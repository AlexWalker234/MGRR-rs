//! RAY's missiles and Raiden's run over them (`docs/bosses.md`).
//!
//! * **Shoulder missiles** (`0x3B002`, model `wpb002`, `0x00AF0AC0`,
//!   `0x00AFEB10`, the roof's `0x005509C0`): launched along the tube, they
//!   climb and dive on their mark (`FUN_00416E30(pos, target, angles, speed,
//!   800)`; the flight path itself is *inferred*: a quadratic curve 25 m over
//!   the midpoint, at the launch speed).
//! * **Arm missiles** (`0x3B003`, `wpb003`, `0x00AF4190`): launched toward
//!   their pod + 50 m up at speed 2, then homing on Raiden
//!   (`FUN_0043FED0(target)`; turn rate *inferred*).
//! * **The stream** (`0x00551D10`): the roof's missiles Raiden can run on.
//!   DEVIATION: the exe's paths climb the `NEWTOWER` (control points in its
//!   frame, e.g. (1.8, 64, 1.7), (1, 182, 0.7)); ours fly from RAY's tubes
//!   in a line past Raiden.
//!
//! **The missile run** (`Pl0000` actions `0x3E` / `0x3D` / `0x3F`): with the
//! ninja run held, a stream missile within 12 m, in front (±60°,
//! `0x00BEC070` / `FUN_00C58840`), at least 3 m away and not more than 15 m
//! above → a hop onto it along a curve raised `min(d / 3, 2)` m in the middle
//! (`0x00BC6E00`), progress `+2 / (25 / speed)` a frame (speed `clamp(1 −
//! (d − 5)·k, 0.7, 1.1)`), the world slowed to 0.02 during the first four
//! hops; on the missile Raiden rides it; jump / the held ninja run hops on to
//! the next one; with RAY in reach the last hop lands on it (the end).

use super::RayAssets;
use crate::enemy::ray::{MissileKind, MissileReq};
use crate::game::AppState;
use bevy::prelude::*;

/// A missile in flight.
#[derive(Component, Debug, Clone)]
pub struct Missile {
    pub kind: MissileKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub from: Vec3,
    pub target: Vec3,
    /// Shoulder: the curve's control point (over the middle, out along the tube).
    pub ctrl: Vec3,
    /// Shoulder: curve progress 0..1 and its length in frames.
    pub t: f32,
    pub frames: f32,
    /// Arm: climbing (0) or homing (1).
    pub phase: u8,
    pub age: f32,
    pub damage: i32,
    pub exploded: bool,
    /// Raiden stands on it.
    pub ridden: bool,
    /// Its flight effect is playing (`crate::fx`, owned by the entity).
    pub fx_started: bool,
}

/// Explosion radius (*inferred*).
pub const BLAST: f32 = 4.0;
/// Raiden's reach for a hop (`0x00BEC070`: 12 m, ±60°).
pub const HOP_RANGE: f32 = 12.0;

impl Missile {
    pub fn new(req: &MissileReq, damage: i32) -> Missile {
        let speed = req.speed.max(0.1) * 60.0;
        let (vel, frames) = match req.kind {
            MissileKind::Shoulder => {
                let len = req.from.distance(req.target) + 30.0;
                (req.dir * speed, (len / speed * 60.0).max(30.0))
            }
            MissileKind::Arm => (req.dir * speed, 0.0),
            // DEVIATION (see the module docs): a third of the exe's speed
            // so the hops can catch them.
            MissileKind::Stream => ((req.target + Vec3::Y * 1.5 - req.from).normalize_or_zero() * speed * 0.35, 0.0),
        };
        let ctrl = (req.from + req.target) * 0.5 + Vec3::Y * 25.0 + req.dir.with_y(0.0).normalize_or_zero() * 10.0;
        Missile { kind: req.kind, pos: req.from, vel, from: req.from, target: req.target, ctrl, t: 0.0, frames, phase: 0, age: 0.0, damage, exploded: false, ridden: false, fx_started: false }
    }

    /// One step of `dt` frames; true when it reached its end (explodes).
    pub fn step(&mut self, dt: f32, raiden: Vec3, world: &crate::collision::CollisionWorld) -> bool {
        let prev = self.pos;
        self.age += dt;
        match self.kind {
            MissileKind::Shoulder => {
                // Up, then down on the mark: a quadratic curve.
                self.t = (self.t + dt / self.frames).min(1.0);
                let u = self.t;
                let p = self.from * (1.0 - u) * (1.0 - u) + self.ctrl * 2.0 * u * (1.0 - u) + self.target * u * u;
                if dt > 1e-4 {
                    self.vel = (p - self.pos) * 60.0 / dt;
                }
                self.pos = p;
                if self.t >= 1.0 {
                    return true;
                }
            }
            MissileKind::Arm => {
                if self.phase == 0 {
                    let up = self.from + Vec3::Y * 50.0;
                    let d = up - self.pos;
                    if d.length() < 3.0 || self.age > 60.0 {
                        self.phase = 1;
                    } else {
                        self.vel = d.normalize() * self.vel.length().max(60.0);
                    }
                } else {
                    // Homing on Raiden's chest (turn 4° a frame, *inferred*).
                    let want = (raiden + Vec3::Y * 1.2 - self.pos).normalize_or_zero();
                    let cur = self.vel.normalize_or_zero();
                    let ang = cur.angle_between(want);
                    let dir = if ang > 1e-4 { cur.lerp(want, (4f32.to_radians() * dt / ang).min(1.0)).normalize_or_zero() } else { want };
                    self.vel = dir * 72.0;
                }
                self.pos += self.vel * dt / 60.0;
            }
            MissileKind::Stream => {
                self.pos += self.vel * dt / 60.0;
                if self.age > 480.0 {
                    return true;
                }
            }
        }
        // The ground / the stage.
        let d = self.pos - prev;
        if d.length_squared() > 1e-8 && self.age > 10.0 {
            if let Some(h) = world.raycast_except(prev, d.normalize(), d.length(), crate::collision::CollisionWorld::invisible_wall) {
                self.pos = h.point;
                return true;
            }
        }
        self.age > 900.0
    }

    pub fn transform(&self) -> Transform {
        let dir = self.vel.normalize_or_zero();
        let rot = if dir == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Z, dir) };
        Transform::from_translation(self.pos).with_rotation(rot)
    }
}

/// Spawns a missile with its model.
pub fn spawn(commands: &mut Commands, assets: Option<&RayAssets>, req: &MissileReq, damage: i32) -> Entity {
    let m = Missile::new(req, damage);
    let tf = m.transform();
    let e = commands.spawn((m, tf, Visibility::Visible, crate::stage::StageEntity, DespawnOnExit(AppState::InGame), Name::new("RAY missile"))).id();
    let model = assets.and_then(|a| if req.kind == MissileKind::Arm { a.arm_missile.as_ref() } else { a.missile.as_ref() });
    if let Some(model) = model {
        crate::render::spawn_model_draws(commands, e, model, None, true);
    }
    e
}

/// The run's state (Raiden's side).
#[derive(Debug, Clone, Default)]
pub struct Run {
    /// The missile he rides, or the hop in progress.
    pub riding: Option<Entity>,
    pub hop: Option<Hop>,
    pub hops: u32,
    pub ride_time: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Hop {
    pub from: Vec3,
    /// The missile, or `None` for RAY (the last hop).
    pub to: Option<Entity>,
    pub to_pos: Vec3,
    pub progress: f32,
    pub speed: f32,
}

/// The hop's curve (`0x00BC6E00`): the middle raised `min(d / 3, 2)` m.
pub fn hop_point(from: Vec3, to: Vec3, p: f32) -> Vec3 {
    let d = from.distance(to);
    let mid = (from + to) * 0.5 + Vec3::Y * (d / 3.0).min(2.0);
    from * (1.0 - p) * (1.0 - p) + mid * 2.0 * p * (1.0 - p) + to * p * p
}

/// The hop's speed factor `clamp(1 − (d − 5)·0.02, 0.7, 1.1)` (`k` *inferred*).
pub fn hop_speed(d: f32) -> f32 {
    (1.0 - (d - 5.0) * 0.02).clamp(0.7, 1.1)
}

/// The best hop target among `(entity, position)` from `at` facing `dir`
/// (`0x00BEC070`): within 12 m, ±60°, ≥ 3 m, at most 15 m higher; the one
/// nearest `goal` (RAY).
pub fn pick_target(at: Vec3, dir: Vec3, goal: Vec3, candidates: &[(Entity, Vec3)], skip: Option<Entity>) -> Option<(Entity, Vec3)> {
    candidates
        .iter()
        .filter(|(e, p)| {
            if Some(*e) == skip {
                return false;
            }
            let d = *p - at;
            let h = d.with_y(0.0);
            let dist2 = d.length_squared();
            (9.0..=HOP_RANGE * HOP_RANGE).contains(&dist2) && d.y < 15.0 && (h.length() < 0.5 || h.normalize().dot(dir) >= 0.5)
        })
        .min_by(|a, b| a.1.distance_squared(goal).total_cmp(&b.1.distance_squared(goal)))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hop_curve() {
        let a = Vec3::ZERO;
        let b = Vec3::new(9.0, 0.0, 0.0);
        assert!(hop_point(a, b, 0.0).distance(a) < 1e-5);
        assert!(hop_point(a, b, 1.0).distance(b) < 1e-5);
        // The middle is raised half the control height (2 m → 1 m).
        assert!((hop_point(a, b, 0.5).y - 1.0).abs() < 1e-5);
        assert_eq!(hop_speed(5.0), 1.0);
        assert_eq!(hop_speed(40.0), 0.7);
    }

    #[test]
    fn target_choice() {
        let e = |i| Entity::from_raw_u32(i).unwrap();
        let c = [(e(1), Vec3::new(0.0, 0.0, 6.0)), (e(2), Vec3::new(0.0, 0.0, 11.0)), (e(3), Vec3::new(0.0, 0.0, -6.0)), (e(4), Vec3::new(0.0, 0.0, 1.0))];
        // Ahead, in range, nearest the goal far ahead: #2; behind / too near ignored.
        let t = pick_target(Vec3::ZERO, Vec3::Z, Vec3::new(0.0, 0.0, 50.0), &c, None);
        assert_eq!(t.map(|t| t.0), Some(e(2)));
        assert!(pick_target(Vec3::ZERO, Vec3::X, Vec3::new(0.0, 0.0, 50.0), &c, None).is_none());
    }
}
