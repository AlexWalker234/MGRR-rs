//! RAY's roof-stream missiles along their Bézier paths (kind 9).
//!
//! Original: 0x00AD8570 (`BehaviorBulletBase` kind 9, `0x00AE8970`'s case 9),
//! read 2026-10-12 (`docs/re/ray_followups.md` section 5):
//!
//! * the bullet owns the curve built by `0x00ADD9D0` (`enemy::ray::stream::
//!   bezier_path`); its progress (`+0x8D4`) is a segment index plus the
//!   Bézier parameter, advanced each frame by `dt * speed * scale` metres of
//!   *arc length* (`0x00A581B0`: walks the per-segment length table, the
//!   parameter solved to 0.1 m);
//! * scale 1, but past progress 2.0 with the target ahead along the missile's
//!   own axis by 20..30 m: 0.4, by -3..20 m: 0.2 (it dawdles by Raiden, the
//!   run's hop window);
//! * it turns toward the curve's tangent a little ahead (`0x00A585A0`, 3
//!   steps on): rate 0.1 / 1.5 degrees a frame, 0.3 / 5 degrees on the last
//!   segment (the model's facing: ours takes the motion direction);
//! * a hit (vtable `+0x308`) or the frames used up (`+0x2FC`, range / speed)
//!   -> state 3: sound `em0200_se_atk_missile_exp`, the explosion, ended; at
//!   the curve's end it simply stays there (progress clamps to the segment
//!   count; the `+0x8D8` end test compares with the *point* count, never met).
//!
//! Not built: the stage collision of the bullet's capsule (`0x00ACBBE0`) and
//! the roll (4 degrees a frame about its axis, cosmetic).

use bevy::prelude::*;

/// Samples per segment for the arc-length table.
const SAMPLES: usize = 32;

/// Original: 0x00AD8570 — progress beyond which the speed scale applies.
pub const SLOW_AFTER: f32 = 2.0;
/// Original: 0x00AD8570 — the target-ahead windows (lo, hi, scale).
pub const SLOW_FAR: (f32, f32, f32) = (20.0, 30.0, 0.4);
pub const SLOW_NEAR: (f32, f32, f32) = (-3.0, 20.0, 0.2);

/// A missile's curve and where it is on it.
#[derive(Debug, Clone)]
pub struct StreamPath {
    ctrl: Vec<Vec3>,
    /// Cumulative arc length at each sample, per segment.
    tables: Vec<[f32; SAMPLES + 1]>,
    /// Segment index plus parameter (`+0x8D4`).
    pub progress: f32,
    /// The last non-zero step's direction.
    pub facing: Vec3,
}

impl StreamPath {
    /// `ctrl` is `bezier_path`'s polygon (P0, c1, c2, P1, ...).
    pub fn new(ctrl: Vec<Vec3>) -> StreamPath {
        let segs = ctrl.len().saturating_sub(1) / 3;
        let mut tables = Vec::with_capacity(segs);
        for i in 0..segs {
            let mut t = [0.0; SAMPLES + 1];
            let mut prev = seg_point(&ctrl, i, 0.0);
            for k in 1..=SAMPLES {
                let p = seg_point(&ctrl, i, k as f32 / SAMPLES as f32);
                t[k] = t[k - 1] + p.distance(prev);
                prev = p;
            }
            tables.push(t);
        }
        let facing = if ctrl.len() > 1 { (ctrl[1] - ctrl[0]).normalize_or(Vec3::Z) } else { Vec3::Z };
        StreamPath { ctrl, tables, progress: 0.0, facing }
    }

    pub fn segments(&self) -> usize {
        self.tables.len()
    }

    pub fn point(&self) -> Vec3 {
        let segs = self.segments();
        if segs == 0 {
            return self.ctrl.first().copied().unwrap_or(Vec3::ZERO);
        }
        let i = (self.progress.floor() as usize).min(segs - 1);
        seg_point(&self.ctrl, i, (self.progress - i as f32).clamp(0.0, 1.0))
    }

    /// Original: 0x00A581B0 — `step` metres further along the arc length;
    /// returns the new point (the end point once past the last segment).
    pub fn advance(&mut self, step: f32) -> Vec3 {
        let segs = self.segments();
        if segs == 0 {
            return self.point();
        }
        let before = self.point();
        let mut i = (self.progress.floor() as usize).min(segs - 1);
        let t = (self.progress - i as f32).clamp(0.0, 1.0);
        let mut d = dist_at(&self.tables[i], t) + step;
        loop {
            let l = self.tables[i][SAMPLES];
            if d <= l {
                self.progress = i as f32 + t_at(&self.tables[i], d);
                break;
            }
            d -= l;
            i += 1;
            if i >= segs {
                self.progress = segs as f32;
                break;
            }
        }
        let p = self.point();
        if let Some(dir) = (p - before).try_normalize() {
            self.facing = dir;
        }
        p
    }

    pub fn finished(&self) -> bool {
        self.progress >= self.segments() as f32
    }
}

fn seg_point(ctrl: &[Vec3], i: usize, t: f32) -> Vec3 {
    let [p0, p1, p2, p3] = [ctrl[i * 3], ctrl[i * 3 + 1], ctrl[i * 3 + 2], ctrl[i * 3 + 3]];
    let m = 1.0 - t;
    p0 * (m * m * m) + p1 * (3.0 * m * m * t) + p2 * (3.0 * m * t * t) + p3 * (t * t * t)
}

fn dist_at(table: &[f32; SAMPLES + 1], t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0) * SAMPLES as f32;
    let k = (x as usize).min(SAMPLES - 1);
    table[k] + (table[k + 1] - table[k]) * (x - k as f32)
}

fn t_at(table: &[f32; SAMPLES + 1], d: f32) -> f32 {
    let k = table.iter().position(|&c| c >= d).unwrap_or(SAMPLES).max(1);
    let (a, b) = (table[k - 1], table[k]);
    let f = if b > a { (d - a) / (b - a) } else { 0.0 };
    ((k - 1) as f32 + f.clamp(0.0, 1.0)) / SAMPLES as f32
}

/// Original: 0x00AD8570 — the speed scale for a target `ahead` metres in
/// front of the missile's axis at `progress`.
pub fn speed_scale(progress: f32, ahead: f32) -> f32 {
    if progress > SLOW_AFTER {
        if ahead < SLOW_FAR.1 && ahead > SLOW_FAR.0 {
            return SLOW_FAR.2;
        }
        if ahead <= SLOW_NEAR.1 && ahead > SLOW_NEAR.0 {
            return SLOW_NEAR.2;
        }
    }
    1.0
}

/// One step of `dt` frames of a path missile: the new position.
pub fn step(path: &mut StreamPath, speed: f32, dt: f32, target: Vec3, pos: Vec3) -> Vec3 {
    let ahead = (target - pos).dot(path.facing);
    path.advance(dt * speed * speed_scale(path.progress, ahead))
}

/// Spawns a stream shot (`PARAM` 0x1C damage): the missile on its curve.
pub fn spawn_shot(commands: &mut Commands, assets: Option<&super::RayAssets>, shot: &crate::enemy::ray::stream::StreamShot, damage: i32) -> Option<Entity> {
    use crate::enemy::ray::{MissileKind, MissileReq};
    let ctrl = shot.path.clone()?;
    let path = StreamPath::new(ctrl);
    let req = MissileReq { from: path.point(), dir: path.facing, target: shot.target, param: crate::enemy::ray::stream::PARAM, speed: shot.speed, kind: MissileKind::Stream, range: shot.range, damage: Some(damage) };
    let mut m = super::missile::Missile::new(&req, damage);
    m.vel = path.facing * shot.speed * 60.0;
    m.path = Some(Box::new(path));
    Some(super::missile::spawn_with(commands, assets, m, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::ray::stream::bezier_path;

    #[test]
    fn walks_arc_length_to_the_end() {
        let pts = [Vec3::ZERO, Vec3::new(0.0, 0.0, 10.0), Vec3::new(2.0, 64.0, 2.0), Vec3::new(1.0, 182.0, 1.0), Vec3::new(1.0, 183.0, -1.0)];
        let mut p = StreamPath::new(bezier_path(&pts, 1.0));
        assert_eq!(p.segments(), 4);
        let a = p.advance(1.3);
        assert!((a.distance(Vec3::ZERO) - 1.3).abs() < 0.2, "{a:?}");
        let mut n = 0;
        while !p.finished() && n < 2000 {
            p.advance(1.3);
            n += 1;
        }
        assert!(p.finished());
        assert!(p.point().distance(pts[4]) < 1e-3);
        assert!(n > 40);
    }

    #[test]
    fn slows_near_the_target() {
        assert_eq!(speed_scale(1.0, 25.0), 1.0);
        assert_eq!(speed_scale(2.5, 25.0), 0.4);
        assert_eq!(speed_scale(2.5, 10.0), 0.2);
        assert_eq!(speed_scale(2.5, -5.0), 1.0);
    }
}
