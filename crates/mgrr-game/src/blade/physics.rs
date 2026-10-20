//! Cut pieces as rigid bodies.
//!
//! DEVIATION: the game hands the halves of a cut model to Havok 2010.2
//! (`hkpWorld`, the HKX collision of the rooms and objects; `CutModel` /
//! `CutParts` objects, `0x00A1BAF0`). We use Rapier: the stage collision
//! (`collision::CollisionWorld`, the same HKX triangles) as fixed trimesh
//! colliders — one for the rooms, one per placed object so a cut object's
//! collision can be removed — and a convex hull per piece. Raiden is a
//! kinematic capsule (1.8 m / 0.35 m, `Pl0000::startup`) that pushes pieces.
//! The pieces' world runs at the world time scale (`slow.rs`).

use crate::collision::CollisionWorld;
use bevy::prelude::*;
use rapier3d::prelude::*;
use std::collections::HashMap;

/// Gravity of the piece world (m/s²). DEVIATION (inferred): the Havok world
/// gravity is not recovered; 9.8 as for the player (`docs/player.md`).
pub const GRAVITY: f32 = 9.8;
/// Density of pieces (kg/m³, inferred: only mass ratios matter; the exe's
/// debris mass is the sum of its parts' masses, `0x00923FF0`, whose source
/// for a cut model was not traced). The pieces' velocities do not depend on
/// it (`pieces::cut_push` is an impulse scaled by the piece's own mass).
pub const DENSITY: f32 = 400.0;
/// The debris body's `hkpRigidBodyCinfo` (`0x00923FF0` over the defaults of
/// `0x0118F7B0`): friction 0.5, restitution 0, linear damping 0, angular
/// damping 0.05, mass at least 0.05.
pub const FRICTION: f32 = 0.5;
pub const RESTITUTION: f32 = 0.0;
pub const LINEAR_DAMPING: f32 = 0.0;
pub const ANGULAR_DAMPING: f32 = 0.05;
pub const MIN_MASS: f32 = 0.05;

/// Rapier world of the cut pieces.
#[derive(Resource)]
pub struct PiecePhysics {
    pub world: PhysicsWorld,
    /// Fixed trimesh collider per placed object (index into
    /// `StageInfo::objects`).
    objects: HashMap<u32, ColliderHandle>,
    /// Raiden's kinematic capsule.
    player: Option<RigidBodyHandle>,
    /// Spines in the world (`add_spine`).
    extra: usize,
}

/// A dropped spine's bounce (*inferred*: the gut's Havok body setup is not
/// traced; footage shows it bounce once or twice).
pub const SPINE_RESTITUTION: f32 = 0.35;

impl PiecePhysics {
    /// The fixed world from the stage collision.
    pub fn new(collision: &CollisionWorld) -> PiecePhysics {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -GRAVITY, 0.0);
        world.integration_parameters.dt = 1.0 / 60.0;
        let fixed = world.insert_body(RigidBodyBuilder::fixed());
        type Soup = (Vec<Vector>, Vec<[u32; 3]>);
        let mut groups: HashMap<Option<u32>, Soup> = HashMap::new();
        for t in &collision.tris {
            let instance = collision.bodies.get(t.body as usize).and_then(|b| b.instance);
            let g = groups.entry(instance).or_default();
            let base = g.0.len() as u32;
            g.0.extend([t.a, t.b, t.c]);
            g.1.push([base, base + 1, base + 2]);
        }
        let mut objects = HashMap::new();
        let mut n = 0;
        for (instance, (verts, idx)) in groups {
            let Ok(b) = ColliderBuilder::trimesh_with_flags(verts, idx, TriMeshFlags::MERGE_DUPLICATE_VERTICES | TriMeshFlags::DELETE_DEGENERATE_TRIANGLES) else {
                continue;
            };
            let h = world.insert_collider(b.friction(FRICTION).restitution(RESTITUTION), Some(fixed));
            n += 1;
            if let Some(i) = instance {
                objects.insert(i, h);
            }
        }
        // Raiden: kinematic capsule (feet at the body origin).
        let player = world.insert_body(RigidBodyBuilder::kinematic_position_based().translation(Vector::new(0.0, -1000.0, 0.0)));
        world.insert_collider(
            ColliderBuilder::capsule_y(
                (crate::player::physics::HEIGHT - 2.0 * crate::player::physics::RADIUS) * 0.5,
                crate::player::physics::RADIUS,
            )
            .translation(Vector::new(0.0, crate::player::physics::HEIGHT * 0.5, 0.0)),
            Some(player),
        );
        info!("piece physics: {n} fixed trimesh colliders ({} objects)", objects.len());
        PiecePhysics { world, objects, player: Some(player), extra: 0 }
    }

    /// Removes the fixed collider of placed object `instance`.
    pub fn remove_object(&mut self, instance: u32) {
        if let Some(h) = self.objects.remove(&instance) {
            self.world.remove_collider(h);
        }
    }

    /// Moves Raiden's capsule (feet position).
    pub fn set_player(&mut self, feet: Vec3) {
        if let Some(h) = self.player {
            if let Some(b) = self.world.bodies.get_mut(h) {
                b.set_next_kinematic_translation(feet);
            }
        }
    }

    /// A dynamic piece: convex hull of `points` (body space), at `pose`.
    pub fn add_piece(&mut self, points: &[Vec3], pose: (Vec3, Quat), linvel: Vec3, angvel: Vec3, fixed: bool) -> RigidBodyHandle {
        let body = if fixed { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic() }
            .pose(Pose::from_parts(pose.0, pose.1))
            .linvel(linvel)
            .angvel(angvel)
            .ccd_enabled(true)
            .linear_damping(LINEAR_DAMPING)
            .angular_damping(ANGULAR_DAMPING);
        let h = self.world.insert_body(body);
        let collider = ColliderBuilder::convex_hull(points).unwrap_or_else(|| {
            let (lo, hi) = points.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
            let half = ((hi - lo) * 0.5).max(Vec3::splat(0.01));
            ColliderBuilder::cuboid(half.x, half.y, half.z).translation((lo + hi) * 0.5)
        });
        // Havok combines restitution by product: a debris body (0) never
        // bounces.
        self.world.insert_collider(
            collider.density(DENSITY).friction(FRICTION).restitution(RESTITUTION).restitution_combine_rule(CoefficientCombineRule::Multiply),
            Some(h),
        );
        if let Some(b) = self.world.bodies.get_mut(h) {
            let m = b.mass();
            if m < MIN_MASS {
                b.set_additional_mass(MIN_MASS - m, true);
            }
        }
        h
    }

    /// `hkpEntity::applyLinearImpulse` (`0x00918D40`).
    pub fn apply_impulse(&mut self, h: RigidBodyHandle, impulse: Vec3) {
        if let Some(b) = self.world.bodies.get_mut(h) {
            b.apply_impulse(impulse, true);
        }
    }

    pub fn mass(&self, h: RigidBodyHandle) -> f32 {
        self.world.bodies.get(h).map_or(0.0, |b| b.mass())
    }

    /// Turns a body's collisions off (the fading debris, `0x005DDA00`).
    pub fn disable_collisions(&mut self, h: RigidBodyHandle) {
        let Some(b) = self.world.bodies.get(h) else { return };
        let cs: Vec<ColliderHandle> = b.colliders().to_vec();
        for c in cs {
            if let Some(c) = self.world.colliders.get_mut(c) {
                c.set_enabled(false);
            }
        }
    }

    /// A dropped spine (`BehaviorDatsu` state 2, `0x00AE1C40`: a rigid body
    /// until it rests): a box of `half` extents around `center` (body space)
    /// that bounces (restitution *inferred*). Counted in `extra` so the world
    /// keeps stepping while it falls.
    pub fn add_spine(&mut self, half: Vec3, center: Vec3, pose: (Vec3, Quat), linvel: Vec3, angvel: Vec3) -> RigidBodyHandle {
        let body = RigidBodyBuilder::dynamic().pose(Pose::from_parts(pose.0, pose.1)).linvel(linvel).angvel(angvel).ccd_enabled(true).linear_damping(0.1).angular_damping(0.4);
        let h = self.world.insert_body(body);
        let half = half.max(Vec3::splat(0.02));
        self.world.insert_collider(ColliderBuilder::cuboid(half.x, half.y, half.z).translation(center).density(DENSITY).friction(0.5).restitution(SPINE_RESTITUTION), Some(h));
        self.extra += 1;
        h
    }

    /// Removes a spine body.
    pub fn remove_spine(&mut self, h: RigidBodyHandle) {
        if self.world.remove_body_with_colliders(h, true).is_some() {
            self.extra = self.extra.saturating_sub(1);
        }
    }

    /// RAY's broken hand (`0x00AE4860` / `0x00915E60`): a convex hull of
    /// `points` (body space) of `mass` kg, counted like a spine so the world
    /// keeps stepping; removed with [`remove_spine`](Self::remove_spine).
    /// Original: 0x00AE4860
    pub fn add_hand_body(&mut self, points: &[Vec3], pose: (Vec3, Quat), linvel: Vec3, mass: f32) -> RigidBodyHandle {
        let h = self.add_piece(points, pose, linvel, Vec3::ZERO, false);
        let mut cs: Vec<ColliderHandle> = Vec::new();
        if let Some(b) = self.world.bodies.get_mut(h) {
            let m = b.mass();
            if m > 0.0 {
                b.set_additional_mass(mass - m, true);
            }
            cs = b.colliders().to_vec();
        }
        // Layer 0xB (`0x0091C6C0`): the filter's pair table
        // (`collision_layers`). Bodies of the other worlds keep Rapier's
        // default groups (all layers).
        let layer = crate::boss::hand_break::LAYER;
        let groups = InteractionGroups::new(Group::from_bits_truncate(1 << layer), Group::from_bits_truncate(crate::collision_layers::mask(layer)), InteractionTestMode::And);
        for c in cs {
            if let Some(c) = self.world.colliders.get_mut(c) {
                c.set_collision_groups(groups);
            }
        }
        self.extra += 1;
        h
    }

    /// The first world contact point of a body against the fixed stage
    /// (`hkpAllCdPointCollector`, `0x0090EC70`), if touching.
    pub fn world_contact(&self, h: RigidBodyHandle) -> Option<Vec3> {
        let b = self.world.bodies.get(h)?;
        for &c in b.colliders() {
            for pair in self.world.narrow_phase.contact_pairs_with(c) {
                let other = if pair.collider1 == c { pair.collider2 } else { pair.collider1 };
                let fixed = self.world.colliders.get(other).and_then(|o| o.parent()).and_then(|p| self.world.bodies.get(p)).is_some_and(|b| b.is_fixed());
                if !fixed {
                    continue;
                }
                let Some(col) = self.world.colliders.get(pair.collider1) else { continue };
                if let Some(p) = pair.manifolds().iter().find_map(|m| m.points.first()) {
                    return Some(col.position().transform_point(p.local_p1));
                }
            }
        }
        None
    }

    /// Whether a piece's convex hull at `pose` overlaps the fixed stage
    /// before it is added: the placement phantom of the debris activation
    /// (`0x005E1870`, its `hkpAllCdPointCollector` query); a touching piece
    /// gets no cut push.
    pub fn hull_touches_world(&self, points: &[Vec3], pose: (Vec3, Quat)) -> bool {
        let Some(shape) = SharedShape::convex_hull(points) else { return false };
        let pos = Pose::from_parts(pose.0, pose.1);
        self.world.colliders.iter().any(|(_, c)| {
            let fixed = c.parent().and_then(|p| self.world.bodies.get(p)).is_some_and(|b| b.is_fixed());
            fixed
                && c.is_enabled()
                && rapier3d::parry::query::intersection_test(&pos, shape.as_ref(), c.position(), c.shape())
                    .is_ok_and(|r| r.intersecting)
        })
    }

    /// Dynamic bodies other than cut pieces (spines) are in the world.
    pub fn has_extra(&self) -> bool {
        self.extra > 0
    }

    /// Moves a body (a fixed piece carried by its owner).
    pub fn set_pose(&mut self, h: RigidBodyHandle, pose: (Vec3, Quat)) {
        if let Some(b) = self.world.bodies.get_mut(h) {
            b.set_position(Pose::from_parts(pose.0, pose.1), true);
        }
    }

    /// A fixed piece let go: dynamic from here, at `linvel` / `angvel`.
    pub fn release(&mut self, h: RigidBodyHandle, linvel: Vec3, angvel: Vec3) {
        if let Some(b) = self.world.bodies.get_mut(h) {
            b.set_body_type(RigidBodyType::Dynamic, true);
            b.set_linvel(linvel, true);
            b.set_angvel(angvel, true);
        }
    }

    pub fn remove_piece(&mut self, h: RigidBodyHandle) -> Option<(Vec3, Vec3)> {
        let b = self.world.remove_body_with_colliders(h, true)?;
        Some((b.linvel(), b.angvel()))
    }

    /// Pose (translation, rotation) and velocity at a world point of a body.
    pub fn pose(&self, h: RigidBodyHandle) -> Option<(Vec3, Quat)> {
        let b = self.world.bodies.get(h)?;
        let p = b.position();
        Some((p.translation, p.rotation))
    }

    pub fn velocity(&self, h: RigidBodyHandle) -> (Vec3, Vec3) {
        self.world.bodies.get(h).map_or((Vec3::ZERO, Vec3::ZERO), |b| (b.linvel(), b.angvel()))
    }

    /// A body's world centre of mass (`0x00916D50` → `0x00913C30`: the Havok
    /// motion's swept centre, `hkpRigidBody` `+0x140`).
    pub fn centre_of_mass(&self, h: RigidBodyHandle) -> Option<Vec3> {
        self.world.bodies.get(h).map(|b| b.center_of_mass())
    }

    /// The height of the stage `depth` below `from` (`0x0090B130`, a single-hit
    /// ray cast with filter layer 0x12, which `0x008FD8F0` pairs only with
    /// layer 1, the stage hit bodies: the port's fixed colliders).
    pub fn floor_below(&self, from: Vec3, depth: f32) -> Option<f32> {
        let ray = Ray::new(from, Vec3::NEG_Y);
        self.world.cast_ray(&ray, depth, true, QueryFilter::only_fixed()).map(|(_, t)| from.y - t)
    }

    /// Moves a body by `delta` and scales its vertical speed by `k`
    /// (`0x005DCDE0`'s floor snap).
    pub fn shift_and_scale_vy(&mut self, h: RigidBodyHandle, delta: Vec3, k: f32) {
        if let Some(b) = self.world.bodies.get_mut(h) {
            let t = b.translation();
            b.set_translation(t + delta, true);
            let mut v = b.linvel();
            v.y *= k;
            b.set_linvel(v, true);
        }
    }

    /// One step of `dt` seconds (the world time scale applied by the caller).
    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.world.integration_parameters.dt = dt;
        self.world.step();
    }

    pub fn bodies(&self) -> usize {
        self.world.bodies.len()
    }
}
