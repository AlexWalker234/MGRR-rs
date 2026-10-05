//! The event camera of the in-engine cutscenes, as the exe evaluates it
//! (`docs/cutscenes.md` "Camera"; all functions traced, see
//! `docs/re/functions.md`):
//!
//! * `0x00E7FE20` per frame: the active key is the last `CameraSeq` record of
//!   the event object (`0x7F0000`) whose (cut, frame) is reached
//!   (`0x00E849B0`); its `InterType` picks the blend:
//!   0 none (`0x00E7E590`), 1 linear between two keys (`0x00E7F510` /
//!   `0x00E697D0`), 2 cardinal spline through four keys (`0x00E7F5B0` /
//!   `0x00E74A70` / `0x00E6B810`), 3 / 4 arcs about the target / eye
//!   (`0x00E7F6C0` / `0x00E7F890`; DEVIATION: blended linearly here);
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

/// `0x00E7FE20` (+ `0x00E7F510` / `0x00E7F5B0`): the view at event frame
/// `now`. `eval` gives a key's own view (`0x00E7E590`), `start` the view at
/// the event's start, `shown_before` the key active before the current one.
pub fn view_at(keys: &[CamKey], now: f32, start: CamView, shown_before: Option<usize>, eval: &mut dyn FnMut(&CamKey) -> CamView) -> Option<(usize, CamView)> {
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
            // Four points of the same InterType: (prev, cur, next, next of next).
            let prev = prev_of(keys, i).filter(|&p| keys[p].inter_type == k.inter_type);
            let next = next_of(keys, i);
            let after = next.and_then(|n| next_of(keys, n)).filter(|&a| keys[a].inter_type == k.inter_type);
            let a = prev.map_or(own, |p| eval(&keys[p]));
            let c = next.map_or(own, |n| eval(&keys[n]));
            let d = after.map_or(c, |n| eval(&keys[n]));
            let w = weight(keys, i, next, now);
            spline_view(&a, &own, &c, &d, SPLINE_TENSION, w)
        }
        1 | 3 | 4 => match partner(keys) {
            Partner::Key(o) => {
                let w = weight(keys, i, Some(o), now);
                own.lerp(&eval(&keys[o]), w)
            }
            Partner::Start => own.lerp(&start, weight(keys, i, None, now)),
            Partner::None => own,
        },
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
    fn spline_passes_its_inner_points() {
        assert_eq!(spline(0.0, 1.0, 2.0, 3.0, 0.5, 0.0), 1.0);
        assert!((spline(0.0, 1.0, 2.0, 3.0, 0.5, 1.0) - 2.0).abs() < 1e-6);
        assert!((spline(0.0, 1.0, 2.0, 3.0, 0.5, 0.5) - 1.5).abs() < 1e-6);
    }
}
