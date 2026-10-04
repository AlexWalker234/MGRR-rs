//! Enemies (subsystem 13, `docs/enemies.md`): the phase's `EnemySet`
//! spawned as the exe places them, the cyborg soldier `Em0010` (R-00's
//! `em0142`) with its action machine (`em0010.rs`), its hit bodies, weapon and
//! sounds; battle between Raiden and them is `crate::combat`.
//!
//! Per tick (`GameSet::Objects`, after the player, before the cuts):
//! `enemy_tick` runs each soldier (sight, action, motion, capsule), poses its
//! skeleton and posts its sounds; `combat::resolve` then checks the attack
//! volumes both ways, parries, Blade Mode cuts and Zandatsu targets.

pub mod assets;
pub mod cut;
pub mod em0010;
pub mod set;

use crate::anim::Animator;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::stage::{StageEntity, StageInfo, Uploads};
use anyhow::{Context as ContextExt, Result};
use assets::{HitBody, SoldierBody, SoldierClass, WeaponAsset};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use em0010::Soldier;
use mgrr_anim::Skeleton;
use mgrr_formats::wta::TextureSet;
use set::{EnemySet, SetInfo};
use std::sync::Arc;

/// Sound game objects of enemies: `ENEMY_OBJECT_BASE + index`.
pub const ENEMY_OBJECT_BASE: mgrr_audio::GameObject = 200;
/// The soldier's right hand (`Em0010_drawBlade` `0x00B3A190` attaches the
/// weapon here) and the hip holder of the sheathed blade (`0x00B3A290`).
pub const HAND_BONE: i16 = 0x009;
pub const HIP_BONE: i16 = 0xA00;

/// An enemy on the stage.
#[derive(Component)]
pub struct Enemy {
    pub info: SetInfo,
    pub index: usize,
    pub object: mgrr_audio::GameObject,
    pub hit_bodies: Arc<Vec<HitBody>>,
    /// Draw entities with their WMB mesh names (mesh visibility switches).
    pub draws: Vec<(Entity, String, bool)>,
    pub weapon: Option<Entity>,
    pub weapon_poses: (Mat4, Mat4),
    pub body: Arc<cut::CutSource>,
}

/// The soldier's brain and body (`Em0010`).
#[derive(Component)]
pub struct SoldierBrain(pub Soldier);

/// A weapon held by an enemy.
#[derive(Component)]
pub struct EnemyWeapon;

/// Counters for logs and captures.
#[derive(Resource, Debug, Default, Clone)]
pub struct EnemyStats {
    pub spawned: usize,
    pub alive: usize,
    pub killed: usize,
    pub cut: usize,
}

/// The enemies the BGM director sees (`0x00C27930` nearest enemy,
/// `0x00C3CB10` in combat), `None` = no enemies on the stage.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct EnemyPresence(pub Option<mgrr_audio::bgm::EnemyInfo>);

/// The Zandatsu spine (`et0501`: vertebrae `naizou_*`, glow `blue_*`), drawn
/// in its bind pose (DEVIATION: its motions `et0501_000x` are not played).
#[derive(Resource, Clone)]
pub struct SpineModel(pub crate::render::model::GameModel);

/// The shared attack cooldown of the soldiers (`0x00C27260` arms it, in
/// seconds × 60; `0x00C15850` tests it): one attack starts at a time.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct AttackCooldown(pub f32);

pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyStats>()
            .init_resource::<EnemyPresence>()
            .init_resource::<AttackCooldown>()
            .add_systems(
                FixedUpdate,
                enemy_tick
                    .in_set(GameSet::Objects)
                    .after(crate::player::player_tick)
                    .before(crate::combat::resolve)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, pose_weapons.in_set(GameSet::Motion).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut s: ResMut<EnemyStats>, mut p: ResMut<EnemyPresence>, mut c: ResMut<AttackCooldown>| {
                *s = EnemyStats::default();
                *p = EnemyPresence::default();
                *c = AttackCooldown::default();
            });
    }
}

/// Which corps to place: `--enemies` (`corps[,corps..]`, `none`), else the
/// sub-phase's `EnemyRequest`.
fn corps_to_spawn(cli: &crate::cli::Cli, sub_bxm: Option<&[u8]>, subphase: &str) -> Vec<usize> {
    match cli.enemies.as_deref() {
        Some("none") => Vec::new(),
        Some(list) => list.split(',').filter_map(|s| s.trim().parse().ok()).collect(),
        None => sub_bxm.and_then(|b| set::enemy_request(b, subphase)).into_iter().collect(),
    }
}

/// Loads the phase's enemy set and spawns the requested corps (soldiers of
/// the `Em0010` family; other enemy types are listed and skipped).
#[allow(clippy::too_many_arguments)]
pub fn spawn_enemies(
    commands: &mut Commands,
    up: &mut Uploads,
    vfs: &GameVfs,
    stage: &StageInfo,
    cli: &crate::cli::Cli,
    inv_bind: &mut Assets<SkinnedMeshInverseBindposes>,
    fx: &mut crate::fx::Effects,
) -> Result<usize> {
    let Some(phase) = stage.desc.phase.as_deref() else { return Ok(0) };
    let dat_path = format!("ph{}/{phase}.dat", &phase[1..2]);
    let bytes = vfs.read(&dat_path).with_context(|| format!("loading {dat_path}"))?;
    let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
    let Some(set_bytes) = dat.get(&format!("{phase}_EnemySet.bxm")) else { return Ok(0) };
    let set = EnemySet::parse(set_bytes)?;
    let sub = stage.desc.subphase.as_deref().unwrap_or("start");
    let corps = corps_to_spawn(cli, dat.get(&format!("{phase}_sub.bxm")), sub);
    let members: Vec<SetInfo> = corps.iter().flat_map(|&c| set.members(c, set::NORMAL)).collect();
    info!("enemy set {phase}: corps {corps:?} on Normal → {:?}", members.iter().map(|m| (m.object_name(), m.set_rtn, m.set_type)).collect::<Vec<_>>());
    if members.is_empty() {
        return Ok(0);
    }
    let class = Arc::new(SoldierClass::load(vfs)?);
    let params = Arc::new(class.params.clone());
    // The class's effect pack (`em0010.eff` in em0012.dat).
    if let Err(e) = fx.lib.add_dat(vfs, "em/em0012.dat") {
        warn!("enemy effects: {e:#}");
    }
    let mut bodies: std::collections::HashMap<u32, Arc<SoldierBody>> = std::collections::HashMap::new();
    let mut weapons: std::collections::HashMap<u32, Arc<WeaponAsset>> = std::collections::HashMap::new();
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    // The Zandatsu spine model (`0x00B88B90` creates `et0501`).
    let spine_files = mgrr_vfs::object::ObjectFiles::load(vfs, "et/et0501.dat");
    match spine_files.as_ref().map_err(|e| anyhow::anyhow!("{e:#}")).and_then(|f| f.model().map_err(anyhow::Error::from)) {
        Ok((wmb, tex)) => {
            let mut sets: Vec<&TextureSet> = vec![&tex];
            sets.extend(shared_set.as_ref());
            let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), "et0501", &wmb, &sets, false);
            commands.insert_resource(SpineModel(model));
        }
        Err(e) => warn!("spine model et0501: {e:#}"),
    }
    let mut n = 0;
    for (i, info) in members.iter().enumerate() {
        if !matches!(info.id, 0x20010 | 0x20140 | 0x20142 | 0x20144) {
            warn!("enemy {} (corps {} group {}): type not implemented yet", info.object_name(), info.corps, info.group);
            continue;
        }
        let body = match bodies.get(&info.id) {
            Some(b) => b.clone(),
            None => {
                let b = Arc::new(SoldierBody::load(vfs, info.id)?);
                bodies.insert(info.id, b.clone());
                b
            }
        };
        let lib = class.motion_lib(Skeleton::from_wmb(&body.wmb))?;
        let soldier = Soldier::new(lib, params.clone(), info, 0x5EED_0000 + i as u64 * 7919);
        let weapon_id = match soldier.weapons[0] {
            1 => Some(0x30030),
            2 => Some(0x30040),
            3 => Some(0x31003),
            _ => None,
        };
        let weapon = match weapon_id {
            Some(id) => match weapons.get(&id) {
                Some(w) => Some(w.clone()),
                None => match WeaponAsset::load(vfs, id) {
                    Ok(w) => {
                        let w = Arc::new(w);
                        weapons.insert(id, w.clone());
                        Some(w)
                    }
                    Err(e) => {
                        warn!("{e:#}");
                        None
                    }
                },
            },
            None => None,
        };
        spawn_soldier(commands, up, stage, &body, soldier, weapon.as_deref(), info, i, shared_set.as_ref(), inv_bind)?;
        n += 1;
    }
    commands.insert_resource(EnemyStats { spawned: n, alive: n, ..default() });
    Ok(n)
}

/// Mesh visibility of a soldier body (`Em0010` startup and the weapon
/// functions): the blade in the hand shows the gripping hands (`hand_mac`,
/// `0x00B3A190`), no rifle grips (`hand_gun`) / spare grip (`hand_mac2`), no
/// double scabbards (`saya_Double`, hidden unless weapon type 6), no rifle
/// attachments; `*_DEC` are the cut-section decals of severed limbs.
pub fn soldier_mesh_visible(name: &str, drawn: bool) -> bool {
    if name.contains("_DEC") || name.contains("saya_Double") || name.contains("rifle_ATT") {
        return false;
    }
    if name.contains("hand_mac2") {
        return false;
    }
    if name.contains("hand_mac") {
        return drawn;
    }
    if name.contains("hand_gun") {
        return !drawn;
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn spawn_soldier(
    commands: &mut Commands,
    up: &mut Uploads,
    stage: &StageInfo,
    body: &SoldierBody,
    soldier: Soldier,
    weapon: Option<&WeaponAsset>,
    info: &SetInfo,
    index: usize,
    shared: Option<&TextureSet>,
    inv_bind: &mut Assets<SkinnedMeshInverseBindposes>,
) -> Result<()> {
    let (wmb, tex) = body.files.model()?;
    let mut sets: Vec<&TextureSet> = vec![&tex];
    sets.extend(shared);
    // DEVIATION (inferred): characters' light category (the player's).
    let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &body.name, &wmb, &sets, true);
    let transform = Transform::from_translation(info.trans).with_rotation(Quat::from_rotation_y(info.rotation));
    let root = commands
        .spawn((transform, Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("{} #{index}", body.name))))
        .id();
    let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
    let mut animator = Animator::controlled(Skeleton::from_wmb(&wmb));
    animator.joints = joints.clone();
    let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
    let mut draws = Vec::new();
    for d in &model.draws {
        let name = model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default();
        let visible = d.visible && soldier_mesh_visible(&name, soldier.drawn);
        let mut e = commands.spawn((
            Mesh3d(d.mesh.clone()),
            MeshMaterial3d(model.materials[d.material].clone()),
            Transform::IDENTITY,
            if visible { Visibility::Inherited } else { Visibility::Hidden },
            ChildOf(root),
            bevy::camera::visibility::NoFrustumCulling,
        ));
        if d.skinned {
            e.insert(skin.clone());
        }
        draws.push((e.id(), name, d.visible));
    }
    let cut_source = Arc::new(cut::CutSource::new(&wmb, &model, body.name.clone()));
    let mut weapon_entity = None;
    let mut poses = (Mat4::IDENTITY, Mat4::IDENTITY);
    if let Some(w) = weapon {
        let (wwmb, wtex) = w.files.model()?;
        let mut wsets: Vec<&TextureSet> = vec![&wtex];
        wsets.extend(shared);
        let wmodel = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &w.name, &wwmb, &wsets, false);
        let e = commands
            .spawn((EnemyWeapon, Transform::IDENTITY, Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("{} of #{index}", w.name))))
            .id();
        crate::render::spawn_model_draws(commands, e, &wmodel, None, true);
        weapon_entity = Some(e);
        poses = (w.sheathed, w.drawn);
    }
    commands.entity(root).insert((
        Enemy {
            info: info.clone(),
            index,
            object: ENEMY_OBJECT_BASE + index as mgrr_audio::GameObject,
            hit_bodies: Arc::new(body.hit_bodies.clone()),
            draws,
            weapon: weapon_entity,
            weapon_poses: poses,
            body: cut_source,
        },
        SoldierBrain(soldier),
        animator,
    ));
    info!("spawned {} #{index} at {:.2?} yaw {:.2} (SetRtn {}, SetType {}, SetFlag {:#x})", body.name, info.trans, info.rotation, info.set_rtn, info.set_type, info.set_flag);
    Ok(())
}

/// Fixed step: every soldier's tick (`Em0010` update `0x00B60310` →
/// `0x00B5F290`), skeleton pose, transform, sounds; the BGM director's view
/// of the enemies.
#[allow(clippy::too_many_arguments)]
pub fn enemy_tick(
    clock: Res<GameClock>,
    status: Res<crate::player::PlayerStatus>,
    combat: Res<crate::combat::Combat>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    time: Res<crate::blade::TimeScale>,
    mut cooldown: ResMut<AttackCooldown>,
    mut q: Query<(Entity, &mut Enemy, &mut SoldierBrain, &mut Animator, &mut Transform)>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    mut presence: ResMut<EnemyPresence>,
    mut stats: ResMut<EnemyStats>,
    mut commands: Commands,
) {
    let empty = crate::collision::CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let dt = time.world;
    if cooldown.0 > 0.0 {
        cooldown.0 -= dt;
    }
    // Who holds the attack: the soldiers attacking now.
    let attackers: Vec<(Entity, f32)> = q
        .iter()
        .filter(|(_, _, b, _, _)| b.0.attacking() || b.0.action == em0010::action::JUMP_SLASH)
        .map(|(e, _, b, _, _)| (e, b.0.body.pos.distance_squared(status.position)))
        .collect();
    let now = clock.seconds();
    let mut nearest = f32::MAX;
    let mut nearest_combat = f32::MAX;
    let mut alive = 0;
    // Separation: other bodies (capsules) this tick.
    let positions: Vec<(Entity, Vec3, bool)> = q.iter().map(|(e, _, b, _, _)| (e, b.0.body.pos, b.0.alive())).collect();
    for (e, mut enemy, mut brain, mut anim, mut t) in &mut q {
        let s = &mut brain.0;
        let target = if status.active {
            let to = status.position - s.body.pos;
            let d2 = to.length_squared();
            let rel = wrap(to.x.atan2(to.z) - s.yaw);
            em0010::TargetInfo {
                present: true,
                pos: status.position,
                dist2: d2,
                hdist2: to.x * to.x + to.z * to.z,
                dy: to.y,
                rel_yaw: rel,
                abs_rel_yaw: rel.abs(),
                attacking_me: combat.player_attacking && {
                    let back = s.body.pos - status.position;
                    let fwd = Vec3::new(status.yaw.sin(), 0.0, status.yaw.cos());
                    back.length() < 4.0 && back.normalize_or_zero().dot(fwd) > 0.5
                },
            }
        } else {
            em0010::TargetInfo::default()
        };
        let other_attacking = attackers.iter().any(|&(o, _)| o != e);
        let input = em0010::TickIn { target, other_attacking, global_cooldown: cooldown.0, world, time: dt };
        let out = s.tick(&input);
        if let Some(sec) = out.arm_cooldown {
            cooldown.0 = sec * 60.0;
        }
        // Push apart from Raiden and the other soldiers (the Havok proxies
        // collide; *inferred* as a horizontal separation of the capsules).
        if s.alive() {
            let mut push = Vec3::ZERO;
            if status.active {
                let d = Vec3::new(s.body.pos.x - status.position.x, 0.0, s.body.pos.z - status.position.z);
                let min = em0010::CAPSULE.radius + crate::player::physics::RADIUS;
                if d.length() < min && d.length() > 1e-4 {
                    push += d.normalize() * (min - d.length());
                }
            }
            for &(o, p, a) in &positions {
                if o == e || !a {
                    continue;
                }
                let d = Vec3::new(s.body.pos.x - p.x, 0.0, s.body.pos.z - p.z);
                let min = em0010::CAPSULE.radius * 2.0;
                if d.length() < min && d.length() > 1e-4 {
                    push += d.normalize() * (min - d.length()) * 0.5;
                }
            }
            if push != Vec3::ZERO {
                crate::player::physics::move_shape(world, &em0010::CAPSULE, &mut s.body, push, 1.0 / 60.0, em0010::GRAVITY);
            }
        }
        // Pose.
        let a = &mut *anim;
        s.motion.pose(&a.skeleton, &mut a.pose);
        a.set_pose();
        *t = Transform::from_translation(s.body.pos).with_rotation(Quat::from_rotation_y(s.yaw));
        // Sounds at the soldier's chest.
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(enemy.object, s.body.pos + Vec3::Y * 1.2);
        }
        for (frac, name) in out.sounds {
            queue.post(name, enemy.object, now + frac / GameClock::HZ);
        }
        if out.remove {
            stats.killed += 1;
            commands.entity(e).despawn();
            if let Some(w) = enemy.weapon.take() {
                commands.entity(w).despawn();
            }
            continue;
        }
        if s.alive() {
            alive += 1;
            let d = s.body.pos.distance(status.position);
            nearest = nearest.min(d);
            if s.caution == em0010::Caution::Battle {
                nearest_combat = nearest_combat.min(d);
            }
        }
    }
    stats.alive = alive;
    presence.0 = (alive > 0).then_some(mgrr_audio::bgm::EnemyInfo { nearest, combat: (nearest_combat < f32::MAX).then_some(nearest_combat) });
    // `MGRR_ENEMY_LOG=1`: every soldier twice a second.
    if clock.tick.is_multiple_of(30) && std::env::var_os("MGRR_ENEMY_LOG").is_some() {
        for (_, enemy, brain, _, _) in &q {
            let s = &brain.0;
            info!(
                "t {:.2} soldier #{} action {:#x}/{} motion {} pos {:.2?} yaw {:.2} hp {}/{} caution {:?} dist {:.1}",
                now,
                enemy.index,
                s.action,
                s.step,
                s.motion.name(),
                s.body.pos,
                s.yaw,
                s.hp,
                s.max_hp,
                s.caution,
                s.body.pos.distance(status.position)
            );
        }
        info!("t {:.2} raiden {} pos {:.2?} yaw {:.2} cam {:.2} life {:.2}", now, status.state, status.position, status.yaw, status.cam_yaw, status.life);
    }
}

fn wrap(a: f32) -> f32 {
    let mut a = a % std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// Fixed step (after the poses): the weapon in the hand (bone 9 with the
/// weapon's `_0001` pose) or in the hip holder (bone `0xA00`, `_0000`).
fn pose_weapons(enemies: Query<(&Enemy, &SoldierBrain, &Animator, &Transform)>, mut weapons: Query<&mut Transform, (With<EnemyWeapon>, Without<Enemy>)>) {
    for (enemy, brain, anim, t) in &enemies {
        let Some(w) = enemy.weapon else { continue };
        let Ok(mut wt) = weapons.get_mut(w) else { continue };
        let (bone, pose) = if brain.0.drawn { (HAND_BONE, enemy.weapon_poses.1) } else { (HIP_BONE, enemy.weapon_poses.0) };
        let Some(b) = anim.bone_world(bone) else { continue };
        *wt = Transform::from_matrix(t.to_matrix() * b * pose);
    }
}
