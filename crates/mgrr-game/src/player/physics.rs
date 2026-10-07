//! Raiden's character body: the capsule the game creates for the player and
//! moving it through the stage's collision.
//!
//! From the exe: `Pl0000::startup` (`0x00C02660`) creates the
//! `CharacterControl` (`0x008EC660` → `createCapsule` `0x008EBEC0`) with
//! height 1.8 m and radius 0.35 m, the capsule centred 0.9 m above the feet;
//! its gravity is the world's times 5 (`0x008EBCD0`) times 0.75 for the player
//! (`0x00C02B90`); the free-run state machine raises it to the full ×5 while
//! it runs (`GlobalStatePl0010` enter / exit `0x00BAAAD0` / `0x00BAAF90`).
//! `CharacterControl_isOnGround` (`0x008E2740`) is the proxy's support state.
//!
//! DEVIATION: the game moves an `hkpCharacterProxy` (linear casts + the
//! Havok simplex solver). We sweep the capsule as three spheres on its axis
//! and slide along the hit planes (collide and slide), with a step-up and
//! ground snapping; the world gravity (9.8) and the walkable slope / step
//! height are inferred (the proxy's cinfo values were not recovered).

use crate::collision::CollisionWorld;
use bevy::prelude::*;

/// Capsule height and radius (`0x00C02B20`: 1.8, 0.35).
pub const HEIGHT: f32 = 1.8;
pub const RADIUS: f32 = 0.35;
/// Sphere centres on the capsule axis, above the feet.
pub const SPHERES: [f32; 3] = [RADIUS, HEIGHT * 0.5, HEIGHT - RADIUS];
/// Havok world gravity (m/s²; inferred) and the player's factors.
pub const WORLD_GRAVITY: f32 = 9.8;
pub const GRAVITY: f32 = WORLD_GRAVITY * 5.0 * 0.75;
pub const FREERUN_GRAVITY: f32 = WORLD_GRAVITY * 5.0;
/// Inferred: steepest walkable slope, step height, ground snap distance.
pub const MAX_SLOPE_DEG: f32 = 50.0;
pub const STEP_HEIGHT: f32 = 0.3;
pub const SNAP: f32 = 0.25;
const SKIN: f32 = 0.01;

/// Kinematic state of the capsule (`pos` = the feet).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Body {
    pub pos: Vec3,
    /// Vertical velocity (m/s, + up).
    pub vel_y: f32,
    pub grounded: bool,
    pub ground_normal: Vec3,
    /// Height of the last ground contact (for fall heights).
    pub ground_y: f32,
}

impl Body {
    pub fn new(pos: Vec3) -> Body {
        Body { pos, vel_y: 0.0, grounded: true, ground_normal: Vec3::Y, ground_y: pos.y }
    }
}

/// What a move ran into.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveResult {
    /// Horizontal normal of the steepest wall hit (zero if none).
    pub wall: Vec3,
    pub landed: bool,
    pub hit_ceiling: bool,
    /// Fraction of the horizontal move that was made.
    pub moved: f32,
}

fn walkable(n: Vec3) -> bool {
    n.y >= MAX_SLOPE_DEG.to_radians().cos()
}

/// A character capsule (`CharacterControl_create` height / radius): Raiden's
/// 1.8 / 0.35, a cyborg soldier's 1.9 / 0.5 (`Em0010` startup `0x00B53390`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapsuleShape {
    pub height: f32,
    pub radius: f32,
}

impl CapsuleShape {
    pub const PLAYER: CapsuleShape = CapsuleShape { height: HEIGHT, radius: RADIUS };

    /// Sphere centres on the axis above the feet (bottom, middle, top).
    pub fn spheres(&self) -> [f32; 3] {
        [self.radius, self.height * 0.5, (self.height - self.radius).max(self.radius)]
    }
}

/// First contact of the capsule (three spheres) moving by `delta`.
pub fn sweep_capsule(world: &CollisionWorld, feet: Vec3, delta: Vec3) -> Option<crate::collision::Hit> {
    sweep_shape(world, &CapsuleShape::PLAYER, feet, delta)
}

/// `sweep_capsule` for any capsule.
pub fn sweep_shape(world: &CollisionWorld, shape: &CapsuleShape, feet: Vec3, delta: Vec3) -> Option<crate::collision::Hit> {
    let mut best: Option<crate::collision::Hit> = None;
    for h in shape.spheres() {
        if let Some(hit) = world.sweep_sphere(feet + Vec3::Y * h, shape.radius, delta) {
            if best.is_none_or(|b| hit.t < b.t) {
                best = Some(hit);
            }
        }
    }
    best
}

/// Pushes the capsule out of anything it overlaps (a few iterations).
pub fn depenetrate(world: &CollisionWorld, feet: Vec3) -> Vec3 {
    depenetrate_shape(world, &CapsuleShape::PLAYER, feet)
}

/// `depenetrate` for any capsule.
pub fn depenetrate_shape(world: &CollisionWorld, shape: &CapsuleShape, mut feet: Vec3) -> Vec3 {
    let mut contacts = Vec::new();
    let radius = shape.radius;
    for _ in 0..4 {
        let mut push = Vec3::ZERO;
        for h in shape.spheres() {
            world.sphere_contacts(feet + Vec3::Y * h, radius - SKIN * 0.5, &mut contacts);
            for (n, depth, _) in &contacts {
                // Ground under the feet pushes straight up (no sliding down
                // walkable slopes); everything else along its normal.
                let (dir, amount) = if h <= radius + 1e-3 && walkable(*n) { (Vec3::Y, depth / n.y.max(0.2)) } else { (*n, *depth) };
                let along = push.dot(dir);
                if along < amount {
                    push += dir * (amount - along);
                }
            }
        }
        if push.length_squared() < 1e-10 {
            break;
        }
        feet += push;
    }
    feet
}

/// Moves the capsule horizontally by `delta` (collide and slide; with a step
/// up and down when grounded), then applies `vel_y` over `dt` with gravity
/// `gravity` when airborne. Returns what was hit.
/// The proxy with its gravity off (`0x008E0AF0`: proxy `+0x104` = 1, read
/// by the update `0x008E9360`, which then adds no `g·dt²` to the vertical
/// speed; it still collides): the whole displacement swept at once, sliding
/// along what it hits (4 iterations, *inferred* like `move_shape`), no step
/// or snap. The parkour states move Raiden this way.
pub fn move_free(world: &CollisionWorld, body: &mut Body, delta: Vec3) -> MoveResult {
    let shape = &CapsuleShape::PLAYER;
    let mut res = MoveResult::default();
    let mut pos = body.pos;
    let mut remaining = delta;
    let want = Vec3::new(delta.x, 0.0, delta.z).length();
    body.grounded = false;
    for _ in 0..4 {
        if remaining.length_squared() < 1e-10 {
            break;
        }
        match sweep_shape(world, shape, pos, remaining) {
            None => {
                pos += remaining;
                break;
            }
            Some(hit) => {
                let len = remaining.length();
                let go = (hit.t * len - SKIN).max(0.0) / len;
                pos += remaining * go;
                remaining *= 1.0 - go;
                let n = hit.normal;
                if walkable(n) && remaining.y <= 0.0 {
                    body.grounded = true;
                    body.ground_normal = n;
                    res.landed = true;
                } else if n.y < -0.5 {
                    res.hit_ceiling = true;
                } else {
                    let nh = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
                    if nh != Vec3::ZERO && (res.wall == Vec3::ZERO || nh.dot(delta) < res.wall.dot(delta)) {
                        res.wall = nh;
                    }
                }
                remaining -= n * remaining.dot(n);
            }
        }
    }
    let hmoved = Vec3::new(pos.x - body.pos.x, 0.0, pos.z - body.pos.z).length();
    res.moved = if want > 1e-6 { (hmoved / want).min(1.0) } else { 1.0 };
    pos = depenetrate_shape(world, shape, pos);
    body.vel_y = 0.0;
    if body.grounded {
        body.ground_y = pos.y;
    }
    body.pos = pos;
    res
}

pub fn move_body(world: &CollisionWorld, body: &mut Body, delta: Vec3, dt: f32, gravity: f32) -> MoveResult {
    move_shape(world, &CapsuleShape::PLAYER, body, delta, dt, gravity)
}

/// `move_body` for any capsule.
pub fn move_shape(world: &CollisionWorld, shape: &CapsuleShape, body: &mut Body, delta: Vec3, dt: f32, gravity: f32) -> MoveResult {
    let sweep_capsule = |w: &CollisionWorld, feet: Vec3, d: Vec3| sweep_shape(w, shape, feet, d);
    let depenetrate = |w: &CollisionWorld, feet: Vec3| depenetrate_shape(w, shape, feet);
    let mut res = MoveResult::default();
    let horizontal = Vec3::new(delta.x, 0.0, delta.z);
    let want = horizontal.length();
    let start = body.pos;
    // Step up before the horizontal move (only on the ground).
    let lift = if body.grounded && want > 1e-5 {
        match sweep_capsule(world, body.pos, Vec3::Y * STEP_HEIGHT) {
            Some(h) => (STEP_HEIGHT * h.t - SKIN).max(0.0),
            None => STEP_HEIGHT,
        }
    } else {
        0.0
    };
    let mut pos = body.pos + Vec3::Y * lift;
    let mut remaining = horizontal;
    for _ in 0..4 {
        if remaining.length_squared() < 1e-10 {
            break;
        }
        match sweep_capsule(world, pos, remaining) {
            None => {
                pos += remaining;
                break;
            }
            Some(hit) => {
                let len = remaining.length();
                let go = (hit.t * len - SKIN).max(0.0) / len;
                pos += remaining * go;
                remaining *= 1.0 - go;
                let n = hit.normal;
                if walkable(n) {
                    // Ramp / edge under the feet: keep moving horizontally.
                    remaining -= n * remaining.dot(n);
                    remaining.y = 0.0;
                } else {
                    let nh = Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
                    if nh != Vec3::ZERO {
                        remaining -= nh * remaining.dot(nh);
                        if res.wall == Vec3::ZERO || nh.dot(horizontal) < res.wall.dot(horizontal) {
                            res.wall = nh;
                        }
                    }
                    remaining.y = 0.0;
                }
            }
        }
    }
    // Step back down onto the ground (lift + snap), or stay lifted when the
    // ground went away (walked off a ledge: start falling from there).
    if lift > 0.0 || body.grounded {
        let down = lift + SNAP;
        match sweep_capsule(world, pos, Vec3::NEG_Y * down) {
            Some(h) if walkable(h.normal) => {
                pos.y -= (h.t * down - SKIN).max(0.0);
                body.ground_normal = h.normal;
                body.grounded = true;
            }
            Some(h) => {
                pos.y -= (h.t * down - SKIN).max(0.0);
                body.grounded = false;
            }
            None => {
                pos.y -= lift;
                body.grounded = false;
            }
        }
    }
    let hmoved = Vec3::new(pos.x - start.x, 0.0, pos.z - start.z).length();
    res.moved = if want > 1e-6 { (hmoved / want).min(1.0) } else { 1.0 };
    // Vertical.
    if !body.grounded {
        body.vel_y -= gravity * dt;
        let dy = body.vel_y * dt + delta.y;
        if dy.abs() > 1e-7 {
            let d = Vec3::Y * dy;
            match sweep_capsule(world, pos, d) {
                Some(h) => {
                    pos.y += (h.t * dy.abs() - SKIN).max(0.0) * dy.signum();
                    if dy < 0.0 && walkable(h.normal) {
                        body.grounded = true;
                        body.ground_normal = h.normal;
                        res.landed = true;
                        body.vel_y = 0.0;
                    } else if dy > 0.0 {
                        res.hit_ceiling = true;
                        body.vel_y = body.vel_y.min(0.0);
                    } else {
                        // Steep slope below: slide off it.
                        let nh = Vec3::new(h.normal.x, 0.0, h.normal.z).normalize_or_zero();
                        pos += nh * 0.02;
                    }
                }
                None => pos.y += dy,
            }
        }
    } else {
        body.vel_y = 0.0;
        if delta.y.abs() > 1e-7 {
            pos.y += delta.y;
        }
    }
    pos = depenetrate(world, pos);
    if body.grounded {
        body.ground_y = pos.y;
    }
    body.pos = pos;
    res
}

/// Distance from the feet down to walkable ground (up to `max`).
pub fn ground_distance(world: &CollisionWorld, feet: Vec3, max: f32) -> Option<f32> {
    ground_distance_shape(world, &CapsuleShape::PLAYER, feet, max)
}

/// `ground_distance` for any capsule.
pub fn ground_distance_shape(world: &CollisionWorld, shape: &CapsuleShape, feet: Vec3, max: f32) -> Option<f32> {
    sweep_shape(world, shape, feet, Vec3::NEG_Y * max).filter(|h| walkable(h.normal)).map(|h| h.t * max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::Tri;

    /// Floor at y = 0, a 0.25 m step at x ≥ 2, a wall at x = 6, a 0.6 m
    /// block at z ≥ 3.
    fn world() -> CollisionWorld {
        let mut w = CollisionWorld::default();
        let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
            for (p, q, r) in [(a, b, c), (a, c, d)] {
                let n = (q - p).cross(r - p).normalize();
                w.tris.push(Tri { a: p, b: q, c: r, n, body: 0, solid: false });
            }
        };
        quad(Vec3::new(-20.0, 0.0, -20.0), Vec3::new(-20.0, 0.0, 20.0), Vec3::new(2.0, 0.0, 20.0), Vec3::new(2.0, 0.0, -20.0));
        quad(Vec3::new(2.0, 0.0, -20.0), Vec3::new(2.0, 0.25, -20.0), Vec3::new(2.0, 0.25, 20.0), Vec3::new(2.0, 0.0, 20.0));
        quad(Vec3::new(2.0, 0.25, -20.0), Vec3::new(2.0, 0.25, 20.0), Vec3::new(20.0, 0.25, 20.0), Vec3::new(20.0, 0.25, -20.0));
        quad(Vec3::new(6.0, 0.0, -20.0), Vec3::new(6.0, 5.0, -20.0), Vec3::new(6.0, 5.0, 20.0), Vec3::new(6.0, 0.0, 20.0));
        w.bodies.push(crate::collision::BodyInfo { name: "t".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: None });
        w.build();
        w
    }

    #[test]
    fn walks_up_a_step_and_stops_at_a_wall() {
        let w = world();
        let mut b = Body::new(Vec3::new(0.0, 0.0, 0.0));
        for _ in 0..120 {
            move_body(&w, &mut b, Vec3::new(0.1, 0.0, 0.0), 1.0 / 60.0, GRAVITY);
        }
        assert!(b.grounded);
        assert!((b.pos.y - 0.25).abs() < 0.03, "{b:?}");
        assert!((b.pos.x - (6.0 - RADIUS)).abs() < 0.05, "{b:?}");
        // Sliding along the wall still moves along z.
        let z0 = b.pos.z;
        let r = move_body(&w, &mut b, Vec3::new(0.1, 0.0, 0.1), 1.0 / 60.0, GRAVITY);
        assert!(b.pos.z > z0 + 0.09 && r.wall.x < -0.9, "{r:?} {b:?}");
    }

    #[test]
    fn falls_and_lands() {
        let w = world();
        let mut b = Body::new(Vec3::new(0.0, 3.0, 0.0));
        b.grounded = false;
        let mut landed = false;
        for _ in 0..60 {
            landed |= move_body(&w, &mut b, Vec3::ZERO, 1.0 / 60.0, GRAVITY).landed;
        }
        assert!(landed && b.grounded && b.pos.y.abs() < 0.03, "{b:?}");
    }
}
