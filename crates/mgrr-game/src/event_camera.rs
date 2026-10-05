//! The event camera of the in-engine cutscenes, as the exe evaluates it
//! (`docs/cutscenes.md` "Camera"; all functions traced, see
//! `docs/re/functions.md`):
//!
//! * `0x00E7FE20` per frame: the active key is the last `CameraSeq` record of
//!   the event object (`0x7F0000`) whose (cut, frame) is reached
//!   (`0x00E849B0`); its `InterType` picks the blend:
//!   0 none (`0x00E7E590`), 1 linear between two keys (`0x00E7F510` /
//!   `0x00E697D0`), 2 cardinal spline through four keys (`0x00E7F5B0` /
//!   `0x00E74A70` / `0x00E6B810`), 3 / 4 arcs: the target swings about
//!   the eye / the eye about the target (`0x00E7F6C0` / `0x00E7F890` →
//!   `0x00E74C40` / `0x00E74E40`, `0x00E6F970`, `0x00E6FBE0`);
//! * the hand / roll jiggle (`0x00E701F0`: noise `0x00E699D0` /
//!   `0x00E81F40` over the tables at `0x018D02A0`, clock in `0x00E7FE20`);
//! * a key with `CommonFlag` bit 0 shows the game camera (`0x00E69960`);
//! * the blend partner (`InterTarget`, `0x1F`): 0 the next key of the same
//!   object (`0x00E84670`), 1 the previous one (`0x00E846D0`) or the view at
//!   the event's start, 2 the key shown before;
//! * the weight (`0x00E7BE60`): time since the key (`0x00E7A060`) minus
//!   `KeepFrame`, over `InterFrame` (0 = until the next key, `0x00E7A000`),
//!   through the acceleration curve `0x00E71A60` (`DisplaceRate` first, then
//!   `AccType` 1 in / 2 out / 3 in-out with `AccRate`: `0x00E6B6A0`,
//!   `0x00E6B710`, `0x00E6B780`); toward a previous key the weight runs 1 → 0;
//! * a key's own view (`0x00E7E590` by `Type`): 0 fixed `Pos` / `Target` /
//!   `Roll`, `Fovy` (radians) only with `Flag` bit 0, else 50° (`0x0163D304`),
//!   parented by `PosParentType` / `TargetParentType` (1 add the object's
//!   position, 2 its matrix, 3 = the position's; `0x00E78740`, `0x00E787E0`);
//!   1 a motion's camera bones (`0x00E7BF90`: `0x7000` eye, `0x7001` target,
//!   at the key's time − `StartFrame`, in the parent object's frame with
//!   `Flag` bit 0); 2 the view at the event's start; 3 / 4 the game camera.

use bevy::math::Vec3;
use mgrr_formats::evn::Seq;
use mgrr_formats::mot::Curve;
use std::sync::Arc;

/// The exe's default event FOV (`0x0163D304`: 0.8727 rad = 50°).
pub const DEFAULT_FOV: f32 = 0.872_664_6;
/// Tension of the spline blend (`+0x2C` of the key; no `.evn` attribute sets
/// it: *inferred* 0.5, Catmull-Rom).
pub const SPLINE_TENSION: f32 = 0.5;

/// A camera result (`0x00E7E590`'s 0x50-byte struct).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CamView {
    pub eye: Vec3,
    pub target: Vec3,
    pub roll: f32,
    pub fov: f32,
    pub jiggle_speed: f32,
    pub hand_jiggle: f32,
    pub roll_jiggle: f32,
}

impl CamView {
    pub fn new(eye: Vec3, target: Vec3, fov: f32) -> CamView {
        CamView { eye, target, roll: 0.0, fov, jiggle_speed: 0.0, hand_jiggle: 0.0, roll_jiggle: 0.0 }
    }

    /// `0x00E697D0`: componentwise lerp.
    pub fn lerp(&self, o: &CamView, w: f32) -> CamView {
        let l = |a: f32, b: f32| a + (b - a) * w;
        CamView {
            eye: self.eye.lerp(o.eye, w),
            target: self.target.lerp(o.target, w),
            roll: l(self.roll, o.roll),
            fov: l(self.fov, o.fov),
            jiggle_speed: l(self.jiggle_speed, o.jiggle_speed),
            hand_jiggle: l(self.hand_jiggle, o.hand_jiggle),
            roll_jiggle: l(self.roll_jiggle, o.roll_jiggle),
        }
    }
}

/// The camera bones of a motion (`0x7000` eye, `0x7001` target; track 15 of
/// the eye = FOV, track 5 = roll).
#[derive(Debug, Clone)]
pub struct CamCurves {
    pub eye: [Curve; 3],
    pub target: [Curve; 3],
    pub fov: Option<Curve>,
    pub roll: Option<Curve>,
    pub frames: f32,
}

impl CamCurves {
    pub fn from_mot(m: &mgrr_formats::mot::Mot) -> Option<CamCurves> {
        let get = |bone: i16, track: u8| m.records.iter().find(|r| r.bone == bone && r.track == track).map(|r| r.curve.clone());
        let eye = [get(0x7000, 0)?, get(0x7000, 1)?, get(0x7000, 2)?];
        let target = [get(0x7001, 0)?, get(0x7001, 1)?, get(0x7001, 2)?];
        Some(CamCurves { eye, target, fov: get(0x7000, 15), roll: None, frames: m.frame_count as f32 })
    }

    pub fn at(&self, frame: f32) -> (Vec3, Vec3, Option<f32>) {
        let f = frame.min(self.frames.max(1.0) - 1.0).max(0.0);
        let v = |c: &[Curve; 3]| Vec3::new(c[0].sample(f), c[1].sample(f), c[2].sample(f));
        (v(&self.eye), v(&self.target), self.fov.as_ref().map(|c| c.sample(f)))
    }
}

/// One `CameraSeq` record as the evaluator needs it.
#[derive(Debug, Clone)]
pub struct CamKey {
    pub seq: Seq,
    /// Absolute event frame the key starts (cut start + `LaunchFrame`).
    pub at: f32,
    pub kind: u8,
    pub inter_type: u8,
    pub inter_target: u8,
    pub acc_type: u8,
    pub keep: f32,
    pub inter: f32,
    pub acc_rate: f32,
    pub displace: f32,
    pub flag: u32,
    pub motion: Option<Arc<CamCurves>>,
}

impl CamKey {
    pub fn new(seq: Seq, at: f32, motion: Option<Arc<CamCurves>>) -> CamKey {
        let b = |k: &str| seq.i(k) as u8;
        CamKey {
            kind: b("Type"),
            inter_type: b("InterType"),
            inter_target: b("InterTarget"),
            acc_type: b("AccType"),
            keep: seq.f("KeepFrame"),
            inter: seq.f("InterFrame"),
            acc_rate: if seq.has("AccRate") { seq.f("AccRate") } else { 1.0 },
            displace: seq.f("DisplaceRate"),
            flag: seq.i("Flag") as u32,
            at,
            motion,
            seq,
        }
    }
}

/// `0x00E6B6A0`: ease in — `1 − cos(t·π/2)`, mixed with `t` by `rate` < 1,
/// raised to `rate` ≥ 1.
pub fn ease_in(t: f32, rate: f32) -> f32 {
    let v = (t * std::f32::consts::FRAC_PI_2 + std::f32::consts::PI).cos() + 1.0;
    if rate < 1.0 {
        rate * v + t * (1.0 - rate)
    } else {
        v.max(0.0).powf(rate)
    }
}

/// `0x00E6B710`: ease out — `sin(t·π/2)`, mixed with `t` by `rate` < 1,
/// raised to `1 / rate` ≥ 1.
pub fn ease_out(t: f32, rate: f32) -> f32 {
    let v = (t * std::f32::consts::FRAC_PI_2).sin();
    if rate < 1.0 {
        (1.0 - rate) * t + v * rate
    } else {
        v.max(0.0).powf(1.0 / rate)
    }
}

/// `0x00E6B780`: in for the first half, out for the second.
pub fn ease_in_out(t: f32, rate: f32) -> f32 {
    if t < 0.5 {
        ease_in(t + t, rate) * 0.5
    } else if t > 0.5 {
        0.5 + ease_out((t - 0.5) * 2.0, rate) * 0.5
    } else {
        0.5
    }
}

/// `0x00E71A60`: `DisplaceRate` (> 0 out, < 0 in), then `AccType`.
pub fn accelerate(acc_type: u8, t: f32, rate: f32, displace: f32) -> f32 {
    let t = if displace > 0.0 {
        ease_out(t, displace)
    } else if displace < 0.0 {
        ease_in(t, displace.abs())
    } else {
        t
    };
    match acc_type {
        1 => ease_in(t, rate),
        2 => ease_out(t, rate),
        3 => ease_in_out(t, rate),
        _ => t,
    }
}

/// `0x00E6B810`: cardinal spline segment between `p1` and `p2`.
pub fn spline(p0: f32, p1: f32, p2: f32, p3: f32, tension: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    (p3 - p1) * tension * (t3 - t2) + (2.0 * t3 - 3.0 * t2 + 1.0) * p1 + (3.0 * t2 - 2.0 * t3) * p2 + (p2 - p0) * tension * (t3 - 2.0 * t2 + t)
}

fn spline_v(a: Vec3, b: Vec3, c: Vec3, d: Vec3, k: f32, t: f32) -> Vec3 {
    Vec3::new(spline(a.x, b.x, c.x, d.x, k, t), spline(a.y, b.y, c.y, d.y, k, t), spline(a.z, b.z, c.z, d.z, k, t))
}

fn spline_view(a: &CamView, b: &CamView, c: &CamView, d: &CamView, k: f32, t: f32) -> CamView {
    let s = |f: fn(&CamView) -> f32| spline(f(a), f(b), f(c), f(d), k, t);
    CamView {
        eye: spline_v(a.eye, b.eye, c.eye, d.eye, k, t),
        target: spline_v(a.target, b.target, c.target, d.target, k, t),
        roll: s(|v| v.roll),
        fov: s(|v| v.fov),
        jiggle_speed: s(|v| v.jiggle_speed),
        hand_jiggle: s(|v| v.hand_jiggle),
        roll_jiggle: s(|v| v.roll_jiggle),
    }
}

/// `0x00E849B0`: the last key reached at event frame `now`.
pub fn active(keys: &[CamKey], now: f32) -> Option<usize> {
    keys.iter().rposition(|k| k.at <= now)
}

/// `0x00E7BE60`: blend weight of key `i` toward `other` at `now`.
pub fn weight(keys: &[CamKey], i: usize, other: Option<usize>, now: f32) -> f32 {
    let k = &keys[i];
    let t = now - k.at - k.keep;
    if k.inter_target == 0 {
        if t < 0.0 {
            return 0.0;
        }
        let dur = if k.inter > 0.0 { k.inter } else { other.map_or(0.0, |o| keys[o].at - k.at) - k.keep };
        if dur > 0.0 && t <= dur {
            return accelerate(k.acc_type, t / dur, k.acc_rate, k.displace);
        }
        1.0
    } else {
        if t < 0.0 {
            return 1.0;
        }
        if k.inter > 0.0 && t <= k.inter {
            return accelerate(k.acc_type, 1.0 - t / k.inter, k.acc_rate, k.displace);
        }
        0.0
    }
}

fn same_object(a: &CamKey, b: &CamKey) -> bool {
    a.seq.id == b.seq.id && a.seq.sub_no == b.seq.sub_no
}

/// `0x00E84670`: the next key of the same object.
pub fn next_of(keys: &[CamKey], i: usize) -> Option<usize> {
    (i + 1..keys.len()).find(|&j| same_object(&keys[j], &keys[i]))
}

/// `0x00E846D0`: the previous key of the same object.
pub fn prev_of(keys: &[CamKey], i: usize) -> Option<usize> {
    (0..i).rev().find(|&j| same_object(&keys[j], &keys[i]))
}

/// The partner view source of an `InterTarget`.
enum Partner {
    Key(usize),
    Start,
    None,
}

/// `0x00DDBA30`: an angle wrapped into [−π, π].
pub fn wrap_angle(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// `0x00E6F970`: splits the eye → target vector of `v` into its part along
/// `axis` and the rest (zero part when the vector lies across the axis or
/// the axis is zero).
pub fn arc_parts(v: &CamView, axis: Vec3) -> (Vec3, Vec3) {
    let d = v.target - v.eye;
    let dot = d.dot(axis);
    if dot != 0.0 && axis != Vec3::ZERO {
        let mut par = axis * dot;
        let nd = if d.length_squared() > 0.0 { d.normalize() } else { Vec3::Y };
        let np = if par.length_squared() > 0.0 { par.normalize() } else { Vec3::Y };
        if nd.dot(np) < 0.0 {
            par = -par;
        }
        (par, d - par)
    } else {
        (Vec3::ZERO, d)
    }
}

/// `0x00E6FBE0`: the arc from `a` to `b` (the parts across the axis) at
/// weight `w`: the direction of `a` turned toward `b` by `w` × their angle
/// about their common normal (or `axis` / `−axis`, whichever agrees with
/// it; (0, 1, 0) when they point apart), with the length blended linearly.
/// `None` when they are within acos(0.99) of each other (the callers then
/// blend linearly).
pub fn arc_rotate(a: Vec3, b: Vec3, axis: Vec3, w: f32) -> Option<Vec3> {
    let la = a.length();
    let lb = b.length();
    if la <= 0.0 || lb <= 0.0 {
        return None;
    }
    let na = a / la;
    let nb = b / lb;
    let c = na.dot(nb);
    // 0x01640FF8 / 0x016CF978: ±0.99000001 (doubles; 0.99 as f32).
    if c > 0.99 {
        return None;
    }
    let mut n = if c < -0.99 { Vec3::Y } else { na.cross(nb).try_normalize().unwrap_or(Vec3::Y) };
    if axis != Vec3::ZERO {
        n = if axis.dot(n) >= 0.0 { axis } else { -axis };
    }
    let len = lb * w + (1.0 - w) * la;
    let angle = c.clamp(-1.0, 1.0).acos() * w;
    let n = n.try_normalize().unwrap_or(Vec3::Y);
    Some(bevy::math::Quat::from_axis_angle(n, angle) * na * len)
}

/// The fields every arc blend interpolates the same way (`0x00E74C40` /
/// `0x00E74E40`): roll through the wrapped difference, the rest linearly.
fn arc_common(a: &CamView, b: &CamView, w: f32, eye: Vec3, target: Vec3) -> CamView {
    let l = |x: f32, y: f32| x * (1.0 - w) + y * w;
    CamView {
        eye,
        target,
        roll: wrap_angle(wrap_angle(b.roll - a.roll) * w + a.roll),
        fov: l(a.fov, b.fov),
        jiggle_speed: l(a.jiggle_speed, b.jiggle_speed),
        hand_jiggle: l(a.hand_jiggle, b.hand_jiggle),
        roll_jiggle: l(a.roll_jiggle, b.roll_jiggle),
    }
}

/// `0x00E74C40` (`InterType` 3): the eye moves linearly, the target swings
/// about it: target = eye + lerp of the along-axis parts + the arc of the
/// across-axis parts. Linear (`0x00E697D0`) when the arc degenerates.
pub fn arc_about_eye(a: &CamView, b: &CamView, axis: Vec3, w: f32) -> CamView {
    let (pa, qa) = arc_parts(a, axis);
    let (pb, qb) = arc_parts(b, axis);
    match arc_rotate(qa, qb, axis, w) {
        Some(arc) => {
            let eye = a.eye.lerp(b.eye, w);
            arc_common(a, b, w, eye, eye + pa.lerp(pb, w) + arc)
        }
        None => a.lerp(b, w),
    }
}

/// `0x00E74E40` (`InterType` 4): the target moves linearly, the eye swings
/// about it: eye = target − (lerp of the along-axis parts + the arc).
pub fn arc_about_target(a: &CamView, b: &CamView, axis: Vec3, w: f32) -> CamView {
    let (pa, qa) = arc_parts(a, axis);
    let (pb, qb) = arc_parts(b, axis);
    match arc_rotate(qa, qb, axis, w) {
        Some(arc) => {
            let target = a.target.lerp(b.target, w);
            arc_common(a, b, w, target - (pa.lerp(pb, w) + arc), target)
        }
        None => a.lerp(b, w),
    }
}

/// The hand / roll jiggle noise tables (`0x018D02A0`, 7 × 4 × (speed,
/// phase, amplitude), read from the exe): x / y / z of the first and second
/// target offsets, then roll.
const JIGGLE_TABLES: [u32; 84] = [
    0x3f828f5c, 0x3f29c91f, 0x3b03126f, 0x400851ec, 0x404d87ac, 0x3f800000, 0x3fdd70a4, 0x3d567750, 0x3b03126f, 0x3ff5c28f, 0x3fa5514d, 0x3f800000, //
    0x3f68f5c3, 0x3dfa35dd, 0x3b03126f, 0x400a3d71, 0x3f63dec4, 0x3f800000, 0x3fb1eb85, 0x4086998c, 0x3b03126f, 0x3fd5c28f, 0x40072886, 0x3f800000, //
    0x3f851eb8, 0x3f937207, 0x3b03126f, 0x40066666, 0x3fbba866, 0x3f800000, 0x3fe3d70a, 0x3f7a35dd, 0x3b03126f, 0x4001eb85, 0x406f0a51, 0x3f800000, //
    0x40000000, 0x00000000, 0x3b03126f, 0x4041eb85, 0x3e97e9d8, 0x3f800000, 0x40670a3d, 0x3f8cbe4c, 0x3a83126f, 0x4083851f, 0x3ffeadae, 0x3f800000, //
    0x403e147b, 0x3ff7f9f4, 0x3b03126f, 0x4051eb85, 0x3ec49809, 0x3f800000, 0x405e147b, 0x403de44e, 0x3a83126f, 0x40966666, 0x3fa9c91f, 0x3f800000, //
    0x403c28f6, 0x40738222, 0x3b03126f, 0x404ccccd, 0x3f714639, 0x3f800000, 0x406147ae, 0x3f3730f4, 0x3a83126f, 0x409e147b, 0x4002b0b4, 0x3f800000, //
    0x3f7ae148, 0x4064fcb9, 0x3a64c388, 0x4000a3d7, 0x3f402037, 0x3f800000, 0x3fbd9168, 0x3dfa35dd, 0x3a64c388, 0x3fe28f5c, 0x3ffc71c6, 0x3f800000, //
];

/// `0x00E81F40`: one sine of the noise at jiggle time `ticks`.
fn jiggle_sine(ticks: i64, speed: f32, phase: f32, amp: f32) -> f32 {
    // (ticks × 10) × speed rounded, the low 32 bits modulo 36000, over
    // 36000 turns (0x016CEE10), plus the phase.
    let x = ((ticks.wrapping_mul(10)) as f32 * speed).round() as i64;
    let r = (x as u32) % 36000;
    let a = (r as f64 / 36000.0 * std::f64::consts::TAU) as f32 + phase;
    wrap_angle(a).sin() * amp
}

/// `0x00E699D0`: one channel of the jiggle noise (table `n` of 7).
pub fn jiggle_noise(ticks: i64, n: usize) -> f32 {
    let t: Vec<f32> = JIGGLE_TABLES[n * 12..n * 12 + 12].iter().map(|b| f32::from_bits(*b)).collect();
    let s = |k: usize| jiggle_sine(ticks, t[k * 3], t[k * 3 + 1], t[k * 3 + 2]);
    // The constant added to each first factor (0x016C4360) is 0.
    s(0) * s(1) - s(2) * s(3)
}

/// The event camera's hand / roll jiggle (`0x00E7FE20` clock + `0x00E701F0`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Jiggle {
    /// Integer jiggle time and its fraction.
    pub ticks: i64,
    pub frac: f32,
    /// `JiggleSpeed` of the view shown last (`+0x198`, set by `0x00E75120`).
    pub speed: f32,
}

impl Jiggle {
    /// Advances the clock by one frame at event time rate `rate`: 10 units
    /// per frame (`0x016C4350`) × the last view's `JiggleSpeed`.
    pub fn advance(&mut self, rate: f32) {
        let f = rate * 10.0 * self.speed + self.frac;
        let n = f.floor();
        self.ticks += n as i64;
        self.frac = f - n;
    }

    /// `0x00E701F0`: the view with the jiggle added: the target shakes by
    /// 2 × `HandJiggleRate` × the eye–target distance / 5 (`0x016CE970`)
    /// along noises 0+3 / 1+4 / 2+5, the roll by `RollJiggleRate` × noise 6.
    /// Remembers the view's `JiggleSpeed` for the next frame.
    pub fn apply(&mut self, v: &CamView) -> CamView {
        let mut out = *v;
        if v.hand_jiggle != 0.0 || v.roll_jiggle != 0.0 {
            let n: Vec<f32> = (0..7).map(|k| jiggle_noise(self.ticks, k)).collect();
            let s = (v.hand_jiggle + v.hand_jiggle) * ((v.eye - v.target).length() / 5.0);
            out.target += s * Vec3::new(n[3] + n[0], n[4] + n[1], n[5] + n[2]);
            out.roll += v.roll_jiggle * n[6];
        }
        // `0x00E701F0` copies the jiggle fields out cleared (`0x00E864A0`).
        out.jiggle_speed = 0.0;
        out.hand_jiggle = 0.0;
        out.roll_jiggle = 0.0;
        self.speed = v.jiggle_speed;
        out
    }
}

/// `0x00E7FE20` (+ `0x00E7F510` / `0x00E7F5B0` / `0x00E7F6C0` /
/// `0x00E7F890`): the view at event frame `now`. `eval` gives a key's own
/// view (`0x00E7E590`), `axis` the swing axis of an arc key (`InterType`
/// 3: (0, 1, 0) in the position parent's frame; 4: in the target parent's,
/// `0x00E749D0`), `start` the view at the event's start, `shown_before` the
/// key active before the current one.
pub fn view_at(keys: &[CamKey], now: f32, start: CamView, shown_before: Option<usize>, eval: &mut dyn FnMut(&CamKey) -> CamView, axis: &mut dyn FnMut(&CamKey) -> Vec3) -> Option<(usize, CamView)> {
    let i = active(keys, now)?;
    let k = &keys[i];
    let own = eval(k);
    let partner = |keys: &[CamKey]| match k.inter_target {
        1 => prev_of(keys, i).map_or(Partner::Start, Partner::Key),
        2 => shown_before.map_or(Partner::None, Partner::Key),
        _ => next_of(keys, i).map_or(Partner::None, Partner::Key),
    };
    let v = match k.inter_type {
        2 => {
            // `0x00E7F5B0`: (prev, cur, next, after). prev = the previous key
            // with the same InterType, else the start view with InterTarget
            // 1 when there is none, else the key itself; next = the next key
            // (or itself); after = the next key's next when the next key has
            // the same InterType, else the next key.
            let a = match prev_of(keys, i) {
                Some(p) if keys[p].inter_type == k.inter_type => eval(&keys[p]),
                None if k.inter_target == 1 => start,
                _ => own,
            };
            let next = next_of(keys, i);
            let c = next.map_or(own, |n| eval(&keys[n]));
            let n = next.unwrap_or(i);
            let d = match next_of(keys, n) {
                Some(a) if keys[n].inter_type == k.inter_type => eval(&keys[a]),
                _ => c,
            };
            let w = weight(keys, i, Some(n).filter(|&n| n != i), now);
            spline_view(&a, &own, &c, &d, SPLINE_TENSION, w)
        }
        1 | 3 | 4 => {
            let (other, w) = match partner(keys) {
                Partner::Key(o) => (eval(&keys[o]), weight(keys, i, Some(o), now)),
                Partner::Start => (start, weight(keys, i, None, now)),
                Partner::None => return Some((i, own)),
            };
            match k.inter_type {
                3 => arc_about_eye(&own, &other, axis(k), w),
                4 => arc_about_target(&own, &other, axis(k), w),
                _ => own.lerp(&other, w),
            }
        }
        _ => own,
    };
    Some((i, v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eases_hit_their_ends() {
        for r in [0.5, 1.0, 1.3, 2.0] {
            for f in [ease_in, ease_out, ease_in_out] {
                assert!(f(0.0, r).abs() < 1e-5, "{r}");
                assert!((f(1.0, r) - 1.0).abs() < 1e-5, "{r}");
            }
        }
        assert!(ease_in(0.5, 1.0) < 0.5 && ease_out(0.5, 1.0) > 0.5);
    }

    #[test]
    fn arcs_end_on_their_keys_and_keep_distance() {
        let a = CamView::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 4.0), 0.8);
        let b = CamView::new(Vec3::ZERO, Vec3::new(4.0, 1.0, 0.0), 0.8);
        let m = arc_about_eye(&a, &b, Vec3::Y, 0.5);
        // Halfway the target turned 45° about the eye at the same radius.
        let flat = Vec3::new(m.target.x, 0.0, m.target.z);
        assert!((flat.length() - 4.0).abs() < 1e-4, "{m:?}");
        assert!((m.target.y - 0.5).abs() < 1e-5);
        assert!((flat.x - flat.z).abs() < 1e-4);
        let e = arc_about_eye(&a, &b, Vec3::Y, 1.0);
        assert!((e.target - b.target).length() < 1e-4);
        // About the target: the eye swings around it.
        let c = CamView::new(Vec3::new(0.0, 0.0, -4.0), Vec3::ZERO, 0.8);
        let d = CamView::new(Vec3::new(-4.0, 0.0, 0.0), Vec3::ZERO, 0.8);
        let m = arc_about_target(&c, &d, Vec3::Y, 0.5);
        assert!((m.eye.length() - 4.0).abs() < 1e-4, "{m:?}");
    }

    #[test]
    fn jiggle_is_zero_without_rates_and_bounded_with() {
        let mut j = Jiggle::default();
        let v = CamView { hand_jiggle: 0.0, roll_jiggle: 0.0, jiggle_speed: 1.0, ..CamView::new(Vec3::ZERO, Vec3::Z * 5.0, 0.8) };
        assert_eq!(j.apply(&v).target, v.target);
        let v = CamView { hand_jiggle: 2.0, roll_jiggle: 3.0, ..v };
        for _ in 0..600 {
            j.advance(1.0);
            let o = j.apply(&v);
            assert!((o.target - v.target).length() < 2.0 * 2.0 * 1.0 * 4.0);
        }
        assert_eq!(j.ticks, 6000);
    }

    #[test]
    fn spline_passes_its_inner_points() {
        assert_eq!(spline(0.0, 1.0, 2.0, 3.0, 0.5, 0.0), 1.0);
        assert!((spline(0.0, 1.0, 2.0, 3.0, 0.5, 1.0) - 2.0).abs() < 1e-6);
        assert!((spline(0.0, 1.0, 2.0, 3.0, 0.5, 0.5) - 1.5).abs() < 1e-6);
    }
}
