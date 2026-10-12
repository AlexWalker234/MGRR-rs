//! The roof's animated placed objects (`docs/bosses.md` "The roof's props").
//!
//! Three classes of `BehaviorAppBase` objects stand in R-00's RAY rooms:
//!
//! * **`Ba0017`** — the bell tower `ba0017` (`BELL`, object `0xF0017`,
//!   vtable `0x0168409C`, ctor `0x00AB0040`). Startup `0x00404740`, teardown
//!   `0x00404610`, update `0x00404AA0`: action 0 plays `0000` once; action 1
//!   (`0x00404800`) plays `0001` (its `SeTrack` `ba0017_se_collapse`, its
//!   `EffectTrack` EST 1 of `ba0017.eff`) and, while its frame is in
//!   (40, 290] (`0x00A94EE0`), pulls the pieces' bones `0x005`, `0x008`,
//!   `0x00C`, `0x00D`, `0x00E`, `0x010`, `0x011`, `0x012` toward Raiden: x / z
//!   by 0.1 of the difference a frame, y kept (`0x00404680`; the bones'
//!   `+0xA2` bit 4 holds them off the motion). `0x00404990` puts it back:
//!   effects off, action 0, the bones back on the motion.
//!   `btl_ray02_2_start`'s script (`0x00D59630`) drives it during the
//!   missile run: Raiden's z above 117.5 (`0x016BD560`) → action 1 once
//!   (`0x00404670`); back below 102.5 (`0x016BD558`) → `0x00404990`, and
//!   again when the run reaches the left-arm QTE (z above 182.5).
//! * **`Ba0012`** — `TOWER` (`0xF0012`, vtable `0x01683A5C`, ctor
//!   `0x00AAFF30`): no bones and no meshes that change in R-00's data (its
//!   motions only carry constant tracks; one mesh, no `_BF` / `_AF` pair);
//!   nothing of it is drawn differently. Its logic — 400 hit points
//!   (`0x00402820`), hits by RAY's first body (`0x00403A90`, attack kinds
//!   other than 0 / 1 / 2 / `0x1B0` / `0x147`) → action 1 (`0x00403E30`,
//!   `0003` and its EST 1), actions 2 / 3 (`0x00403F10` / `0x00403490`), the
//!   `HASHIRA1..4` links (`0x00403C70`) — needs RAY's blows against placed
//!   objects, which the port does not have: not ported.
//! * **`Ba0105`** (vtable `0x0168D224`, ctor `0x00AB1310`, 13 in `ra43`):
//!   registers a `SubPhaseSlot` on channel 0x3B (`0x00405740` / `0x00405790`)
//!   and on an event name containing `_bridge_start` (`0x004056B0`) plays
//!   `0100` and drops its collision. No R-00 data carries such a name
//!   (`pha/pa50.dat`, `sta/ra43.dat`), so in R-00 it stays as placed: the
//!   static instance is kept.
//!
//! DEVIATION: the bell's collision (`ba0017_col.hkx`) stays where it was
//! placed (the moving pieces' bodies are not ported); the pulled bones move
//! their children by the same delta (*inferred*: the exe's `+0xA2` bit 4
//! holds the bone's world matrix).

use crate::anim::Animator;
use crate::audio::SoundQueue;
use crate::game::{AppState, GameClock, GameVfs};
use crate::player::motion::{MotionLib, MotionPlayer, Track};
use crate::player::Player;
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::stage::{StageEntity, StageInfo, Uploads};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use mgrr_anim::Skeleton;
use mgrr_vfs::object::ObjectFiles;

/// `BELL`'s object id (its pack's `EffDataId`).
pub const BELL_OBJECT: u32 = 0xF0017;
/// The sound object of the bell tower.
const BELL_SOUND: mgrr_audio::GameObject = 0xF0017;
/// `0x00404800`: the pieces pulled toward Raiden.
pub const BELL_PULLED: [i16; 8] = [0x005, 0x008, 0x00C, 0x00D, 0x00E, 0x010, 0x011, 0x012];
/// `0x00404800`: the frames of `0001` in which they are pulled (`0x28`, `0x122`).
pub const BELL_PULL_FRAMES: (f32, f32) = (40.0, 290.0);
/// `0x00404680`: the pull's rate a frame (`0x0163B728`).
pub const BELL_PULL_RATE: f32 = 0.1;
/// `0x00D59630`: Raiden's z past which the bell falls (`0x016BD560`) and
/// below which it is put back (`0x016BD558`).
pub const BELL_FALL_Z: f32 = 117.5;
pub const BELL_RESET_Z: f32 = 102.5;

/// The bell tower (`Ba0017`).
#[derive(Component)]
pub struct Bell {
    /// `+0x618` / `+0x61C`.
    pub action: u32,
    pub step: u32,
    lib: MotionLib,
    player: MotionPlayer,
    /// Pulled bones: (skeleton index, world position) while held off the
    /// motion.
    pulled: Vec<(usize, Option<Vec3>)>,
    /// The script's flag (`[ESP + 0x5C]` of `0x00D59630`): the bell fell.
    pub fell: bool,
    /// The run's script was running last tick.
    was_running: bool,
    pack: Option<mgrr_fx::PackId>,
}

/// Banks of the props, loaded with the stage's (`ingame::try_load`).
#[derive(Resource, Default)]
pub struct PropBanks(pub Vec<String>);

/// Spawns the props of the loaded stage that R-00 animates: each bell
/// tower instance replaces its static draw with a skinned one.
pub fn spawn_props(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>, fx: &mut crate::fx::Effects) -> Vec<String> {
    spawn_ray_props(commands, up, vfs, stage, inv_bind, fx);
    let mut tower_banks = super::newtower::spawn(commands, up, vfs, stage, inv_bind, fx);
    let bells: Vec<_> = stage.object_instances.iter().filter(|i| i.id.eq_ignore_ascii_case("ba0017")).cloned().collect();
    if bells.is_empty() {
        return tower_banks;
    }
    let files = match ObjectFiles::load(vfs, "ba/ba0017.dat") {
        Ok(f) => f,
        Err(e) => {
            warn!("bell tower: {e:#}");
            return tower_banks;
        }
    };
    let Ok((wmb, tex)) = files.model() else { return tower_banks };
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| mgrr_formats::wta::TextureSet::from_wtb(b).ok());
    let mut sets = vec![&tex];
    sets.extend(shared_set.iter());
    let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Stage), "ba0017", &wmb, &sets, true);
    let pack = match fx.lib.add_dat(vfs, "ba/ba0017.dat") {
        Ok(p) => p,
        Err(e) => {
            warn!("bell tower effects: {e:#}");
            None
        }
    };
    for inst in bells {
        let skeleton = Skeleton::from_wmb(&wmb);
        let lib = match MotionLib::load(files.dat.to_vec(), "ba0017", skeleton.clone()) {
            Ok(l) => l,
            Err(e) => {
                warn!("bell tower motions: {e:#}");
                continue;
            }
        };
        // The static instance gives way to the animated one.
        commands.entity(inst.entity).insert(Visibility::Hidden);
        let root = commands
            .spawn((Transform::from_matrix(inst.transform), Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new("ba0017 (BELL)")))
            .id();
        let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
        let mut animator = Animator::controlled(skeleton.clone());
        animator.joints = joints.clone();
        let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
        crate::render::spawn_model_draws(commands, root, &model, Some(&skin), true);
        let pulled = BELL_PULLED.iter().filter_map(|&id| skeleton.index_of(id)).map(|i| (i, None)).collect();
        commands.entity(root).insert((animator, Bell { action: 0, step: 0, lib, player: MotionPlayer::default(), pulled, fell: false, was_running: false, pack }));
        info!("bell tower at {:.1?}", inst.transform.w_axis.truncate());
    }
    tower_banks.push("ba/ba0017.dat".to_string());
    tower_banks
}

impl Bell {
    fn play(&mut self, name: &str) {
        let full = format!("ba0017_{name}");
        if let Some(motion) = self.lib.motion(&full) {
            let seq = self.lib.seq(&full);
        self.player.play(Track { name: full, motion, seq, frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false }, 0.0);
        }
    }

    /// `0x00404670`: the fall.
    pub fn fall(&mut self) {
        self.action = 1;
        self.step = 0;
    }

    /// `0x00404990`: back to action 0, the pieces back on the motion (the
    /// object's effects are stopped by the caller).
    pub fn reset(&mut self) {
        self.action = 0;
        self.step = 0;
        for p in &mut self.pulled {
            p.1 = None;
        }
    }
}

/// Fixed step: `btl_ray02_2_start`'s bell rules, then each bell's update
/// (`0x00404AA0`) at the world rate.
#[allow(clippy::too_many_arguments)]
pub fn bell_tick(
    battle: Res<super::BossBattle>,
    clock: Res<GameClock>,
    time: Res<crate::blade::TimeScale>,
    mut queue: ResMut<SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    player: Query<&Transform, (With<Player>, Without<Bell>)>,
    mut bells: Query<(Entity, &mut Bell, &mut Animator, &Transform)>,
) {
    let raiden = player.single().ok().map(|t| t.translation);
    let running = battle.run_script();
    let now = clock.seconds();
    for (e, mut bell, mut anim, tf) in &mut bells {
        let bell = &mut *bell;
        let owner = crate::fx::owner_of(e);
        // `0x00D59630` (the run's script, every frame while it runs).
        if let Some(p) = raiden.filter(|_| running) {
            if !bell.fell {
                if p.z > BELL_FALL_Z {
                    bell.fall();
                    bell.fell = true;
                    info!("bell tower falls at tick {} (Raiden z {:.1})", clock.tick, p.z);
                }
            } else if p.z < BELL_RESET_Z {
                if let Some(fx) = fx.as_mut() {
                    fx.stop_all(owner, 0.0, 0.0);
                }
                bell.reset();
                bell.fell = false;
            }
        }
        // The run reached the left-arm QTE: put back with it (`0x00404990`
        // before `0x00B8FBA0`).
        if bell.was_running && !running && bell.fell {
            if let Some(fx) = fx.as_mut() {
                fx.stop_all(owner, 0.0, 0.0);
            }
            bell.reset();
            bell.fell = false;
        }
        bell.was_running = running;

        // `0x00404AA0`.
        match (bell.action, bell.step) {
            (0, 0) => {
                bell.step = 1;
                bell.play("0000");
            }
            (1, 0) => {
                bell.step = 1;
                bell.play("0001");
            }
            _ => {}
        }
        let mut sounds = Vec::new();
        bell.player.step(time.world, &mut sounds);
        let root = tf.to_matrix();
        if !sounds.is_empty() {
            if let Some(a) = audio.as_ref() {
                a.lock().set_position(BELL_SOUND, root.w_axis.truncate());
            }
            for (frac, name) in sounds {
                queue.post(name, BELL_SOUND, now + frac / GameClock::HZ);
            }
        }
        let a = &mut *anim;
        bell.player.pose(&a.skeleton, &mut a.pose);
        a.set_pose();
        // `0x00404800`: the pieces pulled toward Raiden (world x / z).
        let f = bell.player.frame();
        let pulling = bell.action == 1 && f > BELL_PULL_FRAMES.0 && f <= BELL_PULL_FRAMES.1;
        let inv = root.inverse();
        for (i, held) in bell.pulled.iter_mut() {
            let animated = root.transform_point3(a.world[*i].w_axis.truncate());
            if pulling {
                if let Some(r) = raiden {
                    let cur = held.unwrap_or(animated);
                    *held = Some(Vec3::new(cur.x + (r.x - cur.x) * BELL_PULL_RATE, cur.y, cur.z + (r.z - cur.z) * BELL_PULL_RATE));
                }
            }
            let Some(w) = *held else { continue };
            // The bone held at `w`; its children follow by the same move.
            let old = a.world[*i];
            let mut new = old;
            new.w_axis = inv.transform_point3(w).extend(1.0);
            let delta = new * old.inverse();
            a.world[*i] = new;
            for c in (*i + 1)..a.skeleton.bones.len() {
                let mut p = a.skeleton.bones[c].parent;
                let mut under = false;
                while let Some(q) = p {
                    if q == *i {
                        under = true;
                        break;
                    }
                    p = a.skeleton.bones[q].parent;
                }
                if under {
                    a.world[c] = delta * a.world[c];
                }
            }
        }
        // Its motion's `EffectTrack` (EST 1 of `ba0017.eff` at the start of `0001`).
        let fired = bell.player.effects_fired.clone();
        if let (Some(fx), Some(pack)) = (fx.as_mut(), bell.pack) {
            for es in fired {
                if es.data_id != BELL_OBJECT {
                    continue;
                }
                let local = Mat4::from_translation(es.offset) * Mat4::from_scale(Vec3::splat(es.scale.max(0.01)));
                fx.spawn_attached(pack, es.eff_no, root * local, crate::fx::attach_of(root, a), None, local, Some(owner));
            }
        }
    }
}

// --- RAY's companion objects (`docs/bosses.md` "RAY's hands and halves") ---
//
// RAY's paired events make objects of their own (`FUN_00A82090(name, id)`)
// and attach them to RAY (`0x00ACF8B0(RAY, 1)`):
//
// * `Em0200RightHand` (`em0201`, `0x20201`, class `cRayRightHand`, vtable
//   `0x0169D99C`): QTE1 step 0xC (`0x00B00770`, with RAY's `0x102`) makes
//   it; its startup (`0x00AFFE60`) plays `0000` and hides `m017_01`; RAY
//   plays `90c5` on it with `0x106` (`0x00AEA310`), shows `m017_01` when
//   its own arm comes off (flag 10), `90c6` with `0x107` (`0x00AEA390`),
//   `90c7` with `0x108` (`0x00AEA3C0`); deleted when the QTE ends.
//   Not ported: on `0x108` frame 3 its eight bone chunks become rigid
//   bodies (`0x00B00540`, bones `0x900`..`0x907`) that hit the ground with
//   effects 0x18 / 0x19 (its update `0x00B00100`, "Ray RoghtHand").
// * `Em020aLeftHand` (`em0205`, `0x20205`, class `cRayLeftHand`, vtable
//   `0x0167C6EC`; startup `0x00AEA400`): the left-arm QTE's step 0
//   (`0x00558D60`) makes it with `9050`, units `0x66`..`0x69` play
//   `9051`..`9054` on it; deleted on `9054` frame 142.
// * `Em020b` (`em020b`, `0x2020B`, RAY cut in two: `R_side` / `L_side`):
//   the end's step 0 (`0x0054C9B0`, action 0x17) makes it hidden; RAY's
//   step 8 hides RAY (`+0x58D`) and shows it (vtable `+0x1C`); it runs the
//   same end as action 0x18 and plays `0x8F` = `90ac` there.
//
// Hands attach at bone 0x16 (00AFFE60 / 00AEA400); the halves use RAY's
// root. DEVIATION: the companion object's own root motion is
// not applied; its motions run at the world rate.

/// A companion object of RAY.
#[derive(Component)]
pub struct RayProp {
    pub id: u32,
    prefix: &'static str,
    lib: MotionLib,
    player: MotionPlayer,
    /// The draws' mesh names and their own visibility (the children are
    /// the draws in order).
    meshes: Vec<(String, bool)>,
    /// Meshes shown by the script (`"+name"`).
    shown: Vec<String>,
    /// Meshes the object hides at its startup.
    startup_hidden: &'static [&'static str],
    /// The RAY it rides.
    pub owner: Option<Entity>,
    pub live: bool,
    /// The right hand's break (`super::hand_break`).
    hand: Option<(super::hand_break::HandAssets, super::hand_break::HandBreak)>,
    /// The motion playing.
    motion: String,
    /// Mesh-name stems hidden by the break.
    hidden: Vec<String>,
}

/// Commands for the companion objects: (object id, motion / `""` delete /
/// `"+mesh"` show, the RAY entity), from `Ray::props_out`.
#[derive(Resource, Default)]
pub struct RayPropCmds(pub Vec<(u32, &'static str, Entity)>, pub u8);
// The second field: the slash bits Raiden's `RUNSLASH` windows hand to the
// right hand (`+0xA60`, `0x00AECF90`).

/// (object id, DAT, motion prefix, meshes hidden at startup).
const RAY_PROPS: [(u32, &str, &str, &[&str]); 3] = [(0x20201, "em/em0201.dat", "em0201", &["m017_01"]), (0x20205, "em/em0205.dat", "em0205", &[]), (0x2020B, "em/em020b.dat", "Em0200", &[])];

/// Spawns RAY's companion objects (hidden) when the phase is RAY's (`pa15`).
pub fn spawn_ray_props(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>, fx: &mut crate::fx::Effects) {
    if !stage.desc.phase.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("pa15")) {
        return;
    }
    super::battery::spawn(commands, up, vfs, stage, inv_bind, fx);
    // The hands have no textures of their own: RAY's.
    let ray_tex: Vec<ObjectFiles> = ["em/em0200.dat", "em/em020a.dat"].iter().filter_map(|p| ObjectFiles::load(vfs, p).ok()).collect();
    for (id, path, prefix, hidden) in RAY_PROPS {
        let files = match ObjectFiles::load(vfs, path) {
            Ok(f) => f,
            Err(e) => {
                warn!("RAY prop {path}: {e:#}");
                continue;
            }
        };
        let Ok((wmb, tex)) = files.model() else { continue };
        let others: Vec<_> = ray_tex.iter().filter_map(|f| f.model().ok().map(|(_, t)| t)).collect();
        let mut sets = vec![&tex];
        sets.extend(others.iter());
        let name = path.trim_start_matches("em/").trim_end_matches(".dat");
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Enemy), name, &wmb, &sets, true);
        let skeleton = Skeleton::from_wmb(&wmb);
        let lib = match MotionLib::load(files.dat.to_vec(), name, skeleton.clone()) {
            Ok(l) => l,
            Err(e) => {
                warn!("RAY prop motions {path}: {e:#}");
                continue;
            }
        };
        let root = commands.spawn((Transform::IDENTITY, Visibility::Hidden, StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("{name} (RAY prop)")))).id();
        let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
        let mut animator = Animator::controlled(skeleton);
        animator.joints = joints.clone();
        let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
        crate::render::spawn_model_draws(commands, root, &model, Some(&skin), true);
        let meshes = model.draws.iter().map(|d| (model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default(), d.visible)).collect();
        let hand = (id == 0x20201).then(|| {
            let pack = fx.lib.add_dat(vfs, path).ok().flatten();
            let col = mgrr_formats::dat::Dat::parse(&files.dat).ok().and_then(|d| d.get("em0201_col.hkx"));
            (super::hand_break::HandAssets::load(col, pack), super::hand_break::HandBreak::default())
        });
        commands.entity(root).insert((animator, RayProp { id, prefix, lib, player: MotionPlayer::default(), meshes, shown: Vec::new(), startup_hidden: hidden, owner: None, live: false, hand, motion: String::new(), hidden: Vec::new() }));
        info!("RAY prop {name} ({id:#x}) loaded");
    }
}

impl RayProp {
    fn play(&mut self, m: &str) -> bool {
        let full = format!("{}_{m}", self.prefix);
        let Some(motion) = self.lib.motion(&full) else {
            warn!("RAY prop {:#x}: no motion {full}", self.id);
            return false;
        };
        let seq = self.lib.seq(&full);
        self.motion = full.clone();
        self.player.play(Track { name: full, motion, seq, frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false }, 0.0);
        true
    }

    fn mesh_visible(&self, name: &str) -> bool {
        (!self.startup_hidden.contains(&name) || self.shown.iter().any(|s| s == name)) && !self.hidden.iter().any(|h| name.contains(h.as_str()))
    }
}

/// Fixed step (after `boss_tick`): the companion objects' commands, their
/// motions at the world rate, their root on their RAY.
#[allow(clippy::type_complexity)]
pub fn ray_prop_tick(
    mut cmds: ResMut<RayPropCmds>,
    time: Res<crate::blade::TimeScale>,
    mut physics: Option<ResMut<crate::blade::physics::PiecePhysics>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    owners: Query<(&Transform, &crate::enemy::brain::Brain), (With<crate::enemy::Enemy>, Without<RayProp>)>,
    mut props: Query<(&mut RayProp, &mut Animator, &mut Transform, &mut Visibility, &Children), Without<crate::enemy::Enemy>>,
    mut draws: Query<&mut Visibility, (Without<RayProp>, Without<crate::enemy::Enemy>)>,
) {
    let slash_bits = cmds.1;
    for (id, m, owner) in std::mem::take(&mut cmds.0) {
        let Some((mut p, _, _, mut vis, children)) = props.iter_mut().find(|q| q.0.id == id) else { continue };
        if m.is_empty() {
            p.live = false;
            *vis = Visibility::Hidden;
            continue;
        }
        if let Some(mesh) = m.strip_prefix('+') {
            p.shown.push(mesh.to_string());
        } else {
            if !p.live || m == "0000" {
                p.shown.clear();
                p.hidden.clear();
                if let Some((_, hb)) = p.hand.as_mut() {
                    hb.reset(physics.as_deref_mut());
                }
            }
            if p.play(m) {
                p.live = true;
                p.owner = Some(owner);
                *vis = Visibility::Visible;
            }
        }
        for (i, c) in children.iter().enumerate() {
            let Some((name, own)) = p.meshes.get(i) else { continue };
            if let Ok(mut v) = draws.get_mut(c) {
                *v = if *own && p.mesh_visible(name) { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    for (mut p, mut anim, mut tf, _, children) in &mut props {
        if !p.live {
            continue;
        }
        if let Some((t, brain)) = p.owner.and_then(|o| owners.get(o).ok()) {
            // Native right/left hand startup (00AFFE60 / 00AEA400)
            // sets attachment bone +A50 to 0x16. Their MOTs animate only
            // the detached blade/pod joints, not the parent forearm.
            *tf = if matches!(p.id, 0x20201 | 0x20205) {
                Transform::from_matrix(brain.ray().and_then(|r| r.bone_world(0x16)).unwrap_or(t.to_matrix()))
            } else { *t };
        }
        let mut sounds = Vec::new();
        p.player.step(time.world, &mut sounds);
        let a = &mut *anim;
        p.player.pose(&a.skeleton, &mut a.pose);
        a.set_pose();
        // The right hand: RAY's `0x108` frame 3 breaks it into bodies
        // (`0x00B00540`); its update (`0x00B00100`) drives and deletes them.
        if p.id == 0x20201 {
            let (frame, breaking) = (p.player.frame(), p.motion.ends_with("90c7"));
            let (owner_y, root) = (p.owner.and_then(|o| owners.get(o).ok()).map_or(0.0, |(t, _)| t.translation.y), tf.to_matrix());
            let Some(physics) = physics.as_deref_mut() else { continue };
            let p = &mut *p;
            let Some((assets, hb)) = p.hand.as_mut() else { continue };
            if breaking && frame >= 3.0 && !hb.broken {
                let sk = &a.skeleton;
                let world = &a.world;
                hb.start(slash_bits, assets, |id| sk.index_of(id).and_then(|i| world.get(i).map(|w| (i, root * *w))), physics);
            }
            let hide = hb.update(physics, owner_y, root, &mut a.world, fx.as_deref_mut(), assets.pack);
            if !hide.is_empty() {
                p.hidden.extend(hide);
                for (i, c) in children.iter().enumerate() {
                    let Some((name, own)) = p.meshes.get(i) else { continue };
                    if let Ok(mut v) = draws.get_mut(c) {
                        *v = if *own && p.mesh_visible(name) { Visibility::Inherited } else { Visibility::Hidden };
                    }
                }
            }
        }
    }
}
