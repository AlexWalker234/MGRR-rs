//! Raiden's camera: wall steering while running and the lock-on pull-back
//! (`docs/re/camera_raiden.md` sections 3 and 4).
//!
//! * `0x00DCC900` turns the view toward the wall tangent when a wall lies
//!   ahead of the run ([`WallSteer::step`]).
//! * `0x00DCA7C0` slides the eye 10 % toward the tangent point ([`view_slide`]).
//! * `0x00DBFE60` is the lock-on camera's pull-back ([`pull_back`]).
//!
//! Not built (not traced): the `work +0x155 == 4` off switch (its meaning is
//! unknown) and any reader of the steering offset `[1]` / weight `[2]`
//! outside `0x00DCC900` (they are kept, nothing reads them yet).

use crate::collision::CollisionWorld;
use crate::follow_cam::{offset_world, wrap, PIVOT_HEIGHT};
use bevy::prelude::*;

const SPHERE_R: f32 = 0.3;
/// `DAT_0163D308`: 4 degrees.
const STEER_BASE: f32 = 0.069_813_17;
const STEER_MAX: f32 = 6.0 * std::f32::consts::PI / 180.0;

/// `StateNormal +4`: the steering state (`[0]` ramp, `[1]` offset x, `[2]` weight).
#[derive(Debug, Clone, Copy, Default)]
pub struct WallSteer {
    pub ramp: f32,
    pub offset_x: f32,
    pub weight: f32,
}

/// The sphere cast of the camera (`0x00DC9770`): the hit centre and normal.
fn cast(world: &CollisionWorld, from: Vec3, to: Vec3, r: f32) -> Option<(Vec3, Vec3)> {
    let d = to - from;
    if d.length_squared() == 0.0 {
        return None;
    }
    world.sweep_sphere_except(from, r, d, CollisionWorld::invisible_wall).map(|h| (from + d * h.t, h.normal))
}

fn project_plane(p: Vec3, point: Vec3, n: Vec3) -> Vec3 {
    p - n * (p - point).dot(n)
}

/// Original: 0x00DE19D0 (distance from `p` to the segment `a`..`b`; degenerate branch unverified).
fn dist_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let l2 = ab.length_squared();
    let t = if l2 > 0.0 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// The yaw (`0x00DA9820`) of the view from `eye` to `target`.
fn view_yaw(eye: Vec3, target: Vec3) -> f32 {
    let d = target - eye;
    d.x.atan2(d.z)
}

impl WallSteer {
    /// Original: 0x00DD1F30 (StateNormal update, the decay part)
    /// `StateNormal` update (`0x00DD1F30`) on a frame without steering.
    pub fn decay(&mut self) {
        self.ramp = (self.ramp - 0.1).max(0.0);
        self.weight *= 0.98;
    }

    /// Original: 0x00DCC900 (wall steering). `pos` / `prev` = Raiden's position now / last frame,
    /// `eye` / `target` / `offset` = the state's view record, `cam_yaw` and
    /// `player_yaw` the angles, `run` the run button. `Some(v)` = steering
    /// (the yaw velocity, possibly 0); `None` = nothing to steer.
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, world: &CollisionWorld, pos: Vec3, prev: Vec3, eye: Vec3, target: Vec3, offset: Vec3, cam_yaw: f32, player_yaw: f32, run: bool) -> Option<f32> {
        let d = pos - prev;
        let c = pos + Vec3::Y * PIVOT_HEIGHT + Vec3::new(d.x, 0.0, d.z) * 20.0;
        let o = offset_world(eye, target, offset);
        let (e, mut t) = (eye + o, target + o);
        let (h, n) = cast(world, c, e, SPHERE_R)?;
        let n = Vec3::new(n.x, 0.0, n.z).try_normalize().unwrap_or(Vec3::Y);
        let p = h - n * SPHERE_R;
        let a = project_plane(c, h, n);
        let b = project_plane(e, h, n);
        let s2 = (c - e).length_squared() - (c - a).length_squared();
        if s2 <= 0.0 {
            return None;
        }
        let dist = if cast(world, c, e, 0.01).is_some() { 0.0 } else { dist_segment(p, c, e) };
        let w = (1.0 - (dist - 0.15) * 6.666_666_5).clamp(0.0, 1.0);
        let k = Vec2::new(d.x, d.z).length().min(0.1) * 10.0;
        self.ramp = (self.ramp + 0.1).min(1.0);
        let m = k * w * self.ramp;
        let ba = (b - a).try_normalize()?;
        let b2 = a + ba * s2.sqrt();
        // `0x00DC1920`: cross((0,1,0), horizontal forward) of the record.
        let fwd = Vec3::new(t.x - e.x, 0.0, t.z - e.z).try_normalize().unwrap_or(Vec3::Z);
        let side = Vec3::Y.cross(fwd);
        let off_x = offset.x;
        let q = (b2 - e).dot(side);
        if off_x * q > 0.0 {
            let q = q.clamp(-off_x.abs(), off_x.abs());
            self.weight += (1.0 - self.weight) * 0.1;
            self.offset_x = off_x - 0.1 * q;
            t -= side * 0.1 * q;
        }
        let delta = wrap(view_yaw(b2, t) - cam_yaw);
        let v1 = delta.clamp(-STEER_BASE * m, STEER_BASE * m);
        let r = m * m * if run { 0.2 } else { 0.9 };
        let v = ((1.0 - r) * v1 + r * delta).clamp(-STEER_MAX, STEER_MAX);
        // Only turns toward the way he faces.
        Some(if wrap(player_yaw - cam_yaw) * v <= 0.0 { 0.0 } else { v })
    }
}

/// The chest point of `0x00DCA7C0` step 1 (a 0.15 cast waist -> head that
/// hits lowers it by the overshoot).
fn chest(world: &CollisionWorld, pos: Vec3) -> Vec3 {
    let head = pos + Vec3::Y * 1.8;
    let waist = pos + Vec3::Y * 0.5;
    let mut s = pos + Vec3::Y * PIVOT_HEIGHT;
    if let Some((h, _)) = cast(world, waist, head, 0.15) {
        s += h - head;
    }
    s
}

/// Original: 0x00DCA7C0 (view slide). Steps 2-4: `eye` / `target` = the final view (offset
/// included), `dist` = `+0x928` (the last frame's distance; <= 0 = use
/// `|target - eye|`). Returns the new (eye, yaw), `None` when the view
/// stays (no hit).
pub fn view_slide(world: &CollisionWorld, pos: Vec3, eye: Vec3, target: Vec3, dist: f32) -> Option<(Vec3, f32)> {
    let c = chest(world, pos);
    let d = if dist > 0.0 { dist } else { (target - eye).length() };
    let q = c + (eye - c).try_normalize()? * d;
    let (h, n) = cast(world, c, q, SPHERE_R)?;
    let n = n.try_normalize()?;
    let c2 = project_plane(c, h, n);
    let e2 = project_plane(eye, h, n);
    let r2 = (c - eye).length_squared() - (c - c2).length_squared();
    if r2 <= 0.0 {
        return None;
    }
    let q2 = c2 + (e2 - c2).try_normalize()? * r2.sqrt();
    let clipped = cast(world, h, q2, SPHERE_R).map_or(q2, |(p, _)| p);
    let new_eye = clipped * 0.1 + eye * 0.9;
    Some((new_eye, view_yaw(new_eye, target)))
}

/// Original: 0x00DBFE60 (lock-on pull-back change). `top_y` = the target's top projected
/// on the screen (y down, pixels), `depth` = `|(top - eye) . dir|`, `h` the
/// screen height. 0 between 5 % and 10 % of `h`.
pub fn pull_back(top_y: f32, depth: f32, h: f32) -> f32 {
    let (lo, hi) = (0.05 * h, 0.1 * h);
    if lo <= top_y && top_y <= hi {
        return 0.0;
    }
    let edge = if top_y < lo { lo } else { hi };
    // `DAT_01640330` = 0.8726646 (50 degrees), taken whole, not halved.
    (edge - top_y) / h * depth * 2.0 * 0.872_664_6_f32.tan()
}

/// Original: 0x00DC3B10 (the `+0x120` part). `+0x120` grows only while Raiden stands on the ground
/// with `vel_y <= 0`, clamped to `0..range` (`LockOnDistMax - LockOnDistMin`).
pub fn pull_back_update(cur: f32, grounded: bool, vel_y: f32, delta: impl FnOnce() -> f32, range: f32) -> f32 {
    if grounded && vel_y <= 0.0 {
        (cur + delta()).clamp(0.0, range.max(0.0))
    } else {
        cur
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pull_back_band() {
        assert_eq!(pull_back(50.0, 5.0, 720.0), 0.0);
        assert!(pull_back(10.0, 5.0, 720.0) > 0.0);
        assert!(pull_back(300.0, 5.0, 720.0) < 0.0);
    }

    #[test]
    fn pull_back_needs_ground() {
        assert_eq!(pull_back_update(0.5, false, 0.0, || 1.0, 3.0), 0.5);
        assert_eq!(pull_back_update(0.5, true, 1.0, || 1.0, 3.0), 0.5);
        assert_eq!(pull_back_update(0.5, true, 0.0, || 9.0, 3.0), 3.0);
        assert_eq!(pull_back_update(0.5, true, -1.0, || -9.0, 3.0), 0.0);
    }

    #[test]
    fn decay() {
        let mut w = WallSteer { ramp: 0.05, offset_x: 0.0, weight: 1.0 };
        w.decay();
        assert_eq!(w.ramp, 0.0);
        assert!((w.weight - 0.98).abs() < 1e-6);
    }
}

/// Distance above Raiden beyond which the view target steers the pitch.
const TARGET_ABOVE: f32 = 3.0;
const RUN_GOAL: f32 = 7.0 * std::f32::consts::PI / 180.0;

/// Original: 0x00DD0E40 (the pitch goal, moving or running airborne).
/// `target_y` is the final view's target y (`+0x474`), `eye` / `target` the
/// state record's (`+0x4B0` / `+0x4C0`). Returns (goal, weight). When the
/// target is more than 3 m above Raiden and `g` (the pitch of eye - target,
/// the sign of `0x00DDE510` read as the doc's "-pitch of target - eye")
/// exceeds 7 degrees, the goal is `g` with weight 1.
pub fn pitch_goal(player_y: f32, target_y: f32, eye: Vec3, target: Vec3, run_weight: f32) -> (f32, f32) {
    if target_y - player_y > TARGET_ABOVE {
        let d = eye - target;
        let g = d.y.atan2(d.x.hypot(d.z));
        if g > RUN_GOAL {
            return (g, 1.0);
        }
    }
    (RUN_GOAL, run_weight)
}

/// Original: 0x00DD0E40. The extra run-button case: airborne, run held and
/// the target above Raiden: the same goal and weight, unscaled.
pub fn airborne_run_case(airborne: bool, run_held: bool, player_y: f32, target_y: f32) -> bool {
    airborne && run_held && target_y - player_y > TARGET_ABOVE
}

/// Original: 0x00DB57D0 (Raiden `+0x265C`, set by the walk action `0x00BBEF10`
/// and cleared every frame by `0x00B93700`; its meaning is unknown): halves
/// the ported yaw follow.
pub fn walk_flag_yaw(v: f32, flag: bool) -> f32 {
    if flag { v * 0.5 } else { v }
}
