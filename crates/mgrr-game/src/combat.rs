//! Battle between Raiden and the enemies (`docs/combat.md`): attack volumes
//! against hit bodies both ways, damage, hit effects and hit-stop, parry,
//! the auto-target / lock-on, Blade Mode cuts through enemies (whole bodies,
//! soldiers' limbs, the Gekko's legs) and the Zandatsu.
//!
//! * **Attack volumes** come from the motions' `AttackTrack` (`0x00E42550`;
//!   `player::motion::AttackSeq`): entries with a battle-parameter id (`No`)
//!   hit; `No` 0 entries are the "attack coming" areas (the parry / evade
//!   cue). Raiden's blade volumes follow bone `0x700` (`PartsNo` 1792), a
//!   soldier's machete its right hand (9), the Gekko's legs their bones.
//!   Each window hits a target once.
//! * **Hit bodies**: an enemy's `_col.hkx` convex hulls keyframed to its
//!   bones (`enemy::assets::HitBody`); Raiden: his character capsule
//!   (1.8 / 0.35 m).
//! * **Damage**: the attack's battle parameter (`ints[0]` on Normal, the
//!   per-difficulty floats otherwise).
//! * **Parry** (`0x00B8CD60`, `0x00B96FA0`): light attack with the stick
//!   within 60° of an enemy whose attack is coming → the stance (90-frame
//!   window); a hit inside it is parried, early in it perfectly.
//! * **Auto-target / lock-on**: `player::targeting` (the exe's handles to the
//!   enemies' lock-on parts, `0x00B85D20`): the attack target is the best part
//!   of a 46° / 10 m search along the stick or his facing; a press of the
//!   lock-on button (RB / E) toggles the lock, which takes the attack target.

use crate::anim::Animator;
use crate::blade::pieces::CutCommand;
use crate::enemy::brain::{Brain, Class};
use crate::enemy::{cut, cutinfo, Enemy};
use crate::game::{AppState, GameClock, GameSet};
use crate::player::controller::{Act, Controller, HitResult};
use crate::player::motion::AttackSeq;
use crate::player::{Player, PlayerStatus};
use bevy::prelude::*;
use std::sync::Arc;

/// Reach of a Zandatsu grab: the targets within 10 m (`0x00BE6620`,
/// distance² ≤ `DAT_0163B764` = 100); in reach and without the press the
/// prompt is requested (`+0xBB8` = 2, hint kind 2 = B).
pub const ZANDATSU_REACH: f32 = 10.0;
/// A soldier's stagger gauge (`+0x174C` = 30 at startup).
pub const STAGGER: i32 = 30;
/// Half size of RAY's weak-point square during its free cut (m, *inferred*:
/// RAY's free cut is scripted, its target entry was not traced). Soldiers
/// and the Gekko use their datsu target's size (`Brain::datsu_target`).
pub const WEAK_RADIUS_RAY: f32 = 2.5;
/// The gut's appear state (`DAT_0163CB98` = 120 frames at the world rate,
/// `0x00AE1C40` state 0), then it waits while Raiden is in Blade Mode.
pub const GUT_APPEAR_FRAMES: f32 = 120.0;
/// The gut's appear motion `0001` plays at 2× (`DAT_0163B740`, `0x00AE4160`).
pub const GUT_APPEAR_RATE: f32 = 2.0;
/// The dropped gut's settle test (`0x00AE1C40` state 2): moved more than
/// 0.5 m (`DAT_0163B5E4`) with a vertical speed under 0.1 (`DAT_0163B728`),
/// or slower than 0.1 overall.
pub const GUT_SETTLE_MOVED: f32 = 0.5;
pub const GUT_SETTLE_SPEED: f32 = 0.1;
/// The damage of a limb cut (the soldier's cut evaluation `0x00B392C0` reads
/// battle parameter `0x7A`: 50).
pub const LIMB_PARAM: u32 = 0x7A;

/// Raiden's side of the battle this tick.
#[derive(Resource, Default)]
pub struct Combat {
    /// The current auto-target / lock-on enemy.
    pub target: Option<Entity>,
    pub locked: bool,
    /// The lock-on toggle and the target handles (`player::targeting`).
    pub targeting: crate::player::targeting::Targeting,
    /// `TargetManagerImplement` (`DAT_01BEA108`, created on first use by
    /// `0x00C26530`): written by Raiden's lock-on upkeep and the Zangeki
    /// root (`player::target_mgr_wire`).
    pub target_mgr: crate::game_mgr::TargetManager,
    /// The manager's entity list (`0x00A7CA30`) as of the last tick.
    pub target_units: Vec<crate::game_mgr::Unit>,
    /// Raiden is swinging (an attack act).
    pub player_attacking: bool,
    /// Raiden's act at the last tick: an attack action that starts calls
    /// `0x00B86010` (`Targeting::choose_attack_target`).
    last_act: Option<Act>,
    /// Raiden's attack windows that already hit (window key, enemy).
    hits: Vec<(String, u32, Entity)>,
    /// Last frame/loop of both animation layers, to distinguish repeated swings.
    attack_tracks: Vec<(String, f32, u32)>,
    /// Counters for logs.
    pub stats: CombatStats,
    /// Raiden's attack collisions this tick (`0x00A9F960`, group 1 / 5),
    /// for the defence collisions outside `resolve` (RAY's pods,
    /// `enemy::gun`).
    pub player_attacks: Vec<PlayerAttack>,
    /// A spine in Zandatsu reach while in Blade Mode (the prompt).
    pub zandatsu_ready: Option<Vec3>,
    /// The locked enemy's point and object id (lock-on camera and marker).
    pub lock_view: Option<(Vec3, u32)>,
    /// The locked enemy for the lock-on camera: feet, object id, capsule
    /// radius / height, yaw, entity bits.
    pub lock_target: Option<LockTarget>,
    /// Living enemies within 12 m of Raiden (the camera's distance).
    pub enemies_near: u32,
    /// The button prompt Sam's struggle asks for this tick (X mash,
    /// `0x00CBC8F0(0x1000)`; `enemy::sam_finish`).
    pub struggle_prompt: Option<u32>,
}

impl Combat {
    fn retain_attack_hits(&mut self, tracks: &[(String, f32, u32)]) {
        self.hits.retain(|(name, _, _)| tracks.iter().any(|(n, frame, loops)| {
            n == name && self.attack_tracks.iter().any(|(old, previous, lap)|
                old == n && frame >= previous && loops == lap)
        }));
        self.attack_tracks = tracks.to_vec();
    }
}

/// One of Raiden's attack collisions of the tick: its volume, the
/// record's kind (`+0`; `No` 1 makes type `0x147`, `0x00A9F960`) and flag
/// word `+0x8C`, and its group ([`crate::collision_pairs::attack_group`]).
#[derive(Debug, Clone, Copy)]
pub struct PlayerAttack {
    pub vol: Volume,
    pub kind: u32,
    pub f8c: u32,
    pub group: u32,
}

/// The locked enemy as the lock-on camera reads it.
#[derive(Debug, Clone, Copy)]
pub struct LockTarget {
    pub pos: Vec3,
    pub id: u32,
    pub radius: f32,
    pub height: f32,
    pub yaw: f32,
    pub entity: u64,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct CombatStats {
    pub hits_given: u32,
    pub hits_taken: u32,
    pub parries: u32,
    pub perfect_parries: u32,
    pub cuts: u32,
    pub limbs: u32,
    pub zandatsu: u32,
}

/// The attack volume of an `AttackTrack` entry in world space.
#[derive(Debug, Clone, Copy)]
pub enum Volume {
    Capsule { a: Vec3, b: Vec3, r: f32 },
    Box { m: Mat4, half: Vec3 },
    Sphere { c: Vec3, r: f32 },
    /// Axis along `m`'s local Y, ±`h` around its origin, radius `r`.
    Cylinder { m: Mat4, r: f32, h: f32 },
}

/// `AttackSeq` → world volume under `frame` (the bone or character matrix),
/// as the shared builder `0x00A9F960` makes it (`player::attack_collision`):
/// the entry's frame `frame · T(Offset) · Rz·Ry·Rx`; shape 0 a sphere of
/// radius `Size.x`; 1 a capsule of radius `Size.x` over ±`Size.y` along the
/// local Y (`0x00A6B450`); 2 a box of half extents `Size` (`0x00D787D0`);
/// 4 a cylinder of radius `Size.x`, half height `Size.y`. Shape 3 and
/// others make no collision in the exe (`attack_collision::makes_collision`).
/// The "attack coming" areas (`No` 0) are `player::warning`'s.
/// The owner's `+0x784` scale is [`volume_scaled`]'s (1 here).
/// Original: 0x00A9F960 (the shape part)
pub fn volume(a: &AttackSeq, frame: Mat4) -> Volume {
    volume_scaled(a, frame, 1.0)
}

/// [`volume`] with the owner's `+0x784` scale: when it is not 1 a capsule's
/// length (2 · `Size.y`) and the entry's offset (the vector handed to
/// `0x00D77C90`, collision `+0x400`) are multiplied by it; the radius and
/// the other shapes are not. `+0x784` is 1.0 from the `Behavior` init
/// `0x00A91E90` (copied by `0x00A36590` / `0x00A3E950`); its setter
/// `0x00A8E720` is called only by `0x005EDC60` / `0x005EDCB0`, so Raiden's
/// is 1.
/// Original: 0x00A9F960 (shape 1, `0x00AA05BA`..`0x00AA0619`)
pub fn volume_scaled(a: &AttackSeq, frame: Mat4, scale: f32) -> Volume {
    let mut e = *a;
    let mut half = a.size.y;
    if a.shape == 1 && scale != 1.0 {
        e.offset *= scale;
        half *= scale;
    }
    let m = frame * crate::player::attack_collision::entry_local(&e, false);
    match a.shape {
        0 => Volume::Sphere { c: m.w_axis.truncate(), r: a.size.x },
        1 => Volume::Capsule { a: m.transform_point3(Vec3::new(0.0, -half, 0.0)), b: m.transform_point3(Vec3::new(0.0, half, 0.0)), r: a.size.x },
        4 => Volume::Cylinder { m, r: a.size.x, h: a.size.y },
        _ => Volume::Box { m, half: a.size.abs().max(Vec3::splat(0.01)) },
    }
}

/// Distance² from a point to a solid cylinder (axis local Y of `m`).
fn point_cylinder_distance2(m: Mat4, r: f32, h: f32, p: Vec3) -> f32 {
    let l = m.inverse().transform_point3(p);
    let radial = (Vec2::new(l.x, l.z).length() - r).max(0.0);
    let axial = (l.y.abs() - h).max(0.0);
    radial * radial + axial * axial
}

/// Closest points between segments `p0-p1` and `q0-q1`: distance².
pub fn segment_distance2(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> f32 {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    let (s, t);
    if a <= 1e-9 && e <= 1e-9 {
        return r.length_squared();
    }
    if a <= 1e-9 {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= 1e-9 {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut ss = if denom > 1e-9 { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
            let mut tt = (b * ss + f) / e;
            if tt < 0.0 {
                tt = 0.0;
                ss = (-c / a).clamp(0.0, 1.0);
            } else if tt > 1.0 {
                tt = 1.0;
                ss = ((b - c) / a).clamp(0.0, 1.0);
            }
            s = ss;
            t = tt;
        }
    }
    ((p0 + d1 * s) - (q0 + d2 * t)).length_squared()
}

/// Distance² from a segment to an axis-aligned box (sampled: the segment's
/// closest point to the box, 12 samples).
fn segment_box_distance2(a: Vec3, b: Vec3, min: Vec3, max: Vec3) -> f32 {
    let mut best = f32::MAX;
    let n = 12;
    for i in 0..=n {
        let p = a.lerp(b, i as f32 / n as f32);
        let c = p.clamp(min, max);
        best = best.min(p.distance_squared(c));
    }
    best
}

impl Volume {
    /// The frame-to-frame sweep a collision adds to its query when its
    /// `+0x38C` is 1 (`detectionForPenetration`), as a second volume of
    /// the shape's radius. Capsule (`0x00D78380`): from the second end's
    /// last place (`+0x560`: the `ShapeCapsule` update `0x00A6B450` copies
    /// `+0x550` there before it places the ends again; `+0x540` is the
    /// local +Y end, `+0x550` the −Y end) to the first end now (`+0x540`),
    /// only when those differ and the place moved (`+0x3C0`, the change
    /// `0x00D7D970` keeps); sphere (`0x00D786C0`): centre to centre
    /// (`+0x3D0` → `+0x3E0`, kept by `0x00D7D970`); box (`0x00D787D0`):
    /// centre to centre, radius 0.1; cylinder (`0x00D788E0`, ends `+0x530`
    /// local +Y and `+0x540` −Y from `ShapeCylinder` `0x00A6B260`, radius
    /// `+0x570`, height `+0x574`): when the place moved, a cylinder from the
    /// last place (`+0x3D0`) moved by the height toward the +Y end to the −Y
    /// end now (a zero axis takes +Y with a warning). `+0x38C` is zeroed by
    /// every collision's init (`0x00D7C050`) and set by the projectiles'
    /// hit volumes (`0x00ACB020` and the bullet kinds' setups, `0x00A99280`),
    /// never by `0x00A9F960`: Raiden's and the enemies' `AttackTrack`
    /// volumes do not sweep.
    /// DEVIATION: the exe's "place" is the collision's frame without the
    /// shape's offset; these volumes carry the offset in `m`, so the
    /// cylinder's start differs by it when an entry has an `Offset`.
    /// Original: 0x00D78380, 0x00D786C0, 0x00D787D0, 0x00D788E0, 0x00A6B450, 0x00A6B260
    pub fn sweep(&self, last: &Volume) -> Option<Volume> {
        match (*self, *last) {
            (Volume::Capsule { a, b, r }, Volume::Capsule { a: la, b: lb, .. }) => {
                let moved = (a + b) * 0.5 - (la + lb) * 0.5;
                (b != la && moved != Vec3::ZERO).then_some(Volume::Capsule { a: la, b, r })
            }
            (Volume::Sphere { c, r }, Volume::Sphere { c: lc, .. }) => (c != lc).then_some(Volume::Capsule { a: lc, b: c, r }),
            (Volume::Box { m, .. }, Volume::Box { m: lm, .. }) => {
                let (c, lc) = (m.w_axis.truncate(), lm.w_axis.truncate());
                (c != lc).then_some(Volume::Capsule { a: lc, b: c, r: 0.1 })
            }
            (Volume::Cylinder { m, r, h }, Volume::Cylinder { m: lm, .. }) => {
                let (c, lc) = (m.w_axis.truncate(), lm.w_axis.truncate());
                if c == lc {
                    return None;
                }
                let up = m.transform_vector3(Vec3::Y).normalize_or(Vec3::Y);
                let start = lc + up * (2.0 * h);
                let end = c - up * h;
                let axis = start - end;
                let rot = Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(Vec3::Y));
                Some(Volume::Cylinder { m: Mat4::from_rotation_translation(rot, (start + end) * 0.5), r, h: axis.length() * 0.5 })
            }
            _ => None,
        }
    }

    /// Does it touch the capsule `a-b` of radius `r`?
    pub fn hits_capsule(&self, a: Vec3, b: Vec3, r: f32) -> bool {
        match *self {
            Volume::Capsule { a: p, b: q, r: vr } => segment_distance2(p, q, a, b) <= (r + vr) * (r + vr),
            Volume::Box { m, half } => {
                let inv = m.inverse();
                let (la, lb) = (inv.transform_point3(a), inv.transform_point3(b));
                segment_box_distance2(la, lb, -half, half) <= r * r
            }
            Volume::Sphere { c, r: vr } => segment_distance2(c, c, a, b) <= (r + vr) * (r + vr),
            // Sampled along the capsule's segment, like the box test.
            Volume::Cylinder { m, r: vr, h } => (0..=12).any(|i| point_cylinder_distance2(m, vr, h, a.lerp(b, i as f32 / 12.0)) <= r * r),
        }
    }

    /// Does it touch the box `min..max` in the frame `frame`?
    pub fn hits_box(&self, frame: Mat4, min: Vec3, max: Vec3) -> bool {
        let inv = frame.inverse();
        match *self {
            Volume::Capsule { a, b, r } => segment_box_distance2(inv.transform_point3(a), inv.transform_point3(b), min, max) <= r * r,
            Volume::Box { m, half } => {
                // Box against box: the attack box's centre segment along its
                // longest axis as a capsule of the other half extents.
                let axis = if half.x >= half.y && half.x >= half.z {
                    Vec3::X * half.x
                } else if half.y >= half.z {
                    Vec3::Y * half.y
                } else {
                    Vec3::Z * half.z
                };
                let r = (half - axis.abs()).max_element();
                let (a, b) = (m.transform_point3(-axis), m.transform_point3(axis));
                segment_box_distance2(inv.transform_point3(a), inv.transform_point3(b), min, max) <= r * r
            }
            Volume::Sphere { c, r } => {
                let l = inv.transform_point3(c);
                segment_box_distance2(l, l, min, max) <= r * r
            }
            // Sampled: points along the cylinder's axis, the box point
            // nearest each tested against the cylinder.
            Volume::Cylinder { m, r, h } => (0..=12).any(|i| {
                let p = m.transform_point3(Vec3::new(0.0, -h + 2.0 * h * i as f32 / 12.0, 0.0));
                let near = frame.transform_point3(inv.transform_point3(p).clamp(min, max));
                point_cylinder_distance2(m, r, h, near) <= 1e-6
            }),
        }
    }

    /// Is `p` inside (the "attack coming" areas)?
    pub fn contains(&self, p: Vec3) -> bool {
        match *self {
            Volume::Capsule { a, b, r } => segment_distance2(a, b, p, p) <= r * r,
            Volume::Box { m, half } => {
                let l = m.inverse().transform_point3(p);
                l.abs().cmple(half).all()
            }
            Volume::Sphere { c, r } => c.distance_squared(p) <= r * r,
            Volume::Cylinder { m, r, h } => point_cylinder_distance2(m, r, h, p) <= 0.0,
        }
    }

    /// A point of the volume (where a hit lands, for its effect).
    pub fn centre(&self) -> Vec3 {
        match *self {
            Volume::Capsule { a, b, .. } => (a + b) * 0.5,
            Volume::Box { m, .. } | Volume::Cylinder { m, .. } => m.w_axis.truncate(),
            Volume::Sphere { c, .. } => c,
        }
    }
}

/// An `AttackTrack` entry as a mirrored motion plays it (`0x00BBE290` /
/// `0x00A9F960`): `PartsNo` → its partner in the model's pair list
/// (`attack_collision::mirror_partner`, `0x00A96170`; ids off the list keep
/// their bone), `Offset.x` and `Rot.y` negated.
fn mirrored_entry(a: &AttackSeq, mirror: bool, pairs: &[(i16, i16)]) -> AttackSeq {
    let mut m = *a;
    if !mirror {
        return m;
    }
    m.offset.x = -m.offset.x;
    m.rot.y = -m.rot.y;
    m.parts = i32::from(crate::player::attack_collision::mirror_partner(pairs, m.parts as i16));
    m
}

/// The frame an attack entry follows on a character.
fn attack_frame(parts: i32, root: Mat4, anim: &Animator) -> Option<Mat4> {
    match parts {
        -1 | 3840 => Some(root),
        4094 => None,
        p => anim.bone_world(p as i16).map(|b| root * b),
    }
}

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Combat>()
            .init_resource::<crate::gamework::GameWork>()
            .add_systems(FixedUpdate, crate::gamework::update_game_work.in_set(GameSet::Objects).after(crate::enemy::enemy_tick).after(resolve).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut w: ResMut<crate::gamework::GameWork>| *w = crate::gamework::GameWork::default())
            .init_resource::<crate::ui::weakpoint::WeakPoints>()
            .add_systems(
                FixedUpdate,
                resolve.in_set(GameSet::Objects).after(crate::enemy::enemy_tick).before(crate::blade::apply_cuts).run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, crate::enemy::sam_grab::sam_grabs.in_set(GameSet::Objects).after(resolve).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, crate::enemy::gekko_wire::gekko_wire.in_set(GameSet::Objects).after(resolve).after(crate::enemy::sam_finish::sam_finish_grab).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, crate::enemy::sam_finish::sam_finish_grab.in_set(GameSet::Objects).after(resolve).after(crate::enemy::sam_grab::sam_grabs).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, spine_pose.in_set(GameSet::Motion).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut c: ResMut<Combat>| *c = Combat::default());
    }
}

/// Core EST of the debris / vanish explosion (`EffectAttr` call `0x7204`).
pub const DEBRIS_EXPLOSION: u32 = 131;

/// An enemy's cut pieces belong to the debris manager
/// (`crate::blade::debris`, `crate::blade::debris::DebrisHandle`).
/// The posed world positions of a set of bone ids.
fn bone_points(anim: &Animator, root: Mat4, ids: &[i16]) -> Vec<Vec3> {
    ids.iter().filter_map(|&id| anim.bone_world(id).map(|b| root.transform_point3(b.w_axis.truncate()))).collect()
}

/// A soldier cut by one plane, judged as the exe judges its pieces
/// (`enemy::cutinfo`): the box states and judgement of the two halves
/// (0 = the plane's positive side), the main piece (`0x00ACF1D0`), the limb
/// segments the main piece lost and a point on the cut.
struct SoldierCut {
    states: [cutinfo::BoxStates; 2],
    evals: [cutinfo::PieceEval; 2],
    main: Option<usize>,
    lost: Vec<&'static str>,
    at: Option<Vec3>,
}

/// The soldier's current meshes at its pose split by the plane (`None`: the
/// plane misses them), then `0x00A91D70` + `0x00B392C0` per half and the
/// main piece.
fn soldier_cut(enemy: &Enemy, brain: &Brain, anim: &Animator, root: Mat4, cmd: &CutCommand, info: &cutinfo::CutInfo) -> Option<SoldierCut> {
    let s = brain.soldier()?;
    let (drawn, gun, severed) = (s.drawn, crate::enemy::gun_held(s), s.severed.clone());
    let (mesh, bind) = enemy.body.bake_with_bind(&anim.world, |n| crate::enemy::soldier_mesh_visible_cut(n, drawn, gun, &severed));
    let mut above = Vec::with_capacity(mesh.vertices.len());
    let mut near = (Vec3::ZERO, 0u32);
    for v in &mesh.vertices {
        let w = root.transform_point3(v.position);
        let d = cmd.plane.distance(w);
        above.push(d >= 0.0);
        if d.abs() < 0.05 {
            near = (near.0 + w, near.1 + 1);
        }
    }
    if above.iter().all(|a| *a) || above.iter().all(|a| !*a) {
        return None;
    }
    let masks: Vec<u64> = bind.iter().map(|p| info.mask_of(*p)).collect();
    let prev = s.boxes.unwrap_or_else(|| cutinfo::BoxStates::whole(info));
    let states = prev.split(&masks, &above);
    let ctx = cutinfo::EvalContext {
        datsu: brain.cut_ready(),
        dying: !brain.alive(),
        group_12: s.action & 0xFFFF_0000 == 0x12_0000,
        // `0x00B353C0`: the bodies `0x20010` / `0x20140` / `0x20142` /
        // `0x20144` / `0x20160` (R-00's `em0142` among them).
        kind_4d: matches!(enemy.info.id, 0x20010 | 0x20140 | 0x20142 | 0x20144 | 0x20160),
        ..Default::default()
    };
    let evals = [cutinfo::evaluate(&states[0], &ctx), cutinfo::evaluate(&states[1], &ctx)];
    let main = cutinfo::main_piece(&evals, &states);
    let lost = main.map(|m| cutinfo::lost_segments(&states[m]).into_iter().filter(|g| !severed.contains(g)).collect()).unwrap_or_default();
    let at = (near.1 > 0).then(|| near.0 / near.1 as f32);
    Some(SoldierCut { states, evals, main, lost, at })
}

/// The half of a soldier cut that leaves the soldier (`CutParts` /
/// debris, `0x00A1BAF0`): the far side of its remaining meshes plus the
/// whole segments it lost (*inferred*: the soldier draws its limb meshes
/// whole, so a lost segment goes whole with the piece).
#[allow(clippy::too_many_arguments)]
fn spawn_soldier_debris(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    physics: &mut crate::blade::physics::PiecePhysics,
    enemy: &Enemy,
    brain: &Brain,
    anim: &Animator,
    root: Mat4,
    cmd: &CutCommand,
    main: usize,
    lost: &[&'static str],
    _seed: u32,
) {
    let Some(s) = brain.soldier() else { return };
    let (drawn, gun) = (s.drawn, crate::enemy::gun_held(s));
    let before = s.severed.clone();
    let mut after = before.clone();
    after.extend_from_slice(lost);
    let vis = |n: &str, sev: &[&str]| crate::enemy::soldier_mesh_visible_cut(n, drawn, gun, sev);
    let rest = enemy.body.bake(&anim.world, |n| vis(n, &before) && vis(n, &after));
    let limbs = enemy.body.bake(&anim.world, |n| vis(n, &before) && !vis(n, &after));
    let model = enemy.body.cut_model(rest.clone());
    let cap = crate::blade::pieces::piece_cap(&model, &rest);
    let (_, rot, pos) = root.to_scale_rotation_translation();
    // `halves[0]` is the plane's positive side.
    let far = 1 - main;
    let mut piece = match crate::blade::pieces::cut_mesh(&rest, &cap, (pos, rot), &cmd.plane) {
        Some((above, below)) => {
            if far == 0 {
                above
            } else {
                below
            }
        }
        None => mgrr_cut::CutMesh::default(),
    };
    append_mesh(&mut piece, &limbs);
    if piece.vertices.is_empty() {
        return;
    }
    let push = crate::blade::pieces::gate_push(physics, &piece, (pos, rot), crate::blade::pieces::cut_push(cmd)[far]);
    if let Some(p) = crate::blade::pieces::spawn_piece(commands, meshes, physics, &model, piece, cap, (pos, rot), (push, Vec3::ZERO), false, 1) {
        commands.entity(p).insert(crate::blade::debris::DebrisHandle { owner: enemy.index as u64, class: model.id.clone() });
    }
}

/// Appends `b`'s vertices and surfaces to `a`.
fn append_mesh(a: &mut mgrr_cut::CutMesh, b: &mgrr_cut::CutMesh) {
    a.append(b);
}

/// Which side of the plane a point is on.
fn side(cmd: &CutCommand, p: Vec3) -> bool {
    cmd.plane.distance(p) >= 0.0
}

/// Fixed step: every attack volume against the hit bodies, the parry cue,
/// the target, Blade Mode cuts through enemies, Zandatsu targets.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn resolve(
    mut combat: ResMut<Combat>,
    clock: Res<GameClock>,
    input: Res<crate::input::PlayerInput>,
    status: Res<PlayerStatus>,
    mut player: Query<(&mut Controller, &Animator, &Transform), With<Player>>,
    mut enemies: Query<(Entity, &mut Enemy, &mut Brain, &Animator, &Transform), Without<Player>>,
    (cuts, swords): (Res<crate::blade::CutQueue>, Res<crate::blade::SwordCuts>),
    mut physics: Option<ResMut<crate::blade::physics::PiecePhysics>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility>,
    spines: Query<(Entity, &cut::Spine)>,
    (mut queue, audio): (ResMut<crate::audio::SoundQueue>, Option<Res<crate::audio::GameAudio>>),
    (mut stats, mut work, lock_parts): (ResMut<crate::enemy::EnemyStats>, ResMut<crate::gamework::GameWork>, Res<crate::enemy::lockon::LockOnParts>),
    mut commands: Commands,
    (events, pparams, spine_model, packs, pfx): (Res<crate::player::PlayerEvents>, Option<Res<crate::player::PlayerParams>>, Option<Res<crate::enemy::SpineModel>>, Option<Res<crate::enemy::EnemyPacks>>, Option<Res<crate::player::fx::PlayerFx>>),
    (mut fx, mut free_cut, mut weak, cams): (Option<ResMut<crate::fx::Effects>>, Option<ResMut<crate::boss::FreeCut>>, ResMut<crate::ui::weakpoint::WeakPoints>, Query<(&GlobalTransform, &Projection), With<Camera3d>>),
) {
    weak.0.clear();
    let Ok((mut ctl, panim, ptf)) = player.single_mut() else { return };
    let now = clock.seconds();
    let proot = ptf.to_matrix();
    // Raiden's motion effects (`EffectTrack`) are `player::fx::player_fx`'s.
    let _ = &packs;
    let ppos = ctl.body.pos;
    let pcap = (ppos + Vec3::Y * crate::player::physics::RADIUS, ppos + Vec3::Y * (crate::player::physics::HEIGHT - crate::player::physics::RADIUS), crate::player::physics::RADIUS);
    // Raiden's hurtbox for enemy attack volumes: the body `DefenseCol`
    // (set 0, 1.3 m / r 0.3 on bone 0; `attack_collision::body_hurtbox`).
    let bone0 = panim.bone_world(0).map(|b| proot * b);
    let pbody = crate::player::attack_collision::body_hurtbox(bone0, ppos);
    // The "attack coming" receiver (`player::warning`: r 0.3, ± 0.95 m on
    // bone 0); the character capsule only before he has a pose.
    let pwarn = bone0.map_or(pcap, crate::player::warning::receiver);
    combat.player_attacking = matches!(ctl.act, Act::Attack { .. } | Act::FreeStrong { .. } | Act::AirAttack { .. } | Act::Parry { perfect: true }) || ctl.player.overlay_name().is_some_and(|n| n.ends_with("_3f60") || n.ends_with("_3f61"));
    let mut rng_seed = clock.tick as u32;

    // --- Raiden's attacks → enemies ---
    let mut active: Vec<(AttackSeq, String, bool)> = Vec::new();
    // The motion and its upper-body layer (the ninja run's slashes).
    // The exe's mirror test (`0x00BBE290`: the layer-0 motion node's flag
    // word `+0x64` bit 0x40, `0x00E3A1E0`) is the animation map's `mirror`:
    // the map-id plays (`0x00AA3F60`, `0x00AA41C0`, `0x00AA42D0`,
    // `0x00AA43E0`) add play flag 0x40 when the entry's `+0x34` is set
    // (`0x008D8050`) and the node keeps the play flags at `+0x64`
    // (`0x00E339B0`).
    let mut slash = None;
    for t in ctl.player.cur.iter().chain(ctl.player.overlay.iter()) {
        let s = t.seconds();
        for a in t.seq.attacks.iter().filter(|a| s >= a.start && s <= a.end) {
            if a.shape == 3 {
                // `0x00BBE290`: the slash-record feed (outside Blade Mode;
                // the manager modes 4 / 8 are not R-00's). A bone the lookup
                // misses (`PartsNo` 4094) keeps Raiden's frame.
                let m = mirrored_entry(a, t.mirror, ctl.player.mirror_pairs);
                let frame = attack_frame(m.parts, proot, panim).unwrap_or(proot);
                let world = frame * crate::player::attack_collision::entry_local(&m, false);
                slash = crate::player::attack_collision::slash_feed(&m, world, ctl.blade.is_some(), true).or(slash);
            }
            if crate::player::attack_collision::makes_collision(a) {
                active.push((*a, t.name.clone(), t.mirror));
            }
        }
    }
    let tracks: Vec<_> = ctl.player.cur.iter().chain(ctl.player.overlay.iter())
        .map(|t| (t.name.clone(), t.frame, t.loops)).collect();
    combat.retain_attack_hits(&tracks);
    let params: Option<Arc<mgrr_formats::battle_param::BattleParams>> = pparams.map(|p| p.0.clone());
    let mut hits_given = Vec::new();
    combat.player_attacks.clear();
    for (a, motion, mirror) in &active {
        // `0x00BBE290`: a mirrored motion's entry follows the partner bone
        // (`0x00A96170`) with `Offset.x` / `Rot.y` negated.
        let a = &mirrored_entry(a, *mirror, ctl.player.mirror_pairs);
        let Some(frame) = attack_frame(a.parts, proot, panim) else { continue };
        let vol = volume(a, frame);
        {
            let hit = params.as_ref().map(|p| crate::raiden_hits::raiden_hit(p, a.no, u32::from(ctl.difficulty), ctl.energy.prologue));
            let f8c = hit.map_or(crate::raiden_hits::f8c::NORMAL, |h| h.f8c);
            let kind = if a.no == 1 { 0x147 } else { hit.map_or(crate::raiden_hits::kind_of(a.no), |h| h.kind) };
            let group = crate::collision_pairs::attack_group(crate::collision_pairs::RAIDEN, f8c);
            combat.player_attacks.push(PlayerAttack { vol, kind, f8c, group });
        }
        // The record's attack direction `+0x30` (`0x00BBE290`, by `Dir`).
        let hit_yaw = {
            use crate::player::attack_collision as ac;
            let entry = frame * ac::entry_local(a, false);
            ac::yaw(ac::direction(a.dir, proot, entry, *mirror))
        };
        let key = (motion.clone(), (a.start * 600.0) as u32);
        for (e, enemy, brain, anim, tf) in &enemies {
            if !enemy.active || !brain.alive() || brain.ray().is_some_and(|r| r.scripted()) || combat.hits.iter().any(|(m, s, x)| *x == e && *m == key.0 && *s == key.1) {
                continue;
            }
            let root = tf.to_matrix();
            let ray = brain.ray();
            let touched = enemy.hit_bodies.iter().find(|hb| {
                ray.is_none_or(|r| r.hurtbox_on(&hb.part)) && anim.bone_world(hb.bone).is_some_and(|b| match hb.capsule {
                    // RAY's capsule bodies.
                    Some((ca, cb, r)) => {
                        let m = root * b;
                        let (p, q) = (m.transform_point3(ca), m.transform_point3(cb));
                        match vol {
                            Volume::Capsule { a, b, r: vr } => segment_distance2(a, b, p, q) <= (r + vr) * (r + vr),
                            _ => vol.hits_capsule(p, q, r),
                        }
                    }
                    None => vol.hits_box(root * b, hb.min, hb.max),
                })
            });
            if let Some(hb) = touched {
                combat.hits.push((key.0.clone(), key.1, e));
                let at = anim.bone_world(hb.bone).map(|b| (root * b).transform_point3((hb.min + hb.max) * 0.5)).unwrap_or(vol.centre());
                hits_given.push((e, a.no, a.power, at, hb.part.clone(), hb.bone, hit_yaw, slash.is_some()));
                // Raiden's hit callback (`0x00BDA310`): `+0x27C0` = 1.
                ctl.attack_hit = true;
            }
        }
    }
    for (e, no, power, at, part, bone, hit_yaw, slash) in hits_given {
        let Ok((_, enemy, mut brain, _, _)) = enemies.get_mut(e) else { continue };
        // Raiden's hit record (`0x00BE6E90`, `crate::raiden_hits`): his
        // battle parameter looked up by the attack number, the damage by
        // difficulty (× parameter `0x19D` in the prologue), the level, the
        // reaction bits. Without the table: 8 at the `AttackTrack` power.
        let hit = params.as_ref().map_or(
            crate::raiden_hits::RaidenHit {
                kind: crate::raiden_hits::kind_of(no),
                damage: 8,
                level: power.clamp(0, 255) as u8,
                f8c: crate::raiden_hits::f8c::NORMAL,
                f90: 0x800,
                ..Default::default()
            },
            |p| crate::raiden_hits::raiden_hit(p, no, u32::from(ctl.difficulty), ctl.energy.prologue),
        );
        let damage = hit.damage.max(1);
        let heavy = matches!(ctl.act, Act::Attack { chain: crate::player::controller::Chain::Strong, .. } | Act::FreeStrong { .. }) || matches!(ctl.act, Act::Parry { perfect: true });
        let dir = hit_yaw;
        if let Some(r) = brain.ray_mut() {
            // RAY: by the part hit (`0x00AFC7E0`; the roof's `Em020a`:
            // `0x0054F6A0`). A blow past its gates is relayed to Raiden with
            // the result word 1 (`vtable +0x198` = `0x00A8CDE0` → Raiden's
            // `+0x1A4` = `0x00BDA310`), so it gives energy like the others.
            let relayed = r.relays_hit();
            // The record's cut plane (`+0x94`, the slash-record feed).
            r.slash_record_hit(slash);
            for s in r.take_hit(damage, &part) {
                queue.post(s, enemy.object, now);
            }
            if relayed {
                // `0x00BDA310`: `+0x27D0` = the result word (1).
                ctl.hit_word = 1;
                let in_blade = ctl.blade.is_some();
                let raiden_ok = crate::player::vitals::can_take_damage(i32::from(in_blade), ctl.slow.timer, 0);
                if let Some(x) = crate::player::energy::hit_energy(1, hit.f8c, raiden_ok, true, ctl.hit_energy_scale(hit.f8c)) {
                    let p = ctl.energy_params;
                    crate::player::energy::gain(&mut ctl.energy, &p, x, in_blade);
                }
            }
        } else {
            // `0x00BDA310`'s `+0x27D0`: the victim's result word.
            let energy = ctl.energy.prologue || ctl.energy.total() > 0.0;
            let reply = brain.raiden_hit(&hit, dir, heavy, bone, energy);
            // `0x00BDA310`'s energy (`player::energy::hit_energy`): the
            // victim's `vtable +0x23C` is `0x004ED8F0` (1) for every R-00
            // class (`Em0010`, `Em0020`, `Em0030`, `Em0200`, `Em020a`).
            if let Some(word) = reply.word {
                // `0x00BDA310`: `+0x27D0` = the result word.
                ctl.hit_word = word;
                let in_blade = ctl.blade.is_some();
                let raiden_ok = crate::player::vitals::can_take_damage(i32::from(in_blade), ctl.slow.timer, 0);
                let victim_ok = true;
                if let Some(x) = crate::player::energy::hit_energy(word, hit.f8c, raiden_ok, victim_ok, ctl.hit_energy_scale(hit.f8c)) {
                    let p = ctl.energy_params;
                    crate::player::energy::gain(&mut ctl.energy, &p, x, in_blade);
                }
            }
            // The specials' hold 0x27A / 0x27B reading `+0x27D0` is not ported.
            trace!("{:?} #{} attack {no:#x} kind {:#x}: {:?}, result word {:x?}", enemy.class, enemy.index, hit.kind, reply.outcome, reply.word);
            if reply.outcome == crate::enemy::em0010::HitOutcome::Blocked {
                debug!("{:?} #{} blocked attack {no:#x}", enemy.class, enemy.index);
            }
        }
        combat.stats.hits_given += 1;
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(enemy.object, at);
        }
        // The blade on the body: the slash sound and the hit effect of
        // `EffectAttr.bxm` call 0 for the object hit, nothing else (the
        // data's own rule): `EffectAttrHit_ObjId` — the soldiers' red blood
        // spray core 15 (`EM0142` / `EM0010`), the Gekko's core 19
        // (`EM0030`) — else `EffectAttrHit_Em` core 20 (RAY, Sam). The old
        // extra sparks (core 52 on the Gekko, 50 / 52 on RAY) were guesses.
        let object = enemy.info.object_name();
        let attr = pfx.as_ref().and_then(|p| p.attrs.object(0, &object)).filter(|(d, _)| *d == "core").map(|(_, e)| e);
        let se = match enemy.class {
            Class::Soldier | Class::Sam => "core_se_slash_body",
            Class::Gekko | Class::Ray => "core_se_hit_metal_solid",
        };
        // `FrameCallBan` 8 of call 0 (`0x009E5FD0`): one spray per 8 frames.
        let allowed = fx.as_mut().is_none_or(|f| f.attr_call_allowed(0));
        let effects: Vec<u32> = attr.into_iter().filter(|_| allowed).collect();
        queue.post(se, enemy.object, now);
        if let Some(fx) = fx.as_mut() {
            for &id in &effects {
                fx.spawn(mgrr_fx::CORE_PACK, id, Mat4::from_translation(at));
            }
        }
        // No hit stop on a landed blow: the exe's only hit stops are the
        // motions' `Flag0` bit 14–16 windows and the parry's
        // (`player::controller`, `blade::slow::Slow::hit_stop`).
        let _ = heavy;
        if !brain.alive() {
            info!("{:?} #{} killed at tick {} (hits {})", enemy.class, enemy.index, clock.tick, combat.stats.hits_given);
        }
    }

    // --- Enemies' attacks → Raiden; the "attack coming" cue ---
    let mut incoming = Vec::new();
    let mut taken: Vec<(Entity, u32, crate::player::damage::HitSpec, Vec3, Vec3)> = Vec::new();
    for (e, enemy, mut brain, anim, tf) in &mut enemies {
        if !enemy.active || !brain.alive() {
            continue;
        }
        let root = tf.to_matrix();
        let bpos = brain.body().pos;
        for (a, motion) in brain.active_attacks() {
            let Some(frame) = attack_frame(a.parts, root, anim) else { continue };
            let vol = volume(&a, frame);
            if a.no == 0 {
                // `0x00C63390` → `0x00C64890`: the area against the receiver.
                if crate::player::warning::area(&a, frame).is_some_and(|w| crate::player::warning::touches(&w, pwarn.0, pwarn.1, pwarn.2)) {
                    incoming.push(bpos);
                }
                continue;
            }
            let key = (motion.clone(), a.no, (a.start * 600.0) as u32);
            if brain.hit_done().contains(&key) {
                continue;
            }
            // RAY's blows reach far beyond its warning areas: a damaging
            // volume closing in on Raiden (6 m) warns too (*inferred*).
            if enemy.class == Class::Ray && !incoming.contains(&bpos) && vol.hits_capsule(pwarn.0, pwarn.1, pwarn.2 + 6.0) {
                incoming.push(bpos);
            }
            if vol.hits_capsule(pbody.0, pbody.1, pbody.2) {
                brain.hit_done().push(key);
                // The class's hit record (`crate::enemy::hits`); `None`:
                // Raiden's handler ignores it.
                if let Some(spec) = crate::enemy::hits::hit_spec(enemy.class, a.no) {
                    taken.push((e, a.no, spec, bpos, vol.centre()));
                }
            }
        }
        // The attack is coming from the swing's start too (the enemy is in
        // an attack action and near).
        let reach = match enemy.class {
            Class::Gekko => 6.0,
            Class::Ray => 0.0,
            Class::Soldier | Class::Sam => 4.0,
        };
        if brain.swinging() && bpos.distance(ppos) < reach && !incoming.contains(&bpos) && brain.motion().seconds() < 1.2 {
            incoming.push(bpos);
        }
    }
    for (e, no, spec, from, at) in taken {
        let (rec, is_ray, diff) = enemies.get(e).ok().map_or((None, false, 1), |(_, en, b, _, _)| (b.params().by_key(no).copied(), en.class == Class::Ray, b.ray().map_or(1, |r| r.difficulty)));
        // `AtkPower` (the battle parameter's first int; the fourth is
        // `HitStopTime`, `0x00D75D00`); the reaction comes from the class's
        // hit record (`crate::enemy::hits`, `player::damage`).
        // `0x00AC8520`: `AtkPower` on Normal, else the difficulty's column
        // when above 0 (`0x00AC4820`).
        let damage = enemies
            .get(e)
            .ok()
            .and_then(|(_, _, b, _, _)| crate::enemy::assets::param_attack(b.params(), no, u32::from(ctl.difficulty)))
            .or(rec.map(|r| r.ints[0]))
            .unwrap_or(60)
            .max(1);
        // RAY's blows: the difficulty's damage.
        let damage = if is_ray {
            enemies.get(e).ok().and_then(|(_, _, b, _, _)| crate::enemy::assets::param_attack(b.params(), no, diff)).unwrap_or(crate::enemy::ray::DEFAULT_DAMAGE).max(1)
        } else {
            damage
        };
        // Sam after his finish (`+0x1200`): a blow that would be lethal is
        // armed (`+0x10B8`, `0x0041EE70`) and knocks Raiden back instead
        // (`0x004213B0`, which also sets `+0x121C`).
        if let Ok((_, _, mut b, _, _)) = enemies.get_mut(e) {
            if let Brain::Sam(s) = &mut *b {
                // The hook's grabs come first (`0x004213B0`).
                if s.grab.is_some() {
                    continue;
                }
                if ctl.can_be_grabbed() && s.try_grab() {
                    continue;
                }
                // The duel's first 700 frames: the blow repels Raiden
                // (`0xF3`) and does nothing else.
                if s.duel && s.duel_time <= 700.0 && ctl.can_be_grabbed() {
                    ctl.duel_repel(s.yaw);
                    info!("Sam's blow in the duel: Raiden repelled (0xF3)");
                    continue;
                }
                if s.ending && ctl.hp < damage {
                    s.lethal_armed = true;
                }
                if s.lethal_armed && ctl.damage_action != 0xC9 {
                    s.knocked = true;
                    ctl.forced_knockback = true;
                }
            }
        }
        let (res, sounds) = ctl.on_enemy_hit(from, damage, spec);
        for (_, name) in sounds {
            queue.post(name, crate::player::PLAYER_OBJECT, now);
        }
        let Ok((_, enemy, mut brain, _, _)) = enemies.get_mut(e) else { continue };
        let hit_at = (at + ppos + Vec3::Y * 1.2) * 0.5;
        match res {
            HitResult::Parried | HitResult::PerfectParry => {
                let perfect = res == HitResult::PerfectParry;
                if perfect {
                    combat.stats.perfect_parries += 1;
                } else {
                    combat.stats.parries += 1;
                }
                if brain.parried(perfect, no) {
                    info!("{:?} #{} parried into its event at tick {}", enemy.class, enemy.index, clock.tick);
                }
                // No effect of its own: the exe's parry (`0x00B8CD60` →
                // action 0xB7 `0x00B96BD0`) spawns none; the flare is the
                // parry motion's `EffectTrack` (`pl0010_4615`: `pl000f` 206).
                info!("{}parry of {:?} #{} at tick {}", if perfect { "perfect " } else { "" }, enemy.class, enemy.index, clock.tick);
            }
            HitResult::Damaged => {
                combat.stats.hits_taken += 1;
                // `0x00AE9670` result bit 1: RAY's attack landed (`+0x1D20`).
                if let Some(r) = brain.ray_mut() {
                    r.attack_result(no, true, false);
                }
                let se = match enemy.class {
                    Class::Soldier => "em0010_se_machete_hit",
                    Class::Gekko => "em0030_se_kick",
                    Class::Ray => "em0200_se_atk_ground_s",
                    // His motions' `SeTrack`s carry the swings; the hit itself is core's.
                    Class::Sam => "core_se_slash_body",
                };
                queue.post(se, enemy.object, now);
                if let Some(fx) = fx.as_mut() {
                    fx.spawn(mgrr_fx::CORE_PACK, 93, Mat4::from_translation(hit_at));
                }
                info!("Raiden hit by {:?} #{} attack {no} for {damage} (life {:.2}) at tick {}", enemy.class, enemy.index, ctl.life, clock.tick);
            }
            HitResult::GuardBroken => {
                // `vtable +0x198` word 8 to the attacker: no port enemy reacts to it.
                info!("guard broken by {:?} #{} at tick {}", enemy.class, enemy.index, clock.tick);
            }
            HitResult::Ignored => {}
        }
    }

    // --- Targets: the lock-on toggle, the lock and attack target handles (`player::targeting`) ---
    // RAY is targeted at the leg nearest Raiden (its root is between its
    // feet, out of the blade's reach; *inferred*).
    let ray_point = |en: &Enemy, b: &Brain, anim: &Animator, tf: &Transform| -> Vec3 {
        let root = tf.to_matrix();
        en.hit_bodies
            .iter()
            .filter_map(|hb| {
                let (ca, cb, _) = hb.capsule?;
                let m = root * anim.bone_world(hb.bone)?;
                let (p, q) = (m.transform_point3(ca), m.transform_point3(cb));
                let low = if p.y < q.y { p } else { q };
                (low.y < b.body().pos.y + 6.0).then_some(low)
            })
            .min_by(|a, c| a.distance_squared(ppos).total_cmp(&c.distance_squared(ppos)))
            .map_or(b.body().pos, |p| Vec3::new(p.x, b.body().pos.y, p.z))
    };
    let alive: Vec<(Entity, Vec3, u32, f32, f32, f32)> = enemies
        .iter()
        .filter(|(_, en, b, _, _)| en.active && b.alive() && !b.ray().is_some_and(|r| r.scripted()))
        .map(|(e, en, b, anim, tf)| {
            let cap = b.capsule();
            if en.class == Class::Ray {
                (e, ray_point(en, b, anim, tf), en.info.id, 3.0, cap.radius, b.yaw())
            } else {
                (e, b.body().pos, en.info.id, cap.height, cap.radius, b.yaw())
            }
        })
        .collect();
    // The player's `+0x11A0` (`0x00B85D20` → `0x00C4D9A0(pos, 12.0)`):
    // living enemies within 12 m, read by the camera's distance.
    combat.enemies_near = alive.iter().filter(|a| a.1.distance(status.position) <= 12.0).count() as u32;
    let (lock_row, target, aim_pos) = {
        use crate::player::targeting as tg;
        let toggled = tg::toggle(combat.targeting.lock_on, input.pad.pressed(crate::input::action::LOCK_ON), false);
        let stick_yaw = crate::player::controller::stick_world_dir(input.pad.left, status.cam_yaw).map_or(0.0, |d| d.x.atan2(d.z));
        let usable = |p: &crate::enemy::lockon::LockOnPart| p.usable() && alive.iter().any(|a| a.0 == p.owner);
        let open = |_: Vec3, _: Vec3| true;
        // `0x00D9FA80` + `0x00C15090`: the screen x of a point on screen.
        let screen_x = |p: Vec3| -> Option<f32> {
            let (g, proj) = cams.iter().next()?;
            if !crate::enemy::on_screen(g, proj, p) {
                return None;
            }
            let v = g.to_matrix().inverse().transform_point3(p);
            Some(v.x / -v.z)
        };
        // An enemy's `+0x40..+0x48` (the root).
        let owner_pos = |e: Entity| enemies.get(e).ok().map(|(_, _, b, _, _)| b.body().pos);
        // `vtable +0x210`: null for the R-00 classes.
        let body_of = |_: Entity| None;
        // `vtable +0x1D8`: the action's input handler set `+0x68C`.
        let wide = match ctl.act {
            Act::AirAttack { action } => tg::wide_action(action),
            Act::Attack { chain: crate::player::controller::Chain::Special, .. } => tg::wide_action(0x6B),
            _ => false,
        };
        let ctx = tg::Ctx {
            parts: &lock_parts,
            pos: ppos,
            yaw: ctl.yaw,
            stick_len2: input.pad.stick_len2(),
            stick_yaw,
            cam_yaw: status.cam_yaw,
            wide,
            flick: tg::Flick::of(input.pad.pressed),
            dt: 1.0,
            freeze_attack: false,
            usable: &usable,
            clear: &open,
            screen_x: &screen_x,
            owner_pos: &owner_pos,
            body_of: &body_of,
        };
        let was_locked = combat.locked;
        combat.targeting.lock_on = toggled.0;
        combat.targeting.update(&ctx, toggled.1, false);
        // The attack target is chosen as an attack action starts (`0x00B86010`
        // from each attack action's start).
        let attack_act = matches!(ctl.act, Act::Attack { .. } | Act::AirAttack { .. });
        if attack_act && combat.last_act != Some(ctl.act) {
            combat.targeting.choose_attack_target(&ctx, true);
        }
        combat.last_act = Some(ctl.act);
        let lock_entity = ctx.part(combat.targeting.lock.key).map(|p| p.owner);
        combat.locked = combat.targeting.lock_on && lock_entity.is_some();
        // The target manager (`player::target_mgr_wire`). Its list is the
        // global entity list; the port's holds the spawned enemies, each at
        // its root (*inferred*: the object centre `+0x50` and origin are
        // taken as the root). Entities that left it are let go first
        // (`0x00A806D0`).
        {
            use crate::player::target_mgr_wire as tw;
            let units: Vec<crate::game_mgr::Unit> =
                enemies.iter().filter(|(_, en, ..)| en.active).map(|(e, _, b, _, _)| crate::game_mgr::Unit::new(e, b.body().pos)).collect();
            let gone: Vec<Entity> = combat.target_units.iter().map(|u| u.entity).filter(|e| !units.iter().any(|u| u.entity == *e)).collect();
            let old = std::mem::take(&mut combat.target_units);
            for e in gone {
                tw::entity_removed(&mut combat.target_mgr, &old, e);
            }
            // The Zangeki root's calls (`0x00BD2570`) made in Raiden's tick.
            // DEVIATION: the exe makes them inside the root execute; the port
            // queues them on the context and applies them here, before the
            // upkeep tail.
            if let Some((out, t)) = ctl.zctx.tm_root.take() {
                tw::apply_root_lock(&mut combat.target_mgr, &units, out, t);
            }
            // `DAT_018A9EEC`: a RAY is up (`Ray::boss_flag`).
            let boss_flag = enemies.iter().any(|(_, _, b, _, _)| b.ray().is_some_and(|r| r.boss_flag));
            let inp = tw::UpkeepIn {
                lock_owner: lock_entity,
                boss_flag,
                lt_pressed: input.pad.pressed(crate::input::action::BLADE_MODE),
                // `0x00B7D160` (`+0x11A8`, else the grab partner `+0x1198`):
                // the port keeps neither handle.
                partner: None,
                raiden: crate::game_mgr::Unit::new(Entity::PLACEHOLDER, ppos),
                yaw: ctl.yaw,
                blade_wanted: ctl.blade_wanted(),
            };
            tw::upkeep_tail(&mut combat.target_mgr, &units, &inp);
            combat.target_units = units;
        }
        if combat.locked && !was_locked {
            queue.post("core_se_btl_lockon", crate::player::PLAYER_OBJECT, now);
        }
        // What the attacks aim at (`0x00B7B180`); the lock target without one.
        let aim = combat.targeting.attack_aim(&ctx);
        combat.target = aim.map(|p| p.owner).or(lock_entity);
        let lock_row = lock_entity.filter(|_| combat.locked).and_then(|t| alive.iter().find(|a| a.0 == t));
        (lock_row, combat.target.and_then(|t| alive.iter().find(|a| a.0 == t)), aim.map(|p| p.pos))
    };
    let target_pos = target.map(|a| a.1);
    let lock_pos = lock_row.map(|a| a.1);
    // The lock-on camera aims at the enemy object's position (`0x00DB5A00`:
    // `+0x40..+0x48`, a Gekko 1 m behind it -- `camera.rs`), not at the lock
    // part (only id `0x20080` takes the part's point). RAY's `alive` row is
    // its leg point (*inferred*, for the attacks), so its root is taken here.
    // The reticle is `ui::enemy_target` (`cEnemyTarget`, on the lock part's
    // point); `hud0523` is the "enemy locking onto Raiden" warning (unused).
    combat.lock_view = lock_row.map(|a| (a.1 + Vec3::Y * a.3 * 0.6, a.2));
    combat.lock_target = lock_row.map(|a| {
        let root = enemies.get(a.0).map_or(a.1, |(_, _, b, _, _)| b.body().pos);
        LockTarget { pos: root, id: a.2, radius: a.4, height: a.3, yaw: a.5, entity: a.0.to_bits() }
    });

    // --- Blade Mode cuts through enemies ---
    let cuts_before = combat.stats.cuts;
    let mut entered = false;
    // The cutter's record: Raiden's record for its `AttackTrack` No 0x34
    // (`Pl001c` vtable +0x130 `0x005EE420` → `0x00BE6E90`). The victims'
    // cut entries (`crate::blade::cut_gate`) sever only in Blade Mode with a
    // slow (soldiers) or with armour off and a slow running (Gekko); else
    // the record lands as an ordinary blow.
    let cutter_hit = params.as_ref().map_or(
        crate::raiden_hits::RaidenHit {
            kind: crate::raiden_hits::kind_of(crate::blade::cut_gate::CUTTER_ATTACK_NO),
            damage: 8,
            level: 5,
            f8c: crate::raiden_hits::f8c::NORMAL,
            f90: 0x800,
            ..Default::default()
        },
        |p| crate::raiden_hits::raiden_hit(p, crate::blade::cut_gate::CUTTER_ATTACK_NO, u32::from(ctl.difficulty), ctl.energy.prologue),
    );
    let blade_slow = ctl.blade.as_ref().is_some_and(|b| b.mode != crate::player::blade::SlowMode::Off);
    let slow_running = ctl.slow.timer > 0.0;
    let blow_energy = ctl.energy.prologue || ctl.energy.total() > 0.0;
    let cut_request = |reaches: bool| crate::blade::cut_gate::CutRequest { f8c: cutter_hit.f8c, f90: cutter_hit.f90, plane: true, reaches };
    if let Some(physics) = physics.as_mut() {
        for (ci, cmd) in cuts.0.iter().enumerate() {
            if !matches!(ctl.act, Act::Blade) && status.blade.is_none() {
                // Sword swings outside Blade Mode damage enemies, they don't cut them.
                continue;
            }
            // Blade Mode cuts reach enemies through the cutter `Pl001c`
            // (its `AttackTrack` sends the cut to what it touches,
            // `0x005EFBF0` → the hit receiver `0x00B5CCC0` → the cut entry
            // `0x00B35B80`): the cutter's disc (`CutCommand::in_cutter`).
            let sword = swords.0.contains(cmd);
            // The slash's id (`+0xE0` of the cut request; the game work
            // counts one hit per slash): ours per tick and command.
            let slash = (clock.tick as u32).wrapping_mul(8).wrapping_add(ci as u32 + 1);
            for (e, mut enemy, mut brain, anim, tf) in &mut enemies {
                if !enemy.active || !brain.alive() {
                    continue;
                }
                let root = tf.to_matrix();
                let pos = brain.body().pos;
                let (r, h) = (brain.capsule().radius.max(0.7), brain.capsule().height);
                let bounds = (pos - Vec3::new(r, 0.0, r), pos + Vec3::new(r, h, r));
                if !(if sword { cmd.reaches(bounds) } else { cmd.in_cutter(bounds) }) {
                    continue;
                }
                rng_seed = rng_seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                let chest = anim.bone_world(crate::enemy::CHEST_BONE).map(|b| root.transform_point3(b.w_axis.truncate())).unwrap_or(pos + Vec3::Y * 1.3);
                // The datsu target (`0x00C51ED0`): the gut comes out only when
                // the plane passes within the target's size of its bone.
                // No datsu targets in the prologue: the registration
                // `0x00C5ABE0` refuses every entry while the prologue flag
                // (`0x01BEA090` bit 31, the same flag that removes Blade
                // Mode's energy) is set, so R-00's soldiers drop no spine.
                let target = if ctl.energy.prologue { None } else { brain.datsu_target().and_then(|(bone, size)| anim.bone_world(bone).map(|b| (root * b, size))) };
                let gut = target.filter(|(m, size)| cmd.plane.distance(m.w_axis.truncate()).abs() <= *size).map(|t| t.0);
                if let Some((m, size)) = target.filter(|_| brain.cut_ready()) {
                    let p = m.w_axis.truncate();
                    info!("{:?} #{} cut {:.2} m from its datsu target at {p:.2?} (size {size:.2})", enemy.class, enemy.index, cmd.plane.distance(p));
                }
                let key = enemy.index as u64;
                let target_mark = move |cut: bool| target.map(|(m, size)| crate::ui::weakpoint::WeakPoint { key, world: m.w_axis.truncate(), radius: size, cut, lit: true, force: false });
                let pelvis = anim.bone_world(0x000).map(|b| root.transform_point3(b.w_axis.truncate())).unwrap_or(pos + Vec3::Y);
                let torso_side = side(cmd, chest);
                // Through the torso: the plane parts pelvis and chest or runs
                // along the spine (*inferred* 0.15 m; wider planes take limbs).
                let torso_cut = side(cmd, pelvis) != torso_side || cmd.plane.distance(chest).abs().min(cmd.plane.distance(pelvis).abs()) < 0.15;
                match enemy.class {
                    Class::Soldier => {
                        let dir = {
                            let d = pos - ppos;
                            d.x.atan2(d.z)
                        };
                        let Some(info) = enemy.body.cut_info.clone() else { continue };
                        let cut = soldier_cut(&enemy, &brain, anim, root, cmd, &info);
                        // The cut entry (`0x00B35B80`): refused → the
                        // ordinary blow (`0x00B53330` → `0x00B4DDD0`).
                        // `0x00AC8CD0`: the permission (`enemy.cut_permit`,
                        // `SetType` 0x14 cut off) before the box test.
                        let reaches = crate::enemy::cut_permit::enemy_cut_test(enemy.cut_permit.as_ref(), true, || cut.is_some());
                        let gate = crate::blade::cut_gate::soldier(&cut_request(reaches), crate::blade::cut_gate::SOLDIER_CUT_MODE, blade_slow, crate::blade::cut_gate::SOLDIER_FORCED_CUT);
                        if gate == crate::blade::cut_gate::CutGate::Blow {
                            let reply = brain.raiden_hit(&cutter_hit, dir, false, crate::enemy::CHEST_BONE, blow_energy);
                            queue.post("core_se_slash_body", enemy.object, now);
                            combat.stats.hits_given += 1;
                            info!("soldier #{} Blade Mode cut refused: blow {:?} (tick {})", enemy.index, reply.outcome, clock.tick);
                            continue;
                        }
                        let Some(cut) = cut else { continue };
                        // The cut job's game-work calls (`0x00A1C910`): a
                        // piece each, the slash's hit on an enemy.
                        work.part();
                        work.part();
                        work.hit(slash);
                        entered = true;
                        let main = cut.main.map(|m| (m, cut.evals[m]));
                        info!("soldier #{} cut: pieces {:?} / {:?}, main {:?} (tick {})", enemy.index, cut.evals[0], cut.evals[1], cut.main, clock.tick);
                        // The Zandatsu kind with the plane through the
                        // datsu target: the spine (`0x00C51ED0`).
                        let datsu_gut = gut.filter(|_| main.is_some_and(|(_, e)| e.kind == 0x10));
                        let kind = main.map(|(_, e)| if e.kind == 0x10 { e.sub } else { e.kind });
                        let dies = match kind {
                            // No body piece: the soldier goes whole (`0x00B39E70`).
                            None => true,
                            Some(k) => datsu_gut.is_some() || cutinfo::reaction(k) == cutinfo::CutReaction::Death,
                        };
                        if dies {
                            let mark = target_mark(datsu_gut.is_some());
                            cut_whole(&mut commands, &mut meshes, physics, &mut vis, &mut queue, audio.as_deref(), fx.as_deref_mut(), cmd, e, &mut enemy, &mut brain, anim, root, chest, now, clock.tick, spine_model.as_deref(), datsu_gut);
                            weak.0.extend(mark);
                            combat.stats.cuts += 1;
                            stats.cut += 1;
                            continue;
                        }
                        let (m, kind) = (cut.main.expect("main piece"), kind.expect("kind"));
                        // The soldier goes on as the main piece; the other
                        // half flies off with the limb segments it took.
                        let lost = cut.lost.clone();
                        spawn_soldier_debris(&mut commands, &mut meshes, physics, &enemy, &brain, anim, root, cmd, m, &lost, rng_seed);
                        let at = cut.at.unwrap_or(chest);
                        if let Some(s) = brain.soldier_mut() {
                            s.boxes = Some(cut.states[m]);
                            s.cut_reaction_for(kind, &lost, dir);
                        }
                        combat.stats.limbs += lost.len() as u32;
                        stats.limbs += lost.len();
                        section_effects(fx.as_deref_mut(), &mut queue, audio.as_deref(), enemy.object, at, now, Class::Soldier, &enemy.info.object_name());
                        info!("soldier #{} kind {kind:#x} lost {lost:?} at tick {}", enemy.index, clock.tick);
                    }
                    Class::Gekko => {
                        // The legs (right x < 0: 0x050 → 0x052 knee → 0x055 → 0x056;
                        // left 0x030 → 0x032 → 0x035 → 0x036).
                        let base = bone_points(anim, root, &[0x000]).first().copied().unwrap_or(pos + Vec3::Y * 3.3);
                        let body_side = side(cmd, base);
                        let leg = |anim: &Animator, knee: i16, low: i16| -> (bool, bool) {
                            let k = bone_points(anim, root, &[knee]);
                            let l = bone_points(anim, root, &[low]);
                            let lower = l.first().is_some_and(|p| side(cmd, *p) != body_side);
                            let upper = k.first().is_some_and(|p| side(cmd, *p) != body_side);
                            (lower, upper)
                        };
                        let (r_low, r_up) = leg(anim, 0x052, 0x056);
                        let (l_low, l_up) = leg(anim, 0x032, 0x036);
                        let body_hit = cmd.plane.distance(base).abs() < 0.8;
                        // The cut entry (`0x00B6C7B0`): refused → the
                        // ordinary blow (`0x00B6BE30`).
                        let armour_off = brain.gekko().is_some_and(|g| g.armour.iter().any(|&b| b));
                        // `0x00AC8CD0`: the permission (`enemy.cut_permit`) before the box test.
                        let reaches = crate::enemy::cut_permit::enemy_cut_test(enemy.cut_permit.as_ref(), true, || body_hit || r_low || l_low);
                        let gate = crate::blade::cut_gate::gekko(&cut_request(reaches), armour_off, slow_running);
                        if gate == crate::blade::cut_gate::CutGate::Blow {
                            if !(body_hit || r_low || l_low) {
                                continue;
                            }
                            let dir = {
                                let d = pos - ppos;
                                d.x.atan2(d.z)
                            };
                            // The record's hit part (*inferred*, as
                            // `em0030::hit_part`): the leg the plane crossed.
                            let bone = if r_low { 0x056 } else if l_low { 0x036 } else { 0x000 };
                            let reply = brain.raiden_hit(&cutter_hit, dir, false, bone, blow_energy);
                            queue.post("core_se_hit_metal_solid", enemy.object, now);
                            combat.stats.hits_given += 1;
                            info!("Gekko #{} Blade Mode cut refused: blow {:?} (tick {})", enemy.index, reply.outcome, clock.tick);
                            continue;
                        }
                        if body_hit && !(r_low || l_low) {
                            if brain.cut_ready() {
                                let mark = target_mark(gut.is_some());
                                cut_whole(&mut commands, &mut meshes, physics, &mut vis, &mut queue, audio.as_deref(), fx.as_deref_mut(), cmd, e, &mut enemy, &mut brain, anim, root, chest, now, clock.tick, spine_model.as_deref(), gut);
                                weak.0.extend(mark);
                                combat.stats.cuts += 1;
                                stats.cut += 1;
                                work.part();
                                work.part();
                                work.hit(slash);
                            } else {
                                let dir = {
                                    let d = pos - ppos;
                                    d.x.atan2(d.z)
                                };
                                brain.take_hit(20, 10, dir, false);
                                queue.post("core_se_hit_metal_solid", enemy.object, now);
                            }
                            continue;
                        }
                        let (cut_r, cut_l) = {
                            let g = brain.gekko().expect("gekko");
                            (r_low && !g.cut_sides.0, l_low && !g.cut_sides.1)
                        };
                        if !(cut_r || cut_l) {
                            continue;
                        }
                        let upper = (cut_r && r_up) || (cut_l && l_up);
                        let mut parts: Vec<&str> = Vec::new();
                        if cut_r {
                            parts.push("leg_b_r");
                            if r_up {
                                parts.push("leg_a_r");
                            }
                        }
                        if cut_l {
                            parts.push("leg_b_l");
                            if l_up {
                                parts.push("leg_a_l");
                            }
                        }
                        let mesh = enemy.body.bake(&anim.world, |n| parts.contains(&n));
                        spawn_cut_part(&mut commands, &mut meshes, physics, &enemy, mesh, root, cmd, body_side, rng_seed);
                        let damage = brain.max_hp() / 5;
                        if let Some(g) = brain.gekko_mut() {
                            g.hp = (g.hp - damage).max(1);
                            g.cut_leg(cut_r, cut_l, upper);
                        }
                        let knee = bone_points(anim, root, &[if cut_r { 0x055 } else { 0x035 }]).first().copied().unwrap_or(pos + Vec3::Y);
                        section_effects(fx.as_deref_mut(), &mut queue, audio.as_deref(), enemy.object, knee, now, Class::Gekko, &enemy.info.object_name());
                        combat.stats.limbs += 1;
                        stats.limbs += 1;
                        work.part();
                        work.part();
                        work.hit(slash);
                        info!("Gekko #{} lost {:?} at tick {} (state {:#x})", enemy.index, parts, clock.tick, brain.gekko().map_or(0, |g| g.cut_state));
                    }
                    // RAY: only its scripted free cut parts it (`crate::boss`).
                    Class::Ray => {
                        if free_cut.as_ref().is_some_and(|f| f.armed) && !brain.ray().is_some_and(|r| r.action == crate::enemy::ray::action::CUT) {
                            cut_whole(&mut commands, &mut meshes, physics, &mut vis, &mut queue, audio.as_deref(), fx.as_deref_mut(), cmd, e, &mut enemy, &mut brain, anim, root, chest, now, clock.tick, spine_model.as_deref(), None);
                            weak.0.push(crate::ui::weakpoint::WeakPoint { key: enemy.index as u64, world: chest, radius: WEAK_RADIUS_RAY, cut: true, lit: true, force: true });
                            if let Some(f) = free_cut.as_mut() {
                                f.armed = false;
                                f.done = true;
                                f.plane = Some(cmd.plane.normal);
                            }
                            work.part();
                            work.part();
                            work.hit(slash);
                            combat.stats.cuts += 1;
                            stats.cut += 1;
                        }
                    }
                    // R-00's Sam is not cut (fixed hit points): a cut lands as a blow.
                    Class::Sam => {
                        if torso_cut {
                            brain.take_hit(20, 10, 0.0, false);
                            queue.post("core_se_slash_body", enemy.object, now);
                        }
                    }
                }
            }
        }
    }

    // A cut entered a target (`EntryCutTarget` slot): the slash's next cut
    // waits (`ZangekiYoko` `+0x8C`).
    if combat.stats.cuts > cuts_before || entered {
        ctl.blade_cut_entered();
    }
    // --- Weak points: Blade Mode shows the Zandatsu-able enemies' marker ---
    // (`ui::weakpoint`; registered only while Raiden is in Blade Mode, as
    // `0x00CDA6C0` tests his `+0x4C0` bit 0) at their datsu target: its bone
    // and size. Lit while the cut plane at the blade's current angle passes
    // within that size (the gut test `0x00C51ED0`; the marker's own lit
    // source is *inferred*).
    if ctl.act == Act::Blade {
        let plane = ctl.blade.as_ref().map(|b| crate::player::blade::cut_command(ctl.body.pos, ctl.yaw, b.angle, false, b.pitch).plane);
        let armed = free_cut.as_ref().is_some_and(|f| f.armed);
        for (_, enemy, brain, anim, tf) in &enemies {
            if !enemy.active || !brain.alive() {
                continue;
            }
            let ray = enemy.class == Class::Ray;
            // Prologue: no datsu targets (`0x00C5ABE0`), so no markers on
            // soldiers / Gekkos; RAY's free-cut marker is forced (not a
            // datsu target).
            if !((brain.cut_ready() && !ctl.energy.prologue) || (ray && armed)) {
                continue;
            }
            let root = tf.to_matrix();
            let pos = brain.body().pos;
            let (bone, radius) = brain.datsu_target().unwrap_or((crate::enemy::CHEST_BONE, WEAK_RADIUS_RAY));
            let world = anim.bone_world(bone).map(|b| root.transform_point3(b.w_axis.truncate())).unwrap_or(pos + Vec3::Y * brain.capsule().height * 0.6);
            let lit = plane.is_some_and(|p| p.distance(world).abs() <= radius);
            weak.0.push(crate::ui::weakpoint::WeakPoint { key: enemy.index as u64, world, radius, cut: false, lit, force: ray });
        }
    }

    // --- Zandatsu: a spine in reach; the crush removes it ---
    // Only a gut still waiting for it (states 0 / 1) or already in hand.
    let mut grab = None;
    for (e, sp) in &spines {
        if (sp.grabbed || (sp.state <= 1 && sp.position.distance(ppos) <= ZANDATSU_REACH)) && grab.is_none() {
            grab = Some((e, sp.position));
        }
    }
    // The chain Zandatsu's gut (`0x00BD5D10` at 5 m, `controller/datsu_chain.rs`).
    let chain = spines
        .iter()
        .filter(|(_, sp)| !sp.grabbed && sp.state <= 1)
        .map(|(_, sp)| sp.position)
        .find(|p| p.distance(ppos) <= crate::player::controller::CHAIN_RADIUS && (p.y >= ppos.y || (p.y - ppos.y).abs() <= crate::player::controller::CHAIN_BELOW));
    // The B prompt: in Blade Mode, and in the chain window (`0x00BE6620`
    // without the press: `+0x358` = 1, hint kind 2).
    combat.zandatsu_ready = grab.filter(|_| ctl.act == Act::Blade || ctl.chain_window()).map(|g| g.1);
    if events.zandatsu_crush {
        if let Some((e, _)) = grab {
            // Crushed: its drips / glows stop (the red eye and the flash are
            // the Zandatsu motion's own EST 155, frames 180..190).
            if let Some(fx) = fx.as_mut() {
                fx.stop_owner(crate::fx::owner_of(e));
            }
            commands.entity(e).despawn();
        }
        combat.stats.zandatsu += 1;
        info!("Zandatsu at tick {}", clock.tick);
    }

    // AvoidMiddleOverJump's message 0x24 and its search's list
    // (`player/controller/avoid_vault.rs`, `enemy/em0010/vault_over.rs`).
    use crate::enemy::em0010::vault_over;
    if let Some(i) = ctl.vault_message.take() {
        for (_, enemy, mut brain, _, _) in &mut enemies {
            if enemy.index == i {
                vault_over::deliver(&mut brain, ppos);
            }
        }
    }
    let vault_targets = enemies.iter().map(|(_, e, b, _, _)| vault_over::vault_target(e, b)).collect();

    // The aim target's `vtable +0x228` (`0x00AC4B90` on the enemy base: its
    // motion flag 0x1D is clear), read by the attack homing `0x00B8CED0`.
    let aim_flag_1d = combat
        .target
        .and_then(|t| enemies.get(t).ok())
        .is_some_and(|(_, _, b, _, _)| b.motion().flags().0 & crate::player::controller::FLAG0_1D != 0);

    // Next tick's input for Raiden.
    ctl.combat = crate::player::controller::CombatIn {
        target: target_pos,
        aim: aim_pos,
        aim_flag_1d,
        lock: lock_pos,
        lock_entity: lock_row.map(|a| a.0),
        locked: combat.locked,
        incoming,
        zandatsu: grab.map(|g| g.1),
        chain,
        vault_targets,
    };
}

/// Original: 0x00A1C5B0 (ModelCutCtrl_callCutFaceEffect), 0x009F26B0 (hit-effect request)
///
/// The cut section's effect and sounds (`core_se_section_blood` / `_spark`).
/// The effect is what the exe requests per cut face (`blade::cut_face_effects`):
/// `EffectAttr.bxm` call 256 (`CUT_FACE_CALL`) for the object — `EM0010`
/// core 70, the other soldiers, the Gekko and RAY nothing (`_Em`, kind 2) —
/// one on each piece's face (two here; the face points are not kept for
/// enemy cuts). The earlier call 0 (core 15 / 19: the blade-on-body hit's
/// spray, up to ~100 of them per cut) and the older core 93 + 52 / 50 + 55
/// were wrong.
fn section_effects(
    fx: Option<&mut crate::fx::Effects>,
    queue: &mut crate::audio::SoundQueue,
    audio: Option<&crate::audio::GameAudio>,
    object: mgrr_audio::GameObject,
    at: Vec3,
    now: f32,
    class: Class,
    object_name: &str,
) {
    if let Some(a) = audio {
        a.lock().set_position(object, at);
    }
    match class {
        Class::Soldier => {
            queue.post("core_se_hit_cyborg", object, now);
            queue.post("core_se_section_blood", object, now);
        }
        Class::Gekko => {
            queue.post("core_se_section_spark", object, now);
            queue.post("em0030_se_dmg_blood", object, now);
        }
        Class::Ray => {
            queue.post("core_se_section_spark", object, now);
        }
        Class::Sam => {
            queue.post("core_se_hit_cyborg", object, now);
        }
    }
    if let Some(fx) = fx {
        let est = fx.attrs.clone().and_then(|a| a.entry(crate::blade::CUT_FACE_CALL, None, object_name).filter(|e| e.data == "core").map(|e| e.est));
        if let Some(est) = est {
            for _ in 0..2 {
                fx.spawn(mgrr_fx::CORE_PACK, est, Mat4::from_translation(at));
            }
        }
    }
}

/// Bakes `mesh` (model space of the enemy at `root`), slices it by the cut
/// and spawns the half away from the body (`body_side`) as a debris piece.
#[allow(clippy::too_many_arguments)]
fn spawn_cut_part(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    physics: &mut crate::blade::physics::PiecePhysics,
    enemy: &Enemy,
    mesh: mgrr_cut::CutMesh,
    root: Mat4,
    cmd: &CutCommand,
    body_side: bool,
    _seed: u32,
) {
    if mesh.vertices.is_empty() {
        return;
    }
    let model = enemy.body.cut_model(mesh.clone());
    let cap = crate::blade::pieces::piece_cap(&model, &mesh);
    let (_, rot, pos) = root.to_scale_rotation_translation();
    // The debris push (`0x005E1870`, `blade::pieces::cut_push`).
    let push = crate::blade::pieces::cut_push(cmd);
    let vel = [(push[0], Vec3::ZERO), (push[1], Vec3::ZERO)];
    let half = match crate::blade::pieces::cut_mesh(&mesh, &cap, (pos, rot), &cmd.plane) {
        // `above` lies on the plane's positive side.
        Some((above, below)) => {
            if body_side {
                (below, vel[1])
            } else {
                (above, vel[0])
            }
        }
        None => (mesh, vel[if body_side { 1 } else { 0 }]),
    };
    let push = crate::blade::pieces::gate_push(physics, &half.0, (pos, rot), half.1 .0);
    let half = (half.0, (push, half.1 .1));
    if let Some(p) = crate::blade::pieces::spawn_piece(commands, meshes, physics, &model, half.0, cap, (pos, rot), half.1, false, 1) {
        commands.entity(p).insert(crate::blade::debris::DebrisHandle { owner: enemy.index as u64, class: model.id.clone() });
    }
}

/// The whole body sliced (cut-ready enemies): CPU-skinned at its pose, both
/// halves become debris, the weapons go, and when the plane passes the chest
/// the spine is exposed (soldiers; the Gekko's core too — *inferred*).
#[allow(clippy::too_many_arguments)]
fn cut_whole(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    physics: &mut crate::blade::physics::PiecePhysics,
    vis: &mut Query<&mut Visibility>,
    queue: &mut crate::audio::SoundQueue,
    audio: Option<&crate::audio::GameAudio>,
    fx: Option<&mut crate::fx::Effects>,
    cmd: &CutCommand,
    e: Entity,
    enemy: &mut Enemy,
    brain: &mut Brain,
    anim: &Animator,
    root: Mat4,
    chest: Vec3,
    now: f32,
    tick: u64,
    spine_model: Option<&crate::enemy::SpineModel>,
    gut: Option<Mat4>,
) {
    let mesh = match &*brain {
        Brain::Soldier(s) => {
            let (drawn, gun, severed) = (s.drawn, crate::enemy::gun_held(s), s.severed.clone());
            enemy.body.bake(&anim.world, |n| crate::enemy::soldier_mesh_visible_cut(n, drawn, gun, &severed))
        }
        Brain::Gekko(g) => {
            let legs = crate::enemy::gekko_cut_legs(g.cut_state, g.cut_sides);
            enemy.body.bake(&anim.world, |n| crate::enemy::gekko_mesh_visible(n, g, &legs) && !n.contains("_EFD"))
        }
        Brain::Ray(r) => enemy.body.bake(&anim.world, |n| crate::enemy::ray_mesh_visible(n, r)),
        Brain::Sam(_) => enemy.body.bake(&anim.world, crate::enemy::sam_mesh_visible),
    };
    let model = enemy.body.cut_model(mesh.clone());
    let cap = crate::blade::pieces::piece_cap(&model, &mesh);
    let (_, rot, pos) = root.to_scale_rotation_translation();
    let Some((above, below)) = crate::blade::pieces::cut_mesh(&mesh, &cap, (pos, rot), &cmd.plane) else { return };
    let vel = if enemy.class == Class::Ray {
        // RAY's halves topple away from the cut (the exe plays `90AC`;
        // *inferred*): a push along the normal, a tip about the cut line.
        let n = cmd.plane.normal;
        let tip = Vec3::Y.cross(n).normalize_or_zero() * 0.3;
        [(n * 2.0, tip), (-n * 2.0, -tip)]
    } else {
        // The debris push (`0x005E1870`, `blade::pieces::cut_push`).
        let push = crate::blade::pieces::cut_push(cmd);
        [(push[0], Vec3::ZERO), (push[1], Vec3::ZERO)]
    };
    let mut halves = [None, None];
    for (k, (half, mut v)) in [(above, vel[0]), (below, vel[1])].into_iter().enumerate() {
        if enemy.class != Class::Ray {
            v.0 = crate::blade::pieces::gate_push(physics, &half, (pos, rot), v.0);
        }
        if let Some(p) = crate::blade::pieces::spawn_piece(commands, meshes, physics, &model, half, cap.clone(), (pos, rot), v, false, 1) {
            halves[k] = Some(p);
            // RAY's halves stay (they fall apart, `90AC`); the others burst.
            if enemy.class != Class::Ray {
                commands.entity(p).insert(crate::blade::debris::DebrisHandle { owner: enemy.index as u64, class: model.id.clone() });
            } else {
                // Their cut faces glow hot (`crate::cutscene::HotCut`).
                commands.entity(p).insert(crate::cutscene::HotCut::default());
            }
        }
    }
    if let Ok(mut v) = vis.get_mut(e) {
        *v = Visibility::Hidden;
    }
    for m in enemy.weapons.drain(..) {
        commands.entity(m.entity).despawn();
    }
    // The gut: a body cut through a Zandatsu-able enemy (the cut kind 0x10 of
    // `Em0010_cutEvaluate`, `0x00B392C0`) whose plane passes the datsu target
    // (`0x00C51ED0`) creates the gut object at the target bone's world
    // position and rotation, at its own scale (`0x00C5F540`), riding on the
    // cut half that holds the bone (`0x00AE11F0`).
    let class = enemy.class;
    if let Some(m) = gut {
        let (_, brot, bpos) = m.to_scale_rotation_translation();
        let start = Mat4::from_rotation_translation(brot, bpos);
        let side = usize::from(cmd.plane.distance(bpos) < 0.0);
        let follow = halves[side].map(|p| (p, Mat4::from_rotation_translation(rot, pos).inverse() * start));
        if let Some(g) = spine_model.and_then(|s| s.for_class(class)) {
            spawn_gut(commands, g, start, follow);
        }
        queue.post("core_se_btl_datsu_target", enemy.object, now);
        // `+0xBFC` (set by `0x00C5F540`): the gut is the enemy's item now,
        // its own drop is skipped (`0x00ACF6E0`, `enemy::item`).
        enemy.gut_taken = true;
        info!("{class:?} #{} cut, spine exposed at {bpos:.2?} (tick {tick})", enemy.index);
    } else {
        info!("{class:?} #{} cut at tick {tick}", enemy.index);
    }
    brain.set_cut();
    if let Some(a) = audio {
        a.lock().set_position(enemy.object, chest);
    }
    let se = match class {
        Class::Gekko => "em0030_se_dmg_spark_death",
        Class::Ray => "em0200_se_dmg_split_down",
        Class::Soldier | Class::Sam => "em0010_se_dmg_spark_death",
    };
    queue.post(se, enemy.object, now);
    section_effects(fx, queue, audio, enemy.object, chest, now, class, &enemy.info.object_name());
}

/// Spawns a gut object at `start` (world position and rotation, scale 1):
/// its skinned draws and joints, its appear motion.
fn spawn_gut(commands: &mut Commands, g: &crate::enemy::GutModel, start: Mat4, follow: Option<(Entity, Mat4)>) -> Entity {
    let (_, rot, pos) = start.to_scale_rotation_translation();
    let mut anim = mgrr_anim::AnimPlayer::new(g.motions.clone());
    anim.play(0, false, 0.0);
    let mut animator = Animator::controlled(g.skeleton.clone());
    anim.pose(&g.skeleton, &mut animator.pose);
    animator.set_pose();
    let root = commands
        .spawn((Transform::from_translation(pos).with_rotation(rot), Visibility::Visible, crate::stage::StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("{} gut", g.model.name))))
        .id();
    let joints: Vec<Entity> = (0..=g.skeleton.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), ChildOf(root))).id()).collect();
    animator.joints = joints.clone();
    let skin = bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: g.inverse_bindposes.clone(), joints };
    // The glow meshes of its kind (`0x00AC6A70`: names containing
    // `glow_meshes(kind)`), tinted per gut (`render::mesh_colour`).
    let object = if g.model.name.contains("0520") { 0x40520 } else { 0x40501 };
    let glow_names = crate::blade::datsu_gut::glow_meshes(crate::blade::datsu_live::gut_new(object).kind);
    let mut glow_draws = Vec::new();
    for d in &g.model.draws {
        let glow = g.model.mesh_names.get(d.mesh_index).is_some_and(|n| glow_names.iter().any(|k| n.contains(k)));
        let mut e = commands.spawn((
            Mesh3d(d.mesh.clone()),
            MeshMaterial3d(g.model.materials[d.material].clone()),
            Transform::IDENTITY,
            if d.visible { Visibility::Inherited } else { Visibility::Hidden },
            ChildOf(root),
        ));
        if d.skinned {
            e.insert(skin.clone());
        }
        crate::render::cull_draw(&mut e, d, Some(&skin));
        if glow {
            glow_draws.push(e.id());
        }
    }
    let center = start.transform_point3(gut_center(&animator));
    commands.entity(root).insert(crate::render::mesh_colour::MeshTint::new(glow_draws));
    commands.entity(root).insert((cut::Spine { position: center, state: 0, timer: GUT_APPEAR_FRAMES, grabbed: false, follow, fall: 0.0, anim, object, fx_on: false, body: None, drop_from: Vec3::ZERO, gut: crate::blade::datsu_live::gut_new(object), motion_rate: GUT_APPEAR_RATE }, animator));
    root
}

/// The gut's centre (its bone 0) in its own space, as posed.
fn gut_center(a: &Animator) -> Vec3 {
    a.bone_world(0x000).map_or(Vec3::ZERO, |m| m.w_axis.truncate())
}

/// The gut objects (fixed step, `BehaviorDatsu`): the appear motion `0001`
/// at 2× then the held one; riding on their cut half through the appear
/// state (120 frames) and while Raiden stays in Blade Mode, else dropped as
/// a rigid body that tumbles and bounces (`0x00AE1C40` state 2) and rests;
/// in the Zandatsu the grabbed one is held from the grab frame on
/// (`0x00AE4660`: jump `8581` frame 52, short frame 36) on Raiden's bone
/// `0x700` (`SPINE_HAND_BONE`; its centre on the bone: *inferred*, the
/// attach offset was not traced). While it exists it plays its own effect
/// (`0x00AE2430`: EST 0 of `et0501` for the blue kind: the neon-blue glows on
/// its bones, the blue fluid dripping from it, refracting droplets).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn spine_pose(
    mut commands: Commands,
    mut spines: Query<(Entity, &mut cut::Spine, &mut Transform, &mut Animator, Option<&mut crate::render::mesh_colour::MeshTint>), Without<Player>>,
    pieces: Query<&Transform, (With<crate::blade::pieces::Piece>, Without<cut::Spine>, Without<Player>)>,
    player: Query<(&Controller, &Animator, &Transform), With<Player>>,
    time: Res<crate::blade::TimeScale>,
    mut physics: Option<ResMut<crate::blade::physics::PiecePhysics>>,
    (mut fx, packs): (Option<ResMut<crate::fx::Effects>>, Option<Res<crate::enemy::EnemyPacks>>),
    (items, mut drops, status, clock): (Option<Res<crate::enemy::item::ItemAssets>>, ResMut<crate::enemy::item::ItemDrops>, Res<PlayerStatus>, Res<crate::game::GameClock>),
    (mut queue, audio): (ResMut<crate::audio::SoundQueue>, Option<Res<crate::audio::GameAudio>>),
    (mut draws, mut materials): (Query<&mut MeshMaterial3d<crate::render::material::D3dMaterial>>, Option<ResMut<Assets<crate::render::material::D3dMaterial>>>),
) {
    let dt = 1.0 / crate::game::GameClock::HZ;
    let rate = time.world;
    let (act, hand) = match player.single() {
        // Attached to the hand only from the state's grab frame on
        // (`0x00AE4660`: `Controller::gut_in_hand`).
        Ok((ctl, anim, tf)) => (Some(ctl.act), (ctl.act == Act::Zandatsu && ctl.gut_in_hand()).then(|| anim.bone_world(crate::player::controller::SPINE_HAND_BONE).map(|b| tf.to_matrix() * b)).flatten()),
        Err(_) => (None, None),
    };
    let datsu_able = matches!(act, Some(Act::Blade | Act::Zandatsu));
    for (e, mut s, mut t, mut a, tint) in &mut spines {
        // Motion: the update by kind and the follow (`0x00AE8B50` mode 0,
        // `blade::datsu_live`): kind 0 cuts to `0001` at 2.0, then `0002`
        // at the world rate; kind 3 `0001` at 2 / world, then `0000`. The
        // motion stops once dropped (`0x00AE1C40` state 2, as before).
        let s = &mut *s;
        let tick = crate::blade::datsu_live::gut_tick(&mut s.gut, s.state, &mut s.anim, rate);
        if let Some(r) = tick.rate {
            s.motion_rate = r;
        }
        // The glow colour on the glow meshes (`0x00AC6A70` mesh `+0x10`),
        // drawn through `0x00A09090` / `0x00FB0190` into c77.
        if let (Some(argb), Some(mut tint), Some(mats)) = (tick.glow, tint, materials.as_deref_mut()) {
            tint.apply(crate::blade::datsu_gut::glow_rgba(argb), &mut draws, mats);
        }
        if s.body.is_none() {
            s.anim.update(dt * s.motion_rate);
        }
        // The follow rides the cut half only while not held (`0x00AE4000`).
        let ride = tick.ride;
        let skeleton = a.skeleton.clone();
        s.anim.pose(&skeleton, &mut a.pose);
        a.set_pose();
        let c0 = gut_center(&a);
        let owner = crate::fx::owner_of(e);
        let mut placed = false;
        // Grabbed (the Zandatsu): in Raiden's right hand.
        if let Some(h) = hand.filter(|_| s.grabbed || s.state <= 1) {
            if s.grabbed || s.position.distance(h.w_axis.truncate()) <= ZANDATSU_REACH {
                if !s.grabbed {
                    // The take (`0x00AE45B0`): rate 1.0, held.
                    if let Some(r) = crate::blade::datsu_live::gut_taken(&mut s.gut, &mut s.anim, rate).rate {
                        s.motion_rate = r;
                    }
                }
                s.grabbed = true;
                let (_, hrot, hpos) = h.to_scale_rotation_translation();
                t.rotation = hrot;
                t.translation = hpos - hrot * c0;
                s.position = hpos;
                placed = true;
            }
        }
        if !placed {
            match s.state {
                0 | 1 => {
                    if s.state == 0 {
                        s.timer -= rate;
                        if s.timer <= 0.0 {
                            s.state = 1;
                        }
                    }
                    let piece = s.follow.filter(|_| ride).and_then(|(p, off)| pieces.get(p).ok().map(|pt| pt.to_matrix() * off));
                    match piece {
                        Some(m) => {
                            let (_, r, p) = m.to_scale_rotation_translation();
                            t.rotation = r;
                            t.translation = p;
                        }
                        None if ride => s.follow = None,
                        None => {}
                    }
                    // `0x00AE1C40` state 1: Raiden out of the Zandatsu-able
                    // states (or the piece gone) → the gut drops.
                    if s.state == 1 && (!datsu_able || s.follow.is_none()) {
                        s.state = 2;
                        s.follow = None;
                        s.drop_from = s.position;
                        if let Some(ph) = physics.as_mut() {
                            // A box around its posed bones (local space).
                            let pts: Vec<Vec3> = a.world.iter().map(|m| m.w_axis.truncate()).collect();
                            let (lo, hi) = pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
                            let half = ((hi - lo) * 0.5).max(Vec3::splat(0.04));
                            // A small tumble as it slips off (*inferred*).
                            let spin = Vec3::new(1.5, 0.4, -1.1);
                            s.body = Some(ph.add_spine(half, (lo + hi) * 0.5, (t.translation, t.rotation), Vec3::new(0.0, 0.5, 0.0), spin));
                        }
                    }
                }
                2 => {
                    let settled;
                    match (s.body, physics.as_ref()) {
                        (Some(b), Some(ph)) => {
                            if let Some((p, r)) = ph.pose(b) {
                                t.translation = p;
                                t.rotation = r;
                            }
                            let (v, _) = ph.velocity(b);
                            let here = t.transform_point(c0);
                            settled = (here.distance(s.drop_from) > GUT_SETTLE_MOVED && v.y.abs() < GUT_SETTLE_SPEED) || v.length() < GUT_SETTLE_SPEED;
                        }
                        _ => {
                            // No piece world: straight down (*inferred*).
                            s.fall += 9.8 * dt * rate;
                            t.translation.y -= s.fall * dt * rate;
                            settled = s.fall > 20.0;
                        }
                    }
                    // `0x00AE1C40`: settled while Raiden is in no slow
                    // (`0x00416DB0`) and not taking it (`0x00B8BB10` /
                    // vtable `+0x32C`, *inferred*: not in the Zandatsu) →
                    // the gut becomes the FallViscera item ("naizou_syo"
                    // `0x70500`, the mechanical one `0x70510`) where it lies,
                    // with core EST 0x114 (`0x00951970`, no splash).
                    if settled && !status.slowed && act != Some(Act::Zandatsu) {
                        let here = t.transform_point(c0);
                        if let (Some(b), Some(ph)) = (s.body.take(), physics.as_mut()) {
                            ph.remove_spine(b);
                        }
                        if let Some(fx) = fx.as_mut() {
                            fx.stop_owner(owner);
                            fx.spawn(mgrr_fx::CORE_PACK, 0x114, Mat4::from_rotation_translation(t.rotation, here));
                        }
                        let alias = if s.object == 0x40520 { crate::enemy::item::VISCERA_MECA } else { crate::enemy::item::VISCERA };
                        if let Some(items) = items.as_deref() {
                            if let Some(item) = items.list.by_alias(alias).cloned() {
                                let object = crate::enemy::item::next_object(&mut drops);
                                if let Some(a) = audio.as_ref() {
                                    a.lock().set_position(object, here);
                                }
                                queue.post("core_se_sys_item_drop", object, clock.seconds());
                                crate::enemy::item::spawn_viscera(&mut commands, items, &mut drops, fx.as_deref_mut(), &item, here, t.rotation, None, object);
                                info!("gut dropped: {} at {here:.2?}", item.disp_name);
                            }
                        }
                        commands.entity(e).despawn();
                        continue;
                    }
                }
                _ => {}
            }
        }
        s.position = t.transform_point(c0);
        // Its own effect, on its bones.
        if let Some(fx) = fx.as_mut() {
            let attach = crate::fx::attach_of(t.to_matrix(), &a);
            if s.fx_on {
                fx.update_attach(owner, attach);
            } else if let Some(&pack) = packs.as_ref().and_then(|p| p.by_object.get(&s.object)) {
                // Kind blue → EST 0 (`0x00AE2430`; R-00's soldiers are blue).
                s.fx_on = fx.spawn_attached(pack, 0, t.to_matrix(), attach, None, Mat4::IDENTITY, Some(owner));
                // No flash here: EST 174 (`0x00AE24F0`) is started only by
                // the Zandatsu states' `Flag0` bit 22 (`0x00BF0530`,
                // `0x00BEF4C0`; `controller/datsu_chain.rs`) and by four
                // non-R-00 classes, never when the gut appears.
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owner_scale_and_sweep() {
        let a = AttackSeq { start: 0.0, end: 1.0, no: 4, shape: 1, dir: 0, power: 1, parts: -1, offset: Vec3::new(0.0, 1.0, 0.0), rot: Vec3::ZERO, size: Vec3::new(0.2, 0.5, 0.0) };
        let Volume::Capsule { a: p, b: q, r } = volume_scaled(&a, Mat4::IDENTITY, 2.0) else { panic!() };
        assert!((p.y - 1.0).abs() < 1e-5 && (q.y - 3.0).abs() < 1e-5 && r == 0.2);
        let Volume::Capsule { a: p, b: q, .. } = volume(&a, Mat4::IDENTITY) else { panic!() };
        assert!((p.y - 0.5).abs() < 1e-5 && (q.y - 1.5).abs() < 1e-5);
        let now = volume(&a, Mat4::from_translation(Vec3::X));
        let last = volume(&a, Mat4::IDENTITY);
        // From the last −Y end to the +Y end now.
        let Some(Volume::Capsule { a: s0, b: s1, r: sr }) = now.sweep(&last) else { panic!() };
        assert!((s0 - Vec3::new(0.0, 0.5, 0.0)).length() < 1e-5 && (s1 - Vec3::new(1.0, 1.5, 0.0)).length() < 1e-5 && sr == 0.2);
        assert!(last.sweep(&last).is_none());
        let bx = Volume::Box { m: Mat4::from_translation(Vec3::Z), half: Vec3::ONE };
        let Some(Volume::Capsule { a, b, r }) = bx.sweep(&Volume::Box { m: Mat4::IDENTITY, half: Vec3::ONE }) else { panic!() };
        assert!(a == Vec3::ZERO && b == Vec3::Z && r == 0.1);
        // Cylinder: from the last place + the height (2 · 0.5) to the −Y end now.
        let cy = |x: f32| Volume::Cylinder { m: Mat4::from_translation(Vec3::new(x, 0.0, 0.0)), r: 0.3, h: 0.5 };
        let Some(Volume::Cylinder { m, r, h }) = cy(1.0).sweep(&cy(0.0)) else { panic!() };
        let (top, bottom) = (m.transform_point3(Vec3::Y * h), m.transform_point3(-Vec3::Y * h));
        assert!(r == 0.3 && (top - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-4 && (bottom - Vec3::new(1.0, -0.5, 0.0)).length() < 1e-4, "{top} {bottom}");
    }

    #[test]
    fn segment_distances() {
        let d = segment_distance2(Vec3::ZERO, Vec3::X, Vec3::new(0.5, 1.0, 0.0), Vec3::new(0.5, 2.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
        let d = segment_distance2(Vec3::ZERO, Vec3::X, Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
    }

    /// Raiden's blade capsules (`pl0010_2100`, `0x00A9F960`: ±`Size.y`
    /// around `Offset`): from 0.1 m to 0.9 / 1.5 / 2.9 m along the blade (+Z
    /// of bone 0x700), radius 0.5.
    #[test]
    fn blade_capsule() {
        let a = AttackSeq { start: 0.0, end: 1.0, no: 4, shape: 1, dir: 0, power: 0, parts: 1792, offset: Vec3::new(0.0, 0.0, 0.8), rot: Vec3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.0), size: Vec3::new(0.5, 0.7, 0.0) };
        match volume(&a, Mat4::IDENTITY) {
            Volume::Capsule { a, b, r } => {
                assert!((a - Vec3::new(0.0, 0.0, 1.5)).length() < 1e-5, "{a}");
                assert!((b - Vec3::new(0.0, 0.0, 0.1)).length() < 1e-5, "{b}");
                assert_eq!(r, 0.5);
            }
            _ => panic!(),
        }
        // A soldier's "attack coming" box (`Em0010_2101`): 0..3 m up, 0..2.6 m ahead.
        let n = AttackSeq { start: 0.0, end: 1.0, no: 0, shape: 2, dir: 0, power: 29, parts: -1, offset: Vec3::new(0.0, 1.5, 1.3), rot: Vec3::ZERO, size: Vec3::new(1.5, 1.5, 1.3) };
        let v = volume(&n, Mat4::IDENTITY);
        assert!(v.contains(Vec3::new(0.0, 1.0, 2.0)));
        assert!(!v.contains(Vec3::new(0.0, 1.0, 3.0)));
        // Shape 0: a sphere of radius `Size.x` (Raiden's `No` 80 sweeps).
        let s0 = AttackSeq { shape: 0, size: Vec3::new(4.0, 0.5, 1.5), offset: Vec3::new(0.0, 0.3, 0.0), rot: Vec3::ZERO, ..n };
        let v = volume(&s0, Mat4::IDENTITY);
        assert!(v.contains(Vec3::new(3.9, 0.3, 0.0)) && !v.contains(Vec3::new(0.0, 0.3, 4.1)));
        // Shape 4: a cylinder, radius `Size.x`, half height `Size.y`.
        let c = AttackSeq { shape: 4, size: Vec3::new(5.0, 4.6, 1.0), offset: Vec3::ZERO, rot: Vec3::ZERO, ..n };
        let v = volume(&c, Mat4::IDENTITY);
        assert!(v.contains(Vec3::new(4.9, 4.5, 0.0)) && !v.contains(Vec3::new(4.9, 4.7, 0.0)) && !v.contains(Vec3::new(3.6, 0.0, 3.6)));
        assert!(v.hits_capsule(Vec3::new(5.2, -1.0, 0.0), Vec3::new(5.2, 1.0, 0.0), 0.3));
        assert!(v.hits_box(Mat4::from_translation(Vec3::new(5.5, 0.0, 0.0)), Vec3::splat(-0.6), Vec3::splat(0.6)));
        assert!(!v.hits_box(Mat4::from_translation(Vec3::new(6.0, 0.0, 0.0)), Vec3::splat(-0.6), Vec3::splat(0.6)));
    }
}

#[cfg(test)]
mod attack_history_tests {
    use super::*;

    #[test]
    fn ninja_overlay_hits_once_until_a_new_swing() {
        let mut combat = Combat::default();
        let enemy = Entity::from_bits(1);
        let tracks = |frame| vec![("run".into(), frame, 0), ("slash".into(), frame, 0)];
        combat.retain_attack_hits(&tracks(5.0));
        combat.hits.push(("slash".into(), 100, enemy));
        for frame in 6..20 {
            combat.retain_attack_hits(&tracks(frame as f32));
            assert_eq!(combat.hits.len(), 1, "overlay must stay deduplicated");
        }
        combat.retain_attack_hits(&tracks(1.0));
        assert!(combat.hits.is_empty(), "restarted slash can hit again");
        combat.hits.push(("slash".into(), 100, enemy));
        combat.retain_attack_hits(&[("run".into(), 2.0, 0)]);
        assert!(combat.hits.is_empty(), "finished overlay is forgotten");
    }
}
