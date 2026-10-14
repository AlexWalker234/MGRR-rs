//! Two-point strips (`cEspStrip2p`, PART types 5/6/21/34): ribbons between
//! two moving points, e.g. the base and tip of Raiden's blade.
//!
//! The game keeps a short history of the two points per frame and draws a
//! subdivided strip through it (`cEspStrip2p` init `0x00F2E1E0`: history
//! length `4 + FWK[0]`, `1 + FWK[1]` subdivisions per segment, up to 5
//! extra layers). Raiden's trail is `pl/pl000f.dat` → `pl0010.eff` EST 000:
//! a white core (texture `core 006` frame 23, alpha 3.2, narrowed by 0.1 m)
//! and two blue glow layers (frame 7, colour (0.5, 1.0, 2.1), alpha
//! 0.2 / 0.15, widened by 0.16 / 0.1 m via `FVWK[2]`); records 3–4 are the
//! red variant selected with `PART+0x20` bit `0x04000000` (blue = `0x02000000`).
//! The strip is created by `EspControllerHitStrip` (vtable `0x016D2B0C`)
//! from the attack code. DEVIATION: we drive it from the motion's
//! `AttackTrack` windows (`*_seq.bxm`) and sample the points from the sword
//! model (bone `0x700` of pl0100 + the blade along +Z) ourselves; the
//! Catmull-Rom smoothing and the fade along the strip are approximations.

use crate::sim::{Blend, TexKey};
use crate::{EffectLibrary, PackId};
use glam::{Vec2, Vec3, Vec4};
use std::collections::VecDeque;

/// One layer of a strip effect.
#[derive(Debug, Clone, Copy)]
pub struct TrailLayer {
    pub color: Vec4,
    pub texture: TexKey,
    /// Extra length added at both ends of the blade segment (metres).
    pub widen: f32,
    /// History samples drawn (newest first).
    pub samples: usize,
    pub subdivisions: usize,
    /// The layer record's blend (`TEX+0x25`).
    pub blend: Blend,
    /// Shimmer (refraction) layer and its strength (`TEX+0x28`).
    pub shimmer: Option<f32>,
}

/// The layers of a strip EST.
#[derive(Debug, Clone, Default)]
pub struct TrailStyle {
    pub layers: Vec<TrailLayer>,
}

/// `PART` types created as `cEspStrip2p` (factory registrations in `0x00ECB5E0`).
pub fn is_strip(kind: i16) -> bool {
    matches!(kind, 5 | 6 | 21 | 34)
}

impl TrailStyle {
    /// Layers of `pack`/`id`; `variant_bit` picks among alternative colour
    /// sets (`PART+0x20` bit, e.g. `0x0200_0000` blue / `0x0400_0000` red;
    /// layers without a variant bit are always used).
    pub fn from_effect(lib: &EffectLibrary, pack: PackId, id: u32, variant_bit: u32) -> Option<TrailStyle> {
        let def = lib.effect(pack, id)?;
        let mut layers = Vec::new();
        for r in def.records.iter().filter(|r| is_strip(r.part.kind)) {
            let v = r.part.variant & 0x0600_0000;
            if v != 0 && v & variant_bit == 0 {
                continue;
            }
            // Shader family 1 (`TEX+0x2E`, selector `0x00F5B790`) is the
            // shimmer (refraction) family: record 0 of Raiden's trail is a
            // heat-haze strip whose texture (core 006 frame 23) is a
            // distortion map, not a colour. Drawn as colour it made the
            // trail a broad white sheet; it refracts the frame behind it.
            let shimmer = crate::sim::is_shimmer(&r.texture).then_some(r.texture.rate);
            let Some((tp, tf)) = lib.texture(pack, r.texture.texture) else { continue };
            let fwk = r.free_work.unwrap_or(mgrr_formats::est::FreeWork { shorts: [0; 16] });
            layers.push(TrailLayer {
                color: Vec4::from(r.movement.color),
                shimmer,
                texture: TexKey {
                    pack: tp as u16,
                    file: r.texture.texture,
                    frame: (r.texture.frame as usize % tf.frames.max(1)) as u16,
                },
                widen: r.free_vec.map_or(0.0, |f| f[2]) + r.texture.size,
                samples: fwk.strip_samples(),
                subdivisions: fwk.strip_subdivisions(),
                blend: Blend::from_index(r.texture.blend),
            });
        }
        (!layers.is_empty()).then_some(TrailStyle { layers })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RibbonVertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub color: Vec4,
}

/// Triangle list for one layer.
#[derive(Debug, Clone)]
pub struct Ribbon {
    pub vertices: Vec<RibbonVertex>,
    pub texture: TexKey,
    pub blend: Blend,
    /// A shimmer (refraction) strip: its strength (`TEX+0x28`); the texture
    /// is the distortion map and gives the alpha.
    pub shimmer: Option<f32>,
    /// The object's draw work when the game draws these triangles through
    /// the effect draw table like a quad (strips `0x00F27B30`, trails
    /// `0x00F27760`, beams `0x00F2A550`: world-space vertex streams, the
    /// object's draw type, `0x00F26B40` textures and `0x00F49500` colour).
    pub draw: Option<RibbonDraw>,
}

/// What a game-drawn ribbon needs besides its vertices.
#[derive(Debug, Clone)]
pub struct RibbonDraw {
    pub work: crate::esp::DrawWork,
    /// `g_MatrialColor` (`0x00F49500`, the vertices' colour).
    pub color: Vec4,
    /// The mask texture (`+0x1C`).
    pub mask: Option<TexKey>,
    /// The next flipbook frame (`+0x20`).
    pub blend_texture: Option<TexKey>,
}

/// History of (base, tip) samples, newest first; one per 1/60 s step.
#[derive(Debug, Clone, Default)]
pub struct Trail {
    history: VecDeque<(Vec3, Vec3)>,
    /// 0..1 fade of the whole trail (raised while active, lowered after).
    pub intensity: f32,
}

const MAX_HISTORY: usize = 32;

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, s: f32) -> Vec3 {
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * ((2.0 * p1) + (p2 - p0) * s + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * s3)
}

impl Trail {
    pub fn new() -> Trail {
        Trail::default()
    }

    /// Records this step's blade points. `active` = the attack window is on.
    pub fn step(&mut self, base: Vec3, tip: Vec3, active: bool) {
        self.history.push_front((base, tip));
        self.history.truncate(MAX_HISTORY);
        // Short ramps so the trail does not pop in/out.
        let target = if active { 1.0 } else { 0.0 };
        let rate = if active { 0.5 } else { 0.2 };
        self.intensity += (target - self.intensity) * rate;
        if self.intensity < 0.01 {
            self.intensity = 0.0;
        }
    }

    pub fn clear(&mut self) {
        self.history.clear();
        self.intensity = 0.0;
    }

    /// Moves the whole history with its owner (`cEspStrip2p` update
    /// `0x00F13B20` adds the parent's movement to every stored point): a
    /// lunging slash keeps its trail around the blade instead of smearing
    /// it back along the lunge.
    pub fn shift(&mut self, d: Vec3) {
        for (b, t) in self.history.iter_mut() {
            *b += d;
            *t += d;
        }
    }

    /// One ribbon per layer (empty when inactive).
    pub fn ribbons(&self, style: &TrailStyle, out: &mut Vec<Ribbon>) {
        if self.intensity <= 0.0 {
            return;
        }
        for l in &style.layers {
            let n = l.samples.min(self.history.len());
            if n < 2 {
                continue;
            }
            let h: Vec<(Vec3, Vec3)> = self
                .history
                .iter()
                .take(n)
                .map(|&(b, t)| {
                    let d = (t - b).normalize_or_zero();
                    (b - d * l.widen, t + d * l.widen)
                })
                .collect();
            let sub = l.subdivisions.max(1);
            let mut pts = Vec::new();
            for i in 0..n - 1 {
                let k = |j: isize| h[(i as isize + j).clamp(0, n as isize - 1) as usize];
                for s in 0..sub {
                    let f = s as f32 / sub as f32;
                    pts.push((
                        catmull(k(-1).0, k(0).0, k(1).0, k(2).0, f),
                        catmull(k(-1).1, k(0).1, k(1).1, k(2).1, f),
                    ));
                }
            }
            pts.push(h[n - 1]);
            let last = (pts.len() - 1) as f32;
            let mut vertices = Vec::with_capacity(pts.len() * 6);
            let col = |_u: f32| {
                // The fade along the strip is the texture's own (V runs
                // newest → oldest, `0x00ED6550`); `intensity` ramps the
                // whole strip in / out (DEVIATION: the controller's switch
                // is not traced).
                Vec4::new(l.color.x, l.color.y, l.color.z, l.color.w * self.intensity)
            };
            for (i, w) in pts.windows(2).enumerate() {
                let (u0, u1) = (i as f32 / last, (i + 1) as f32 / last);
                let (c0, c1) = (col(u0), col(u1));
                let a = RibbonVertex { position: w[0].0, uv: Vec2::new(0.0, u0), color: c0 };
                let b = RibbonVertex { position: w[0].1, uv: Vec2::new(1.0, u0), color: c0 };
                let c = RibbonVertex { position: w[1].0, uv: Vec2::new(0.0, u1), color: c1 };
                let d = RibbonVertex { position: w[1].1, uv: Vec2::new(1.0, u1), color: c1 };
                vertices.extend_from_slice(&[a, b, c, b, d, c]);
            }
            out.push(Ribbon { vertices, texture: l.texture, blend: l.blend, shimmer: l.shimmer, draw: None });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ribbon_geometry() {
        let style = TrailStyle {
            layers: vec![TrailLayer {
                color: Vec4::ONE,
                texture: TexKey { pack: 0, file: 6, frame: 23 },
                widen: 0.0,
                samples: 8,
                subdivisions: 6,
                blend: Blend::Additive,
                shimmer: None,
            }],
        };
        let mut t = Trail::new();
        for i in 0..10 {
            let a = i as f32 * 0.2;
            t.step(Vec3::ZERO, Vec3::new(a.cos(), 0.0, a.sin()), true);
        }
        let mut out = Vec::new();
        t.ribbons(&style, &mut out);
        assert_eq!(out.len(), 1);
        // 7 segments x 6 subdivisions -> 42 quads.
        assert_eq!(out[0].vertices.len(), 42 * 6);
        for _ in 0..60 {
            t.step(Vec3::ZERO, Vec3::X, false);
        }
        let mut out = Vec::new();
        t.ribbons(&style, &mut out);
        assert!(out.is_empty());
    }
}
