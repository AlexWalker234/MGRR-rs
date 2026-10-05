//! `esp32`, the bouncing debris: a model particle (the effect model `TEX`
//! h4, drawn with its own materials) that ray-casts its motion against the
//! world every ~4 frames and bounces.
//!
//! * init `0x00F35BC0`: `FWK` s0 the collision mode (0 none, 1..3 bounce),
//!   s1 / s2 the restitution of Y / XZ in %, s3 the bounces (0 = endless),
//!   s4 when to start the group s5 (1 / 2 every bounce, 4 the first, 5 the
//!   last; 2 / 3 die after the last bounce), s6 · 0.01, s7 the hit filter
//!   (1 bounce only on the stage, 2 effects only on the stage), byte 0x13 /
//!   0x14 a group started at once, bytes 0x10 / 0x12 the model's motion
//!   speed; `0x00F26E90` (the `FVWK` UV scroll `0x00EC94A0`, `FWK` bytes
//!   0x16 / 0x17 / 0x15 / 0x11, the colour texture `TEX` h6 with `PART+4`
//!   0x8000000), `0x00F27000` (the model), `0x00EE0710` (its batches, render
//!   settings); the first check after 6 frames (`0x018D6B5C`).
//! * update `0x00F2A8A0`: the shared step; every 3.999 frames (`0x018D6B60`)
//!   the segment from the last check to `position + velocity · dt` is cast
//!   (`0x009D60A0`, mask 0x15, "EffectHitSystemProxy"; the first segment is
//!   skipped); a hit reflects the velocity about the normal and scales it
//!   by the restitution, moves the object to the hit, counts a bounce,
//!   stops all motion after the last one, starts the group at the hit
//!   (rotation from the normal); `0x00F26E60` → `0x00EFEE50` (the model
//!   matrix) / `0x00F22BB0` (colour, texture, UV scroll).

use crate::esp::{Blk, Blocks, Camera, Esp};
use crate::esp_model::{model_world, ModelDraw, ModelRender, ModelTexture, UvScroll};
use glam::{Mat4, Vec3, Vec4};

/// A world ray test: the first hit on the segment `from → to` as (point,
/// normal, on the stage `0x009D6110`).
pub type RayFn<'a> = &'a dyn Fn(Vec3, Vec3) -> Option<(Vec3, Vec3, bool)>;

/// A group of this object's effect to start (`0x00F42780` / `0x00F42B60`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupStart {
    pub group: u8,
    pub at: Vec3,
    /// Rotation (radians, X→Y→Z) of the started group.
    pub rot: Vec3,
}

/// The type-32 state (`+0x450..+0x4F4`).
#[derive(Debug, Clone, Default)]
pub struct DebrisProxy {
    pub mode: i32,
    pub rest_y: f32,
    pub rest_xz: f32,
    /// Bounces left (−1 = endless, 0 = at rest).
    pub bounces: i32,
    pub fx_mode: i32,
    pub fx_group: i32,
    pub filter: i32,
    /// `FWK` s3 as read (the "first bounce" test of `fx_mode` 4).
    pub bounces0: i32,
    /// `+0x4B0` the last checked position, `+0x4C0` frames to the next
    /// check, `+0x4F0` checks made.
    pub last: Vec4,
    pub timer: f32,
    pub checks: u32,
    pub model: u16,
    pub first: u8,
    pub last_batch: u8,
    /// `TEX` h6 (`PART+4` 0x8000000): the colour texture; with `PART+4`
    /// 0x1000 also bound as kind 5.
    pub texture: Option<u16>,
    pub scroll: Option<UvScroll>,
    pub layer: i32,
    pub group_kind: i32,
}

impl DebrisProxy {
    /// `0x00F35BC0` after the shared init; `batches` = the model's batch
    /// count. Returns the state and the group to start now (byte 0x13).
    pub fn init(o: &mut Esp, b: &Blocks, fwk: &Blk, fvwk: &Blk, batches: Option<usize>) -> Option<(DebrisProxy, Option<GroupStart>)> {
        let mut p = DebrisProxy { bounces: -1, ..Default::default() };
        let mut start = None;
        if !fwk.is_empty() {
            p.mode = fwk.s(0) as i32;
            p.rest_y = fwk.s(2) as f32;
            p.rest_xz = fwk.s(4) as f32;
            p.bounces = fwk.s(6) as i32;
            p.bounces0 = p.bounces;
            p.fx_mode = fwk.s(8) as i32;
            p.fx_group = fwk.s(0xA) as i32;
            p.filter = fwk.s(0xE) as i32;
            if p.bounces == 0 {
                p.bounces = -1;
            }
            if fwk.c(0x13) != 0 && o.f30 & 0x10 == 0 {
                start = Some(GroupStart { group: fwk.c(0x14) as u8, at: o.wpos.truncate(), rot: Vec3::ZERO });
            }
        }
        // `0x00F26E90`.
        if !fvwk.is_empty() {
            p.scroll = Some(UvScroll::from_words(std::array::from_fn(|i| fvwk.f(i)), &mut o.rng));
        }
        let pick = if fwk.is_empty() { -1 } else { fwk.c(0x17) as i32 - 1 };
        if o.f38 & 0x0800_0000 != 0 {
            let t = b.tex.h(6);
            if !matches!(t, 0xFC..=0xFF) {
                p.texture = Some(t);
            }
        }
        // `0x00F27000`: the model `TEX` h4; `0x00EE0710` the batches.
        p.model = b.tex.h(4);
        let n = batches? as i32;
        if n == 0 {
            return None;
        }
        let pick = match pick {
            -1 => -1,
            -2 => o.rng.int(0, (n - 1) as u16) as i32,
            v if v < 0 => 0,
            v => v.min(n - 1),
        };
        (p.first, p.last_batch) = if pick < 0 { (0, (n - 1).min(255) as u8) } else { (pick as u8, pick as u8) };
        let layer = b.part.c(0x16) as i32;
        (p.group_kind, p.layer) = if o.f3c & 0x0200_0000 == 0 {
            (0, match layer {
                -0x40 => 9999,
                0x3F => -9999,
                l => l,
            })
        } else if layer < 0x14 {
            (1, layer)
        } else {
            (2, layer - 0x14)
        };
        if p.mode >= 4 || p.rest_y > 100.0 || p.rest_xz > 100.0 || !(0..6).contains(&p.fx_mode) {
            return None;
        }
        if (1..4).contains(&p.mode) {
            p.last = o.wpos;
        }
        p.timer = 6.0;
        o.f38 |= 0x10_0000;
        Some((p, start))
    }

    /// `0x00F2A8A0` after the shared step: the collision checks. Returns
    /// the group started by a bounce.
    pub fn collide(&mut self, o: &mut Esp, ray: Option<RayFn>) -> Option<GroupStart> {
        if let Some(s) = self.scroll.as_mut() {
            s.step(o.dt);
        }
        if self.bounces == 0 || o.f30 & 0xC000_0000 != 0 {
            return None;
        }
        self.timer -= o.dt;
        if self.timer > 0.0 || !(1..4).contains(&self.mode) {
            return None;
        }
        self.timer = 3.999;
        let from = self.last;
        let to = o.wpos + o.vel * o.dt;
        self.last = to;
        self.checks += 1;
        if self.checks <= 1 {
            return None;
        }
        let (p, n, stage) = ray?(from.truncate(), to.truncate())?;
        if !stage && self.filter == 1 {
            return None;
        }
        self.bounces -= 1;
        if !o.attached {
            self.last = (p + n * 0.001).extend(self.last.w);
            o.pos = p.extend(o.pos.w);
        }
        // Reflect about the normal, then the restitution.
        let v = o.vel.truncate();
        let r = v - 2.0 * v.dot(n) * n;
        let k = self.rest_xz / 100.0;
        o.vel = Vec3::new(r.x * k, r.y * (self.rest_y / 100.0), r.z * k).extend(o.vel.w);
        if self.bounces == 0 {
            o.vel = Vec4::new(0.0, 0.0, 0.0, from.w);
            o.acc = Vec4::new(0.0, 0.0, 0.0, from.w);
            o.wind = Vec4::new(0.0, 0.0, 0.0, from.w);
            o.spin = Vec4::new(0.0, 0.0, 0.0, from.w);
            o.user = 0;
        }
        let mut start = None;
        if stage || self.filter != 2 {
            let fire = match self.fx_mode {
                1 | 2 => true,
                4 => self.bounces == self.bounces0 - 1,
                5 => self.bounces == 0,
                _ => false,
            };
            if o.f30 & 0x10 == 0 && fire {
                // The rotation from the normal (`0x00F2AE39`).
                let e = n.y.atan2((n.z * n.z + n.x * n.x).sqrt());
                let rot = Vec3::new((std::f32::consts::FRAC_PI_2 - e) - n.x * std::f32::consts::FRAC_PI_2, n.x.atan2(n.z), -n.x * 90.0 * 0.017_453_292);
                start = Some(GroupStart { group: self.fx_group as u8, at: p, rot });
            }
            if matches!(self.fx_mode, 2 | 3) && self.bounces < 1 {
                o.f30 |= crate::esp::F30_DEAD;
            }
        }
        start
    }

    /// `0x00EFEE50` / `0x00F22BB0`: the model draw (`inst_alpha` = the
    /// instance's alpha).
    pub fn draw(&self, o: &Esp, b: &Blocks, cam: &Camera, bone: Option<&Mat4>, inst_alpha: f32) -> ModelDraw {
        let alpha = o.col.w * o.vis * inst_alpha;
        let pivot = Vec3::new(b.tex.f(5) - 0.5, b.tex.f(6) - 0.5, 0.0);
        let uv = match &self.scroll {
            Some(s) if s.flags & 1 != 0 => [s.scale[0], -s.scale[1], s.offset[0], s.offset[1]],
            Some(s) => [1.0, -1.0, s.offset[0], s.offset[1]],
            None => [1.0, -1.0, 0.0, 0.0],
        };
        let mut textures = Vec::new();
        if let Some(file) = self.texture {
            textures.push(ModelTexture { kind: 1, file, frame: o.frame, uv });
            if o.f38 & 0x1000 != 0 {
                textures.push(ModelTexture { kind: 5, file, frame: o.frame, uv });
            }
        }
        ModelDraw {
            model: self.model,
            world: model_world(o, b, cam, bone, 0, pivot),
            first: self.first,
            last: self.last_batch,
            visible: o.f30 & 0xC000_0000 == 0,
            shader: None,
            color: o.col.truncate().extend(alpha),
            consts: [0.0; 20],
            textures,
            render: ModelRender { layer: self.layer, group: self.group_kind, ..Default::default() },
            tex_2c: b.tex.b(0x2C),
            part_17: b.part.b(0x17),
        }
    }
}
