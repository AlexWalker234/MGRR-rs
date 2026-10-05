//! `esp18`, the lens flare: the object projects its source (itself, or the
//! sun) to the screen and draws the records of another EST group as a
//! chain of screen quads along the line through the screen centre. The
//! elements are not simulated: each frame takes their `MOVE` rotation,
//! colour and size and their `TEX` texture as they are.
//!
//! * init `0x00F32270`: `FWK` s0 where the elements come from (0 a group of
//!   this effect, 1 a core EST, 3 an EST of this pack; 2 fails), s1 the EST,
//!   s2 the group, s3 / s4 the facing-angle limit / full angle, s5 the
//!   screen-edge band (percent; < 0 beyond the edge), s6 / s7 the far /
//!   fade-start distance, byte 0x10 follow the camera roll, byte 0x11 how
//!   many elements keep their alpha near the centre, byte 0x12 the sun,
//!   byte 0x13 the sun's extra visibility, byte 0x17 an occlusion query;
//!   `FVWK` f0 the spacing (`+0x490`, 0 → 1), f11 / f12..14 a clamp sphere.
//!   The object draws with draw type 1 (`EspShaderPixelNoClip`).
//! * update: `0x00F12A40` (the plain step).
//! * draw `0x00F32A90`: the fades (edge bands, the source's near / far
//!   fades, facing angle, distance), then each element (`0x00F29530`).

use crate::esp::{euler_xyz, Blk, Blocks, Esp};
use glam::{Mat4, Vec2, Vec3, Vec4};

const W: f32 = 1280.0;
const H: f32 = 720.0;

/// The type-18 state (`+0x458..+0x4B8`).
#[derive(Debug, Clone, Default)]
pub struct FlareProxy {
    /// `+0x45C` element source: 0 own group, 1 core EST, 3 own pack EST.
    pub mode: i16,
    /// `+0x458` the EST.
    pub est: i16,
    /// `+0x460` the group (0xFF for core ESTs).
    pub group: u8,
    /// `+0x464` / `+0x468` the facing-angle limits (doubled degrees).
    pub angle: (u32, u32),
    /// `+0x46C` / `+0x470` the outer, `+0x474` / `+0x478` the inner edge
    /// distances (pixels from the centre).
    pub outer: Vec2,
    pub inner: Vec2,
    /// `+0x47C` / `+0x480` far / fade-start distance.
    pub far: f32,
    pub near: f32,
    /// `+0x484` follow the camera roll.
    pub roll: bool,
    /// FWK byte 0x11: elements up to this index keep their alpha near
    /// the centre (`0x009D4A80`).
    pub keep: i32,
    /// `+0x488` the source is the sun.
    pub sun: bool,
    /// `+0x490` the spacing.
    pub spread: f32,
    /// `+0x48C` / `+0x498` an occlusion query (the record's size ≠ 0).
    pub query: bool,
}

/// One element to draw (pixels of 1280×720 from the centre, y down).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlareElement {
    /// Index into the element records.
    pub index: usize,
    pub pixel: Vec2,
    pub rot: Vec3,
    pub size: Vec2,
    pub color: Vec4,
}

impl FlareProxy {
    /// `0x00F32270` (after the shared init). `None` when it fails.
    pub fn init(o: &mut Esp, mv: &Blk, fwk: &Blk, fvwk: &Blk) -> Option<FlareProxy> {
        let s = |i: usize| if fwk.is_empty() { 0 } else { fwk.s(i * 2) };
        let b = |o: usize| if fwk.is_empty() { 0 } else { fwk.b(o) };
        let mut p = FlareProxy {
            mode: s(0),
            est: s(1),
            group: s(2) as u8,
            angle: (s(3) as u32, s(4) as u32),
            far: s(6) as f32,
            near: s(7) as f32,
            roll: b(0x10) != 0,
            keep: b(0x11) as i8 as i32 - 1,
            sun: b(0x12) == 1,
            query: b(0x17) != 0,
            spread: if fvwk.is_empty() || fvwk.f(0) == 0.0 { 1.0 } else { fvwk.f(0) },
            ..FlareProxy::default()
        };
        // The edge band: s5 > 0 narrows the full-alpha area, < 0 lets it
        // go past the edge.
        let mut extra = Vec2::ZERO;
        let mut band = s(5) as f32 * -2.0;
        if s(5) < 0 {
            extra = Vec2::new(W, H) * 0.5 * (-s(5) as f32 * 0.01);
            band = -2.0;
        }
        p.outer = Vec2::new(W, H) * 0.5 + extra;
        p.inner = p.outer * ((band + 90.0) / 100.0);
        if p.mode == 2 || p.mode > 3 || p.mode < 0 {
            return None;
        }
        if p.mode == 1 {
            p.group = 0xFF;
        }
        let (a, f) = p.angle;
        if a > 360 || f > 360 || a < f || p.far < 0.0 || p.near < 0.0 || p.far < p.near {
            return None;
        }
        // The query exists when the record's size is set (`+0x24` w33).
        p.query = p.query && mv.f(0x21) != 0.0;
        o.f30 |= 0x100;
        o.draw_type = 1;
        Some(p)
    }

    /// `0x00F32A90`: the elements this frame. `source` = the object's
    /// position (or the sun's), `elements` = the element records' blocks
    /// and `PART` words (+4 and +8).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, o: &Esp, b: &Blocks, source: Vec3, view_proj: Mat4, eye: Vec3, bone: Option<&Mat4>, elements: &[(Blocks, u32, u32)]) -> Vec<FlareElement> {
        let mut out = Vec::new();
        let c = view_proj * source.extend(1.0);
        if c.w <= 0.0 {
            return out;
        }
        // Pixels from the centre, y down (`0x00EA0000`).
        let px = Vec2::new(c.x / c.w * W * 0.5, -c.y / c.w * H * 0.5);
        let mut alpha = o.col.w;
        for (d, (outer, inner)) in [(px.x.abs(), (self.outer.x, self.inner.x)), (px.y.abs(), (self.outer.y, self.inner.y))] {
            if d > outer {
                return out;
            }
            if d > inner {
                alpha *= 1.0 - (d - inner) / (outer - inner);
                if alpha <= 0.01 {
                    return out;
                }
            }
        }
        if o.f30 & 0x200 == 0 {
            alpha *= crate::esp::near_fade(eye, source, b.tex.f(3), b.tex.f(4));
            if alpha <= 0.01 {
                return out;
            }
            alpha *= crate::esp::far_fade(eye, source, b.tex.f(0x18), b.tex.f(0x19));
            if alpha <= 0.01 {
                return out;
            }
        }
        if self.angle.0 != 0 {
            // The object's facing (+Z turned by its rotation and bone).
            let mut r = euler_xyz(o.rot.truncate());
            if let Some(m) = bone {
                let mut m = *m;
                m.w_axis = glam::Vec4::W;
                r = m * r;
            }
            let face = r.transform_vector3(Vec3::Z).normalize_or(Vec3::new(0.0078125, 0.0, 0.0));
            let to_eye = (eye - source).normalize_or(Vec3::Y);
            let a = face.dot(to_eye).clamp(-1.0, 1.0).acos() * 2.0 * 360.0 / std::f32::consts::TAU;
            let (max, full) = (self.angle.0 as f32, self.angle.1 as f32);
            if max < a {
                return out;
            }
            if full < a {
                alpha *= 1.0 - (a - full) / (max - full);
                if alpha <= 0.01 {
                    return out;
                }
            }
        }
        if self.far > 0.0 {
            let d = source.distance(eye);
            if self.far < d {
                return out;
            }
            if self.near < d {
                alpha *= 1.0 - (d - self.near) / (self.far - self.near);
                if alpha <= 0.01 {
                    return out;
                }
            }
        }
        // The chain (`0x00F33B14`).
        let x = if px.x >= 0.0 { px.x.max(1e-5) } else { px.x.min(-1e-5) };
        let slope = px.y / x;
        let mut k = Vec2::ZERO;
        let mut first = Vec2::ZERO;
        let mut near_centre = 1.0;
        for (i, (eb, pf4, pf8)) in elements.iter().enumerate() {
            let mv = &eb.mv;
            let deg = std::f32::consts::PI / 180.0;
            let mut rot = Vec3::new(mv.f(0x11), mv.f(0x12), mv.f(0x13)) * deg;
            let mut color = Vec4::new(mv.f(0x32), mv.f(0x33), mv.f(0x34), mv.f(0x35) * alpha);
            let oriented_size = mv.u(0) & 0x10_0000 != 0;
            let mut size = if oriented_size { Vec2::new(mv.f(0x21) * mv.f(0x58), mv.f(0x20) * mv.f(0x58)) } else { Vec2::splat(mv.f(0x21)) };
            let mut at = Vec2::new(x, px.y);
            if i == 0 {
                first = Vec2::new(mv.f(1), mv.f(2));
                k = Vec2::new(if first.x == 0.0 { 0.0 } else { x / first.x }, if first.y == 0.0 { 0.0 } else { px.y / first.y });
                near_centre = 1.0;
                if self.keep >= 0 && k.length_squared() < 0.202_499_99 {
                    near_centre = k.length() / 0.45;
                }
            } else {
                if pf4 & 0x20 == 0 {
                    if k.x != 0.0 {
                        at.x = (first.x + self.spread * (mv.f(1) - first.x)) * k.x;
                    }
                    if k.y != 0.0 {
                        at.y = slope * at.x;
                    }
                } else {
                    at = Vec2::new(mv.f(1), mv.f(2));
                }
                if self.keep < i as i32 {
                    color.w *= near_centre;
                }
                if pf4 & 0x10_0000 != 0 && at != Vec2::new(x, px.y) {
                    let d = Vec2::new(x, px.y) - at;
                    rot.z -= d.y.atan2(d.x) - std::f32::consts::FRAC_PI_2;
                }
                if pf8 & 1 != 0 {
                    let f = (at.x - x).abs() * (1.0 / (W * 0.5));
                    size *= f;
                    if mv.b(0x78) == 0 {
                        size = if !oriented_size {
                            Vec2::splat(mv.f(0x24)) + Vec2::splat(mv.f(0x26)) * size
                        } else {
                            let sx = mv.f(0x28) * mv.f(0x24) + size.x * mv.f(0x26) * mv.f(0x29);
                            Vec2::new(sx, mv.f(0x28) * mv.f(0x24) + sx * mv.f(0x27) * mv.f(0x29))
                        };
                    }
                }
            }
            out.push(FlareElement { index: i, pixel: at, rot, size, color });
        }
        out
    }
}
