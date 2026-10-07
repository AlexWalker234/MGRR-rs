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
    let bells: Vec<_> = stage.object_instances.iter().filter(|i| i.id.eq_ignore_ascii_case("ba0017")).cloned().collect();
    if bells.is_empty() {
        return Vec::new();
    }
    let files = match ObjectFiles::load(vfs, "ba/ba0017.dat") {
        Ok(f) => f,
        Err(e) => {
            warn!("bell tower: {e:#}");
            return Vec::new();
        }
    };
    let Ok((wmb, tex)) = files.model() else { return Vec::new() };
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
    vec!["ba/ba0017.dat".to_string()]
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
