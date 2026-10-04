//! Raiden: `pl/pl0100.dat` (body, skinned), motions from `pl/pl0010.dat`
//! (the `--anim` script), the sword `pl/pl0102.dat` held by bone `0x700`
//! (also `PartsNo` 1792 of the attack hit volumes, blade along +Z).
//! DEVIATION: no player controller yet (subsystem 11).

use crate::anim::{AnimClock, Animator};
use crate::game::{AppState, GameSet, GameVfs};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::render::spawn_model_draws;
use crate::stage::{StageEntity, StageInfo, Uploads};
use anyhow::{Context as ContextExt, Result};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use mgrr_formats::wta::TextureSet;
use mgrr_vfs::object::ObjectFiles;

/// Raiden's body.
pub const BODY: &str = "pl/pl0100.dat";
/// His sword.
pub const SWORD: &str = "pl/pl0102.dat";
/// The bone holding the sword: right-hand helper 0x700.
pub const SWORD_BONE: i16 = 0x700;
/// Blade segment of pl0102 used for the trail (grip at the origin, tip bone
/// 0x001 at (0, 0.019, 0.938)).
pub const BLADE_BASE: Vec3 = Vec3::new(0.0, 0.004, 0.16);
pub const BLADE_TIP: Vec3 = Vec3::new(0.0, 0.019, 0.938);
/// Sound game object of the player (`mgrr-audio`).
pub const PLAYER_OBJECT: mgrr_audio::GameObject = 1;

#[derive(Component)]
pub struct Player;

#[derive(Component)]
pub struct Sword {
    /// Blade base / tip in world space after this tick.
    pub base: Vec3,
    pub tip: Vec3,
}

/// Spawns Raiden (+ sword) at the stage's player start.
pub fn spawn_player(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo, cli: &crate::cli::Cli, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>) -> Result<Entity> {
    let files = ObjectFiles::load(vfs, BODY).with_context(|| format!("loading {BODY}"))?;
    let (wmb, tex) = files.model()?;
    let motions = vfs.read(&cli.anim_dat).with_context(|| format!("loading {}", cli.anim_dat))?;
    let mut animator = Animator::load(&motions, &wmb, &cli.motion_script()?, cli.fade)?;
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    let mut sets: Vec<&TextureSet> = vec![&tex];
    sets.extend(shared_set.iter());
    let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), "pl0100", &wmb, &sets, true);
    info!("{BODY}: {} draws, {} triangles, {} bones", model.draws.len(), model.triangles(), model.bones);

    let root = commands
        .spawn((
            Player,
            Transform::from_matrix(stage.start_transform()),
            Visibility::Visible,
            StageEntity,
            DespawnOnExit(AppState::InGame),
            Name::new("Raiden"),
        ))
        .id();
    // Joints: the bones, then the object joint (render::model).
    let joints: Vec<Entity> = (0..=wmb.bones.len())
        .map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id())
        .collect();
    animator.joints = joints.clone();
    animator.advance_to(0.0);
    let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
    spawn_model_draws(commands, root, &model, Some(&skin), true);
    commands.entity(root).insert((animator, AnimClock::default(), crate::anim::MotionSounds { object: PLAYER_OBJECT }));

    if !cli.no_sword {
        let files = ObjectFiles::load(vfs, SWORD).with_context(|| format!("loading {SWORD}"))?;
        let (wmb, tex) = files.model()?;
        let mut sets: Vec<&TextureSet> = vec![&tex];
        sets.extend(shared_set.iter());
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), "pl0102", &wmb, &sets, false);
        let sword = commands
            .spawn((
                Sword { base: Vec3::ZERO, tip: Vec3::ZERO },
                Transform::IDENTITY,
                Visibility::Visible,
                StageEntity,
                DespawnOnExit(AppState::InGame),
                Name::new("sword pl0102"),
            ))
            .id();
        spawn_model_draws(commands, sword, &model, None, true);
    }
    Ok(root)
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, attach_sword.in_set(GameSet::Motion).after(crate::anim::animate).run_if(in_state(AppState::InGame)));
    }
}

/// The sword follows bone 0x700 of the posed skeleton (before the effects
/// step samples the blade for the trail).
fn attach_sword(stage: Option<Res<StageInfo>>, player: Query<&Animator, With<Player>>, mut swords: Query<(&mut Sword, &mut Transform)>) {
    let (Some(stage), Ok(anim)) = (stage, player.single()) else { return };
    let Some(bone) = anim.bone_world(SWORD_BONE) else { return };
    let m = stage.start_transform() * bone;
    for (mut s, mut t) in &mut swords {
        *t = Transform::from_matrix(m);
        s.base = m.transform_point3(BLADE_BASE);
        s.tip = m.transform_point3(BLADE_TIP);
    }
}
