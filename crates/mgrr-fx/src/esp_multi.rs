//! The GPU multi-particle objects (`esp41`, `esp45`; draw types 0x52..0x5F):
//! the CPU side keeps one object per record emission and fills a draw work
//! the game's vertex shaders (`espshadermultimoveparticle*`,
//! `espshaderpolyline`, `espshaderMultiDirBillbord`) animate a fixed set of
//! random particles with. The particle sets are static meshes the engine
//! builds at start from its generator seeded `0xDEEDBEEF`
//! (`EspPrimitiveWorkMulti*`, `0x00F56DE0` / `0x00F57130` / `0x00F58090`),
//! stored as half floats (`0x00F95C90`); `MultiMesh` rebuilds them
//! bit-for-bit.

use crate::esp::{d3d_mul, Blk, Blocks, Esp, EspRng, StepCtx};
use glam::{Mat4, Vec3, Vec4};

/// `0x00F95C90`: f32 → f16 as the engine converts (mantissa truncated,
/// small values flushed, no NaN handling beyond the exponent clamp).
pub fn f16_exe(x: f32) -> u16 {
    let b = x.to_bits();
    let e = ((b >> 23) & 0xFF) as i32 - 0x70;
    let sign = (b >> 16) & 0x8000;
    let m = b & 0x7F_FFFF;
    if e > 0 {
        let v = m >> 13;
        if e == 0x8F {
            if m != 0 {
                return (v | (v == 0) as u32 | sign | 0x7C00) as u16;
            }
        } else if e < 0x1F {
            return (v | (e as u32) << 10 | sign) as u16;
        }
        return (sign | 0x7C00) as u16;
    }
    if e < -10 {
        return 0;
    }
    ((((m | 0x80_0000) as i32) >> ((1 - e) & 0x1F)) as u32 >> 13 | sign) as u16
}

/// The rejection sampling of `0x00F4FEC0` / `0x00F50A80` / `0x00F57130`:
/// a point in the unit ball (after `limit` tries: the last try normalised,
/// one value discarded).
fn in_ball(rng: &mut EspRng, v: &mut [f32; 4], limit: u32) {
    let len = |v: &[f32; 4]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut l = len(v);
    let mut n = 0;
    while l > 1.0 {
        v[0] = rng.range(-1.0, 1.0);
        v[1] = rng.range(-1.0, 1.0);
        v[2] = rng.range(-1.0, 1.0);
        n += 1;
        if n > limit {
            let f = 1.0 / len(v);
            rng.range(0.0, 1.0);
            v[0] *= f;
            v[1] *= f;
            v[2] *= f;
            return;
        }
        l = len(v);
    }
}

fn rand4(rng: &mut EspRng, lo: f32) -> [f32; 4] {
    std::array::from_fn(|_| rng.range(lo, 1.0))
}

fn half4(v: [f32; 4]) -> [u16; 4] {
    v.map(f16_exe)
}

/// A static particle set: vertex attributes (half4 each) per stream,
/// triangle / point indices, particle count.
#[derive(Debug, Clone)]
pub struct MultiMesh {
    /// Mesh id of the table `0x018D74E0` (12 points, 13 quads, 15 strips).
    pub id: u8,
    /// Streams of vertices; each vertex is `attrs` half4 values.
    pub streams: Vec<Vec<[u16; 4]>>,
    /// Half4 attributes per vertex of each stream (1, or 4 interleaved).
    pub attrs: usize,
    pub indices: Vec<u16>,
    pub particles: u32,
    pub vertices_per_particle: u32,
    pub indices_per_particle: u32,
}

impl MultiMesh {
    /// Mesh 12 (`0x00F56DE0`, 0x400 points, streams A / B).
    pub fn points() -> MultiMesh {
        let n = 0x400;
        let mut rng = EspRng(0xDEED_BEEF);
        let (mut a, mut b) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for _ in 0..n {
            for s in [&mut a, &mut b] {
                let mut v = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(0.0, 1.0)];
                in_ball(&mut rng, &mut v, 10);
                s.push(half4(v));
            }
            for k in 0..8 {
                rng.range(if k % 4 == 3 { 0.0 } else { -1.0 }, 1.0);
            }
        }
        MultiMesh { id: 12, streams: vec![a, b], attrs: 1, indices: Vec::new(), particles: n as u32, vertices_per_particle: 1, indices_per_particle: 0 }
    }

    /// Mesh 13 (`0x00F57130`, 0x400 quads, streams A..D; D's w = random +
    /// corner index).
    pub fn quads() -> MultiMesh {
        let n = 0x400usize;
        let mut rng = EspRng(0xDEED_BEEF);
        let mut s: Vec<Vec<[u16; 4]>> = (0..4).map(|_| Vec::with_capacity(n * 4)).collect();
        for _ in 0..n {
            for (a, st) in s.iter_mut().enumerate() {
                let mut v = rand4(&mut rng, if a < 3 { -1.0 } else { 0.0 });
                if a < 2 {
                    in_ball(&mut rng, &mut v, 10);
                }
                for c in 0..4 {
                    let mut w = v;
                    if a == 3 {
                        w[3] = v[3] + [0.0, 1.0001, 2.0001, 3.0001][c];
                    }
                    st.push(half4(w));
                }
            }
        }
        let mut indices = Vec::with_capacity(n * 6);
        for p in 0..n as u16 {
            let s = 2 + 4 * p;
            indices.extend_from_slice(&[s - 2, s - 1, s, s - 2, s, s + 1]);
        }
        MultiMesh { id: 13, streams: s, attrs: 1, indices, particles: n as u32, vertices_per_particle: 4, indices_per_particle: 6 }
    }

    /// Mesh 15 (`0x00F58090`, 64 strips of 4 rows × 2 sides, one stream of
    /// 4 interleaved attributes; every row of a strip repeats the same
    /// random values with its own `t`).
    pub fn strips() -> MultiMesh {
        let n = 0x40usize;
        let mut rng = EspRng(0xDEED_BEEF);
        let mut verts: Vec<[u16; 4]> = Vec::with_capacity(n * 8 * 4);
        for _ in 0..n {
            let start = rng;
            for k in 0..4u32 {
                rng = start;
                let t = (k as f32 / 3.0).min(0.999);
                let b = rng;
                verts.extend(strip_vertex(&mut rng, 0.0, t));
                rng = b;
                verts.extend(strip_vertex(&mut rng, 1.0, t));
            }
        }
        let mut indices = Vec::with_capacity(n * 18);
        for p in 0..n as u16 {
            let mut s = 1 + 8 * p;
            for _ in 0..3 {
                indices.extend_from_slice(&[s - 1, s, s + 1, s + 1, s, s + 2]);
                s += 2;
            }
        }
        MultiMesh { id: 15, streams: vec![verts], attrs: 4, indices, particles: n as u32, vertices_per_particle: 8, indices_per_particle: 18 }
    }

    /// Indices per particle of mesh `id` (points: 1 vertex).
    pub fn index_count(id: u8) -> Option<u32> {
        match id {
            12 => Some(1),
            13 => Some(6),
            15 => Some(18),
            _ => None,
        }
    }

    /// Particles of mesh `id`.
    pub fn capacity(id: u8) -> u32 {
        match id {
            12 | 13 => 0x400,
            15 => 0x40,
            _ => 0,
        }
    }

    pub fn by_id(id: u8) -> Option<MultiMesh> {
        match id {
            12 => Some(MultiMesh::points()),
            13 => Some(MultiMesh::quads()),
            15 => Some(MultiMesh::strips()),
            _ => None,
        }
    }
}

/// `0x00F50A80`: one strip vertex (4 attributes).
fn strip_vertex(rng: &mut EspRng, side: f32, t: f32) -> [[u16; 4]; 4] {
    std::array::from_fn(|a| {
        let mut v = rand4(rng, if a < 3 { -1.0 } else { 0.0 });
        if a < 2 {
            in_ball(rng, &mut v, 10);
        }
        match a {
            0 => v[3] = t,
            3 => v[3] += side,
            _ => {}
        }
        half4(v)
    })
}

/// The mesh a multi draw type draws (`0x016E151C`).
pub fn mesh_of(draw_type: u16) -> Option<u8> {
    const T: [u8; 17] = [12, 12, 13, 12, 12, 13, 13, 13, 13, 13, 13, 13, 13, 13, 14, 15, 13];
    (0x4F..=0x5F).contains(&draw_type).then(|| T[(draw_type - 0x4F) as usize])
}

/// Vertex layout of a multi draw: for each of the shader's inputs
/// (position, texcoord 0, 1, 2) the stream and byte offset it reads, from
/// the vertex declarations (`0x00EC49B0`: `0x016D9260` .. `0x016D92E8`)
/// and the stream bindings of the variant (`0x018D74A0` / `0x018D74B8`,
/// `0x018D74D8`). `None` = not declared (D3D9's default).
pub fn layout(draw_type: u16, variant: u8) -> [Option<(usize, u32)>; 4] {
    let v = (variant as usize).min(5);
    match mesh_of(draw_type) {
        Some(12) => [Some((0, 0)), Some((1, 0)), None, None],
        Some(13) => {
            // Streams A..D bound in the variant's order.
            const THREE: [[usize; 3]; 6] = [[0, 1, 3], [0, 2, 3], [1, 0, 3], [1, 2, 3], [2, 0, 3], [2, 1, 3]];
            const FOUR: [[usize; 4]; 6] = [[0, 1, 2, 3], [0, 2, 1, 3], [1, 0, 2, 3], [1, 2, 0, 3], [2, 0, 1, 3], [2, 1, 0, 3]];
            if matches!(draw_type, 0x51 | 0x56..=0x58) {
                let s = THREE[v];
                [Some((s[0], 0)), Some((s[1], 0)), None, Some((s[2], 0))]
            } else {
                let s = FOUR[v];
                [Some((s[0], 0)), Some((s[1], 0)), Some((s[2], 0)), Some((s[3], 0))]
            }
        }
        Some(15) => {
            if v & 1 == 0 {
                [Some((0, 0)), Some((0, 8)), Some((0, 16)), Some((0, 24))]
            } else {
                [Some((0, 0)), Some((0, 16)), Some((0, 8)), Some((0, 24))]
            }
        }
        _ => [None; 4],
    }
}

/// The per-type state of a multi object.
#[derive(Debug, Clone, Default)]
pub struct Multi {
    /// PART type (41 or 45).
    pub kind: i16,
    /// The position the object keeps (`+0x450`).
    pub saved: Vec4,
    /// Particles (`+0x49E` / `+0x4A8`).
    pub count: u16,
    /// Shader time and its speed.
    pub t: f32,
    pub t_speed: f32,
    /// Type 41: draw selector (`+0x480`, "RSVWX").
    pub mode: i32,
    /// The stream variant (`+0x49C` / `+0x4AA`).
    pub variant: u8,
    /// Distance fade start / length / floor (`FVWK` w3..5) and its value.
    pub far: [f32; 3],
    pub fade: f32,
    /// Type 41: random offset (`+0x460`) and sizes (`+0x494`, `+0x498`).
    pub offset: Vec3,
    pub size2: [f32; 2],
    /// Type 45: alpha (`+0x490`) and its start, delay, decay, `+0x498` /
    /// `+0x49C`, screen-size compensation (`+0x474`) and size (`+0x488`).
    pub alpha: f32,
    pub alpha0: f32,
    pub delay: f32,
    pub decay: f32,
    pub p498: f32,
    pub p49c: f32,
    pub screen_k: f32,
    pub cam_dist: f32,
    pub size: f32,
    pub selector: u32,
    /// `+0x108` (type 41).
    pub p108: f32,
}

/// One multi draw (the draw work's fields the multi draw functions read).
#[derive(Debug, Clone, Copy)]
pub struct MultiDraw {
    pub draw_type: u16,
    pub variant: u8,
    pub count: u32,
    /// The object's world matrix (`+0x40`, with the pivot shift).
    pub world: Mat4,
    pub color: Vec4,
    /// `+0x90..+0x130` as vec4s (index = (offset − 0x90) / 16).
    pub c: [[f32; 4]; 10],
}

impl MultiDraw {
    pub fn get(&self, off: usize) -> [f32; 4] {
        self.c[(off - 0x90) / 16]
    }
}

impl Multi {
    /// `0x00F372B0` (41) / `0x00F37C90` (45) after the base init.
    pub fn init(o: &mut Esp, b: &Blocks, r: &crate::RawRecord) -> Option<Multi> {
        let fwk = Blk(r.block(8).unwrap_or(&[]));
        let fvwk = Blk(r.block(7).unwrap_or(&[]));
        let mv = &b.mv;
        let mut m = Multi { kind: o.kind, ..Multi::default() };
        match o.kind {
            41 => {
                if fwk.is_empty() || fwk.s(0) < 1 {
                    return None;
                }
                m.count = fwk.s(0) as u16;
                m.t = fwk.s(2) as f32;
                m.t_speed = fwk.s(4) as f32 * 0.01;
                m.mode = fwk.c(0x10) as i32;
                m.variant = fwk.b(0x17);
                if !fvwk.is_empty() {
                    m.far = [fvwk.f(3), fvwk.f(4), fvwk.f(5)];
                    let x = o.rng.range(-fvwk.f(12), fvwk.f(12));
                    let y = o.rng.range(-fvwk.f(13), fvwk.f(13));
                    let z = o.rng.range(-fvwk.f(14), fvwk.f(14));
                    m.offset = Vec3::new(x, y, z);
                }
                if m.t_speed == 0.0 {
                    m.t_speed = 1.0;
                }
                if !(0..=5).contains(&m.mode) {
                    return None;
                }
                o.draw_type = [0x52, 0x53, 0x56, 0x57, 0x58, 0][m.mode as usize];
                if matches!(m.mode, 2..=4) {
                    o.size.x = mv.f(0x21);
                    o.size.y = mv.f(0x20);
                    o.size.w = mv.f(0x58);
                }
                if o.draw_type == 0x58 {
                    o.f30 |= 0x0100_1000;
                }
                m.saved = o.pos;
                o.f38 |= 0x10_0000;
                o.bone_scale = 1.0;
                o.f3c |= 0x8000;
                m.variant = if m.variant == 0 {
                    (o.rng.range(0.0, 1.0) * 5.9) as i32 as u8
                } else if m.variant > 6 {
                    return None;
                } else {
                    m.variant - 1
                };
            }
            45 => {
                m.alpha = 1.0;
                if !fwk.is_empty() {
                    if fwk.s(0) < 1 {
                        return None;
                    }
                    m.count = fwk.s(0) as u16;
                    m.t = fwk.s(2) as f32;
                    m.t_speed = fwk.s(4) as f32 * 0.01;
                    m.alpha += fwk.s(6) as f32 * 0.1;
                    m.delay += fwk.s(10) as f32;
                    m.decay = fwk.s(12) as f32 * 0.01;
                    m.p498 = fwk.s(14) as f32 * 0.1;
                    m.screen_k = fwk.c(0x11) as f32 * 0.005;
                    m.selector = fwk.c(0x16) as i32 as u32;
                    m.variant = fwk.b(0x17);
                }
                m.alpha0 = m.alpha;
                m.p49c = m.p498;
                if !fvwk.is_empty() {
                    m.far = [fvwk.f(3), fvwk.f(4), fvwk.f(5)];
                }
                if m.t_speed == 0.0 {
                    m.t_speed = 1.0;
                }
                if m.selector > 2 {
                    return None;
                }
                o.draw_type = [0x5E, 0x5F, 0][m.selector as usize];
                m.variant = if m.variant == 0 {
                    (o.rng.range(0.0, 1.0) * 1.99) as i32 as u8
                } else {
                    m.variant - 1
                };
                o.size.x = mv.f(0x21);
                o.size.y = mv.f(0x20);
                o.size.w = mv.f(0x58);
                m.saved = o.pos;
                o.f38 |= 0x10_0000;
                o.f3c |= 0x8000 | 0x4000_0000;
                o.f30 &= !0x4000;
                o.f30 &= !0x0200_0000;
                o.vel = Vec4::ZERO;
                m.cam_dist = -1.0;
            }
            _ => return None,
        }
        Some(m)
    }

    /// `0x00F1BE10` (41) / `0x00F1C960` (45).
    pub fn step(&mut self, o: &mut Esp, b: &Blocks, ctx: &StepCtx, eye: Vec3, fov_tan: f32) {
        let was_attached = o.attached;
        o.pos = self.saved;
        o.step_move(b, ctx);
        o.world(b, ctx.bone.as_ref());
        o.draw_size(b, ctx.bone.as_ref());
        o.radius = 500.0;
        let wpos = o.wpos.truncate();
        let fade_of = |far: &[f32; 3]| {
            if far[1] != 0.0 && far[0] * far[0] < wpos.distance_squared(eye) {
                let f = ((wpos.distance(eye) - far[0]) / far[1]).min(1.0);
                let g = (1.0 - f) * (1.0 - f);
                if g <= far[2] {
                    far[2]
                } else {
                    g
                }
            } else {
                1.0
            }
        };
        match self.kind {
            41 => {
                self.t += self.t_speed * o.dt;
                if matches!(self.mode, 2..=4) {
                    self.size2 = [o.draw_size.x, o.draw_size.y];
                }
                self.p108 = if o.f3c & 0x4000_0000 == 0 { o.draw_size.x } else { 1.0 };
                o.draw_size.x = 1.0;
                o.draw_size.y = 1.0;
                self.track(o, was_attached);
                self.fade = fade_of(&self.far);
                if self.fade <= 0.01 {
                    o.f30 |= crate::esp::F30_DEAD;
                }
                self.fade = self.fade.min(1.0);
            }
            _ => {
                self.t += self.t_speed * o.dt;
                let x = o.draw_size.x;
                self.size = x;
                if self.screen_k != 0.0 {
                    if self.cam_dist == -1.0 {
                        self.cam_dist = wpos.distance(eye);
                    }
                    let k = (self.screen_k / (x / (fov_tan * self.cam_dist + 2.0))).clamp(0.4, 1.0);
                    self.size = x * k;
                }
                o.draw_size.x = o.inst_scale;
                o.draw_size.y = o.inst_scale;
                if self.decay != 0.0 {
                    if self.delay > 0.0 {
                        self.delay -= o.dt;
                    } else {
                        self.alpha *= crate::esp::rate(self.decay, o.dt);
                        if self.alpha < 0.01 {
                            o.f30 |= crate::esp::F30_DEAD;
                        }
                    }
                }
                self.track(o, was_attached);
                self.fade = fade_of(&self.far);
                self.p498 = self.alpha / self.alpha0 * self.p49c;
            }
        }
    }

    /// Keeps the object where it was put (or where it was when it let go
    /// of its bone).
    fn track(&mut self, o: &mut Esp, was_attached: bool) {
        if !o.attached && was_attached {
            self.saved = o.pos;
        } else {
            o.pos = self.saved;
        }
    }

    /// The draw work (`0x00F47730` R / S, `0x00F48000` V / W / X,
    /// `0x00F48C80` 0x5E, `0x00F48FC0` 0x5F), with the object's oriented
    /// world matrix `world` (`0x00F0D230`) and colour.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_work(&self, o: &Esp, b: &Blocks, r: &crate::RawRecord, world: Mat4, color: Vec4, cam_fwd: Vec3) -> MultiDraw {
        let fwk = Blk(r.block(8).unwrap_or(&[]));
        let fvwk = Blk(r.block(7).unwrap_or(&[]));
        let mv = &b.mv;
        let tex = &b.tex;
        let mut c = [[0.0f32; 4]; 10];
        let mut color = color;
        let mut world = world;
        let pivot_shift = |w: &mut Mat4, p: Vec3| {
            let d = w.transform_vector3(p);
            w.w_axis += d.extend(0.0);
        };
        let spd = [mv.f(7), mv.f(8), mv.f(9), 0.0];
        let rspd = [mv.f(10), mv.f(11), mv.f(12), mv.f(13)];
        let gravity = |world: &Mat4, local: bool| -> [f32; 4] {
            let g = Vec3::new(mv.f(0x55), mv.f(0x56), mv.f(0x57));
            if g == Vec3::ZERO {
                return [0.0; 4];
            }
            let g = if local { world.inverse().transform_vector3(g) } else { g };
            // The manager's `+0x1ED0` (1 while effects use gravity) × 0.5.
            let k = 0.5;
            [g.x * k, g.y * k, g.z * k, 0.0]
        };
        let part_flags = b.part.u(1);
        let count;
        match o.draw_type {
            0x52 | 0x53 => {
                color.w *= self.fade;
                pivot_shift(&mut world, Vec3::new(-0.5, -0.5, 0.0));
                count = (self.count as f32 * self.fade).round_ties_even() as u32;
                put(&mut c, 0x90, [self.t, tex.f(0xA) * 0.2, 0.0, 0.0]);
                put(&mut c, 0xA0, [0.0, 0.0, 0.0, self.p108 * 48.0]);
                let mut d = spd;
                d[3] = mv.f(0x56);
                put(&mut c, 0xD0, d);
                put(&mut c, 0xE0, rspd);
                let fo = if fvwk.is_empty() { [0.0; 4] } else { [self.offset.x + fvwk.f(0), self.offset.y + fvwk.f(1), self.offset.z + fvwk.f(2), 0.0] };
                put(&mut c, 0x110, fo);
                if o.draw_type == 0x52 {
                    if fwk.is_empty() {
                        put(&mut c, 0x100, [0.005, 0.005, 1.0, 0.0]);
                    } else {
                        put(&mut c, 0x100, [(fwk.c(0x11) as f32 * 0.1).max(0.005), (fwk.c(0x12) as f32 * 0.1).max(0.005), fwk.s(8) as f32, 0.0]);
                    }
                } else {
                    let k = tex.f(0xF);
                    put(&mut c, 0x120, [tex.f(0xC) * k, tex.f(0xD) * k, tex.f(0xE) * k, 0.0]);
                }
            }
            0x56..=0x58 => {
                pivot_shift(&mut world, Vec3::new(-tex.f(5), -tex.f(6), 0.0));
                count = (self.count as f32 * self.fade).round_ties_even() as u32;
                put(&mut c, 0x90, [self.t, mv.f(0x23) / mv.f(0x21), self.size2[0], self.size2[1]]);
                if fvwk.is_empty() {
                    put(&mut c, 0x100, [0.005, 0.005, 0.0, 0.0]);
                } else {
                    put(&mut c, 0x110, [self.offset.x + fvwk.f(0), self.offset.y + fvwk.f(1), self.offset.z + fvwk.f(2), 0.0]);
                    let k = 0.017_444_445;
                    put(&mut c, 0xF0, [fvwk.f(6) * k, fvwk.f(7) * k * 0.1, fvwk.f(8) * k * 0.1, if part_flags & 0x1_0000 != 0 { 1.0 } else { 0.0 }]);
                    put(&mut c, 0x100, [fvwk.f(9), fvwk.f(10), 0.0, 0.0]);
                }
                if fvwk.is_empty() {
                    put(&mut c, 0xF0, [0.0, 0.0, 0.0, if part_flags & 0x1_0000 != 0 { 1.0 } else { 0.0 }]);
                }
                let mut a = c[(0x110 - 0x90) / 16];
                a[3] = if part_flags & 0x2_0000 != 0 { 1.0 } else { 0.0 };
                put(&mut c, 0x110, a);
                let mut p = c[(0x100 - 0x90) / 16];
                let local = if fwk.is_empty() {
                    p[2] = 1.0;
                    p[3] = 0.0;
                    false
                } else {
                    p[2] = fwk.s(8) as f32;
                    p[3] = fwk.c(0x14) as f32 * 0.01;
                    fwk.c(0x13) != 0
                };
                put(&mut c, 0x100, p);
                put(&mut c, 0xD0, spd);
                put(&mut c, 0xE0, rspd);
                put(&mut c, 0x120, gravity(&world, local));
                if o.draw_type == 0x58 {
                    let rate = tex.f(0xA);
                    let s = if o.f38 & 0x100 == 0 { -0.5 } else { 0.0 };
                    put(&mut c, 0xA0, [rate * -0.1, rate * 0.1, s, s]);
                }
            }
            0x5E => {
                color.w *= self.fade;
                pivot_shift(&mut world, Vec3::new(-tex.f(5), -tex.f(6), 0.0));
                count = (self.count as f32 * self.fade).round_ties_even() as u32;
                put(&mut c, 0x90, [self.t, self.alpha, self.size, self.p498]);
                let fo = if fvwk.is_empty() { [0.0; 4] } else { [fvwk.f(0), fvwk.f(1), fvwk.f(2), 0.0] };
                let mut fo = fo;
                fo[3] = if part_flags & 0x2_0000 != 0 { 1.0 } else { 0.0 };
                put(&mut c, 0x110, fo);
                let mut d = spd;
                d[3] = if fwk.is_empty() { 0.0 } else { fwk.s(8) as f32 };
                put(&mut c, 0xD0, d);
                put(&mut c, 0xE0, rspd);
                let local = !fwk.is_empty() && fwk.b(0x10) != 0;
                let mut g = gravity(&world, local);
                g[3] = if part_flags & 0x4_0000 != 0 { 1.0 } else { 0.0 };
                put(&mut c, 0x120, g);
                // `g_CamVec`: the view direction in the object's space,
                // w = the size randomness (MOVE w35 / w33).
                let cv = world.inverse().transform_vector3(cam_fwd);
                put(&mut c, 0xF0, [cv.x, cv.y, cv.z, mv.f(0x23) / mv.f(0x21)]);
            }
            0x5F => {
                color.w *= self.fade;
                pivot_shift(&mut world, Vec3::new(-tex.f(5), -tex.f(6), 0.0));
                count = self.count as u32;
                let p94 = if fwk.is_empty() { 0.0 } else { fwk.s(6) as f32 * 0.1 };
                put(&mut c, 0x90, [o.age, p94, self.size, 1.0]);
                let k = 0.017_444_445;
                let mut fo = [0.0f32; 4];
                let mut rot = [0.0f32; 4];
                if !fvwk.is_empty() {
                    fo = [fvwk.f(0), fvwk.f(1), fvwk.f(2), 0.0];
                    rot = [fvwk.f(3) * k, fvwk.f(4) * k * 0.1, fvwk.f(5) * k * 0.1, 0.0];
                }
                fo[3] = if part_flags & 0x2_0000 != 0 { 1.0 } else { 0.0 };
                rot[3] = if part_flags & 0x1_0000 != 0 { 1.0 } else { 0.0 };
                put(&mut c, 0x110, fo);
                put(&mut c, 0xF0, rot);
                let mut d = spd;
                d[3] = mv.f(0x56);
                put(&mut c, 0xD0, d);
                put(&mut c, 0xE0, rspd);
            }
            _ => count = 0,
        }
        MultiDraw { draw_type: o.draw_type, variant: self.variant, count, world, color, c }
    }
}

fn put(c: &mut [[f32; 4]; 10], off: usize, v: [f32; 4]) {
    c[(off - 0x90) / 16] = v;
}

/// `g_CamVec` of draw type 0x5F (the camera block's view direction).
pub fn cam_vec(cam_fwd: Vec3) -> [f32; 4] {
    [cam_fwd.x, cam_fwd.y, cam_fwd.z, 0.0]
}

/// `g_RotMatrix` of draw types 0x56..0x58 (`0x009CDF70`): the transposed
/// world × view rotation (translation removed); identity on the screen.
pub fn rot_matrix(world: &Mat4, view: &Mat4, screen: bool) -> Mat4 {
    if screen {
        return Mat4::IDENTITY;
    }
    let mut m = d3d_mul(*world, *view);
    m.w_axis = Vec4::W;
    m.transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_conversion() {
        assert_eq!(f16_exe(1.0), 0x3C00);
        assert_eq!(f16_exe(-2.0), 0xC000);
        assert_eq!(f16_exe(0.0), 0);
        // Truncation, not rounding: 1 + 2^-11 + 2^-12 stays 1.0.
        assert_eq!(f16_exe(1.0 + 1.0 / 2048.0 + 1.0 / 4096.0), 0x3C00);
    }

    #[test]
    fn meshes_have_their_sizes() {
        let p = MultiMesh::points();
        assert_eq!(p.streams[0].len(), 0x400);
        let q = MultiMesh::quads();
        assert_eq!(q.streams[3].len(), 0x1000);
        assert_eq!(q.indices.len(), 0x400 * 6);
        let s = MultiMesh::strips();
        assert_eq!(s.streams[0].len(), 64 * 8 * 4);
        assert_eq!(s.indices.len(), 0x480);
    }
}
