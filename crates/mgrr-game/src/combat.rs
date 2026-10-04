//! Battle between Raiden and the enemies (`docs/combat.md`): attack volumes
//! against hit bodies both ways, damage, parry, the auto-target / lock-on,
//! Blade Mode cuts through enemies and the Zandatsu.
//!
//! * **Attack volumes** come from the motions' `AttackTrack` (`0x00E42550`;
//!   `player::motion::AttackSeq`): entries with a battle-parameter id (`No`)
//!   hit; `No` 0 entries are the "attack coming" areas (the parry / evade
//!   cue). Raiden's blade volumes follow bone `0x700` (`PartsNo` 1792), a
//!   soldier's machete its right hand (9). Each window hits a target once.
//! * **Hit bodies**: a soldier's `_col.hkx` convex hulls keyframed to its
//!   bones (`enemy::assets::HitBody`); Raiden: his character capsule
//!   (1.8 / 0.35 m).
//! * **Damage**: the attack's battle parameter (`ints[0]` on Normal: Raiden's
//!   light slash 8; a soldier's slash 40, each combo hit 90 of Raiden's 500
//!   hit points); the
//!   hit level `ints[3]` above 4 wears down the soldier's stagger gauge (30,
//!   `+0x174C`) into a heavy reaction (`0x00B4DDD0`).
//! * **Parry** (`0x00B8CD60`, `0x00B96FA0`): light attack with the stick
//!   within 60° of an enemy whose attack is coming → the stance (90-frame
//!   window); a hit inside it is parried, early in it perfectly (counter +
//!   slow).
//! * **Auto-target / lock-on**: the nearest enemy within the camera's
//!   `SearchRange` (15 m, `CameraFactorGeneral` `<Battle>`), towards the stick
//!   when it is pushed; holding lock-on (LB / C) keeps it.

use crate::anim::Animator;
use crate::enemy::em0010::action;
use crate::enemy::{cut, Enemy, SoldierBrain};
use crate::game::{AppState, GameClock, GameSet};
use crate::player::controller::{Act, Controller, HitResult};
use crate::player::motion::AttackSeq;
use crate::player::{Player, PlayerStatus};
use bevy::prelude::*;
use std::sync::Arc;

/// `CameraFactorGeneral.bxm` `<Battle SearchRange>`.
pub const SEARCH_RANGE: f32 = 15.0;
/// Reach of a Zandatsu grab (*inferred*).
pub const ZANDATSU_REACH: f32 = 3.0;
/// A soldier's stagger gauge (`+0x174C` = 30 at startup).
pub const STAGGER: i32 = 30;
/// Hit points ratio under which Blade Mode cuts go through a soldier
/// (*inferred*; the exe's cut rules were not traced), or while it is
/// stunned by a perfect parry.
pub const CUT_HP_RATIO: f32 = 0.4;
/// Size of the drawn spine (`et0501` is 1 m tall in its bind pose;
/// *inferred* to fit a soldier's torso).
pub const SPINE_SCALE: f32 = 0.5;

/// Raiden's side of the battle this tick.
#[derive(Resource, Default)]
pub struct Combat {
    /// The current auto-target / lock-on enemy.
    pub target: Option<Entity>,
    pub locked: bool,
    /// Raiden is swinging (an attack act).
    pub player_attacking: bool,
    /// Raiden's attack windows that already hit (window key, enemy).
    hits: Vec<(String, u32, Entity)>,
    /// Counters for logs.
    pub stats: CombatStats,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct CombatStats {
    pub hits_given: u32,
    pub hits_taken: u32,
    pub parries: u32,
    pub perfect_parries: u32,
    pub cuts: u32,
    pub zandatsu: u32,
}

/// The attack volume of an `AttackTrack` entry in world space.
#[derive(Debug, Clone, Copy)]
pub enum Volume {
    Capsule { a: Vec3, b: Vec3, r: f32 },
    Box { m: Mat4, half: Vec3 },
}

/// `AttackSeq` → world volume under `frame` (the bone or character matrix).
/// Shape 1: capsule from `Offset + Rot·(0, Size.y, 0)` to `Offset`, radius
/// `Size.x`; others: box at `Offset`, half extents `Size`, rotated by `Rot`
/// (*inferred* from the data, see `AttackSeq`).
pub fn volume(a: &AttackSeq, frame: Mat4) -> Volume {
    let rot = Quat::from_euler(EulerRot::ZYX, a.rot.z, a.rot.y, a.rot.x);
    if a.shape == 1 {
        let p1 = a.offset;
        let p0 = a.offset + rot * Vec3::new(0.0, a.size.y, 0.0);
        Volume::Capsule { a: frame.transform_point3(p0), b: frame.transform_point3(p1), r: a.size.x }
    } else {
        Volume::Box { m: frame * Mat4::from_rotation_translation(rot, a.offset), half: a.size.abs().max(Vec3::splat(0.01)) }
    }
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
/// closest point to the box, 9 samples refined).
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
    /// Does it touch the capsule `a-b` of radius `r`?
    pub fn hits_capsule(&self, a: Vec3, b: Vec3, r: f32) -> bool {
        match *self {
            Volume::Capsule { a: p, b: q, r: vr } => segment_distance2(p, q, a, b) <= (r + vr) * (r + vr),
            Volume::Box { m, half } => {
                let inv = m.inverse();
                let (la, lb) = (inv.transform_point3(a), inv.transform_point3(b));
                segment_box_distance2(la, lb, -half, half) <= r * r
            }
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
        }
    }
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
            .add_systems(
                FixedUpdate,
                resolve.in_set(GameSet::Objects).after(crate::enemy::enemy_tick).before(crate::blade::apply_cuts).run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, spine_pose.in_set(GameSet::Motion).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut c: ResMut<Combat>| *c = Combat::default());
    }
}

/// Fixed step: every attack volume against the hit bodies, the parry cue,
/// the target, Blade Mode cuts through soldiers, Zandatsu targets.
#[allow(clippy::too_many_arguments)]
pub fn resolve(
    mut combat: ResMut<Combat>,
    clock: Res<GameClock>,
    input: Res<crate::input::PlayerInput>,
    status: Res<PlayerStatus>,
    mut player: Query<(&mut Controller, &Animator, &Transform), With<Player>>,
    mut enemies: Query<(Entity, &mut Enemy, &mut SoldierBrain, &Animator, &Transform), Without<Player>>,
    cuts: Res<crate::blade::CutQueue>,
    mut physics: Option<ResMut<crate::blade::physics::PiecePhysics>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility>,
    spines: Query<(Entity, &cut::Spine)>,
    (mut queue, audio): (ResMut<crate::audio::SoundQueue>, Option<Res<crate::audio::GameAudio>>),
    mut stats: ResMut<crate::enemy::EnemyStats>,
    mut commands: Commands,
    (events, pparams, spine_model): (Res<crate::player::PlayerEvents>, Option<Res<crate::player::PlayerParams>>, Option<Res<crate::enemy::SpineModel>>),
) {
    let Ok((mut ctl, panim, ptf)) = player.single_mut() else { return };
    let now = clock.seconds();
    let proot = ptf.to_matrix();
    let ppos = ctl.body.pos;
    let pcap = (ppos + Vec3::Y * crate::player::physics::RADIUS, ppos + Vec3::Y * (crate::player::physics::HEIGHT - crate::player::physics::RADIUS), crate::player::physics::RADIUS);
    combat.player_attacking = matches!(ctl.act, Act::Attack { .. } | Act::Parry { perfect: true });

    // --- Raiden's attacks → soldiers ---
    let mut active: Vec<(AttackSeq, String)> = Vec::new();
    if let Some(t) = &ctl.player.cur {
        let s = t.seconds();
        active.extend(t.seq.attacks.iter().filter(|a| a.no > 0 && s >= a.start && s <= a.end).map(|a| (*a, t.name.clone())));
    }
    let params: Option<Arc<mgrr_formats::battle_param::BattleParams>> = pparams.map(|p| p.0.clone());
    let mut hits_given = Vec::new();
    for (a, motion) in &active {
        let Some(frame) = attack_frame(a.parts, proot, panim) else { continue };
        let vol = volume(a, frame);
        let key = (motion.clone(), (a.start * 600.0) as u32);
        for (e, enemy, brain, anim, tf) in &enemies {
            if !brain.0.alive() || combat.hits.iter().any(|(m, s, x)| *x == e && *m == key.0 && *s == key.1) {
                continue;
            }
            let root = tf.to_matrix();
            let touched = enemy.hit_bodies.iter().any(|hb| anim.bone_world(hb.bone).is_some_and(|b| vol.hits_box(root * b, hb.min, hb.max)));
            if touched {
                combat.hits.push((key.0.clone(), key.1, e));
                hits_given.push((e, a.no));
            }
        }
    }
    for (e, no) in hits_given {
        let Ok((_, enemy, mut brain, _, _)) = enemies.get_mut(e) else { continue };
        let rec = params.as_ref().and_then(|p| p.get(no).copied());
        let (damage, level) = rec.map_or((8, 4), |r| (r.ints[0].max(1), r.ints[3]));
        let s = &mut brain.0;
        // Stagger gauge (`+0x174C`): hit levels above 4 wear it down.
        let mut heavy = matches!(ctl.act, Act::Attack { chain: crate::player::controller::Chain::Strong, .. }) || matches!(ctl.act, Act::Parry { perfect: true });
        if level > 4 {
            s.stagger -= level;
            if s.stagger <= 0 {
                heavy = true;
                s.stagger = STAGGER;
            }
        }
        let dir = { let d = s.body.pos - ppos; d.x.atan2(d.z) };
        s.take_hit(damage, dir, heavy, false);
        combat.stats.hits_given += 1;
        let at = s.body.pos + Vec3::Y * 1.2;
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(enemy.object, at);
        }
        // Blade hits on a cyborg: the slash on the body.
        queue.post("core_se_slash_body", enemy.object, now);
        if !s.alive() {
            info!("soldier #{} killed at tick {} (hits {})", enemy.index, clock.tick, combat.stats.hits_given);
        }
    }
    // Forget windows that ended.
    let cur_name = ctl.player.cur.as_ref().map(|t| t.name.clone()).unwrap_or_default();
    combat.hits.retain(|(m, _, _)| *m == cur_name);

    // --- Soldiers' attacks → Raiden; the "attack coming" cue ---
    let mut incoming = Vec::new();
    let mut taken: Vec<(Entity, u32, Vec3)> = Vec::new();
    for (e, _enemy, mut brain, anim, tf) in &mut enemies {
        let s = &mut brain.0;
        if !s.alive() {
            continue;
        }
        let root = tf.to_matrix();
        for (a, motion) in s.active_attacks() {
            let Some(frame) = attack_frame(a.parts, root, anim) else { continue };
            let vol = volume(&a, frame);
            if a.no == 0 {
                if vol.contains(ppos + Vec3::Y) || vol.hits_capsule(pcap.0, pcap.1, pcap.2) {
                    incoming.push(s.body.pos);
                }
                continue;
            }
            let key = (motion.clone(), a.no, (a.start * 600.0) as u32);
            if s.hit_done.contains(&key) {
                continue;
            }
            if vol.hits_capsule(pcap.0, pcap.1, pcap.2) {
                s.hit_done.push(key);
                taken.push((e, a.no, s.body.pos));
            }
        }
        // The attack is coming from the swing's start too (the soldier is
        // in an attack action and near).
        if s.attacking() && s.body.pos.distance(ppos) < 4.0 && !incoming.contains(&s.body.pos) && s.motion.seconds() < 1.2 {
            incoming.push(s.body.pos);
        }
    }
    for (e, no, from) in taken {
        let rec = enemies.get(e).ok().and_then(|(_, _, b, _, _)| b.0.params.get(no).copied());
        let (damage, level) = rec.map_or((60, 10), |r| (r.ints[0].max(1), r.ints[3]));
        let (res, sounds) = ctl.on_enemy_hit(from, damage, level >= 14);
        for (_, name) in sounds {
            queue.post(name, crate::player::PLAYER_OBJECT, now);
        }
        let Ok((_, enemy, mut brain, _, _)) = enemies.get_mut(e) else { continue };
        match res {
            HitResult::Parried => {
                combat.stats.parries += 1;
                brain.0.parried(false);
                info!("parry at tick {}", clock.tick);
            }
            HitResult::PerfectParry => {
                combat.stats.perfect_parries += 1;
                brain.0.parried(true);
                info!("perfect parry at tick {}", clock.tick);
            }
            HitResult::Damaged => {
                combat.stats.hits_taken += 1;
                queue.post("em0010_se_machete_hit", enemy.object, now);
                info!("Raiden hit by soldier #{} attack {no} for {damage} (life {:.2}) at tick {}", enemy.index, ctl.life, clock.tick);
            }
            HitResult::Ignored => {}
        }
    }

    // --- Target: lock-on keeps it, else the nearest in range (towards the stick) ---
    let locking = input.pad.held(crate::input::action::LOCK_ON);
    let alive: Vec<(Entity, Vec3)> = enemies.iter().filter(|(_, _, b, _, _)| b.0.alive()).map(|(e, _, b, _, _)| (e, b.0.body.pos)).collect();
    let keep = combat.locked && locking && combat.target.is_some_and(|t| alive.iter().any(|(e, _)| *e == t));
    if !keep {
        let stick = input.pad.left;
        let cam = crate::player::controller::stick_world_dir(stick, status_cam_yaw(&status));
        combat.target = alive
            .iter()
            .filter(|(_, p)| p.distance(ppos) <= SEARCH_RANGE)
            .min_by(|(_, a), (_, b)| {
                let score = |p: &Vec3| {
                    let d = *p - ppos;
                    let ang = cam.map_or(0.0, |c| 1.0 - Vec3::new(d.x, 0.0, d.z).normalize_or_zero().dot(c));
                    d.length() * (1.0 + ang * 2.0)
                };
                score(a).total_cmp(&score(b))
            })
            .map(|(e, _)| *e);
        combat.locked = locking && combat.target.is_some();
    }
    let target_pos = combat.target.and_then(|t| alive.iter().find(|(e, _)| *e == t).map(|(_, p)| *p));

    // --- Blade Mode cuts through soldiers ---
    if let Some(physics) = physics.as_mut() {
        for cmd in &cuts.0 {
            if !matches!(ctl.act, Act::Blade) && status.blade.is_none() {
                // Sword swings outside Blade Mode damage soldiers, they don't cut them.
                continue;
            }
            for (e, mut enemy, mut brain, anim, tf) in &mut enemies {
                let s = &mut brain.0;
                if !s.alive() {
                    continue;
                }
                let lo = s.body.pos - Vec3::new(0.7, 0.0, 0.7);
                let hi = s.body.pos + Vec3::new(0.7, 1.9, 0.7);
                if !cmd.reaches((lo, hi)) {
                    continue;
                }
                let cuttable = s.stunned > 0.0 || (s.hp as f32) <= s.max_hp as f32 * CUT_HP_RATIO;
                if !cuttable {
                    // DEVIATION (inferred): a healthy soldier takes the cut as a heavy hit.
                    let dir = { let d = s.body.pos - ppos; d.x.atan2(d.z) };
                    s.take_hit(20, dir, true, false);
                    queue.post("core_se_slash_body", enemy.object, now);
                    continue;
                }
                // Bake the posed body, slice it, the halves become pieces.
                let root = tf.to_matrix();
                let drawn = s.drawn;
                let mesh = enemy.body.bake(&anim.world, |n| crate::enemy::soldier_mesh_visible(n, drawn));
                let model = enemy.body.cut_model(mesh.clone());
                let cap = crate::blade::pieces::piece_cap(&model, &mesh);
                let (scale, rot, pos) = root.to_scale_rotation_translation();
                let _ = scale;
                let Some((above, below)) = crate::blade::pieces::cut_mesh(&mesh, &cap, (pos, rot), &cmd.plane) else { continue };
                let vel = crate::blade::pieces::separation(cmd, (Vec3::ZERO, Vec3::ZERO));
                debug!("soldier #{} halves: {:?} / {:?} at {pos:.2?}", enemy.index, above.bounds(), below.bounds());
                for (half, v) in [(above, vel[0]), (below, vel[1])] {
                    crate::blade::pieces::spawn_piece(&mut commands, &mut meshes, physics, &model, half, cap.clone(), (pos, rot), v, false, 1);
                }
                if let Ok(mut v) = vis.get_mut(e) {
                    *v = Visibility::Hidden;
                }
                if let Some(w) = enemy.weapon.take() {
                    commands.entity(w).despawn();
                }
                // The spine: the plane through the torso (chest bone 0x003).
                let chest = anim.bone_world(0x003).map(|b| root.transform_point3(b.w_axis.truncate())).unwrap_or(pos + Vec3::Y * 1.3);
                if cmd.plane.distance(chest).abs() < 0.35 {
                    let tf = Transform::from_translation(chest - Vec3::Y * SPINE_SCALE * 0.5).with_rotation(rot).with_scale(Vec3::splat(SPINE_SCALE));
                    let sp = commands
                        .spawn((cut::Spine { position: chest, life: 600.0, grabbed: false }, tf, Visibility::Visible, crate::stage::StageEntity, DespawnOnExit(AppState::InGame), Name::new("spine")))
                        .id();
                    if let Some(m) = spine_model.as_ref() {
                        crate::render::spawn_model_draws(&mut commands, sp, &m.0, None, true);
                    }
                    queue.post("core_se_btl_datsu_target", enemy.object, now);
                    info!("soldier #{} cut, spine exposed at {chest:.2?} (tick {})", enemy.index, clock.tick);
                } else {
                    info!("soldier #{} cut at tick {}", enemy.index, clock.tick);
                }
                s.hp = 0;
                s.request(action::CUT);
                s.action = action::CUT;
                combat.stats.cuts += 1;
                stats.cut += 1;
                if let Some(a) = audio.as_ref() {
                    a.lock().set_position(enemy.object, chest);
                }
                queue.post("em0010_se_dmg_spark_death", enemy.object, now);
            }
        }
    }

    // --- Zandatsu: a spine in reach; the crush removes it ---
    let mut grab = None;
    for (e, sp) in &spines {
        if sp.position.distance(ppos) <= ZANDATSU_REACH && grab.is_none() {
            grab = Some((e, sp.position));
        }
    }
    if events.zandatsu_crush {
        if let Some((e, _)) = grab {
            commands.entity(e).despawn();
        }
        combat.stats.zandatsu += 1;
        info!("Zandatsu at tick {}", clock.tick);
    }
    for (e, sp) in &spines {
        if sp.life <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    // Next tick's input for Raiden.
    ctl.combat = crate::player::controller::CombatIn { target: target_pos, locked: combat.locked, incoming, zandatsu: grab.map(|g| g.1) };
}

/// The camera yaw Raiden's stick is relative to.
fn status_cam_yaw(_status: &PlayerStatus) -> f32 {
    _status.cam_yaw
}

/// Spines count down while exposed; in the Zandatsu the grabbed one hangs
/// from Raiden's left hand (fixed step).
fn spine_pose(
    mut spines: Query<(&mut cut::Spine, &mut Transform), Without<Player>>,
    player: Query<(&Controller, &Animator, &Transform), With<Player>>,
    time: Res<crate::blade::TimeScale>,
) {
    let hand = player.single().ok().and_then(|(ctl, anim, tf)| {
        (ctl.act == Act::Zandatsu).then(|| anim.bone_world(crate::player::controller::LEFT_HAND_BONE).map(|b| tf.to_matrix().transform_point3(b.w_axis.truncate())))?
    });
    for (mut s, mut t) in &mut spines {
        if !s.grabbed {
            s.life -= time.world.max(0.05);
        }
        match hand {
            Some(h) if s.grabbed || s.position.distance(h) <= ZANDATSU_REACH => {
                s.grabbed = true;
                t.translation = h - Vec3::Y * SPINE_SCALE * 0.5;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_distances() {
        let d = segment_distance2(Vec3::ZERO, Vec3::X, Vec3::new(0.5, 1.0, 0.0), Vec3::new(0.5, 2.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
        let d = segment_distance2(Vec3::ZERO, Vec3::X, Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0));
        assert!((d - 1.0).abs() < 1e-6);
    }

    /// Raiden's blade capsules (`pl0010_2100`): from 0.1 m to 0.5 / 0.8 /
    /// 1.5 m along the blade (+Z of bone 0x700), radius 0.5.
    #[test]
    fn blade_capsule() {
        let a = AttackSeq { start: 0.0, end: 1.0, no: 4, shape: 1, dir: 0, power: 0, parts: 1792, offset: Vec3::new(0.0, 0.0, 0.8), rot: Vec3::new(-std::f32::consts::FRAC_PI_2, 0.0, 0.0), size: Vec3::new(0.5, 0.7, 0.0) };
        match volume(&a, Mat4::IDENTITY) {
            Volume::Capsule { a, b, r } => {
                assert!((a - Vec3::new(0.0, 0.0, 0.1)).length() < 1e-5, "{a}");
                assert!((b - Vec3::new(0.0, 0.0, 0.8)).length() < 1e-5);
                assert_eq!(r, 0.5);
            }
            _ => panic!(),
        }
        // A soldier's "attack coming" box (`Em0010_2101`): 0..3 m up, 0..2.6 m ahead.
        let n = AttackSeq { start: 0.0, end: 1.0, no: 0, shape: 2, dir: 0, power: 29, parts: -1, offset: Vec3::new(0.0, 1.5, 1.3), rot: Vec3::ZERO, size: Vec3::new(1.5, 1.5, 1.3) };
        let v = volume(&n, Mat4::IDENTITY);
        assert!(v.contains(Vec3::new(0.0, 1.0, 2.0)));
        assert!(!v.contains(Vec3::new(0.0, 1.0, 3.0)));
    }
}
