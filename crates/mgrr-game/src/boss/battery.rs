//! RAY's attached cRayBattery guns (wp0200/wp0201).
//! Native 00B74510/00B74690/00B75180/00B74870: wait/reload, open,
//! fire, close. 60 rounds; reload one per 10 frames; normal shots every
//! 6..8 frames, 1..1.5 m/frame, range 200, drag .998. The run's forced
//! sweep shoots every 2 frames at 1.5..2 m/frame. Parent action enable
//! flags and sweep aim are approximated here; animation/muzzles are data.
use bevy::prelude::*;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use crate::anim::Animator;
use crate::enemy::{Enemy, brain::Brain, em0010::ShotKind, gun};
use crate::game::{AppState, GameClock, GameVfs};
use crate::player::motion::{MotionLib, MotionPlayer, Track};
use crate::render::{d3d::Category, model::{upload_model, inverse_bindposes}};
use crate::stage::{StageEntity, StageInfo, Uploads};
use mgrr_anim::Skeleton;
use mgrr_vfs::object::ObjectFiles;

#[derive(Component)]
pub struct Battery {
    pack: Option<mgrr_fx::PackId>,
    roof: bool,
    bone: i16,
    cut_bit: u16,
    region: u32,
    prefix: &'static str,
    variant: u32,
    lib: MotionLib,
    player: MotionPlayer,
    state: u8,
    wait: f32,
    shot: f32,
    reload: f32,
    ammo: u32,
    barrel: u32,
    yaw: f32,
    pitch: f32,
}

impl Battery {
    fn play(&mut self, state: u8) {
        self.state = state;
        let unit = self.variant + [6, 7, 8, 9][state as usize];
        let Some(u) = self.lib.map.get(unit).cloned() else { return };
        let Some(motion) = self.lib.motion(&u.motion) else { return };
        let seq = self.lib.seq(&u.motion);
        self.player.play(Track { name: u.motion, motion, seq, frame: 0.0,
            looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: false }, 0.0);
    }
}

pub fn spawn(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo,
    inv_bind: &mut Assets<SkinnedMeshInverseBindposes>, fx: &mut crate::fx::Effects) {
    let ray_files = ObjectFiles::load(vfs, "em/em0200.dat").ok();
    let textures = ray_files.as_ref().and_then(|f| f.model().ok().map(|(_, t)| t));
    for (name, attachments) in [
        ("wp0200", [(0x111, 0x2, 0x13), (0x110, 0x4, 0x14)]),
        ("wp0201", [(0x112, 0x20, 0x17), (0x113, 0x80, 0x19)]),
    ] {
        let Ok(files) = ObjectFiles::load(vfs, &format!("wp/{name}.dat")) else { continue };
        let Ok((wmb, tex)) = files.model() else { continue };
        let pack = fx.lib.add_dat(vfs, &format!("wp/{name}.dat")).ok().flatten();
        let mut sets = vec![&tex];
        sets.extend(textures.iter());
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Enemy), name, &wmb, &sets, true);
        for roof in [false, true] {
            for (side, &(bone, cut_bit, region)) in attachments.iter().enumerate() {
                let skeleton = Skeleton::from_wmb(&wmb);
                let Ok(lib) = MotionLib::load(files.dat.clone(), name, skeleton.clone()) else { continue };
                let root = commands.spawn((Transform::IDENTITY, Visibility::Hidden,
                    StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("RAY battery {name} {bone:x}")))).id();
                let joints: Vec<_> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(),
                    StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
                let mut anim = Animator::controlled(skeleton);
                anim.joints = joints.clone();
                let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
                crate::render::spawn_model_draws(commands, root, &model, Some(&skin));
                let mut battery = Battery { pack, roof, bone, cut_bit, region, prefix: name,
                    variant: if side == 1 { 9 } else { 0 }, lib, player: MotionPlayer::default(),
                    state: 0, wait: 0.0, shot: 0.0, reload: 10.0, ammo: 60, barrel: 0, yaw: 0.0, pitch: 0.0 };
                battery.play(0);
                commands.entity(root).insert((anim, battery));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut commands: Commands,
    battle: Res<super::BossBattle>, time: Res<crate::blade::TimeScale>, clock: Res<GameClock>,
    player: Res<crate::player::PlayerStatus>,
    owners: Query<(&Enemy, &Brain)>,
    player_pose: Query<(&Animator, &Transform), With<crate::player::Player>>,
    mut batteries: Query<(&mut Battery, &mut Animator, &mut Transform, &mut Visibility), Without<crate::player::Player>>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    mut stats: ResMut<gun::GunStats>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
) {
    for (mut b, mut anim, mut tf, mut vis) in &mut batteries {
        let owner = if b.roof { battle.ray02 } else { battle.ray01 };
        let Some((enemy, brain)) = owner.and_then(|e| owners.get(e).ok()) else { continue };
        let Some(r) = brain.ray() else { continue };
        // 00B01004..00B011B3 forces the right arm battery during the
        // approach (steps 0x10..0x15), replenishing its ammo each frame.
        let approach = battle.stage == super::Stage::Qte1 && b.bone == 0x111
            && (16..=21).contains(&r.step);
        let arm_gone = match b.bone {
            0x111 => r.hidden.contains(&"right_arm"),
            0x110 => r.hidden.contains(&"left_arm"),
            _ => false,
        };
        let visible = enemy.active && r.alive() && r.cut_parts & b.cut_bit == 0
            && !arm_gone && !r.hidden.contains(&"")
            && !(battle.stage == super::Stage::PartQte && r.cut_region == b.region);
        *vis = if visible { Visibility::Visible } else { Visibility::Hidden };
        if !visible { continue }
        let Some(root) = r.bone_world(b.bone) else { continue };
        *tf = Transform::from_matrix(root);
        let target = if approach {
            player_pose.iter().next().and_then(|(a, t)| a.bone_world(0)
                .map(|m| t.to_matrix().transform_point3(m.w_axis.truncate())))
                .unwrap_or(player.position + Vec3::Y * 0.8)
        } else { player.position + Vec3::Y * 0.8 };
        let local = root.inverse().transform_point3(target);
        let desired_yaw = local.x.atan2(local.z);
        let desired_pitch = (-local.y).atan2(Vec2::new(local.x, local.z).length()).clamp(-1.0472, 1.0472);
        let dt = time.world;
        let wrap = |v: f32| (v + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        b.yaw += (wrap(desired_yaw - b.yaw) * 0.1).clamp(-0.08726646, 0.08726646) * dt;
        b.pitch += ((desired_pitch - b.pitch) * 0.1).clamp(-0.08726646, 0.08726646) * dt;
        let enabled = approach || (player.active && !r.weak && !r.scripted()
            && matches!(battle.stage, super::Stage::Fight1 | super::Stage::Roof)
            && local.length() < 200.0 && local.length() > 5.0);
        if approach { b.ammo = 60; b.wait = 60.0; }
        let running = r.run;
        match b.state {
            0 => {
                b.wait += dt;
                b.reload -= dt;
                if b.reload <= 0.0 { b.ammo = (b.ammo + 1).min(60); b.reload += 10.0; }
                if enabled && b.wait >= 60.0 && b.ammo == 60 { b.play(1); }
            }
            1 if b.player.finished() => { b.play(2); b.shot = 0.0; }
            2 if !enabled || b.ammo == 0 => { b.play(3); }
            3 if b.player.finished() => { b.wait = 0.0; b.play(0); }
            _ => {}
        }
        let b = &mut *b;
        b.player.step(dt * if b.state == 1 { 2.0 } else { 1.0 }, &mut Vec::new());
        let anim = &mut *anim;
        b.player.pose(&anim.skeleton, &mut anim.pose);
        if let Some(i) = anim.skeleton.index_of(0) { anim.pose.bones[i].rotation *= Quat::from_rotation_y(b.yaw); }
        if let Some(i) = anim.skeleton.index_of(1) { anim.pose.bones[i].rotation *= Quat::from_rotation_x(b.pitch); }
        anim.set_pose();
        b.shot -= dt;
        if b.state != 2 || !enabled || b.shot > 0.0 { continue }
        let muzzle_id = 0x800 + (b.barrel % if b.prefix == "wp0200" { 4 } else { 2 }) as i16;
        let Some(muzzle) = anim.bone_world(muzzle_id).map(|m| root * m) else { continue };
        let from = muzzle.w_axis.truncate();
        let direction = muzzle.z_axis.truncate().normalize_or(Vec3::Z);
        if !approach && direction.dot((target - from).normalize_or(direction)) < 15.0_f32.to_radians().cos() { continue }
        b.barrel += 1;
        b.ammo -= 1;
        // Deterministic small variation within the native cadence/speed ranges.
        let variation = ((b.barrel * 17 + b.bone as u32) % 11) as f32 / 10.0;
        b.shot = if running { 2.0 } else { 6.0 + variation * 2.0 };
        let speed = if running { 1.5 } else { 1.0 } + variation * 0.5;
        let damage = crate::enemy::assets::param_damage(&r.params, 0x11, r.difficulty).unwrap_or(15);
        let object = gun::PROJECTILE_OBJECT_BASE + (stats.fired % 16) as mgrr_audio::GameObject;
        commands.spawn((gun::Projectile { kind: ShotKind::Rifle, pos: from, vel: direction * speed,
            fwd: direction, speed, age: 0.0, life: 200.0 / speed, damage, from, object, owner: None },
            StageEntity, DespawnOnExit(AppState::InGame), Name::new("RAY battery round")));
        stats.fired += 1;
        queue.post("em0200_se_atk_armgun_fire", object, clock.seconds());
        if let Some(fx) = fx.as_deref_mut() {
            if let Some(pack) = b.pack {
                fx.spawn(pack, if b.prefix == "wp0200" { 1 } else { 0 }, muzzle);
            }
        }
        if b.barrel % 20 == 1 { info!("RAY battery {} bone {:x}: shot {}, run {}, approach {} at tick {}", b.prefix, b.bone, b.barrel, running, approach, clock.tick); }
    }
}
