//! The tower objects of RAY's roof (`docs/re/ray_followups.md` §6c): `NEWTOWER`
//! (`ba0015`, object `0xF0015`, class `Ba0015`, vtable `0x01683D7C`) and the
//! tilting part `ba0018` (`0xF0018`, no class of its own).
//!
//! * Both are placed from the stage start and are not seen until the tower
//!   flow: the left-arm QTE hides `NEWTOWER` (Raiden's `0xF8` steps 0 / 0xC,
//!   vtable `+0x20` = `0x00A99210`); after the QTE (`0xF8` step 0x13 and
//!   `btl_ray02_2_end` `0x00D60590`) `TOWER` (`ba0012`) goes and `NEWTOWER`
//!   appears (vtable `+0x1C` = `0x00A99170`) with its meshes whose names hold
//!   `_before` shown and those holding `_after` hidden (substring test
//!   `0x00FDBBD0`); at frame 40 of the fall (`btl_ray02_2_end`, and Raiden's
//!   `0xF9` `0x00549250`) they swap.
//! * RAY's think `0x0054A690`: at 178 m `0xF0018` plays `0001` once (the tilt)
//!   and is moved by (0.5, 0, 3.5); while its motion's flag bit 10 is on the
//!   meshes of `NEWTOWER` whose names hold `gareki` are hidden. The ramp
//!   `0x00548420` sets that motion's time (`Animation::Motion::Unit::
//!   setCurrentTimeSlide`, found by its error text) to the eased value / 60
//!   seconds while Raiden is above 120 m.
//! * `ba0015_col.hkx`'s bodies `ba0015_COL._000_0` / `_000_1` are keyframed:
//!   their shapes are in the local space of bone 0 / 1 (*inferred*: with bone 1
//!   12 m along z and `ba0015_0000` leaning bone 0 by -15 degrees about x, the
//!   -Z face of body `_1` passes through Raiden's start of `btl_ray02_3_start`
//!   within 4 cm, which is what the script's ray finds). They follow their
//!   bones (`move_bodies`). `_damage_06` and `ba0018`'s only body follow bone 0
//!   (*inferred*).
//!
//! The meshes have no skinning data, so they are drawn with bone 0's matrix
//! (*inferred*: the tilt of `ba0018`, one bone, moves its mesh that way).
//!
//! * Havok bodies (§6e): `Ba0015`'s startup (`0x00404370`) ends with its own
//!   disappear (vtable `+0x20`), which turns the physics off (vtable `+0xC8` =
//!   `0x00A8F690(0)`: proxy, rigid-body collision `+0x7B0` slot `+0xDC`, body
//!   `+0x7B4`); the appear (`0x00A99170`) turns it on, calls the collision's
//!   slot `+0x88` and places every body from its bone once
//!   (`RigidBodyCollision::applyTransformFromObject`, `0x008F3CB0`). While
//!   shown, the post-update (`0x00AA15C0`, with `+0x8A4` set) keyframes them
//!   each frame. So `NEWTOWER`'s collision is out of the world until it
//!   appears; `ba0018`'s bodies are treated the same (*inferred*).
//!
//! DEVIATIONS (*inferred*): the (0.5, 0, 3.5) move is applied in the world
//! frame; `ba0018` appears together with `NEWTOWER`; `ba0015_0000` is posed from
//! the moment `NEWTOWER` appears; the bodies follow every frame while shown
//! (the writer of `+0x8A4` was not traced).

use crate::anim::Animator;
use crate::audio::SoundQueue;
use crate::collision::{CollisionWorld, Movable};
use crate::game::{AppState, GameClock, GameVfs};
use crate::player::motion::{MotionLib, MotionPlayer, Track};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::stage::{StageEntity, StageInfo, Uploads};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use mgrr_anim::Skeleton;
use mgrr_vfs::object::ObjectFiles;

/// `NEWTOWER`'s object id and the tilting part's.
pub const NEWTOWER_OBJECT: u64 = 0xF0015;
pub const TILT_OBJECT: u64 = 0xF0018;
/// `0x0054A690`: the tilt part's move when it starts (`+0x50`, `+0x58`).
pub const TILT_NUDGE: Vec3 = Vec3::new(0.5, 0.0, 3.5);
/// `0x0054A690`: the motion flag (bit 10 of the first word) that hides the rubble.
pub const GAREKI_FLAG: u32 = 1 << 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `ba0015`.
    Tower,
    /// `ba0018`.
    Tilt,
}

/// One of the two tower objects.
#[derive(Component)]
pub struct NewTowerObj {
    pub kind: Kind,
    lib: MotionLib,
    player: MotionPlayer,
    /// The draws' mesh names and their own visibility (the children in order).
    meshes: Vec<(String, bool)>,
    /// The placed matrix.
    placed: Mat4,
    /// The placed matrix with the tilt part's move.
    base: Mat4,
    /// Static draws of other objects this one replaces when it appears
    /// (`TOWER`, `ba0012`).
    replaces: Vec<Entity>,
    shown: bool,
    started: bool,
    gareki_hidden: bool,
    /// Last mesh state applied: (after, gareki hidden).
    applied: Option<(bool, bool)>,
    /// Keyframed collision bodies and the bone each follows.
    bodies: Vec<(Movable, usize)>,
    last_pose: Vec<Mat4>,
    /// The bodies' physics state last applied (`0x00A8F690`).
    bodies_on: Option<bool>,
    pack: Option<mgrr_fx::PackId>,
}

/// Spawns the two tower objects of `pa15` (hidden); their static instances give way.
pub fn spawn(commands: &mut Commands, up: &mut Uploads, vfs: &GameVfs, stage: &StageInfo, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>, fx: &mut crate::fx::Effects) -> Vec<String> {
    if !stage.desc.phase.as_deref().is_some_and(|p| p.eq_ignore_ascii_case("pa15")) {
        return Vec::new();
    }
    let old: Vec<Entity> = stage.object_instances.iter().filter(|i| i.id.eq_ignore_ascii_case("ba0012")).map(|i| i.entity).collect();
    let mut banks = Vec::new();
    for (id, kind) in [("ba0015", Kind::Tower), ("ba0018", Kind::Tilt)] {
        let Some(inst) = stage.object_instances.iter().find(|i| i.id.eq_ignore_ascii_case(id)) else { continue };
        let path = format!("ba/{id}.dat");
        let files = match ObjectFiles::load(vfs, &path) {
            Ok(f) => f,
            Err(e) => {
                warn!("tower object {id}: {e:#}");
                continue;
            }
        };
        let Ok((wmb, tex)) = files.model() else { continue };
        let shared = up.shared_bytes();
        let shared_set = shared.as_deref().and_then(|b| mgrr_formats::wta::TextureSet::from_wtb(b).ok());
        let mut sets = vec![&tex];
        sets.extend(shared_set.iter());
        let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Stage), id, &wmb, &sets, true);
        let skeleton = Skeleton::from_wmb(&wmb);
        let lib = match MotionLib::load(files.dat.to_vec(), id, skeleton.clone()) {
            Ok(l) => l,
            Err(e) => {
                warn!("tower object {id} motions: {e:#}");
                continue;
            }
        };
        let pack = fx.lib.add_dat(vfs, &path).ok().flatten();
        commands.entity(inst.entity).insert(Visibility::Hidden);
        let root = commands
            .spawn((Transform::from_matrix(inst.transform), Visibility::Hidden, StageEntity, DespawnOnExit(AppState::InGame), Name::new(format!("{id} (NEWTOWER)"))))
            .id();
        let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
        let mut animator = Animator::controlled(skeleton);
        animator.joints = joints.clone();
        let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
        crate::render::spawn_model_draws(commands, root, &model, Some(&skin), true);
        let meshes = model.draws.iter().map(|d| (model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default(), d.visible)).collect();
        commands.entity(root).insert((
            animator,
            NewTowerObj {
                kind,
                lib,
                player: MotionPlayer::default(),
                meshes,
                placed: inst.transform,
                base: inst.transform,
                replaces: if kind == Kind::Tower { old.clone() } else { Vec::new() },
                shown: false,
                started: false,
                gareki_hidden: false,
                applied: None,
                bodies: Vec::new(),
                last_pose: Vec::new(),
                bodies_on: None,
                pack,
            },
        ));
        info!("tower object {id} at {:.1?}", inst.transform.w_axis.truncate());
        banks.push(path);
    }
    banks
}

impl NewTowerObj {
    fn play(&mut self, id: &str, name: &str) {
        let full = format!("{id}_{name}");
        if let Some(motion) = self.lib.motion(&full) {
            let seq = self.lib.seq(&full);
            self.player.play(Track { name: full, motion, seq, frame: 0.0, looping: false, loops: 0, root_scale: Vec3::ONE, mirror: false }, 0.0);
        } else {
            warn!("tower object: no motion {full}");
        }
    }
}

/// The bone a keyframed body of `ba0015_col.hkx` follows: its name's last
/// `_N` (`_000_0` bone 0, `_000_1` bone 1), else bone 0 (*inferred*).
fn body_bone(name: &str) -> usize {
    name.rsplit('_').next().and_then(|d| d.parse::<usize>().ok()).filter(|&d| d < 2 && name.contains("_000_")).unwrap_or(0)
}

/// The matrix RAY's stream paths use for `NEWTOWER`: bone 1's world matrix
/// (`0x00547990` reads `0x00A12210(1)` of `0xF0015`). *Inferred*: the exe's
/// index 1 is the model's second bone, as for the collision bodies; `None`
/// when the model has fewer bones.
/// Original: 0x00547990
pub fn bone1_matrix(base: Mat4, world: &[Mat4]) -> Option<Mat4> {
    world.get(1).map(|b| base * *b)
}

/// Fixed step (after `boss_tick`): shows / poses the tower objects.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    mut battle: ResMut<super::BossBattle>,
    clock: Res<GameClock>,
    time: Res<crate::blade::TimeScale>,
    mut queue: ResMut<SoundQueue>,
    mut world: Option<ResMut<CollisionWorld>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    mut objs: Query<(Entity, &mut NewTowerObj, &mut Animator, &mut Transform, &mut Visibility, &Children)>,
    mut other: Query<&mut Visibility, Without<NewTowerObj>>,
) {
    let flow = &mut battle.tower;
    flow.newtower = None;
    let scrub = flow.scrub_new.take();
    let (appear, after, tilt_started) = (flow.visible, flow.after, flow.tilt_started);
    let now = clock.seconds();
    // `ba0018`'s rubble flag, read first (`0x0054A690`: while its flag 10 is on).
    let mut cam_bone0: Option<Mat4> = None;
    let rubble = objs.iter().any(|(_, o, ..)| o.kind == Kind::Tilt && o.shown && o.player.flags().0 & GAREKI_FLAG != 0);
    for (e, mut o, mut anim, mut tf, mut vis, children) in &mut objs {
        let o = &mut *o;
        let id = if o.kind == Kind::Tower { "ba0015" } else { "ba0018" };
        // `0x00A8F690`: the physics off while hidden (startup `0x00404370`
        // and the disappear), on from the appear (`0x00A99170`).
        if o.bodies_on != Some(appear) {
            if let Some(w) = world.as_deref_mut() {
                let n = w.set_bodies(|b| b.source == id, appear);
                o.bodies_on = Some(appear);
                o.last_pose.clear();
                debug!("tower object {id}: {n} bodies {}", if appear { "on" } else { "off" });
            }
        }
        if !appear {
            if o.shown {
                // Back to the start (a restart of the battle).
                o.shown = false;
                o.started = false;
                o.gareki_hidden = false;
                o.applied = None;
                *vis = Visibility::Hidden;
            }
            continue;
        }
        if !o.shown {
            // `0x00A99170` (appear): visible; `TOWER` goes (`0x00A99210`).
            o.shown = true;
            *vis = Visibility::Visible;
            o.base = o.placed;
            *tf = Transform::from_matrix(o.placed);
            for r in &o.replaces {
                if let Ok(mut v) = other.get_mut(*r) {
                    *v = Visibility::Hidden;
                }
            }
            if o.kind == Kind::Tower {
                o.play(id, "0000");
            }
            info!("tower object {id} appears ({} draws, {} children, own visible {})", o.meshes.len(), children.len(), o.meshes.iter().filter(|m| m.1).count());
        }
        if o.kind == Kind::Tilt && tilt_started && !o.started {
            o.started = true;
            o.play(id, "0001");
            o.base = Mat4::from_translation(TILT_NUDGE) * o.base;
            info!("tower object {id}: the tilt starts");
        }
        let mut sounds = Vec::new();
        o.player.step(time.world, &mut sounds);
        if let (Some(v), true) = (scrub, o.kind == Kind::Tilt && o.started) {
            if let Some(t) = o.player.cur.as_mut() {
                t.frame = v * 60.0;
            }
        }
        for (frac, name) in sounds {
            queue.post(name, if o.kind == Kind::Tower { NEWTOWER_OBJECT } else { TILT_OBJECT }, now + frac / GameClock::HZ);
        }
        let a = &mut *anim;
        o.player.pose(&a.skeleton, &mut a.pose);
        a.set_pose();
        // The meshes are unskinned (no bone sets, no vertex bones): they follow bone 0
        // (*inferred*: `ba0018`'s tilt moves a model that has only that bone).
        *tf = Transform::from_matrix(o.base * a.world[0]);
        // `ba0018`'s bone 0 for the tower camera (`crate::tower_cam`).
        if o.kind == Kind::Tower {
            battle.tower.newtower = bone1_matrix(o.base, &a.world);
        } else {
            cam_bone0 = Some(o.base * a.world[0]);
        }
        // Mesh states by name (`0x00D60590`, `0x0054A690`, `0x00549250`).
        o.gareki_hidden |= rubble;
        let state = (after, o.gareki_hidden);
        if o.applied != Some(state) {
            o.applied = Some(state);
            for (i, c) in children.iter().enumerate() {
                let Some((name, own)) = o.meshes.get(i) else { continue };
                let on = *own && (!name.contains("_before") || !after) && (!name.contains("_after") || after) && (!name.contains("gareki") || !o.gareki_hidden);
                if let Ok(mut v) = other.get_mut(c) {
                    *v = if on { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
        }
        // The keyframed collision follows the bones.
        if let Some(w) = world.as_deref_mut() {
            if o.bodies.is_empty() {
                for bone in 0..a.skeleton.bones.len().min(2) {
                    let m = w.movable(|b| b.source == id && body_bone(&b.name) == bone);
                    o.bodies.push((m, bone));
                }
            }
            let (root, inv_placed) = (o.base, o.placed.inverse());
            let poses: Vec<Mat4> = o.bodies.iter().map(|(_, bone)| root * a.world[*bone] * inv_placed).collect();
            if poses != o.last_pose {
                let moves: Vec<(&Movable, Mat4)> = o.bodies.iter().map(|(m, _)| m).zip(poses.iter().copied()).collect();
                w.move_bodies(&moves);
                o.last_pose = poses;
            }
        }
        // Its motion's `EffectTrack`.
        let fired = o.player.effects_fired.clone();
        if let (Some(fx), Some(pack)) = (fx.as_mut(), o.pack) {
            let owner = crate::fx::owner_of(e);
            let root = tf.to_matrix();
            for es in fired {
                let local = Mat4::from_translation(es.offset) * Mat4::from_scale(Vec3::splat(es.scale.max(0.01)));
                fx.spawn_attached(pack, es.eff_no, root * local, crate::fx::attach_of(root, a), None, local, Some(owner));
            }
        }
    }
    battle.tower.cam.subject.tilt_bone0 = cam_bone0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone1_matrix_is_placed_bone_one() {
        let base = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0));
        let world = [Mat4::IDENTITY, Mat4::from_translation(Vec3::new(0.0, 5.0, 0.0))];
        let m = bone1_matrix(base, &world).unwrap();
        assert!((m.transform_point3(Vec3::ZERO) - Vec3::new(10.0, 5.0, 0.0)).length() < 1e-5);
        assert!(bone1_matrix(base, &world[..1]).is_none());
    }
}
