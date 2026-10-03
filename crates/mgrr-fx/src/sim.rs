//! Emitter and particle simulation for billboard particles (PART type 0,
//! the engine's `espEmt10`), one step per 1/60 s.
//!
//! Re-expressed from (descriptions in `docs/fx.md`):
//! * `0x00F1E9A0` emitter step: spawn timer, interval, count, emission time;
//! * `0x00F119C0` + `0x00EDCEA0` particle spawn: position in the spawn
//!   shape, velocity, rotation/spin, size, colour, alpha decay;
//! * `0x00F0B160` particle step: `0x00EDB1A0` age/lifetime,
//!   `0x00EF8770` acceleration + drag + move, `0x00EF96E0` spin,
//!   `0x00EFA0D0` → `0x00EDB7A0` / `0x00ED4900` size, `0x00F0AEF0` →
//!   `0x00EF9A10` / `0x00ED4600` colour and fade.
//!
//! The game scales per-frame factors for variable time steps
//! (`f / ((dt - f·dt) + f)`); we always step exactly one frame, so they
//! apply as-is.

use crate::rng::Rng;
use crate::{EffectLibrary, PackId, RecordDef};
use glam::{Mat4, Vec2, Vec3, Vec4};
use mgrr_formats::est::{Move, Part};

/// How a sprite is composited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Blend {
    /// Colour × alpha added to the frame (sparks, fire, glows).
    Additive,
    /// Ordinary alpha blending (smoke, dust).
    Alpha,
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

/// One camera-facing quad to draw.
#[derive(Debug, Clone, Copy)]
pub struct Sprite {
    pub position: Vec3,
    /// In-plane rotation (radians).
    pub rotation: f32,
    /// Width, height in metres.
    pub size: Vec2,
    /// Quad pivot in UV units (0.5, 0.5 = centred).
    pub pivot: Vec2,
    /// Linear RGBA; may exceed 1 (the game's colours are HDR-ish).
    pub color: Vec4,
    pub texture: TexKey,
    pub mask: Option<TexKey>,
    pub blend: Blend,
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
    /// Colour/size curve clocks (mode 1).
    color_t: f32,
    size_t: f32,
    faded_in: bool,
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

/// Particle limit per emitter (the game sizes its buffer from the emitter
/// data, `0x00F2C7A0`; this is a safety cap).
const MAX_PARTICLES: usize = 2048;

/// A playing effect: one emitter per supported record.
#[derive(Debug, Clone)]
pub struct EffectInstance {
    pub pack: PackId,
    pub id: u32,
    pub records: Vec<RecordDef>,
    /// Effect → world.
    pub transform: Mat4,
    /// Frames simulated so far.
    pub frame: u32,
    /// Scale applied to particle sizes and spawn offsets (sequence `Scale`).
    pub scale: f32,
    /// Steps since every emitter stopped.
    idle_frames: u32,
    emitters: Vec<EmitterState>,
}

/// PART types simulated as billboard particles.
pub fn is_billboard(part: &Part) -> bool {
    part.kind == 0
}

impl EffectInstance {
    pub fn new(lib: &EffectLibrary, pack: PackId, id: u32, transform: Mat4, seed: u32) -> Option<EffectInstance> {
        let def = lib.effect(pack, id)?;
        let mut emitters = Vec::new();
        for (i, r) in def.records.iter().enumerate() {
            // Other PART types (strips, models, lines, control records) are
            // not simulated here; type-0 records whose texture file does not
            // exist are anchors/dummies.
            if !is_billboard(&r.part) || lib.texture(pack, r.texture.texture).is_none() {
                continue;
            }
            let origin = r.emitter_movement.as_ref().map_or(Vec3::ZERO, |m| Vec3::from(m.offset));
            emitters.push(EmitterState {
                record: i,
                timer: 0.0,
                emitted: 0.0,
                done: false,
                rng: Rng::new(seed.wrapping_mul(31).wrapping_add(i as u32 * 7919)),
                origin,
                particles: Vec::new(),
            });
        }
        Some(EffectInstance { pack, id, records: def.records.clone(), transform, frame: 0, scale: 1.0, idle_frames: 0, emitters })
    }

    /// Number of emitters being simulated.
    pub fn emitter_count(&self) -> usize {
        self.emitters.len()
    }

    pub fn particle_count(&self) -> usize {
        self.emitters.iter().map(|e| e.particles.len()).sum()
    }

    /// All emitters stopped and every particle died.
    pub fn finished(&self) -> bool {
        self.emitters.iter().all(|e| e.done && e.particles.is_empty())
    }

    /// Stops spawning (looping effects end once their particles fade).
    pub fn stop(&mut self) {
        for e in &mut self.emitters {
            e.done = true;
        }
    }

    /// Advances one 1/60 s step.
    pub fn step(&mut self) {
        let scale = self.scale;
        for e in &mut self.emitters {
            let r = &self.records[e.record];
            for p in &mut e.particles {
                step_particle(p, r);
            }
            e.particles.retain(|p| p.alive(r));
            if !e.done {
                emit(e, r, scale);
            }
        }
        // DEVIATION: the game ends a one-shot effect through its control
        // records / effect length (not simulated); particles that never fade
        // (alpha decay 1, no lifetime) are cleared 3 s after emission ended.
        if self.emitters.iter().all(|e| e.done) {
            self.idle_frames += 1;
            if self.idle_frames > 180 {
                for e in &mut self.emitters {
                    e.particles.clear();
                }
            }
        }
        self.frame += 1;
    }

    /// Appends this frame's sprites (world space).
    pub fn sprites(&self, lib: &EffectLibrary, out: &mut Vec<Sprite>) {
        let m = self.transform;
        for e in &self.emitters {
            let r = &self.records[e.record];
            let Some((tex_pack, file)) = lib.texture(self.pack, r.texture.texture) else { continue };
            let frames = file.frames.max(1);
            let mask = (r.part.flags & Part::FLAG_MASK_TEXTURE != 0)
                .then(|| lib.texture(self.pack, r.texture.mask_texture))
                .flatten()
                .map(|(mp, mf)| TexKey {
                    pack: mp as u16,
                    file: r.texture.mask_texture,
                    frame: (r.texture.mask_frame as usize % mf.frames.max(1)) as u16,
                });
            let blend = blend_of(r);
            for p in &e.particles {
                if p.color.w <= 0.0 || p.size.x <= 0.0 {
                    continue;
                }
                let frame = if r.texture.single_frame {
                    r.texture.frame as usize
                } else {
                    // DEVIATION: flipbook rate interpretation is a guess
                    // (TexInfo::frame_rate in percent per game frame).
                    let rate = r.texture.frame_rate as f32 / 100.0 * r.texture.speed.max(0.0);
                    r.texture.frame as usize + (p.age * rate) as usize
                };
                let frame = if r.texture.single_frame { frame % frames } else { frame.min(frames - 1) };
                out.push(Sprite {
                    position: m.transform_point3(p.pos),
                    rotation: p.rot.z,
                    size: Vec2::new(p.size.x, p.size.x * p.size.y) * scale_of(&m),
                    pivot: Vec2::from(r.texture.pivot),
                    color: p.color,
                    texture: TexKey { pack: tex_pack as u16, file: r.texture.texture, frame: frame as u16 },
                    mask,
                    blend,
                });
            }
        }
    }
}

fn scale_of(m: &Mat4) -> f32 {
    m.x_axis.truncate().length()
}

/// DEVIATION: the D3D9 blend state of an effect has not been traced. Masked
/// sprites (`Part::FLAG_MASK_TEXTURE`, smoke/dust with an alpha mask) are
/// alpha blended, everything else additive.
pub fn blend_of(r: &RecordDef) -> Blend {
    if r.part.flags & Part::FLAG_MASK_TEXTURE != 0 {
        Blend::Alpha
    } else {
        Blend::Additive
    }
}

/// `0x00F1E9A0`: run spawn events while the timer is due.
fn emit(e: &mut EmitterState, r: &RecordDef, scale: f32) {
    let em = &r.emitter;
    e.timer -= 1.0;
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
            let p = spawn(&mut e.rng, &r.movement, e.origin, scale);
            e.particles.push(p);
        }
    }
}

fn rand3(rng: &mut Rng, base: [f32; 3], range: [f32; 3]) -> Vec3 {
    Vec3::new(base[0] + rng.signed() * range[0], base[1] + rng.signed() * range[1], base[2] + rng.signed() * range[2])
}

/// `0x00EDCEA0`: initial particle state from `MOVE`.
fn spawn(rng: &mut Rng, m: &Move, origin: Vec3, scale: f32) -> Particle {
    let ext = Vec3::from(m.spawn_extent);
    let shape = match m.spawn_shape {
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
    let pos = origin + (Vec3::from(m.offset) + shape) * scale;
    let vel = if m.flags & Move::FLAG_POLAR_VELOCITY != 0 {
        // Polar form (0x00EDCEA0, flag 0x20000): speed w7 ± w10 along +X,
        // rotated by random angles ± w11 / ± w12 and then by the base
        // angles w8 / w9; angles are in units of 1000° (constant 17.4533
        // = 1000·π/180 at 0x016DF430). DEVIATION: the euler order of the
        // engine helper 0x00DDC1D0 (mode 3) is assumed to be Y·Z.
        const K: f32 = 17.453_293;
        let speed = m.velocity[0] + rng.signed() * m.velocity_random[0];
        let a = rng.signed() * m.velocity_random[1] * K;
        let b = rng.signed() * m.velocity_random[2] * K;
        let spread = glam::Quat::from_rotation_y(a) * glam::Quat::from_rotation_z(b);
        let base = glam::Quat::from_rotation_y(m.velocity[1] * K) * glam::Quat::from_rotation_z(m.velocity[2] * K);
        base * (spread * Vec3::new(speed, 0.0, 0.0)) * scale
    } else {
        rand3(rng, m.velocity, m.velocity_random) * scale
    };
    let deg = std::f32::consts::PI / 180.0;
    let rot = rand3(rng, m.rotation, m.rotation_random) * deg;
    let spin = rand3(rng, m.spin, m.spin_random) * deg;
    let size = Vec2::new(m.size[0] + rng.signed() * m.size_random[0], m.size[1] + rng.signed() * m.size_random[1]);
    let size = Vec2::new(size.x * scale, size.y);
    let size_vel = Vec2::new(
        m.size_velocity[0] + rng.unit() * m.size_velocity_random[0],
        m.size_velocity[1] + rng.unit() * m.size_velocity_random[1],
    );
    let mut color = Vec4::from(m.color);
    for i in 0..4 {
        color[i] += rng.signed() * m.color_random[i];
    }
    let alpha_decay = m.alpha_decay - rng.unit() * m.alpha_decay_random;
    let base_color = color;
    if m.fade_in > 0 {
        color.w = 0.0;
    }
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
        faded_in: m.fade_in <= 0,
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

fn advance_clock(clock: &mut f32, duration: f32, looping: bool) {
    *clock += 1.0;
    if looping {
        if duration <= *clock {
            *clock -= duration;
        }
    } else {
        *clock = clock.min(duration);
    }
}

/// One 1/60 s step of a particle (`0x00F0B160`).
fn step_particle(p: &mut Particle, r: &RecordDef) {
    let m = &r.movement;
    p.age += 1.0;
    // 0x00EF8770: acceleration after its delay, drag, then move.
    if m.flags & Move::FLAG_ACCEL != 0 && m.accel_delay as f32 <= p.age {
        p.vel += Vec3::from(m.accel);
    }
    if m.drag != 1.0 {
        p.vel *= m.drag;
    }
    p.pos += p.vel;
    // 0x00EF96E0: spin with its own drag.
    if m.flags & Move::FLAG_SPIN != 0 {
        if m.spin_drag != 1.0 {
            p.spin *= m.spin_drag;
        }
        p.rot += p.spin;
    }
    // 0x00EFA0D0: size.
    if m.flags & Move::FLAG_SIZE_ANIM != 0 {
        match m.size_mode {
            0 => {
                p.size_vel *= Vec2::from(m.size_damping);
                p.size += p.size_vel;
            }
            1 => {
                let dur = if m.size_curve_frames != 0 { m.size_curve_frames as f32 } else { r.part.lifetime.max(1) as f32 };
                // +0xBC bit 31: loop the curve.
                advance_clock(&mut p.size_t, dur, false);
                let v = curve(p.size_t, dur, &m.size_curve_times, &m.size_curve_values);
                p.size = Vec2::new(p.base_size.x * v, p.base_size.y * v);
            }
            _ => {}
        }
        p.size = p.size.max(Vec2::ZERO);
    }
    // 0x00F0AEF0: fade-in, then the colour mode.
    if m.flags & Move::FLAG_COLOR_ANIM != 0 && r.part.flags2 & 0x1000_0000 == 0 {
        let fade_in = m.fade_in as f32;
        let t = p.age;
        if t <= fade_in {
            p.color.w = t / fade_in * p.base_color.w;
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
                if hold < t && p.alpha_decay != 1.0 {
                    p.color.w *= p.alpha_decay;
                }
                let rgb_delay = m.rgb_decay_delay as f32 + fade_in;
                if rgb_delay < t {
                    p.color.x *= m.rgb_decay[0];
                    p.color.y *= m.rgb_decay[1];
                    p.color.z *= m.rgb_decay[2];
                }
            }
            1 => {
                let dur = if m.color_curve_frames != 0 { m.color_curve_frames as f32 } else { r.part.lifetime.max(1) as f32 };
                advance_clock(&mut p.color_t, dur, false);
                let keys: Vec<Vec4> = m.color_curve.iter().map(|c| Vec4::from(*c)).collect();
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
        RecordDef {
            part: Part::from_bytes(&[0u8; 0x40]),
            movement: mv,
            emitter: em,
            texture: TexInfo::from_bytes(&[0u8; 0xB0]),
            emitter_movement: None,
            free_work: None,
            free_vec: None,
        }
    }

    fn instance(r: RecordDef) -> EffectInstance {
        EffectInstance {
            pack: 0,
            id: 0,
            records: vec![r],
            transform: Mat4::IDENTITY,
            frame: 0,
            scale: 1.0,
            idle_frames: 0,
            emitters: vec![EmitterState {
                record: 0,
                timer: 0.0,
                emitted: 0.0,
                done: false,
                rng: Rng::new(1),
                origin: Vec3::ZERO,
                particles: vec![],
            }],
        }
    }

    #[test]
    fn one_burst_then_fade() {
        let mut fx = instance(record(1, 5, 0));
        fx.step();
        assert_eq!(fx.particle_count(), 5);
        for _ in 0..10 {
            fx.step();
        }
        assert_eq!(fx.particle_count(), 5, "single burst only");
        // Ballistic: rises then falls.
        let y = fx.emitters[0].particles[0].pos.y;
        assert!(y > 0.0);
        for _ in 0..200 {
            fx.step();
        }
        assert!(fx.finished(), "alpha 0.9^n drops below 0.01 and the emitter is done");
    }

    #[test]
    fn continuous_interval() {
        // interval 2 -> an event every 3 frames.
        let mut fx = instance(record(0, 1, 2));
        for _ in 0..30 {
            fx.step();
        }
        let n = fx.particle_count();
        assert!((9..=11).contains(&n), "{n}");
        assert!(!fx.finished());
    }
}
