//! RAY's missiles and Raiden's run over them (`docs/bosses.md`).
//!
//! * **Shoulder missiles** (`0x3B002`, model `wpb002`, `0x00AF0AC0`,
//!   `0x00AFEB10`, the roof's `0x005509C0`): launched along the tube, they
//!   climb and dive on their mark (`FUN_00416E30(pos, target, angles, speed,
//!   800)`; the flight path itself is *inferred*: a quadratic curve 25 m over
//!   the midpoint, at the launch speed).
//!   They are `BehaviorBulletBase` kind 6 (`0x00AE5AD0`, the description's
//!   word `0x45` = 6 in `0x00AF0AC0` / `0x00AFEB10`): what they hit
//!   (`0x00AD8440`) they stick in (state 4): stopped there, a fuse of 360
//!   frames (`DAT_0163D820`), the warning effect (`0x004039A0(4)`) with 120
//!   left (`DAT_0163CB98`), then the explosion (state 3). Stuck, Raiden can
//!   cut them (*inferred*: cut, one falls apart without exploding).
//! * **Arm missiles** (`0x3B003`, `wpb003`; RAY's `0x00AF4190` at 2 m a
//!   frame, range 800; the roof's run `0x0054B430` / `0x0054BC30` at 0.33,
//!   range 200): `BehaviorBulletBase` kind 4 (`0x00AD97E0`): 10 frames
//!   along the pod's axis, then homing on Raiden (`FUN_0043FED0(player)`,
//!   `0x00ACC460` rate 0.06, at most 3° a frame) until within 15 m, for
//!   range / speed frames in all, then the end (state 3).
//! * **The stream** (`0x00551D10`): the tower's shoulder missiles (after the
//!   left-arm QTE, not reached: the tower is not ported). DEVIATION: the
//!   exe's paths climb the `NEWTOWER` (control points in its frame, e.g.
//!   (1.8, 64, 1.7), (1, 182, 0.7)); ours fly from RAY's tubes in a line.
//!   The run itself is on the arm missiles.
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
    /// Arm (`0x00AD97E0`): launch (0), homing (1), straight within 15 m (2),
    /// stopped under Raiden (3, its states 4 / 5).
    pub phase: u8,
    /// Arm: speed (m a frame, description `+0x2E4`) and frames left
    /// (range / speed, `+0x2FC`).
    pub speed: f32,
    pub life: f32,
    pub age: f32,
    pub damage: i32,
    pub exploded: bool,
    /// Raiden stands on it.
    pub ridden: bool,
    /// Its flight effect is playing (`crate::fx`, owned by the entity).
    pub fx_started: bool,
    /// Shoulder (kind 6): stuck where it hit, with the fuse's frames left.
    pub stuck: Option<f32>,
    /// Stuck: its landing / warning effects were started.
    pub stuck_fx: u8,
    /// Stream (`0x00AD8570`): the curve it flies, `None` for the old straight stand-in.
    pub path: Option<Box<super::stream_missile::StreamPath>>,
    /// Stream: the stage hit of last frame's sweep (`0x00ACB320`), taken
    /// at the start of the next step like the exe's hit queue.
    pub stage_hit: Option<Vec3>,
    /// Stuck: the cuttable piece standing in for the model (`plant_piece`),
    /// and whether it was seen alive (it is gone once a cut took it).
    pub piece: Option<Entity>,
    pub piece_seen: bool,
}

/// Kind 6 (`0x00AE5AD0` state 4): the fuse of a stuck missile
/// (`DAT_0163D820`) and the frames left at its warning (`DAT_0163CB98`).
pub const STUCK_FUSE: f32 = 360.0;
pub const STUCK_WARN: f32 = 120.0;

/// `0x00AD97E0`: frames along the launch axis (`+0xD80` = 10,
/// `DAT_0163B618`), the homing rate / cap a frame (`DAT_0163D2D0`,
/// `DAT_0163D8FC`) and the distance that ends it (`DAT_0163BCD4`).
pub const ARM_LAUNCH_FRAMES: f32 = 10.0;
pub const ARM_HOMING_RATE: f32 = 0.06;
pub const ARM_HOMING_MAX: f32 = 0.052_359_88;
pub const ARM_HOMING_STOP: f32 = 15.0;
/// `0x00AD97E0` states 4 / 5: landed on, the missile's velocity is zeroed,
/// then each frame its fall speed becomes (v − 0.003) × 0.94
/// (`DAT_0163EAC0`, `DAT_01640E04`) for 40 + 150 frames (`DAT_0163D390`,
/// `DAT_0163CF68`) before it ends.
pub const ARM_RIDDEN_DROP: f32 = 0.003;
pub const ARM_RIDDEN_DAMP: f32 = 0.94;
pub const ARM_RIDDEN_FRAMES: f32 = 190.0;

/// Explosion radius (*inferred*).
pub const BLAST: f32 = 4.0;
/// Raiden's contact distance for a missile (*inferred* stand-in for the
/// attack capsule, length 1.0 / radius 0.1, `0x00ACBBE0`). A path missile
/// (kind 9) has no blast in the exe: it only hurts within this.
pub const CONTACT: f32 = 1.6;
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
            MissileKind::Arm => (req.dir.normalize_or(Vec3::Y) * speed, 0.0),
            // DEVIATION (see the module docs): a third of the exe's speed
            // so the hops can catch them.
            MissileKind::Stream => ((req.target + Vec3::Y * 1.5 - req.from).normalize_or_zero() * speed * 0.35, 0.0),
        };
        let ctrl = (req.from + req.target) * 0.5 + Vec3::Y * 25.0 + req.dir.with_y(0.0).normalize_or_zero() * 10.0;
        let life = req.range / req.speed.max(0.01);
        Missile { kind: req.kind, pos: req.from, vel, from: req.from, target: req.target, ctrl, t: 0.0, frames, phase: 0, speed: req.speed, life, age: 0.0, damage, exploded: false, ridden: false, fx_started: false, stuck: None, stuck_fx: 0, path: None, stage_hit: None, piece: None, piece_seen: false }
    }

    /// One step of `dt` frames; true when it reached its end (explodes).
    pub fn step(&mut self, dt: f32, raiden: Vec3, world: &crate::collision::CollisionWorld) -> bool {
        let prev = self.pos;
        self.age += dt;
        if let Some(fuse) = self.stuck.as_mut() {
            *fuse -= dt;
            return *fuse < 0.0;
        }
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
                    self.stick(p);
                    return false;
                }
            }
            MissileKind::Arm => {
                // `0x00AD97E0` state 1: along the launch axis; state 2:
                // homing on Raiden (his bone 0, taken 0.8 m up as in
                // `crate::enemy::gun`) until within 15 m (`+0xD90` = 0).
                if self.ridden && self.phase < 3 {
                    self.phase = 3;
                    self.vel = Vec3::ZERO;
                    self.life = ARM_RIDDEN_FRAMES;
                }
                if self.phase == 3 {
                    let vy = (self.vel.y / 60.0 - ARM_RIDDEN_DROP * dt) * ARM_RIDDEN_DAMP.powf(dt);
                    self.vel = Vec3::new(0.0, vy * 60.0, 0.0);
                    self.pos += self.vel * dt / 60.0;
                    self.life -= dt;
                    return self.life < 0.0;
                }
                let mut fwd = self.vel.normalize_or(Vec3::Y);
                if self.phase == 0 {
                    if self.age >= ARM_LAUNCH_FRAMES {
                        self.phase = 1;
                    }
                } else if self.phase == 1 {
                    let to = raiden + Vec3::Y * 0.8 - self.pos;
                    if to.length() < ARM_HOMING_STOP {
                        self.phase = 2;
                    } else {
                        fwd = crate::enemy::gun::turn_toward(fwd, to.normalize(), ARM_HOMING_RATE * dt, ARM_HOMING_MAX * dt);
                    }
                }
                self.vel = fwd * self.speed * 60.0;
                self.pos += self.vel * dt / 60.0;
                self.life -= dt;
                if self.life < 0.0 {
                    return true;
                }
            }
            MissileKind::Stream if self.path.is_some() => {
                // `0x00AD8570`: a hit queued by the last frame's stage sweep
                // (vtable `+0x308`, `0x00ADD6D0` moves the bullet onto the
                // hit point) ends it; else along the curve at speed x
                // scale, the frames used up (range / speed) end it, and
                // the move is swept against the stage (`0x00ACB320`).
                if let Some(h) = self.stage_hit.take() {
                    self.pos = h;
                    return true;
                }
                let mut path = self.path.take().unwrap();
                let at = super::stream_missile::step(&mut path, self.speed, dt, raiden, self.pos);
                if dt > 1e-4 && at != self.pos {
                    self.vel = (at - self.pos) * 60.0 / dt;
                }
                self.stage_hit = super::stream_missile::stage_sweep(world, self.pos, at);
                self.pos = at;
                self.path = Some(path);
                self.life -= dt;
                return self.life < 0.0;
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
                if self.kind == MissileKind::Shoulder {
                    self.stick(h.point);
                    return false;
                }
                return true;
            }
        }
        self.age > 900.0
    }

    /// `0x00AD8440`: stuck where it hit (its nose in the ground), the
    /// fuse running (`0x00AE5AD0` states 4 / 5).
    pub fn stick(&mut self, at: Vec3) {
        self.pos = at;
        self.stuck = Some(STUCK_FUSE);
    }

    pub fn transform(&self) -> Transform {
        let dir = match &self.path {
            Some(p) => p.facing,
            None => self.vel.normalize_or_zero(),
        };
        let rot = if dir == Vec3::ZERO { Quat::IDENTITY } else { Quat::from_rotation_arc(Vec3::Z, dir) };
        Transform::from_translation(self.pos).with_rotation(rot)
    }
}

/// A stuck shoulder missile as a cuttable piece: its model baked at its
/// pose, fixed in place. *Inferred* from the exe's behaviour (`0x00AE5AD0`
/// state 4 arms the missile's cut object `+0x7B0`, which cuts the model like
/// any cuttable object's); the model is drawn by the piece until a cut.
/// Original: 0x00AE5AD0 (BehaviorBulletBase kind 6, state 4)
pub fn plant_piece(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    physics: &mut crate::blade::physics::PiecePhysics,
    asset: &(std::sync::Arc<crate::blade::objects::CutModel>, Vec3),
    m: &Missile,
) -> Option<Entity> {
    let tf = m.transform();
    let (model, centre) = asset;
    let pose = (tf.transform_point(*centre), tf.rotation);
    let cap = crate::blade::pieces::piece_cap(model, &model.mesh);
    crate::blade::pieces::spawn_piece(commands, meshes, physics, model, model.mesh.clone(), cap, pose, (Vec3::ZERO, Vec3::ZERO), true, 1)
}

/// Spawns a missile with its model.
pub fn spawn(commands: &mut Commands, assets: Option<&RayAssets>, req: &MissileReq, damage: i32) -> Entity {
    spawn_with(commands, assets, Missile::new(req, damage), req.kind == MissileKind::Arm)
}

/// Spawns a built missile with its model (`arm`: the arm missile's model).
pub fn spawn_with(commands: &mut Commands, assets: Option<&RayAssets>, m: Missile, arm: bool) -> Entity {
    let tf = m.transform();
    let e = commands.spawn((m, tf, Visibility::Visible, crate::stage::StageEntity, DespawnOnExit(AppState::InGame), Name::new("RAY missile"))).id();
    let model = assets.and_then(|a| if arm { a.arm_missile.as_ref() } else { a.missile.as_ref() });
    if let Some(model) = model {
        crate::render::spawn_model_draws(commands, e, model, None);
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

/// The hop's curve (`0x00BC6E00`, `player::arc_path`): the apex
/// `min(d / 3, 2)` m over the higher end.
pub fn hop_point(from: Vec3, to: Vec3, p: f32) -> Vec3 {
    crate::player::arc_path::arc_point(&crate::player::arc_path::arc_points(from, to), p)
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

/// One candidate of the missile run's collector `0x00C58840`, in its order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunCandidate {
    pub entity: Entity,
    pub pos: Vec3,
    /// `0x00C15090` non-zero.
    pub alive: bool,
    /// It is the run's current target already.
    pub current: bool,
    /// The "Ray Missile Run" sphere cast (radius 0.3, filter low byte 0x1D)
    /// from the origin to `pos` found no hit (only the first pass casts).
    pub ray_clear: bool,
}

/// The first pass's collector: half-angle (60°) and range.
pub const RUN_CONE: (f32, f32) = (1.047_197_6, 12.0);
/// The fallback pass's collector (88°, 45 m).
pub const RUN_FALLBACK_CONE: (f32, f32) = (1.535_889_7, 45.0);
/// Minimum horizontal distance², the limit on the raw height difference
/// `p.y − origin.y` (not squared in the exe) of each pass.
pub const RUN_LIMITS: [(f32, f32); 2] = [(9.0, 225.0), (4.0, 900.0)];
/// The ray origin is the position 1 m up.
pub const RUN_ORIGIN_UP: f32 = 1.0;

/// Original: 0x00BEC070 (Raiden: missile run target) -- the first candidate
/// of the 60°/12 m collector passing [`RUN_LIMITS`]`[0]`, alive, not the
/// current one and with a clear ray; failing that, with `fallback` set, the
/// first of the 88°/45 m collector passing `[1]` (no ray). The hop then runs
/// the arc `0x00BC6E00` from the position (not the origin) to it.
#[allow(dead_code)] // tested pure port; the boss run feeds pick_target, which has no collector order or ray cast
pub fn missile_run_pick(at: Vec3, first: &[RunCandidate], fallback: Option<&[RunCandidate]>) -> Option<RunCandidate> {
    let origin_y = at.y + RUN_ORIGIN_UP;
    let ok = |c: &RunCandidate, (h2, dy): (f32, f32)| {
        let d = c.pos - at;
        d.x * d.x + d.z * d.z >= h2 && c.pos.y - origin_y <= dy && c.alive && !c.current
    };
    if let Some(c) = first.iter().find(|c| ok(c, RUN_LIMITS[0]) && c.ray_clear) {
        return Some(*c);
    }
    fallback?.iter().find(|c| ok(c, RUN_LIMITS[1])).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missile_run_first_found() {
        let c = |i, pos: Vec3| RunCandidate { entity: Entity::from_raw_u32(i).unwrap(), pos, alive: true, current: false, ray_clear: true };
        // Too near horizontally (2.9 m), then 226 m over the origin, then OK.
        let a = [c(1, Vec3::new(2.9, 0.0, 0.0)), c(2, Vec3::new(0.0, 227.0, 3.0)), c(3, Vec3::new(0.0, 226.0, 3.0)), c(4, Vec3::new(5.0, 0.0, 0.0))];
        assert_eq!(missile_run_pick(Vec3::ZERO, &a, None).map(|x| x.entity), Some(a[2].entity));
        let b = [RunCandidate { ray_clear: false, ..a[2] }, RunCandidate { alive: false, ..a[3] }];
        assert_eq!(missile_run_pick(Vec3::ZERO, &b, None), None);
        // The fallback ignores the ray and takes 2 m horizontally.
        let f = [RunCandidate { current: true, ..a[3] }, c(5, Vec3::new(2.0, 900.0, 0.0)), c(6, Vec3::new(1.9, 0.0, 0.0))];
        assert_eq!(missile_run_pick(Vec3::ZERO, &b, Some(&f)).map(|x| x.entity), Some(f[1].entity));
        assert_eq!((RUN_CONE.0.to_degrees().round(), RUN_FALLBACK_CONE.0.to_degrees().round()), (60.0, 88.0));
    }

    #[test]
    fn hop_curve() {
        let a = Vec3::ZERO;
        let b = Vec3::new(9.0, 0.0, 0.0);
        assert!(hop_point(a, b, 0.0).distance(a) < 1e-5);
        assert!(hop_point(a, b, 1.0).distance(b) < 1e-5);
        // The apex: 2 m over the ends.
        assert!((hop_point(a, b, 0.5).y - 2.0).abs() < 1e-5);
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
