//! Raiden as the game puts him together for the current phase
//! (`mgrr_stage::costume`, `docs/re/player.md`): the costume's body (skinned,
//! motions from `pl/pl0010.dat`, the `--anim` script), its parts — hair,
//! visor, sheath, face — connected bone to bone (`mgrr_anim::attach`), hair
//! textures from the wig object, and the blade held by bone `0x700` (also
//! `PartsNo` 1792 of the attack hit volumes, blade along +Z).
//!
//! R-00 (`pa10`) is the prologue: costume 14, the MGS4-style Standard Body
//! `pl0100` with hair `pl0101`, visor `pl0104`, sheath `pl0103` on the hip
//! helper `0x711` and face `pl0106`; other phases use the saved costume
//! (a new game: the Custom Body `pl1010`). `--costume N` overrides it.
//!
//! Without `--anim` Raiden is played: `controller.rs` (states, motions,
//! input), `motion.rs` (animation map, sequences, root motion),
//! `physics.rs` (the character capsule). The blade is in the hand while
//! drawn and in the sheath (`pl0103` bone `0x700`) otherwise. See
//! `docs/player.md`.

pub mod arc_path;
pub mod attack_collision;
pub mod blade;
pub mod qte_mash_event;
pub mod combo;
pub mod controller;
pub mod damage;
pub mod effect_zones;
pub mod energy;
pub mod player_manager;
pub mod et0006;
pub mod et000d;
pub mod event_aim;
pub mod freerun;
pub mod gates_b86;
pub mod raiden_calls;
pub mod knock_air;
pub mod foot_fx;
pub mod fx;
pub mod glow;
pub mod hand_ik;
pub mod helpers_b7a;
pub mod helpers_b7c;
pub mod id_tables;
pub mod lock_part;
pub mod motion;
pub mod anim_map_query;
pub mod physics;
pub mod raiden_gates;
pub mod spine_aim;
pub mod state_ids;
pub mod state_slots;
pub mod raiden_helpers_85c;
pub mod parkour_enters;
pub mod parkour_executes;
pub mod overcome_executes;
pub mod blade_aim;
pub mod blade_hold;
pub mod blade_states;
pub mod zangeki_root;
pub mod context_buffer;
pub mod thrown_weapon;
pub mod parkour_narrow;
pub mod parkour_posts;
pub mod raiden_action_inputs;
pub mod raiden_main_update;
pub mod raiden_qte_inputs;
pub mod raiden_bm_helpers;
pub mod vr_wall_check;
pub mod aerial_attack_5e;
pub mod raiden_speed;
pub mod light_opener;
pub mod raiden_bm_inputs;
pub mod raiden_inputs;
pub mod raiden_resets;
pub mod raiden_rows_b10;
pub mod raiden_b13;
pub mod raiden_body_states;
pub mod raiden_high_jump;
pub mod raiden_short_cliff;
pub mod raiden_dash_execute;
pub mod engine_helpers_b13;
pub mod raiden_pad;
pub mod raiden_action_work;
pub mod target_mgr;
pub mod raiden_small_slots;
pub mod raiden_state_factory;
pub mod state_slots_b;
pub mod zangeki_bbc;
pub mod sai_update;
pub mod sai_weapon;
pub mod overcome_bridge;
pub mod qte_start;
pub mod zangeki_cut_execute;
pub mod zangeki_context;
pub mod pl_pre_post;
pub mod zangeki_helpers;
pub mod zangeki_tick;
pub mod zangeki_ctx_fields;
pub mod event_qte_exec;
pub mod event_qte_plan;
pub mod event_qte_state;
pub mod event_qte_setups;
pub mod zangeki_event_rows;
pub mod state_slot6;
pub mod target_mgr_wire;
pub mod targeting;
pub mod vitals;
pub mod warning;
pub mod weapons_targeting;
// Tested pure ports (0x00BE86F0..0x00BEA700); the controller has no
// neutral-reset / fade / parry-list call sites yet.
pub mod neutral_reset;
pub mod parry_targets;
pub mod weapon_fades;
pub mod pl0000_frame;
pub mod carried_object;
pub mod freerun_params;
pub mod state_machine;
pub mod zangeki_writers;

use crate::anim::{AnimClock, Animator};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model, GameModel};
use crate::render::spawn_model_draws;
use crate::stage::{StageEntity, StageInfo, Uploads};
use anyhow::{Context as ContextExt, Result};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use mgrr_anim::{AttachedPart, Skeleton};
use mgrr_formats::wta::TextureSet;
use mgrr_stage::costume::{self, Loadout, SaveLoadout};
use mgrr_vfs::object::ObjectFiles;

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

/// The blade object's own bones when its model is skinned (`pl0102`: the
/// pommel tassel, bones 0xA01..0xA06, moved by its cloth
/// `pl0102_0_0_clp.bxm` like the parts' cloth moves theirs).
#[derive(Component)]
pub struct SwordBones {
    pub part: AttachedPart,
    /// Joint entities: the blade's bones, then the object joint.
    pub joints: Vec<Entity>,
    /// Blade model-space bone matrices after this tick.
    pub world: Vec<Mat4>,
    /// The blade object's world matrix this tick.
    pub root: Mat4,
    pub cloth: Option<crate::cloth_live::PartCloth>,
}

/// The loadout the player was spawned with.
#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerLoadout(pub Loadout);

/// One attached part: its skeleton and links, joint entities (bones, then the
/// object joint) and, for unskinned meshes, the entity carrying them.
pub struct PartState {
    pub name: String,
    pub part: AttachedPart,
    pub joints: Vec<Entity>,
    pub holder: Entity,
    /// Model-space (body space) bone matrices after this tick.
    pub world: Vec<Mat4>,
    /// The sheath: its root's parent bone from the costume (`0x711` in
    /// the prologue), moved to the left hand while the prologue's sheathe
    /// plays (`controller::SHEATH_HAND_BONE`).
    pub sheath_root: Option<i16>,
    /// The part's chain physics (`<part>_0_0_clp.bxm`: the hair `pl0101`),
    /// stepped after the part follows the body (`crate::cloth_live`).
    pub cloth: Option<crate::cloth_live::PartCloth>,
}

/// Raiden's parts (on the player entity).
#[derive(Component, Default)]
pub struct PlayerParts(pub Vec<PartState>);

/// The loadout for the stage's phase (`--costume` overrides the costume).
pub fn loadout_for(stage: &StageInfo, cli: &crate::cli::Cli) -> Loadout {
    let phase = stage.desc.phase.as_deref().and_then(costume::phase_number).unwrap_or(0);
    let mut l = Loadout::for_phase(phase, &SaveLoadout::default());
    if let Some(c) = cli.costume {
        l = Loadout { wep2: l.wep2, wep3: l.wep3, ..Loadout::with_costume(l.category, c.min(costume::COSTUMES.len() - 1), l.wig.max(0), l.blade) };
    }
    l
}

/// Spawns Raiden (+ parts, + sword) at the stage's player start.
pub fn spawn_player(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo, cli: &crate::cli::Cli, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>) -> Result<Entity> {
    let loadout = loadout_for(stage, cli);
    let body_path = costume::object_path(loadout.body()).context("body object id")?;
    info!(
        "player: category {} costume {} body {body_path} parts {:?} blade {:?} wig {:?}",
        loadout.category,
        loadout.costume,
        loadout.parts().iter().filter_map(|p| costume::object_name(p.id)).collect::<Vec<_>>(),
        costume::object_name(loadout.blade_id()),
        loadout.wig_id().and_then(costume::object_name)
    );
    commands.insert_resource(PlayerLoadout(loadout));

    let files = ObjectFiles::load(vfs, &body_path).with_context(|| format!("loading {body_path}"))?;
    let (wmb, tex) = files.model()?;
    let motions = vfs.read(&cli.anim_dat).with_context(|| format!("loading {}", cli.anim_dat))?;
    let (mut animator, controller) = if cli.play_mode() {
        // Blade Mode parameters (`pl0010_battleParameter.bin`, Normal).
        let table = mgrr_formats::dat::Dat::parse(&motions)
            .ok()
            .and_then(|d| d.get("pl0010_battleParameter.bin").map(|b| b.to_vec()))
            .and_then(|b| mgrr_formats::battle_param::BattleParams::parse(&b).ok());
        let params = table.as_ref().map(|t| blade::BladeParams::from_table(t, 1)).unwrap_or_default();
        let energy_params = table.as_ref().map(|t| energy::EnergyParams::from_table(t, cli.difficulty_index())).unwrap_or_default();
        let cut_stop = table.as_ref().map(blade_states::CutStopParams::from_table).unwrap_or_default();
        let mut mult_tables = raiden_action_work::MultTables::default();
        mult_tables.load(table.is_some(), &mut raiden_action_work::BattleParamTable { table: table.as_ref().unwrap_or(&Default::default()), difficulty: cli.difficulty_index() });
        if let Some(t) = table {
            commands.insert_resource(PlayerParams(std::sync::Arc::new(t)));
        }
        let lib = motion::MotionLib::load(motions, "pl0010", Skeleton::from_wmb(&wmb))?;
        let start = stage.start;
        let mut c = controller::Controller::new(lib, start.position, start.yaw_degrees.to_radians());
        let prologue = match cli.blade_rules.as_str() {
            "prologue" => true,
            "cells" => false,
            _ => loadout.category == 1,
        };
        c.blade_params = params;
        // `0x00C02660`: the per-cut speed set from record 0x100.
        c.zctx.cut_stop = cut_stop;
        c.zctx.raiden_730.model = true;
        // `Et000d`'s Zangeki-jump motion (the free-run strong's event 8).
        c.et000d_jump = et000d::EtMotion::load(vfs, et000d::JUMP_MOTION).map(std::sync::Arc::new);
        // Its vault motion (event 9, Raiden's MiddleOverJump `0xAB`).
        c.et000d_vault = et000d::EtMotion::load(vfs, et000d::VAULT_MOTION).map(std::sync::Arc::new);
        c.difficulty = cli.difficulty_index() as u8;
        // `0x00BE8060`: the fuel cells (the manager's extra-cell count is `--fuel-cells`).
        c.energy = energy::setup(prologue, params.cell_first, params.cell_other, Some(cli.fuel_cells as i32)).0;
        c.energy_params = energy_params;
        // `0x00C02660` → `0x00B7EF20`: the attack / damage multiplier tables from `+0x754`.
        c.work.inputs.tables = mult_tables;
        // `0x00C41040`: the player manager's loadout words from the save (the
        // port's new-game save: cleared possession block, so upgrade level 0
        // and no skill items), and the costume word `DAT_01BEA024`.
        c.manager.phase = stage.desc.phase.as_deref().and_then(costume::phase_number).unwrap_or(0);
        c.manager.setup(loadout.category, &SaveLoadout::default(), 0);
        c.skills |= c.manager.skills;
        c.costume_id = loadout.costume as u32;
        // `DAT_01BEA090` bit 31 (player category 1) for the motions.
        c.prologue = loadout.category == 1;
        // Weapon slot 2 (`0x00C245E0` channel 0) is loaded with the stage, then
        // Raiden's slot 246 (`0x00B948D0`) builds the Sai at his sheath bone.
        c.sai = self::sai_weapon::spawn_subwep1(loadout.wep2_id(), c.work.sub_bone);
        info!("blade mode: {} rules, params {params:?}", if prologue { "prologue" } else { "fuel cell" });
        (Animator::controlled(Skeleton::from_wmb(&wmb)), Some(c))
    } else {
        (Animator::load(&motions, &wmb, &cli.motion_script()?, cli.fade)?, None)
    };
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    // Hair: the wig's textures under the placeholders' ids, searched first.
    let wig_files = loadout.wig_id().and_then(costume::object_path).and_then(|p| ObjectFiles::load(vfs, &p).ok());
    let wig_tex = wig_files.as_ref().and_then(|f| f.model().ok()).map(|(_, t)| t);
    let hair = wig_tex.as_ref().map(|t| costume::hair_override(&loadout.hair_texture_swaps(), t)).unwrap_or_default();
    let body_sets = texture_sets(&hair, &tex, &tex, shared_set.as_ref());
    let body_refs: Vec<&TextureSet> = body_sets.iter().collect();
    let body_name = costume::object_name(loadout.body()).unwrap_or_default();
    let mut model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &body_name, &wmb, &body_refs, true);
    hide_meshes(&mut model, |n| loadout.body_mesh_visible(n));
    info!("{body_path}: {} draws, {} triangles, {} bones", model.draws.len(), model.triangles(), model.bones);

    let root = commands
        .spawn((Player, Transform::from_matrix(stage.start_transform()), Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new("Raiden")))
        .id();
    // Joints: the bones, then the object joint (render::model).
    let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
    animator.joints = joints.clone();
    animator.advance_to(0.0);
    let mut controller = controller;
    if let Some(c) = controller.as_mut() {
        c.player.pose(&animator.skeleton, &mut animator.pose);
        animator.set_pose();
    }
    let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
    spawn_model_draws(commands, root, &model, Some(&skin));

    // Parts. Their textures form one pool: a part may use another's (the
    // Custom Body's helmet `pl1014` draws with the sheath `pl1013`'s atlas).
    let mut parts = PlayerParts::default();
    let part_files: Vec<(costume::Part, String, ObjectFiles)> = loadout
        .parts()
        .into_iter()
        .filter_map(|p| {
            let path = costume::object_path(p.id)?;
            match ObjectFiles::load(vfs, &path) {
                Ok(f) => Some((p, path, f)),
                Err(e) => {
                    warn!("part {path}: {e}");
                    None
                }
            }
        })
        .collect();
    let mut part_models = Vec::new();
    for (_, _, files) in &part_files {
        part_models.push(files.model()?);
    }
    for (i, (p, path, files)) in part_files.iter().enumerate() {
        let (pwmb, ptex) = &part_models[i];
        let mut sets = texture_sets(&hair, ptex, &tex, shared_set.as_ref());
        sets.extend(part_models.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (_, t))| t.clone()));
        let refs: Vec<&TextureSet> = sets.iter().collect();
        let name = costume::object_name(p.id).unwrap_or_default();
        let skinned = !pwmb.bone_sets.is_empty();
        let mut pmodel = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &name, pwmb, &refs, skinned);
        hide_meshes(&mut pmodel, |n| p.mesh_visible(n));
        let mut part = AttachedPart::new(Skeleton::from_wmb(pwmb), &p.links);
        // The part's own default motion (`<part>_0000.mot`, frame 0) poses
        // its unlinked bones: the sheath's swing, the visor, the face.
        if let Some(m) = default_motion(&files.dat, &name, &part.skeleton) {
            part.apply_motion(&m, 0.0);
        }
        // 0x00A92380: the part object's cloth set, set up on its bones as
        // they stand at spawn.
        let cloth = mgrr_formats::dat::Dat::parse(&files.dat).ok().and_then(|dat| {
            let mut model = Vec::new();
            part.world_matrices(|id| animator.bone_world(id), &mut model);
            let bones = crate::cloth_live::ClothBones::new(&part.skeleton, &part.pose, stage.start_transform(), &model, &part.links);
            crate::cloth_live::load_cloth_0(&dat, &name, &bones, |m| warn!("{m}"))
        });
        if let Some(c) = &cloth {
            info!("part {path}: cloth with {} nodes", c.chain.nodes.len());
        }
        info!("part {path} ({:?}): {} draws, {} triangles, {} bones, links {:x?}", p.kind, pmodel.draws.len(), pmodel.triangles(), pmodel.bones, part.links);
        let holder = commands
            .spawn((Transform::IDENTITY, Visibility::Visible, ChildOf(root), StageEntity, Name::new(format!("part {name}"))))
            .id();
        let pjoints: Vec<Entity> =
            (0..=pwmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
        if skinned {
            let pskin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(pwmb))), joints: pjoints.clone() };
            spawn_model_draws(commands, holder, &pmodel, Some(&pskin));
        } else {
            spawn_model_draws(commands, holder, &pmodel, None);
        }
        let sheath_root = (p.kind == costume::PartKind::Sheath).then(|| p.links.iter().find(|l| l.child == 0).map(|l| l.parent)).flatten();
        parts.0.push(PartState { name, part, joints: pjoints, holder, world: Vec::new(), sheath_root, cloth });
    }
    let sword_spawn = stage.start_transform() * animator.bone_world(SWORD_BONE).unwrap_or(Mat4::IDENTITY);
    commands.entity(root).insert((animator, AnimClock::default(), crate::anim::MotionSounds { object: PLAYER_OBJECT }, parts));
    if let Some(c) = controller {
        commands.entity(root).insert(c);
    }

    if !cli.no_sword {
        let path = costume::object_path(loadout.blade_id()).unwrap_or_else(|| "pl/pl0102.dat".into());
        let files = ObjectFiles::load(vfs, &path).with_context(|| format!("loading {path}"))?;
        let (wmb, stex) = files.model()?;
        let mut sets: Vec<&TextureSet> = vec![&stex];
        sets.extend(shared_set.iter());
        let name = costume::object_name(loadout.blade_id()).unwrap_or_default();
        // The blade is drawn skinned on its own bones when its model has
        // bone sets (the tassel), like the body parts.
        let skinned = !wmb.bone_sets.is_empty();
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &name, &wmb, &sets, skinned);
        let sword = commands
            .spawn((Sword { base: Vec3::ZERO, tip: Vec3::ZERO }, Transform::IDENTITY, Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("sword {name}"))))
            .id();
        if skinned {
            let mut part = AttachedPart::new(Skeleton::from_wmb(&wmb), &[]);
            if let Some(m) = default_motion(&files.dat, &name, &part.skeleton) {
                part.apply_motion(&m, 0.0);
            }
            let mut world = Vec::new();
            part.world_matrices(|_| None, &mut world);
            // 0x00A92380 on the blade object: its tassel cloth.
            let cloth = mgrr_formats::dat::Dat::parse(&files.dat).ok().and_then(|dat| {
                let bones = crate::cloth_live::ClothBones::new(&part.skeleton, &part.pose, sword_spawn, &world, &[]);
                crate::cloth_live::load_cloth_0(&dat, &name, &bones, |m| warn!("{m}"))
            });
            if let Some(c) = &cloth {
                info!("sword {path}: cloth with {} nodes", c.chain.nodes.len());
            }
            let joints: Vec<Entity> =
                (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
            let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints: joints.clone() };
            spawn_model_draws(commands, sword, &model, Some(&skin));
            commands.entity(sword).insert(SwordBones { part, joints, world, root: sword_spawn, cloth });
        } else {
            spawn_model_draws(commands, sword, &model, None);
        }
    }
    Ok(root)
}

/// `<name>_0000.mot` of an object DAT bound to `skeleton`.
pub(crate) fn default_motion(dat_bytes: &[u8], name: &str, skeleton: &Skeleton) -> Option<mgrr_anim::Motion> {
    let dat = mgrr_formats::dat::Dat::parse(dat_bytes).ok()?;
    let mot = mgrr_formats::mot::Mot::parse(dat.get(&format!("{name}_0000.mot"))?).ok()?;
    Some(mgrr_anim::Motion::bind(&mot, skeleton))
}

/// Where a costume model looks its textures up, first hit wins: the wig's
/// hair, the model's own, the body's (parts borrow most of theirs from
/// `pl0100`), then `core.dtt`'s shared textures.
fn texture_sets<'a>(hair: &TextureSet<'a>, own: &TextureSet<'a>, body: &TextureSet<'a>, shared: Option<&TextureSet<'a>>) -> Vec<TextureSet<'a>> {
    let mut v = vec![hair.clone(), own.clone(), body.clone()];
    v.extend(shared.cloned());
    v
}

/// Applies a mesh-name visibility rule on top of the default one.
fn hide_meshes(model: &mut GameModel, visible: impl Fn(&str) -> bool) {
    for d in &mut model.draws {
        if let Some(n) = model.mesh_names.get(d.mesh_index) {
            d.visible &= visible(n);
        }
    }
}

/// What other systems read about the player (HUD, camera, sound).
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlayerStatus {
    pub active: bool,
    pub life: f32,
    /// Feet position and facing.
    pub position: Vec3,
    pub yaw: f32,
    pub state: &'static str,
    /// Motion number of the current motion (`0x2100` for `pl0010_2100`),
    /// for the camera's `IncMotion` ranges.
    pub motion_no: u32,
    pub drawn: bool,
    pub grounded: bool,
    /// Vertical velocity (`+0x894`, + up): the lock-on camera's pull-back reads it.
    pub vel_y: f32,
    /// Raiden `+0x265C` (the walk action ran this frame): halves the camera's yaw follow.
    pub walk_flag: bool,
    /// Blade Mode energy bar 0..1 and full extra fuel cells (HUD).
    pub energy: f32,
    pub cells: u32,
    /// In Blade Mode (the aim camera), with the blade's current angle.
    pub blade: Option<f32>,
    /// The camera yaw the stick was read against this tick.
    pub cam_yaw: f32,
    /// The lock-on / auto-target position (the camera's lock-on view).
    pub target: Option<Vec3>,
    pub locked: bool,
    /// The player's slow runs (`Pl0000 +0x341C`): the screen tone.
    pub slowed: bool,
    /// The 斬 display is on (`Slow::zan_disp`).
    pub zan_disp: bool,
    /// The camera's R3 reset (`0x00DA0D70`) asked this tick by Raiden's code.
    pub camera_reset: bool,
    /// The camera's state / direct-view blends asked by Raiden's code
    /// (`0x00DA8810` / `0x00DB3E80`, `crate::camera_blend`).
    pub camera_req: crate::camera_blend::CamRequest,
    /// The motion's camera track this tick (`crate::motion_cam`; eye,
    /// target, fov < 0 = keep the camera's): the camera's direct view.
    pub motion_cam: Option<crate::camera_blend::View>,
    /// Where his hips face (`yaw` + the hips bone's own turn): motions like
    /// the Zandatsu turn the body without root rotation.
    pub body_yaw: f32,
}

impl Default for PlayerStatus {
    fn default() -> Self {
        PlayerStatus {
            active: false,
            life: 1.0,
            position: Vec3::ZERO,
            yaw: 0.0,
            state: "",
            motion_no: 0,
            drawn: false,
            grounded: true,
            vel_y: 0.0,
            walk_flag: false,
            energy: 0.0,
            cells: 0,
            blade: None,
            cam_yaw: 0.0,
            target: None,
            locked: false,
            slowed: false,
            zan_disp: false,
            camera_reset: false,
            camera_req: Default::default(),
            motion_cam: None,
            body_yaw: 0.0,
        }
    }
}

/// Raiden's battle parameters (`pl0010_battleParameter.bin`: his attacks'
/// damage by `AttackTrack No`).
#[derive(Resource, Clone)]
pub struct PlayerParams(pub std::sync::Arc<mgrr_formats::battle_param::BattleParams>);

/// One-tick events of the player for the battle and effect systems.
#[derive(Resource, Debug, Default, Clone)]
pub struct PlayerEvents {
    /// The Zandatsu crush happened (the spine is used up).
    pub zandatsu_crush: bool,
    /// Effects of Raiden's pack his states started (`fx::player_fx`).
    pub fx: Vec<controller::FxEvent>,
    /// Stops of those effects this tick (`Effects::stop_id`).
    pub fx_stops: Vec<controller::FxStop>,
    /// The screen line of a Blade Mode slash made this tick.
    pub blade_slash: Option<(Vec2, Vec2)>,
    /// `Et0006`'s requests of this tick (`fx::player_fx`).
    pub et0006: Vec<et0006::Et0006Op>,
}

/// Yaw (radians, `atan2(dx, dz)` of the view direction) of the camera the
/// stick is relative to; the camera writes it each tick (the exe copies the
/// camera matrix to the player at `+0xD40`).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CameraYaw(pub f32);

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(fx::PlayerFxPlugin)
            .init_resource::<PlayerStatus>()
            .init_resource::<PlayerEvents>()
            .init_resource::<CameraYaw>()
            .add_systems(FixedUpdate, player_tick.in_set(GameSet::Objects).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, player_rumble.after(player_tick).in_set(GameSet::Objects).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, (pose_parts, attach_sword).chain().in_set(GameSet::Motion).after(crate::anim::animate).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut s: ResMut<PlayerStatus>| *s = PlayerStatus::default())
            .add_systems(PostUpdate, (sync_part_joints, sync_sword_joints).after(TransformSystems::Propagate));
    }
}

/// Number of a motion name (`pl0010_2100` → 0x2100).
pub fn motion_number(name: &str) -> u32 {
    name.rsplit('_').next().and_then(|n| u32::from_str_radix(n, 16).ok()).unwrap_or(0)
}

/// Fixed step (object tasks): the controller reads this tick's pad, moves
/// Raiden through the collision, poses him and posts his motion sounds.
/// Sends the controller's pad vibration request (`0x00DDA360` on pad 0:
/// left / right motor held for the frame count, then off, as `0x00DDA900`
/// steps it) to every connected gamepad.
pub fn player_rumble(mut q: Query<&mut controller::Controller, With<Player>>, pads: Query<Entity, With<Gamepad>>, mut rumble: MessageWriter<bevy::input::gamepad::GamepadRumbleRequest>) {
    use bevy::input::gamepad::{GamepadRumbleIntensity, GamepadRumbleRequest};
    for mut c in &mut q {
        let Some((l, r, frames)) = c.rumble.take() else { continue };
        for g in &pads {
            rumble.write(GamepadRumbleRequest::Add {
                gamepad: g,
                intensity: GamepadRumbleIntensity { strong_motor: l.clamp(0.0, 1.0), weak_motor: r.clamp(0.0, 1.0) },
                duration: std::time::Duration::from_secs_f32(frames as f32 / GameClock::HZ),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn player_tick(
    clock: Res<GameClock>,
    input: Res<crate::input::PlayerInput>,
    cam: Res<CameraYaw>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    mut q: Query<(Entity, &mut controller::Controller, &mut Animator, &mut Transform), With<Player>>,
    mut settled: Local<Option<Entity>>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    fx: Option<ResMut<crate::fx::Effects>>,
    mut status: ResMut<PlayerStatus>,
    mut cuts: ResMut<crate::blade::CutQueue>,
    mut time_scale: ResMut<crate::blade::TimeScale>,
    mut events: ResMut<PlayerEvents>,
    mut entered: ResMut<crate::blade::CutEntered>,
    mut ar: Local<controller::ar_mode::ArToggle>,
    (loadout, stage): (Option<Res<PlayerLoadout>>, Option<Res<crate::stage::StageInfo>>),
) {
    let Ok((e, mut c, mut a, mut t)) = q.single_mut() else { return };
    // The game work's AR toggle (`0x00C2C1B0`, from its frame `0x00C2C580`)
    // on the last tick's press; *inferred* order: before Raiden's update.
    if let Some(on) = ar.tick(c.prologue, false, c.ar_press()) {
        c.ar_changed(on);
    }
    c.ar_on = ar.on;
    if std::mem::take(&mut entered.0) {
        c.blade_cut_entered();
    }
    let empty = crate::collision::CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    if *settled != Some(e) && world.triangle_count() > 0 {
        // A start inside a solid (`pa15`'s `btl_ray01_movie` start is 0.7 m
        // under the top of a convex slab, where the capsule's sweeps and
        // contacts cannot get out): stand on the ground found from 1.5 m
        // above it (*inferred*: the exe's proxy settles the start).
        *settled = Some(e);
        let p = c.body.pos;
        if let Some(h) = world.raycast(p + Vec3::Y * 1.5, Vec3::NEG_Y, 3.0).filter(|h| h.normal.y > 0.7 && h.point.y > p.y + 0.05) {
            info!("player start {p:.2?} is under the ground at {:.2?}: placed on it", h.point);
            c.body.pos.y = h.point.y;
            c.body.ground_y = h.point.y;
        }
    }
    let mut out = c.tick(&input.pad, cam.0, world);
    events.zandatsu_crush = out.zandatsu_crush;
    events.fx = std::mem::take(&mut out.fx);
    events.fx_stops = std::mem::take(&mut out.fx_stops);
    events.blade_slash = out.blade_slash;
    // `Et0006`'s own update (`0x005CA350`) after Raiden's: the player
    // object is Raiden (his world matrix). Mode 0's EST by the costume word
    // `DAT_01BEA024` (the loadout's costume: R-00's 14 → `0xF9`) and the
    // phase (`et0006::mode0_alt`).
    // The stroke branch: `DAT_01D618D4` (`ZangekiCut` running: set by its
    // enter `0x00BE1500`, cleared by its exit `0x00BB2BC0`) with context
    // `+0x568` (the last free cut was a stroke, `0x00B8BC70`).
    let stroke_cut = c.blade.as_ref().is_some_and(|b| b.last_stroke && matches!(b.phase, blade::Phase::Slash { kind: blade::SlashKind::Cut, .. }));
    let player_m = Mat4::from_rotation_translation(c.body_rotation(), c.body.pos);
    let phase = stage.as_ref().and_then(|s| s.desc.phase.as_deref()).and_then(costume::phase_number).unwrap_or(0);
    let alt_est = et0006::mode0_alt(loadout.as_ref().map_or(0, |l| l.0.costume as u32), phase);
    events.et0006 = c.et0006.update(Some(player_m), alt_est, stroke_cut, matches!(phase & 0xF00, 0xD00));
    cuts.0.extend(out.cuts.iter().copied());
    *time_scale = crate::blade::TimeScale { world: c.slow.world_rate(), player: c.player_rate() };
    // Hit-stop holds the world with Raiden.
    if c.hit_stop > 0.0 {
        time_scale.world = 0.0;
    }
    let a = &mut *a;
    c.player.pose(&a.skeleton, &mut a.pose);
    c.lean_pose(&a.skeleton, &mut a.pose);
    c.hand_ik_pose(&a.skeleton, &mut a.pose);
    a.set_pose();
    *t = Transform::from_translation(c.body.pos).with_rotation(c.body_rotation());
    let now = clock.seconds();
    for (frac, name) in out.sounds {
        queue.post(name, PLAYER_OBJECT, now + frac / GameClock::HZ);
    }
    if let Some(mut fx) = fx {
        fx.sword_trail = Some(out.sword_active);
        // `DAT_01BEA090` bit 0x40 for the effects' enable test.
        fx.ar_mode = ar.on;
    }
    let (energy, cells) = c.energy.hud();
    // The model update's camera step (`0x00E3F050` → `0x00E3A2C0`, after
    // the motion step): the current motion's camera when a state switched
    // it on, in the world by Raiden's root (`0x00DBDFF0`).
    let cam_root = Mat4::from_rotation_translation(c.body_rotation(), c.body.pos);
    let cam_at = c.player.cur.as_ref().map(|t| (t.name.clone(), t.frame, t.mirror));
    let sample = if c.motion_cam.bits & 1 != 0 {
        cam_at.and_then(|(name, frame, mirror)| c.lib.camera(&name).map(|t| t.sample(frame, mirror)))
    } else {
        None
    };
    let motion_cam = c.motion_cam.update(|| sample).map(|s| s.to_world(cam_root, -1.0));
    *status = PlayerStatus {
        active: true,
        life: c.life,
        position: c.body.pos,
        yaw: c.yaw,
        state: c.act.name(),
        motion_no: motion_number(c.player.name()),
        drawn: c.drawn,
        grounded: c.body.grounded,
        vel_y: c.body.vel_y,
        walk_flag: c.walk_flag,
        energy,
        cells,
        blade: c.blade.as_ref().map(|b| b.angle),
        cam_yaw: cam.0,
        target: c.combat.target,
        locked: c.combat.locked,
        slowed: c.slow.world_rate() < 0.99 && !c.slow.scripted,
        zan_disp: c.slow.zan_disp,
        camera_reset: out.camera_reset,
        camera_req: std::mem::take(&mut c.cam_req),
        motion_cam,
        body_yaw: c.yaw + a.bone_world(0x000).map_or(0.0, |m| {
            let z = m.z_axis;
            z.x.atan2(z.z)
        }),
    };
}

/// The sword follows bone 0x700 of the posed skeleton while drawn, else the
/// sheath's bone 0x700 (`docs/re/player.md`), before the effects step
/// samples the blade for the trail.
pub fn attach_sword(
    player: Query<(&Animator, &Transform, Option<&controller::Controller>, &PlayerParts), With<Player>>,
    mut swords: Query<(&mut Sword, &mut Transform, Option<&mut SwordBones>), Without<Player>>,
    time: Option<Res<crate::blade::TimeScale>>,
    collision: Option<Res<crate::collision::CollisionWorld>>,
) {
    let time_scale = time.map_or(1.0, |t| t.player);
    let Ok((anim, root, ctl, parts)) = player.single() else { return };
    let root = root.to_matrix();
    let sheathed = ctl.is_some_and(|c| !c.drawn);
    let in_sheath = sheathed
        .then(|| parts.0.iter().find_map(|p| p.part.skeleton.index_of(SWORD_BONE).and_then(|i| p.world.get(i).copied())))
        .flatten();
    let Some(bone) = in_sheath.or_else(|| anim.bone_world(SWORD_BONE)) else { return };
    let m = root * bone;
    for (mut s, mut t, bones) in &mut swords {
        *t = Transform::from_matrix(m);
        s.base = m.transform_point3(BLADE_BASE);
        s.tip = m.transform_point3(BLADE_TIP);
        // 0x00A9D3E0 on the blade object: its bones on its own pose, then
        // the tassel's cloth step writes them.
        if let Some(mut sb) = bones {
            let SwordBones { part, world, root, cloth, .. } = &mut *sb;
            part.world_matrices(|_| None, world);
            if let Some(cloth) = cloth.as_mut() {
                let mut b = crate::cloth_live::ClothBones::new(&part.skeleton, &part.pose, m, world, &[]);
                b.collision = collision.as_deref();
                crate::cloth_live::late_update(cloth, &mut b, time_scale);
                b.model_space(world);
            }
            *root = m;
        }
    }
}

/// Fixed step: the parts follow the body's pose of this tick; unskinned
/// parts (the sheath) are placed by their root bone.
fn pose_parts(
    mut players: Query<(&Animator, &mut PlayerParts, Option<&controller::Controller>, &Transform)>,
    mut holders: Query<&mut Transform, Without<PlayerParts>>,
    time: Option<Res<crate::blade::TimeScale>>,
    collision: Option<Res<crate::collision::CollisionWorld>>,
) {
    let time_scale = time.map_or(1.0, |t| t.player);
    for (anim, mut parts, ctl, root) in &mut players {
        let root_m = root.to_matrix();
        let in_hand = ctl.is_some_and(|c| c.sheath_in_hand);
        for p in &mut parts.0 {
            // `FUN_00A9E120(3, bone, 0)`: the sheath's root link.
            if let Some(root) = p.sheath_root {
                let parent = if in_hand { controller::SHEATH_HAND_BONE } else { root };
                if let Some(root_index) = p.part.skeleton.index_of(0) {
                    for l in &mut p.part.links {
                        if l.0 == root_index {
                            l.1 = parent;
                        }
                    }
                }
            }
            let mut world = std::mem::take(&mut p.world);
            p.part.world_matrices(|id| anim.bone_world(id), &mut world);
            // 0x00A9D3E0: the part's cloth step after its attach follow.
            if let Some(cloth) = p.cloth.as_mut() {
                let mut bones = crate::cloth_live::ClothBones::new(&p.part.skeleton, &p.part.pose, root_m, &world, &p.part.links);
                bones.collision = collision.as_deref();
                crate::cloth_live::late_update(cloth, &mut bones, time_scale);
                bones.model_space(&mut world);
            }
            if let Ok(mut t) = holders.get_mut(p.holder) {
                *t = Transform::from_matrix(p.part.object_matrix(&world, 1));
            }
            p.world = world;
        }
    }
}

/// Blade joints: `GlobalTransform = blade object · blade bone` (the object
/// joint is the blade object itself).
fn sync_sword_joints(swords: Query<&SwordBones>, mut joints: Query<&mut GlobalTransform, (Without<SwordBones>, Without<PlayerParts>, Without<Animator>)>) {
    for sb in &swords {
        for (i, &e) in sb.joints.iter().enumerate() {
            let Ok(mut g) = joints.get_mut(e) else { continue };
            let m = sb.world.get(i).map_or(sb.root, |w| sb.root * *w);
            *g = GlobalTransform::from(bevy::math::Affine3A::from_mat4(m));
        }
    }
}

/// Part joints: `GlobalTransform = character · part bone` (the object joint
/// after the bones is the character itself), like the body's.
fn sync_part_joints(players: Query<(&PlayerParts, &GlobalTransform)>, mut joints: Query<&mut GlobalTransform, (Without<PlayerParts>, Without<Animator>)>) {
    for (parts, root) in &players {
        let root_m = root.to_matrix();
        for p in &parts.0 {
            for (i, &e) in p.joints.iter().enumerate() {
                let Ok(mut g) = joints.get_mut(e) else { continue };
                let m = p.world.get(i).map_or(root_m, |w| root_m * *w);
                *g = GlobalTransform::from(bevy::math::Affine3A::from_mat4(m));
            }
        }
    }
}
