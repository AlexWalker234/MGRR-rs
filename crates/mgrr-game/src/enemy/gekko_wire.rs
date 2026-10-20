//! The Gekko's wire in the world: the `Em0030Wire` object (`0x3030B`), its
//! model, its hit on Raiden and Raiden's half of the tug of war.
//!
//! `em0030/wire.rs`, `grab.rs` and `requests.rs` are the pure rules; this is
//! the entity side.
//!
//! * **The object.** `Em0030Wire` draws the weapon model `wp030b`
//!   (`MESH_tentacle_all`, 21 bones hanging 8 m along -Y) and plays the
//!   `wp030b_*` motions of the Gekko's animation map: the units with `other`
//!   `0x1030B` (`0x176` / `0x177` while it is thrown, `0x17F` / `0x181` /
//!   `0x182` / `0x183` while it pulls) are the same motion numbers as the
//!   Gekko's own (`0x173` / `0x174`, `0x179` / `0x17B` / `0x17C` / `0x17D`)
//!   and Raiden's (`0x185` / `0x187` / `0x188` / `0x189`, `Pl0010_9028` ..
//!   `902c` in `em003f.dat`): the three play side by side.
//! * **The hit.** The throw motion `wp030b_2402` carries an attack window
//!   `No` 22 (`0x16`, the grab record of `wire::hit_record`) on bone 19; a
//!   hit on Raiden reserves hit kind `0x32` on both (`wire::grab`), the Gekko
//!   takes `0xA0002` (`Gekko::start_wire_grab`), the wire its pull and Raiden
//!   his action `0xE4` (`0x00B659E0`, message `0x32` of `0x00BF5690`).
//! * **Raiden's half** (`0x00B659E0`, as a scripted event): while the Gekko
//!   stays in `0xA0002` he plays unit `0x185`, then `0x187` / `0x188` /
//!   `0x189` when the tug sets step 2 / 4 / 6 on him; his motion frame
//!   follows the Gekko's; unless his motion flag 22 is up he is placed at the
//!   Gekko's position + the motion's root offset turned by the Gekko's
//!   matrix, yaw = the Gekko's + the root's. The mash is any press
//!   (`0x00B7A7C0`), the prompt mask `0x4000` (`0x00CBC8F0`); the Gekko's
//!   win hurts him three times (battle parameters `0x1F..0x21`), then
//!   `0xCD` or the death; his win ends the action (`vtable +0x388(0)`).
//!
//! Inferred: the wire is placed like Raiden (the Gekko's position + its own
//! motion's root offset in the Gekko's frame; the exe's wire has no placing
//! code of its own and the spawn call carries no position); the frame sync
//! of Raiden and the wire to the Gekko's frame (`0x00407B40` / `0x004B4C60`);
//! the time scale of the wire is the world's. Not ported: the camera calls
//! (`0x00DC1270`, `0x00B80920`, `0x00DB3E80`, `0x00BA6810`), the weapon call
//! `0x008E3C10`, the knock-back record `0x17` (window in `wp030b_902b`: its
//! target is not known), hit kind `0x33`.

use super::brain::Brain;
use super::em0030::wire::{self, Cmd, Wire, WireAction};
use super::em0030::{action, grab, requests, GrabEvent, TugWorld, WireEvent};
use super::Enemy;
use crate::anim::Animator;
use crate::collision::CollisionWorld;
use crate::combat::{volume, Combat};
use crate::game::{AppState, GameClock};
use crate::player::controller::{Act, Controller};
use crate::player::motion::{MotionLib, MotionPlayer, Track};
use crate::player::Player;
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model, GameModel};
use crate::stage::{StageEntity, StageInfo, Uploads};
use anyhow::Result;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use mgrr_anim::Skeleton;
use mgrr_formats::wta::TextureSet;

/// `0x00CBC8F0(0x4000, 1)`: the mask of the tug's mash prompt.
pub const MASH_PROMPT: u32 = 0x4000;
/// Raiden's units in the tug (`0x00B659E0`): the catch and the three steps.
const RAIDEN_UNITS: [(u32, u32); 4] = [(0, 0x185), (2, 0x187), (4, 0x188), (6, 0x189)];
/// The `wp030b` attack `No` of the grab record (`wire::hit_record(0x16)`).
const GRAB_ATTACK: u32 = 0x16;
/// Raiden's motion flag that releases his placement (`0x00A8C760(0x16)`).
const FREE_FLAG: u32 = 22;

/// The wire model and what its motions need.
#[derive(Resource, Clone)]
pub struct GekkoWireAsset {
    pub model: GameModel,
    pub skeleton: Skeleton,
    pub inverse_bindposes: Handle<SkinnedMeshInverseBindposes>,
    /// `em003f.dat` (the `wp030b_*` motions and the animation map).
    pub lib_bytes: std::sync::Arc<Vec<u8>>,
}

/// Loads the wire model (`wp/wp030b.dat`) next to the Gekko class.
pub fn load_asset(up: &mut Uploads, stage: &StageInfo, vfs: &crate::game::GameVfs, class: &super::assets::GekkoClass, shared: Option<&TextureSet>, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>) -> Result<GekkoWireAsset> {
    let files = mgrr_vfs::object::ObjectFiles::load(vfs, "wp/wp030b.dat").map_err(|e| anyhow::anyhow!("wp/wp030b.dat: {e:#}"))?;
    let (wmb, tex) = files.model()?;
    let mut sets: Vec<&TextureSet> = vec![&tex];
    sets.extend(shared);
    let mut u = up.upload(&stage.lighting, Some(&stage.scene), Category::Player);
    let model = upload_model(&mut u, "wp030b", &wmb, &sets, true);
    let skeleton = Skeleton::from_wmb(&wmb);
    let inverse_bindposes = inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb)));
    Ok(GekkoWireAsset { model, skeleton, inverse_bindposes, lib_bytes: std::sync::Arc::new(class.lib_bytes.clone()) })
}

/// One `Em0030Wire` object.
#[derive(Component)]
pub struct WireBody {
    pub owner: Entity,
    lib: MotionLib,
    player: MotionPlayer,
    pub wire: Wire,
    /// The object exists (thrown, not yet dropped); hidden otherwise.
    pub live: bool,
    /// Raiden is caught: his step in `0xE4` (`+0x61C`).
    pub caught: Option<u32>,
}

/// The effect zones of Raiden's work (`+0x297C`, 0x20 bytes each: centre,
/// radius `+0x10`, timer `+0x14`, kind `+0x1C`; `0x00BC39F0` adds one of kind
/// 0, `0x00BC3B00` of kind 1; `0x00BC3C20` is the point test). The Gekko
/// reacts to the kind-0 ones (`requests::zone_request`). The producers (the
/// smoke bullets `0x00AD30A0` / `0x00AD33B0` / `0x00AE32E0`, `0x0052FF40`)
/// are not in the port, so in R-00 the list stays empty.
#[derive(Resource, Debug, Default, Clone)]
pub struct EffectZones {
    pub zones: Vec<Zone>,
}

#[derive(Debug, Clone, Copy)]
pub struct Zone {
    pub center: Vec3,
    pub radius: f32,
    /// Frames left.
    pub timer: f32,
    pub kind: u8,
}

/// Capacity `+0x2980` is not traced; the list is unbounded here.
impl EffectZones {
    /// Original: 0x00BC39F0 / 0x00BC3B00 (add a zone of kind 0 / 1).
    pub fn add(&mut self, kind: u8, center: Vec3, radius: f32, frames: f32) {
        self.zones.push(Zone { center, radius, timer: frames, kind });
    }

    /// Original: 0x00BC3C20 (point test): inside a zone of `kind` with the
    /// radius grown by `margin`.
    pub fn inside(&self, kind: u8, p: Vec3, margin: f32) -> bool {
        self.zones.iter().any(|z| z.kind == kind && p.distance_squared(z.center) < (z.radius + margin) * (z.radius + margin))
    }

    /// Original: 0x00BC3690 (the timers run down by the frame time).
    pub fn tick(&mut self, dt: f32) {
        for z in &mut self.zones {
            z.timer -= dt;
        }
        self.zones.retain(|z| z.timer > 0.0);
    }
}

/// The wire units' motions: the unit's name in the Gekko's map, as the
/// weapon's file (`other` `0x1030B` → `wp030b_<name4>`).
fn wire_motion(unit: &crate::player::motion::AnimUnit) -> String {
    let name4 = unit.motion.rsplit('_').next().unwrap_or("");
    format!("wp{:04x}_{name4}", unit.other & 0xFFFF)
}

fn track_of(lib: &mut MotionLib, unit: u32, weapon: bool) -> Option<Track> {
    let u = lib.map.get(unit).cloned()?;
    let name = if weapon { wire_motion(&u) } else { u.motion.clone() };
    let m = lib.motion(&name)?;
    let seq = lib.seq(&name);
    Some(Track { name, motion: m, seq, frame: u.start_frame.unwrap_or(0.0), looping: u.looping, loops: 0, root_scale: Vec3::ONE, mirror: u.mirror })
}

fn spawn_wire(commands: &mut Commands, asset: &GekkoWireAsset, owner: Entity, pos: Vec3, yaw: f32) {
    let lib = match MotionLib::load((*asset.lib_bytes).clone(), "em0030", asset.skeleton.clone()) {
        Ok(l) => l,
        Err(e) => {
            warn!("Em0030Wire motions: {e:#}");
            return;
        }
    };
    let mut animator = Animator::controlled(asset.skeleton.clone());
    animator.set_pose();
    let root = commands
        .spawn((Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)), Visibility::Visible, StageEntity, DespawnOnExit(AppState::InGame), Name::new("Em0030Wire")))
        .id();
    let joints: Vec<Entity> = (0..=asset.skeleton.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), ChildOf(root))).id()).collect();
    animator.joints = joints.clone();
    let skin = SkinnedMesh { inverse_bindposes: asset.inverse_bindposes.clone(), joints };
    for d in &asset.model.draws {
        let mut e = commands.spawn((
            Mesh3d(d.mesh.clone()),
            MeshMaterial3d(asset.model.materials[d.material].clone()),
            Transform::IDENTITY,
            if d.visible { Visibility::Inherited } else { Visibility::Hidden },
            ChildOf(root),
        ));
        if d.skinned {
            e.insert(skin.clone());
        }
        crate::render::cull_draw(&mut e, d, Some(&skin));
    }
    commands.entity(root).insert((WireBody { owner, lib, player: MotionPlayer::default(), wire: Wire { action: WireAction::Hold, ..Default::default() }, live: true, caught: None }, animator));
}

/// Raiden's hit from the tug (`vtable +0x30C`): the damage taken off his life.
fn hurt_raiden(ctl: &mut Controller, damage: i32) {
    ctl.hp = (ctl.hp - damage).max(if ctl.undying { 1 } else { 0 });
    ctl.life = ctl.hp as f32 / crate::player::controller::MAX_HP as f32;
}

/// The wire, the tug and Raiden's half, one Gekko at a time.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn gekko_wire(
    mut commands: Commands,
    asset: Option<Res<GekkoWireAsset>>,
    time: Res<crate::blade::TimeScale>,
    world: Option<Res<CollisionWorld>>,
    mut combat: ResMut<Combat>,
    mut zones: ResMut<EffectZones>,
    clock: Res<GameClock>,
    mut queue: ResMut<crate::audio::SoundQueue>,
    mut player: Query<(&mut Controller, &mut Transform, Option<&Animator>), With<Player>>,
    mut enemies: Query<(Entity, &Enemy, &mut Brain), Without<Player>>,
    mut wires: Query<(Entity, &mut WireBody, &mut Animator, &mut Transform, &mut Visibility), (Without<Enemy>, Without<Player>)>,
) {
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    zones.tick(time.world);
    let now = clock.seconds();
    let mut alive_owners = Vec::new();
    let mut player = player.single_mut().ok();
    for (e, en, mut brain) in &mut enemies {
        let Brain::Gekko(g) = &mut *brain else { continue };
        if !en.active {
            continue;
        }
        alive_owners.push(e);
        // `0x00B6FC90` → `0x00B68090`: the zone reaction.
        let inside = zones.inside(0, g.body.pos, requests::zone_margin(g.zone_seen));
        g.zone_request(inside, false, false);
        let mut body = wires.iter_mut().find(|w| w.1.owner == e);
        // The throw's calls: create / drop the wire.
        for ev in g.take_wire_events() {
            match ev {
                WireEvent::Create => {
                    if let Some((_, wb, anim, _, vis)) = body.as_mut() {
                        wb.live = true;
                        wb.wire = Wire { action: WireAction::Hold, ..Default::default() };
                        wb.player = MotionPlayer::default();
                        anim.pose = anim.skeleton.bind_pose();
                        anim.set_pose();
                        **vis = Visibility::Visible;
                    } else if let Some(a) = asset.as_deref() {
                        spawn_wire(&mut commands, a, e, g.body.pos, g.yaw);
                    }
                }
                WireEvent::Drop => {
                    if let Some((_, wb, _, _, vis)) = body.as_mut() {
                        wb.live = false;
                        **vis = Visibility::Hidden;
                    }
                }
            }
        }
        let Some((_, wb, anim, tf, vis)) = body.as_mut() else {
            // No wire body yet (just spawned) or none: the tug can't run.
            g.grab_events.clear();
            g.tug_world = TugWorld::default();
            continue;
        };
        // A hit that leaves the throw drops the wire (`0x00B6BE30` →
        // `0x00B66A90`; *inferred* from the caller list).
        if wb.live && wb.wire.action == WireAction::Hold && !matches!(g.action, action::WIRE_THROW) {
            wb.live = false;
            **vis = Visibility::Hidden;
        }
        // The tug's calls on Raiden and the wire.
        for ev in std::mem::take(&mut g.grab_events) {
            match ev {
                GrabEvent::SetSteps(n) => {
                    wb.wire.set_step(n);
                    if wb.caught.is_some() {
                        wb.caught = Some(n);
                    }
                }
                GrabEvent::PromptY => combat.struggle_prompt = Some(MASH_PROMPT),
                GrabEvent::HurtRaiden(d) => {
                    if let Some((ctl, _, _)) = player.as_mut() {
                        hurt_raiden(ctl, d);
                        info!("Gekko's wire: {d} damage (life {:.2})", ctl.life);
                    }
                }
                GrabEvent::Finish(f) => {
                    wb.caught = None;
                    if let Some((ctl, _, _)) = player.as_mut() {
                        if ctl.act == Act::Event {
                            match f {
                                // Raiden gone: nothing to give back.
                                grab::Finish::Aborted => {}
                                // `vtable +0x388(0)`: back to the ground.
                                grab::Finish::RaidenWon { .. } => ctl.end_scripted(Vec3::ZERO, world),
                                // `0xCD` (`0xDB` without life: his death).
                                grab::Finish::GekkoWon { .. } => ctl.end_grab(0xCD),
                            }
                        }
                    }
                    info!("Gekko's wire: the tug is over ({f:?})");
                }
            }
        }
        let dt = time.world;
        // The wire's update (`0x00B70D90`).
        if wb.live {
            let finished = wb.player.finished();
            let cmds = wb.wire.update(dt, finished, true);
            for c in cmds {
                match c {
                    Cmd::PlayOnLink { unit, .. } => {
                        if let Some(t) = track_of(&mut wb.lib, unit, true) {
                            wb.player.play(t, 0.0);
                        }
                    }
                    Cmd::SyncFrameFromGekko => {
                        if let (Some(f), Some(t)) = (g.motion.cur.as_ref().map(|t| t.frame), wb.player.cur.as_mut()) {
                            t.frame = f;
                        }
                    }
                    Cmd::Step => {
                        let mut sounds = Vec::new();
                        wb.player.step(dt, &mut sounds);
                        for (_, name) in sounds {
                            queue.post(name, en.object, now);
                        }
                    }
                }
            }
            // Pose and place: the Gekko's frame + the motion's root.
            let a: &mut Animator = &mut **anim;
            wb.player.pose(&a.skeleton, &mut a.pose);
            a.set_pose();
            // *Inferred*: the wire sits at the Gekko (its root motion is the
            // Gekko's own, already in `body`), so no root offset is applied.
            **tf = Transform::from_translation(g.body.pos).with_rotation(Quat::from_rotation_y(g.yaw));
        }
        let Some((ctl, ptf, panim)) = player.as_mut() else { continue };
        // The hit on Raiden: the throw's window `No` 22 (`wire::hit_record`).
        if wb.live && wb.wire.action == WireAction::Hold && wb.caught.is_none() {
            // The wire's `AttackTrack` window is an attack collision
            // (`0x00A9F960`, its record by `0x00B682C0`): it meets Raiden's
            // body `DefenseCol` (set 0), as the other enemy blows.
            let bone0 = panim.and_then(|a| a.bone_world(0)).map(|b| ptf.to_matrix() * b);
            let cap = crate::player::attack_collision::body_hurtbox(bone0, ctl.body.pos);
            let s = wb.player.cur.as_ref().map_or(0.0, |t| t.seconds());
            let windows: Vec<_> = wb.player.cur.as_ref().map(|t| t.seq.attacks.iter().filter(|a| a.no == GRAB_ATTACK && s >= a.start && s <= a.end).copied().collect()).unwrap_or_default();
            let root = tf.to_matrix();
            let touched = windows.iter().any(|a| {
                let frame = match a.parts {
                    -1 | 3840 => Some(root),
                    p => anim.bone_world(p as i16).map(|b| root * b),
                };
                frame.is_some_and(|f| volume(a, f).hits_capsule(cap.0, cap.1, cap.2))
            });
            let record = wire::hit_record(GRAB_ATTACK as i16);
            if touched && record.is_some_and(|r| wire::grab(r.kind, g.can_take_hit_kind(0x32, false), true, ctl.can_be_grabbed()) == wire::GrabOutcome::Reserved) && g.start_wire_grab() {
                // Kind 0x32 on the three: the wire pulls, Raiden is caught.
                wb.wire.action = wire::start_hit_kind(0x32, true).unwrap_or(WireAction::Pull);
                wb.wire.step = 0;
                wb.caught = Some(0);
                for (_, se) in ctl.start_scripted(Act::Event) {
                    queue.post(se, crate::player::PLAYER_OBJECT, now);
                }
                if ctl.lib.member("pl0010_9028.mot").is_none() {
                    if let Some(a) = asset.as_deref() {
                        if let Err(err) = ctl.lib.add_dat((*a.lib_bytes).clone()) {
                            warn!("Raiden's paired motions: {err:#}");
                        }
                    }
                }
                info!("Gekko's wire caught Raiden (action 0xE4)");
            }
        }
        // Raiden's action `0xE4` (`0x00B659E0`).
        if let Some(step) = wb.caught {
            if g.action != action::WIRE_TUG || ctl.act != Act::Event {
                // The Gekko left the tug (or something took Raiden): give
                // him back, camera and link cleared.
                if ctl.act == Act::Event {
                    ctl.end_scripted(Vec3::ZERO, world);
                }
                wb.caught = None;
            } else {
                if let Some((_, unit)) = RAIDEN_UNITS.iter().find(|(s, _)| *s == step) {
                    // The unit is in the Gekko's map (`other` `0x20010`: Raiden's
                    // `Pl0010_90xx` out of `em003f.dat`).
                    if let Some(u) = g.lib.map.get(*unit).cloned() {
                        ctl.script_motion(&u.motion, 0.0, u.looping);
                        wb.caught = Some(step + 1);
                    }
                }
                // Following the Gekko's motion frame (*inferred*).
                if let (Some(f), Some(t)) = (g.motion.cur.as_ref().map(|t| t.frame), ctl.player.cur.as_mut()) {
                    t.frame = f;
                }
                // Placed by the motion's root unless its flag 22 is up.
                if ctl.player.flags().0 & (1 << FREE_FLAG) == 0 {
                    if let Some(t) = ctl.player.cur.as_ref() {
                        let (off, rot) = t.motion.sample_root(t.frame);
                        ctl.body.pos = g.body.pos + Quat::from_rotation_y(g.yaw) * off;
                        ctl.body.vel_y = 0.0;
                        ctl.yaw = crate::player::controller::wrap_angle(g.yaw + rot.y);
                        **ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
                    }
                }
            }
        }
        // What the tug sees next frame (`0x00B7A7C0`: one for any bit of
        // the pressed word `+0xCFC`, one for the stick push `+0x2600`).
        g.tug_world = TugWorld {
            raiden_present: wb.caught.is_some() && ctl.act == Act::Event,
            wire_present: wb.live,
            presses: grab::mash_count(ctl.work.pad.block.pressed != 0, ctl.stick_cmd.tap),
            raiden_dead: ctl.hp <= 0,
        };
    }
    // A Gekko gone (killed away, removed): its wire goes, Raiden is let go.
    for (ent, wb, _, _, _) in &mut wires {
        if !alive_owners.contains(&wb.owner) {
            if wb.caught.is_some() {
                if let Some((ctl, _, _)) = player.as_mut() {
                    if ctl.act == Act::Event {
                        ctl.end_scripted(Vec3::ZERO, world);
                    }
                }
            }
            commands.entity(ent).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_test_by_radius_and_margin() {
        let mut z = EffectZones::default();
        z.add(0, Vec3::ZERO, 10.0, 600.0);
        z.add(1, Vec3::new(100.0, 0.0, 0.0), 10.0, 60.0);
        assert!(z.inside(0, Vec3::new(9.0, 0.0, 0.0), 0.0));
        assert!(!z.inside(0, Vec3::new(11.0, 0.0, 0.0), 0.0));
        // The 2 m margin once the Gekko has been inside.
        assert!(z.inside(0, Vec3::new(11.0, 0.0, 0.0), 2.0));
        // Kinds are apart.
        assert!(!z.inside(0, Vec3::new(100.0, 0.0, 0.0), 0.0));
        assert!(z.inside(1, Vec3::new(100.0, 0.0, 0.0), 0.0));
        z.tick(61.0);
        assert!(!z.inside(1, Vec3::new(100.0, 0.0, 0.0), 0.0));
        assert!(z.inside(0, Vec3::ZERO, 0.0));
    }

    #[test]
    fn wire_motion_names_the_weapon_file() {
        let u = crate::player::motion::AnimUnit {
            id: 0x176,
            motion: "Pl030b_2400".into(),
            other: 0x1030B,
            looping: false,
            interpolate: None,
            start_frame: None,
            cancel_start: -1,
            cancel_valid: 0,
            mirror: false,
            y_translate_ease_off: false,
            z_translate_ease_off: false,
            cancel_to_landing: true,
            cancel_to_free_fall: true,
        };
        assert_eq!(wire_motion(&u), "wp030b_2400");
    }
}
