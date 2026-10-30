//! Enemies (subsystem 13 / 13b, `docs/enemies.md`): the phase's `EnemySet`
//! spawned as the exe places them (on the chosen difficulty), the classes
//! `Em0010` (cyborg soldiers with blade, assault rifle or RPG,
//! `em0010.rs`) and `Em0030` (the Gekko, `em0030.rs`) behind one `Brain`
//! (`brain.rs`), their hit bodies, weapons, effects and sounds; the
//! soldiers' bullets and rockets (`gun.rs`); battle between Raiden and them
//! is `crate::combat`.
//!
//! Per tick (`GameSet::Objects`, after the player, before the cuts):
//! `enemy_tick` runs each active enemy (sight, action, motion, capsule),
//! poses its skeleton, starts its motion's `EffectTrack` effects and posts
//! its sounds; `combat::resolve` then checks the attack volumes both ways,
//! parries, Blade Mode cuts and Zandatsu targets; `gun::fly` moves the
//! projectiles; `waves` wakes the next wave when one is cleared.

pub mod assets;
pub mod bezier_path;
pub mod brain;
pub mod alert;
pub mod caution;
pub mod soldier_partner;
pub mod noise;
pub mod search;
pub mod cut;
pub mod cutinfo;
pub mod cut_permit;
pub mod em0010;
pub mod em0020;
pub mod em0030;
pub mod gun;
pub mod impact_wave;
pub mod ray;
pub mod sam_finish;
pub mod gekko_wire;
pub mod sam_grab;
pub mod hits;
pub mod item;
pub mod kill_reg;
pub mod item_collect;
pub mod item_manager;
pub mod item_object;
pub mod item_possession;
pub mod item_stage_drop;
pub mod lockon;
pub mod lockon_list;
pub mod lock_list;
pub mod action_points;
pub mod low_check;
pub mod zan_list;
pub mod zan_cut;
pub mod zan_marker;
pub mod zan_marker_update;
pub mod manager_lists;
pub mod path_graph;
pub mod path_walker;
pub mod path_load;
pub mod path_archive;
pub mod set;
pub mod zan_query;
pub mod msg_queue;

use crate::anim::Animator;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::render::d3d::Category;
use crate::render::model::{inverse_bindposes, upload_model};
use crate::stage::{StageEntity, StageInfo, Uploads};
use anyhow::{Context as ContextExt, Result};
use assets::{EnemyBody, GekkoClass, HitBody, RayClass, SamClass, SoldierClass, WeaponAsset};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use brain::{Brain, Class};
use mgrr_anim::Skeleton;
use mgrr_formats::wta::TextureSet;
use set::{EnemySet, SetInfo};
use std::collections::HashMap;
use std::sync::Arc;

/// Sound game objects of enemies: `ENEMY_OBJECT_BASE + index`.
pub const ENEMY_OBJECT_BASE: mgrr_audio::GameObject = 200;
/// The soldier's right hand (`Em0010_drawBlade` `0x00B3A190` attaches the
/// weapon here) and the hip holder of the sheathed blade (`0x00B3A290`).
pub const HAND_BONE: i16 = 0x009;
pub const HIP_BONE: i16 = 0xA00;
/// The chest bone of both classes (`0x003`).
pub const CHEST_BONE: i16 = 0x003;

/// A weapon an enemy carries.
pub struct Mount {
    pub entity: Entity,
    /// (bone, pose) in the hand / when sheathed (the weapon's `_0001` /
    /// `_0000` motion frame 0).
    pub drawn: (i16, Mat4),
    pub sheathed: (i16, Mat4),
    /// The muzzle in the weapon's frame (the far end of its model along +Z).
    pub muzzle: Vec3,
    /// The Gekko's guns ride their mounts always.
    pub fixed: bool,
}

/// An enemy on the stage.
#[derive(Component)]
pub struct Enemy {
    pub info: SetInfo,
    pub index: usize,
    pub class: Class,
    pub object: mgrr_audio::GameObject,
    pub hit_bodies: Arc<Vec<HitBody>>,
    /// Draw entities with their WMB mesh names and default visibility.
    pub draws: Vec<(Entity, String, bool)>,
    pub weapons: Vec<Mount>,
    pub body: Arc<cut::CutSource>,
    /// The wave it belongs to (0 = from the start) and whether it runs.
    pub wave: usize,
    pub active: bool,
    pub shots: u32,
    /// The last visibility applied per draw (to touch only changes).
    vis_state: Vec<bool>,
    /// A Zandatsu gut was taken out of it (`+0xBFC`, set by `0x00C5F540`):
    /// no item drop then (`0x00ACF6E0`).
    pub gut_taken: bool,
    /// Counted as a kill by the game work (`0x00AC8710` registers once).
    pub kill_counted: bool,
    /// Its blended material copies once its mesh alpha drops
    /// (`Brain::mesh_alpha`, `render::fade`).
    pub fade: crate::render::fade::MeshFade,
    /// The cut control's gate words (`+0x370` `+0x00..+0x08`,
    /// [`cut_permit`]): `None` when it has no cut control on this path
    /// (no cut data, RAY, Sam).
    pub cut_permit: Option<mgrr_cut::permit::CutPermit>,
}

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
    pub limbs: usize,
}

/// The enemies the BGM director sees (`0x00C27930` nearest enemy,
/// `0x00C3CB10` in combat), `None` = no enemies on the stage.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct EnemyPresence(pub Option<mgrr_audio::bgm::EnemyInfo>);

/// One Zandatsu "gut" object (`BehaviorDatsu`): the soldier's spine `et0501`
/// (object `0x40501`, "gut": vertebrae `naizou_*`, glow `blue_*`, a 41-bone
/// chain) or the Gekko's `et0520` (`0x40520`, "mechanical"), skinned and
/// posed by its own motions (`docs/combat.md` "Spine").
#[derive(Clone)]
pub struct GutModel {
    pub model: crate::render::model::GameModel,
    pub skeleton: Skeleton,
    pub inverse_bindposes: Handle<SkinnedMeshInverseBindposes>,
    /// The appear motion (`0001`, played at 2×) then the held one (`0002`
    /// for the gut, `0000` for the mechanical one): `0x00AE4160` /
    /// `0x00AE4460`.
    pub motions: Vec<mgrr_anim::Motion>,
}

/// The gut models, by the enemy class whose datsu target makes them.
#[derive(Resource, Clone, Default)]
pub struct SpineModel {
    /// `et0501` (soldiers, entry type 2).
    pub gut: Option<GutModel>,
    /// `et0520` (Gekko, entry type 4).
    pub mechanical: Option<GutModel>,
}

impl SpineModel {
    pub fn for_class(&self, class: Class) -> Option<&GutModel> {
        match class {
            Class::Gekko => self.mechanical.as_ref().or(self.gut.as_ref()),
            _ => self.gut.as_ref(),
        }
    }
}

/// Loads a gut object's model (skinned) and its two motions.
fn load_gut(up: &mut Uploads, stage: &StageInfo, vfs: &GameVfs, name: &str, held: &str, shared: Option<&TextureSet>, inv_bind: &mut Assets<SkinnedMeshInverseBindposes>) -> Result<GutModel> {
    let path = format!("et/{name}.dat");
    let files = mgrr_vfs::object::ObjectFiles::load(vfs, &path)?;
    let (wmb, tex) = files.model()?;
    let mut sets: Vec<&TextureSet> = vec![&tex];
    sets.extend(shared);
    let mut u = up.upload(&stage.lighting, Some(&stage.scene), Category::Player);
    let model = upload_model(&mut u, name, &wmb, &sets, true);
    // The glow tint `0x00AC6A70` is per gut object and live: each gut gets
    // its own copies of its glow draws' materials (`render::mesh_colour`,
    // `combat::spine_pose`).
    info!(
        "Zandatsu gut {name}: draws {:?}",
        model.draws.iter().map(|d| (model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default(), d.visible, d.material)).collect::<Vec<_>>()
    );
    let skeleton = Skeleton::from_wmb(&wmb);
    let bytes = vfs.read(&path)?;
    let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
    let mut motions = Vec::new();
    for m in ["0001", held] {
        let file = format!("{name}_{m}.mot");
        let data = dat.get(&file).with_context(|| format!("{file} not in {path}"))?;
        motions.push(mgrr_anim::Motion::bind(&mgrr_formats::mot::Mot::parse(data)?, &skeleton));
    }
    let inverse_bindposes = inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb)));
    Ok(GutModel { model, skeleton, inverse_bindposes, motions })
}

/// The shared attack cooldown of the enemies (`0x00C27260` arms it, in
/// seconds × 60; `0x00C15850` tests it): one attack starts at a time.
/// `.1` is the second cooldown (`EnemyQueries +0x48`, `0x00C272A0` /
/// `0x00C158C0`), armed by the Gekko legs' attack permits.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct AttackCooldown(pub f32, pub f32);

/// Effect packs of the enemy classes and their weapons.
#[derive(Resource, Debug, Default, Clone)]
pub struct EnemyPacks {
    /// By `EffDataId` (`0x20010` → `em0012.dat`'s `em0010.eff`, `0x20030` →
    /// `em003f.dat`'s `em0030.eff`).
    pub by_object: HashMap<u32, mgrr_fx::PackId>,
    /// The rifle's muzzle flash pack (`wp0040`, `EffectBullet` ShotEffData).
    pub rifle: Option<mgrr_fx::PackId>,
    pub rpg: Option<mgrr_fx::PackId>,
}

/// Sound banks the placed enemies need beyond `--sound-banks` (RAY's).
#[derive(Resource, Debug, Default, Clone)]
pub struct ExtraBanks(pub Vec<String>);

/// Waves: enemies of later waves wait (hidden) until the earlier waves are
/// cleared (DEVIATION: the game requests corps from its trigger scripts
/// `<phase>.trg`, subsystem 15; `--waves` chains the `--enemies` corps).
/// The wave of corps held for a trigger's `EnemyByNumber`.
pub const HELD_WAVE: usize = usize::MAX;

/// Corps numbers a phase's `EnemyByNumber` actions (0xE, word 0) request.
pub fn trigger_corps(trg: &mgrr_formats::trg::Trg) -> Vec<usize> {
    fn walk(a: &mgrr_formats::trg::Action, out: &mut Vec<usize>) {
        if a.kind == mgrr_formats::trg::act::ENEMY_BY_NUMBER {
            let c = a.param(0) as usize;
            if !out.contains(&c) {
                out.push(c);
            }
        }
        for c in &a.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    for t in &trg.triggers {
        walk(&t.action, &mut out);
    }
    out
}

/// Corps requested by the triggers this tick (`EnemyByNumber`), and corps
/// cleared (`EnemyClearByNumber`).
#[derive(Resource, Debug, Default)]
pub struct CorpsRequests(pub Vec<usize>, pub Vec<usize>);

/// The enemy messages' ids (`0x01D64334`: name hash → id, filled in this
/// order by the static initialiser `0x014B13F0`; `MSG_ESCAPE_DIVE_KOGEKKO`
/// goes elsewhere).
pub const MESSAGES: [(&str, u8); 35] = [
    ("MSG_UP_CAUTIONLV1", 0x1),
    ("MSG_UP_CAUTIONLV2", 0x2),
    ("MSG_PL_FOUND", 0x3),
    ("MSG_EM0040_DEAD", 0x4),
    ("MSG_ARMORED_CAR_OPENED", 0x5),
    ("MSG_ARMORED_CAR_GETTINGOFF", 0x6),
    ("MSG_START_GENERATE", 0x7),
    ("MSG_START_ESCAPE", 0x8),
    ("MSG_PL_FIRE_ROCKET", 0x9),
    ("MSG_START_ATTACK", 0xa),
    ("MSG_INITMOVE_START", 0xb),
    ("MSG_GATHERING_KOGEKKO", 0xc),
    ("MSG_GATHERING_KOGEKKO_GIVE", 0xd),
    ("MSG_GATHERING_KOGEKKO_WALL", 0xe),
    ("MSG_GIVE_ARM_KOGEKKO", 0xf),
    ("MSG_BATTLE_OFF", 0x10),
    ("MSG_STAGE_ACTION", 0x11),
    ("MSG_NEED_HELP", 0x12),
    ("MSG_THROW_START_KOGEKKO", 0x13),
    ("MSG_CLING_START_KOGEKKO", 0x14),
    ("MSG_CHANGE_PATROL_PATH", 0x15),
    ("MSG_KILL_THE_HOSTAGE", 0x16),
    ("MSG_EM_RPG_FIRE", 0x17),
    ("MSG_EM_JUMPDOWN", 0x18),
    ("MSG_EM_BEZIER_JUMPDOWN", 0x19),
    ("MSG_EM_BOMB_REQUEST", 0x1a),
    ("MSG_EM_WAKE_UP", 0x1b),
    ("MSG_EM_RESET_TYPE", 0x1c),
    ("MSG_EM_STEALTH_EXIT", 0x1d),
    ("MSG_EM_SET_CAUTION_NOMOVE", 0x1e),
    ("MSG_EM_RESET_CAUTION_NOMOVE", 0x1f),
    ("MSG_EM_GRA_ROBO_CHANGE", 0x20),
    ("MSG_EM_TO_PATROL", 0x21),
    ("MSG_EM_CONVERSATION_START", 0x22),
    ("MSG_EM_CONVERSATION_START2", 0x23),
];

/// A message's id by name (`MESSAGES`).
pub fn message_id(name: &str) -> Option<u8> {
    MESSAGES.iter().find(|m| m.0 == name).map(|m| m.1)
}

/// The enemy manager's message queue (`0x00C5E350`, `msg_queue.rs`): the
/// phase triggers' messages (`cActEmMsgDirectByNumber` `0x00C88350`) and the
/// soldiers' group messages (`0x00A85670` / `0x00A85780`), dispatched by
/// `0x00C61D10` once a frame in `enemy_tick`.
#[derive(Resource, Debug, Default)]
pub struct EnemyMessages(pub msg_queue::MessageQueue<Entity>);

/// The enemies as the queue's dispatch sees them (corps / group / member
/// slot = `SetNo`, the port's mapping of the corps table `DAT_01C78CD0`).
struct QueueTables {
    /// (entity, corps, group, slot, position, live with `+0x4E4` clear, Gekko).
    list: Vec<(Entity, usize, usize, usize, Vec3, bool, bool)>,
    /// What each receiver took: (entity, message id, point).
    got: Vec<(Entity, u32, Vec3)>,
}

impl msg_queue::Receivers<Entity> for QueueTables {
    fn sender_ready(&self, h: Entity) -> bool {
        self.list.iter().any(|m| m.0 == h && m.5)
    }
    fn sender_object(&self, h: Entity) -> Option<Entity> {
        self.list.iter().find(|m| m.0 == h).map(|m| m.0)
    }
    /// The port has no group objects (the corps table's `+0x40` handles).
    fn group_object(&self, _: usize, _: usize) -> Option<Entity> {
        None
    }
    fn member(&self, c: usize, g: usize, slot: usize) -> Option<Entity> {
        self.list.iter().find(|m| m.1 == c && m.2 == g && m.3 == slot).map(|m| m.0)
    }
    /// `+0x4B0` / `+0x80C` are not mapped: every R-00 sender passes the
    /// "any" filters (-1 / 0), so they are never compared.
    fn view(&self, h: Entity) -> msg_queue::View {
        let pos = self.list.iter().find(|m| m.0 == h).map_or(Vec3::ZERO, |m| m.4);
        msg_queue::View { pos, action: -1, kind: 0 }
    }
    /// The receivers' vt+0x268: Em0030 `0x00B675F0` returns its own result;
    /// the others take it while live (`0x00B403F0`'s per-message returns
    /// only matter for senders with a receiver count, none in R-00).
    fn deliver(&mut self, to: Entity, _: Option<Entity>, _: f32, msg: &msg_queue::Message) -> bool {
        let Some(m) = self.list.iter().find(|m| m.0 == to) else { return false };
        let took = if m.6 { em0030::decisions::message(msg.id, !m.5) != em0030::decisions::Message::Ignored } else { m.5 };
        if took {
            self.got.push((to, msg.id, msg.point));
        }
        took
    }
}

/// Fixed step: `EnemyClearByNumber` deletes a corps' members (`0x00CA0B50`:
/// each member object flagged deleted `0x00A805F0`, its task and model
/// released), then `EnemyByNumber` wakes the held members of its corps.
fn corps_requests(mut commands: Commands, mut req: ResMut<CorpsRequests>, mut q: Query<(Entity, &mut Enemy, &mut Visibility)>, mut vis: Query<&mut Visibility, Without<Enemy>>, mut fx: Option<ResMut<crate::fx::Effects>>) {
    for c in std::mem::take(&mut req.1) {
        let mut n = 0;
        for (e, mut en, _) in &mut q {
            if en.info.corps == c {
                // Released with the object: its effect controllers die
                // (`0x00EAA9B0`).
                if let Some(fx) = fx.as_mut() {
                    fx.destroy_character(crate::fx::owner_of(e));
                }
                commands.entity(e).despawn();
                for m in &en.weapons {
                    commands.entity(m.entity).despawn();
                }
                en.weapons.clear();
                en.active = false;
                n += 1;
            }
        }
        info!("EnemyClearByNumber: corps {c} ({n} members)");
    }
    for c in std::mem::take(&mut req.0) {
        let mut n = 0;
        for (_, mut e, mut v) in &mut q {
            if e.info.corps == c && e.wave == HELD_WAVE && !e.active {
                e.active = true;
                e.wave = 0;
                *v = Visibility::Visible;
                for m in &e.weapons {
                    if let Ok(mut wv) = vis.get_mut(m.entity) {
                        *wv = Visibility::Visible;
                    }
                }
                n += 1;
            }
        }
        info!("EnemyByNumber: corps {c} ({n} members)");
    }
}

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Waves {
    pub current: usize,
    pub count: usize,
}

pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(item::ItemPlugin);
        app.init_resource::<EnemyStats>()
            .init_resource::<EnemyPresence>()
            .init_resource::<AttackCooldown>()
            .init_resource::<alert::AlertState>()
            .init_resource::<crate::ui::radar_icons::RadarMarks>()
            .init_resource::<EnemyPacks>()
            .init_resource::<Waves>()
            .init_resource::<CorpsRequests>()
            .init_resource::<EnemyMessages>()
            .init_resource::<lockon::LockOnParts>()
            .init_resource::<gun::GunStats>()
            .init_resource::<gekko_wire::EffectZones>()
            .add_systems(
                FixedUpdate,
                (corps_requests.before(enemy_tick), enemy_tick.after(crate::player::player_tick).before(crate::combat::resolve), gun::fly.after(crate::combat::resolve), impact_wave::update.after(gun::fly), waves.after(gun::fly), lockon::update_parts.after(enemy_tick).before(crate::combat::resolve))
                    .in_set(GameSet::Objects)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, (pose_weapons, mesh_visibility, fade_enemies).in_set(GameSet::Motion).run_if(in_state(AppState::InGame)))
            .add_systems(
                OnExit(AppState::InGame),
                |mut s: ResMut<EnemyStats>, mut p: ResMut<EnemyPresence>, mut c: ResMut<AttackCooldown>, mut w: ResMut<Waves>, mut g: ResMut<gun::GunStats>| {
                    *s = EnemyStats::default();
                    *p = EnemyPresence::default();
                    *c = AttackCooldown::default();
                    *w = Waves::default();
                    *g = gun::GunStats::default();
                },
            );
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

/// The boss corps a sub-phase's trigger script would request (DEVIATION:
/// the `.trg` scripts are subsystem 15): R-00's RAY battle `pa15:btl_ray01`
/// places corps 0 (`em0200`, `SetType` 0) and keeps corps 5 (`em020a`, the
/// roof, requested by `btl_ray02_2_start`) waiting for the second half;
/// `btl_ray02*` starts with corps 5. (corps, wave) pairs. Corps 5 is held
/// (`HELD_WAVE`), not a next wave: the generic wave advance would wake it as
/// soon as the first body falls, but the exe keeps it out of the city and
/// waterway until the roof's trigger (`btl_ray02_1_start`) places it.
pub fn boss_corps(phase: &str, sub: &str) -> Vec<(usize, usize)> {
    match (phase, sub) {
        ("pa15", s) if s.starts_with("btl_ray01") => vec![(0, 0), (5, HELD_WAVE)],
        ("pa15", s) if s.starts_with("btl_ray02") => vec![(5, 0)],
        _ => Vec::new(),
    }
}

/// `--spawn <object>[:SetType]@dx,dz[@yaw°]` → a `SetInfo` (Raiden-start
/// relative; the ground height is found later by the capsule).
fn parse_spawn(spec: &str, stage: &StageInfo) -> Result<SetInfo> {
    let mut parts = spec.split('@');
    let head = parts.next().unwrap_or_default();
    let (obj, st) = head.split_once(':').map_or((head, "0"), |(a, b)| (a, b));
    let id = 0x20000 | u32::from_str_radix(obj.trim_start_matches("em"), 16).with_context(|| format!("--spawn object in {spec}"))?;
    let xz: Vec<f32> = parts.next().unwrap_or("0,5").split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let yaw: f32 = parts.next().map(str::parse).transpose()?.unwrap_or(180.0);
    let local = Vec3::new(*xz.first().unwrap_or(&0.0), 0.0, *xz.get(1).unwrap_or(&5.0));
    let pos = stage.to_world(local) + Vec3::Y * 0.5;
    Ok(SetInfo {
        corps: usize::MAX,
        group: 0,
        set_no: 0,
        id,
        trans: pos,
        rotation: stage.start.yaw_degrees.to_radians() + yaw.to_radians(),
        set_type: st.parse().unwrap_or(0),
        kind: 0,
        set_flag: 0,
        set_rtn: 0,
        hp: -1,
        path_no: -1,
        bezier_no: -1,
        initial_rtn: 0,
        initial_pos: Vec3::ZERO,
        reflex_view: (60.0, 15.0, 15.0),
        scout_view: (60.0, 20.0, 25.0),
        item_alias: 0,
        free0: -1,
        drop_item_normal: 0,
        drop_item_stealth: 0,
        viscera_table_no: 0,
    })
}

/// Loads the phase's enemy set and spawns the requested corps (soldiers and
/// Gekkos; other classes are listed and skipped) plus `--spawn` extras.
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
    let difficulty = cli.difficulty_index();
    let mut members: Vec<(SetInfo, usize)> = Vec::new();
    if let Some(phase) = stage.desc.phase.as_deref() {
        let dat_path = format!("ph{}/{phase}.dat", &phase[1..2]);
        let bytes = vfs.read(&dat_path).with_context(|| format!("loading {dat_path}"))?;
        let dat = mgrr_formats::dat::Dat::parse(&bytes)?;
        if let Some(set_bytes) = dat.get(&format!("{phase}_EnemySet.bxm")) {
            let set = EnemySet::parse(set_bytes)?;
            let sub = stage.desc.subphase.as_deref().unwrap_or("start");
            let mut corps: Vec<(usize, usize)> =
                corps_to_spawn(cli, dat.get(&format!("{phase}_sub.bxm")), sub).into_iter().enumerate().map(|(w, c)| (c, if cli.waves { w } else { 0 })).collect();
            if corps.is_empty() && cli.enemies.is_none() {
                corps = boss_corps(phase, sub);
            }
            // The corps the phase's triggers request later (`EnemyByNumber`,
            // action 0xE): placed now, held hidden until the request.
            if cli.enemies.is_none() {
                if let Some(trg) = dat.get(&format!("{phase}.trg")).and_then(|b| mgrr_formats::trg::Trg::parse(b).ok()) {
                    for c in trigger_corps(&trg) {
                        if !corps.iter().any(|&(k, _)| k == c) {
                            corps.push((c, HELD_WAVE));
                        }
                    }
                }
            }
            for &(c, wave) in &corps {
                members.extend(set.members(c, difficulty).into_iter().map(|m| (m, wave)));
            }
            info!(
                "enemy set {phase}: corps {corps:?} on difficulty {difficulty} → {:?}",
                members.iter().map(|(m, w)| (m.object_name(), m.set_rtn, m.set_type, *w)).collect::<Vec<_>>()
            );
        }
    }
    for spec in &cli.spawn {
        match parse_spawn(spec, stage) {
            Ok(m) => {
                // Dev flag: the retail data never places these (e.g. a
                // Gekko in R-00 below Very Hard).
                info!("--spawn {spec}: dev-only extra {} (not in the phase's EnemySet on this difficulty)", m.object_name());
                members.push((m, 0))
            }
            Err(e) => warn!("--spawn {spec}: {e:#}"),
        }
    }
    if members.is_empty() {
        return Ok(0);
    }
    let shared = up.shared_bytes();
    let shared_set = shared.as_deref().and_then(|b| TextureSet::from_wtb(b).ok());
    // The Zandatsu gut objects (`0x00C5F540` creates "gut" `0x40501` or
    // "mechanical" `0x40520` by the datsu target's type).
    let mut guts = SpineModel::default();
    for (name, held, slot) in [("et0501", "0002", &mut guts.gut), ("et0520", "0000", &mut guts.mechanical)] {
        match load_gut(up, stage, vfs, name, held, shared_set.as_ref(), inv_bind) {
            Ok(g) => *slot = Some(g),
            Err(e) => warn!("Zandatsu gut {name}: {e:#}"),
        }
    }
    commands.insert_resource(guts);
    let mut packs = EnemyPacks::default();
    // Raiden's pack too (`0x10010`: the Zandatsu's `EffectTrack`; `pl000f`
    // is the pack the sword trail comes from, *inferred* to be pl0010's).
    // The gut objects' own packs (`0x40501` `et0501`, `0x40520` `et0520`:
    // their glow / drip effect, `0x00AE2430`).
    for (obj, dat) in [(0x20010, "em/em0012.dat"), (0x20030, "em/em003f.dat"), (0x10010, "pl/pl000f.dat"), (0x40501, "et/et0501.dat"), (0x40520, "et/et0520.dat")] {
        match fx.lib.add_dat(vfs, dat) {
            Ok(Some(p)) => {
                packs.by_object.insert(obj, p);
            }
            Ok(None) => {}
            Err(e) => warn!("enemy effects {dat}: {e:#}"),
        }
    }
    packs.rifle = fx.lib.add_dat(vfs, "wp/wp004f.dat").ok().flatten();
    packs.rpg = fx.lib.add_dat(vfs, "wp/wp1003.dat").ok().flatten();
    // RAY: its pack (`EffDataId` 0x20200, `em0200.eff`), its missiles'
    // (`wpb002` / `wpb003`), its sound banks (`em0200.bnk`, the voices).
    if members.iter().any(|(m, _)| Class::of(m.id) == Some(Class::Ray)) {
        for (obj, dat) in [(ray::RAY01, "em/em0200.dat"), (0x3B002, "wp/wpb002.dat"), (0x3B003, "wp/wpb003.dat")] {
            match fx.lib.add_dat(vfs, dat) {
                Ok(Some(p)) => {
                    packs.by_object.insert(obj, p);
                }
                Ok(None) => {}
                Err(e) => warn!("RAY effects {dat}: {e:#}"),
            }
        }
        commands.insert_resource(ExtraBanks(vec!["em/em0200.dat".into(), "em/eme020_us.dat".into()]));
        // The missiles' models (`0x3B002` → `wpb002`, `0x3B003` → `wpb003`).
        let mut ray_assets = crate::boss::RayAssets::default();
        for path in ["em/em0200.dat", "em/em020a.dat"] {
            if let Ok(files) = mgrr_vfs::object::ObjectFiles::load(vfs, path) {
                let Ok(dat) = mgrr_formats::dat::Dat::parse(&files.dat) else { continue };
                for entry in &dat.entries {
                    if entry.name.to_ascii_lowercase().starts_with("pl0010_") && entry.name.ends_with(".mot") {
                        if let Some(camera) = dat.bytes(entry)
                            .and_then(|bytes| mgrr_formats::mot::Mot::parse(bytes).ok())
                            .and_then(|m| crate::event_camera::CamCurves::from_mot(&m)) {
                            ray_assets.cameras.insert(entry.name.trim_end_matches(".mot").to_ascii_lowercase(), camera);
                        }
                    }
                }
            }
        }
        info!("RAY paired cameras: {}", ray_assets.cameras.len());
        for (slot, dat, name) in [(0, "wp/wpb002.dat", "wpb002"), (1, "wp/wpb003.dat", "wpb003")] {
            let loaded = mgrr_vfs::object::ObjectFiles::load(vfs, dat).map_err(|e| anyhow::anyhow!("{e:#}")).and_then(|f| {
                let (wmb, tex) = f.model()?;
                let mut sets: Vec<&TextureSet> = vec![&tex];
                sets.extend(shared_set.as_ref());
                let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), name, &wmb, &sets, false);
                if slot == 0 {
                    // The stuck missile's cut piece (`boss::missile::plant_piece`).
                    let source = cut::CutSource::new(&wmb, &model, "wpb002".into());
                    let skeleton = mgrr_anim::Skeleton::from_wmb(&wmb);
                    let mut world = Vec::new();
                    skeleton.world_matrices(&skeleton.bind_pose(), &mut world);
                    let mut mesh = source.bake(&world, |_| true);
                    if let Some((lo, hi)) = mesh.bounds() {
                        let c = (lo + hi) * 0.5;
                        for v in &mut mesh.vertices {
                            v.position -= c;
                        }
                        ray_assets.missile_cut = Some((source.cut_model(mesh), c));
                    }
                }
                Ok(model)
            });
            match loaded {
                Ok(m) if slot == 0 => ray_assets.missile = Some(m),
                Ok(m) => ray_assets.arm_missile = Some(m),
                Err(e) => warn!("RAY missile {dat}: {e:#}"),
            }
        }
        // The shoulder missile's collision hull, for cuts of a stuck one.
        ray_assets.missile_bounds = vfs.read("wp/wpb002.dat").ok().and_then(|b| {
            let dat = mgrr_formats::dat::Dat::parse(&b).ok()?;
            let col = dat.entries.iter().find(|e| e.name.ends_with("_col.hkx"))?;
            let scene = mgrr_formats::hkx::physics::PhysicsScene::parse(dat.bytes(col)?).ok()?;
            let mut lo = Vec3::splat(f32::MAX);
            let mut hi = Vec3::splat(f32::MIN);
            for body in &scene.bodies {
                body.shape.visit_leaves(body.transform, &mut |s, m| {
                    if let mgrr_formats::hkx::physics::Shape::ConvexVertices { vertices, .. } = s {
                        let m = Mat4::from_cols_array(&m);
                        for v in vertices {
                            let p = m.transform_point3(Vec3::from_array(*v));
                            lo = lo.min(p);
                            hi = hi.max(p);
                        }
                    }
                });
            }
            (lo.x <= hi.x).then_some((lo, hi))
        });
        info!("RAY missile collision bounds {:?}", ray_assets.missile_bounds);
        // The armour debris (`0x00AFB7A0`), textured from RAY's own set.
        let ray_files = mgrr_vfs::object::ObjectFiles::load(vfs, "em/em0200.dat").ok();
        let ray_tex = ray_files.as_ref().and_then(|f| f.model().ok()).map(|(_, t)| t);
        for (object, bone) in [(0x20209u32, 0x006i16), (0x20202, 0x036), (0x20207, 0x01E), (0x20206, 0x029)] {
            let name = format!("em{:04x}", object & 0xFFFF);
            let dat = format!("em/{name}.dat");
            let loaded = mgrr_vfs::object::ObjectFiles::load(vfs, &dat).map_err(|e| anyhow::anyhow!("{e:#}")).and_then(|f| {
                let (wmb, tex) = f.model()?;
                let mut sets: Vec<&TextureSet> = vec![&tex];
                sets.extend(ray_tex.as_ref());
                sets.extend(shared_set.as_ref());
                let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &name, &wmb, &sets, false);
                Ok(crate::boss::RayDebrisAsset { object, source: Arc::new(cut::CutSource::new(&wmb, &model, name.clone())), bone })
            });
            match loaded {
                Ok(a) => ray_assets.debris.push(a),
                Err(e) => warn!("RAY armour debris {dat}: {e:#}"),
            }
        }
        // Native startup attaches wp0200 at 111/110 and wp0201 at 112/113.
        // These are the follow-up weapon-QTE targets, not armor debris.
        for (region, name, bone) in [(0x13, "wp0200", 0x111), (0x14, "wp0200", 0x110), (0x17, "wp0201", 0x112), (0x19, "wp0201", 0x113)] {
            let dat = format!("wp/{name}.dat");
            let loaded = mgrr_vfs::object::ObjectFiles::load(vfs, &dat).map_err(|e| anyhow::anyhow!("{e:#}")).and_then(|f| {
                let (wmb, tex) = f.model()?;
                let mut sets: Vec<&TextureSet> = vec![&tex];
                sets.extend(ray_tex.as_ref());
                sets.extend(shared_set.as_ref());
                let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), name, &wmb, &sets, false);
                let source = cut::CutSource::new(&wmb, &model, format!("{name}_part_{region:x}"));
                let skeleton = mgrr_anim::Skeleton::from_wmb(&wmb);
                let mut world = Vec::new();
                skeleton.world_matrices(&skeleton.bind_pose(), &mut world);
                let mesh = source.bake(&world, |_| true);
                anyhow::ensure!(mesh.bounds().is_some(), "empty weapon cut mesh");
                Ok(crate::boss::RayWeaponAsset { region, bone, model: source.cut_model(mesh) })
            });
            match loaded {
                Ok(a) => ray_assets.weapons.push(a),
                Err(e) => warn!("RAY weapon {dat}: {e:#}"),
            }
        }
        commands.insert_resource(ray_assets);
    }
    // The items the enemies drop (`enemy::item`).
    match item::load_assets(up, stage, vfs, fx, shared_set.as_ref(), packs.by_object.get(&0x10010).copied()) {
        Ok(a) => commands.insert_resource(a),
        Err(e) => warn!("item assets: {e:#}"),
    }
    commands.insert_resource(packs);

    let mut soldier_class: Option<Arc<SoldierClass>> = None;
    let mut gekko_class: Option<Arc<GekkoClass>> = None;
    let mut bodies: HashMap<u32, Arc<EnemyBody>> = HashMap::new();
    let mut weapons: HashMap<u32, Option<Arc<WeaponAsset>>> = HashMap::new();
    let mut n = 0;
    let mut waves = 0;
    for (i, (info, wave)) in members.iter().enumerate() {
        let Some(class) = Class::of(info.id) else {
            warn!("enemy {} (corps {} group {}): class not implemented yet", info.object_name(), info.corps, info.group);
            continue;
        };
        let body = match bodies.get(&info.id) {
            Some(b) => b.clone(),
            None => {
                let b = Arc::new(EnemyBody::load(vfs, info.id)?);
                bodies.insert(info.id, b.clone());
                b
            }
        };
        let seed = 0x5EED_0000 + i as u64 * 7919;
        let (brain, weapon_ids): (Brain, Vec<(u32, i16)>) = match class {
            Class::Soldier => {
                let c = match &soldier_class {
                    Some(c) => c.clone(),
                    None => {
                        let c = Arc::new(SoldierClass::load(vfs)?);
                        soldier_class = Some(c.clone());
                        c
                    }
                };
                let lib = c.motion_lib(Skeleton::from_wmb(&body.wmb))?;
                let s = em0010::Soldier::new(lib, Arc::new(c.params.clone()), info, seed, difficulty);
                let w = match s.weapons[0] {
                    1 => vec![(0x30030, HAND_BONE)],
                    2 => vec![(0x30040, HAND_BONE)],
                    3 => vec![(0x31003, HAND_BONE)],
                    _ => Vec::new(),
                };
                (Brain::Soldier(Box::new(s)), w)
            }
            Class::Gekko => {
                let c = match &gekko_class {
                    Some(c) => c.clone(),
                    None => {
                        let c = Arc::new(GekkoClass::load(vfs)?);
                        gekko_class = Some(c.clone());
                        c
                    }
                };
                let lib = c.motion_lib(Skeleton::from_wmb(&body.wmb))?;
                let g = em0030::Gekko::new(lib, Arc::new(c.params.clone()), info, seed, difficulty);
                (Brain::Gekko(Box::new(g)), assets::gekko_weapons(info.set_type).to_vec())
            }
            Class::Ray => {
                let c = RayClass::load(vfs, info.id)?;
                let lib = c.motion_lib(Skeleton::from_wmb(&body.wmb))?;
                let mut r = ray::Ray::new(lib, Arc::new(c.params.clone()), info, seed, difficulty);
                if let Some(ratio) = cli.boss_hp {
                    r.hp = ((r.max_hp as f32 * ratio).round() as i32).clamp(1, r.max_hp);
                }
                info!("RAY {}: {} hit points (SetType {}), parts {:?}", info.object_name(), r.hp, info.set_type, r.pools_max);
                (Brain::Ray(Box::new(r)), Vec::new())
            }
            Class::Sam => {
                let c = SamClass::load(vfs)?;
                let lib = c.motion_lib(Skeleton::from_wmb(&body.wmb))?;
                let s = em0020::Sam::new(lib, Arc::new(c.params.clone()), info, seed, difficulty);
                info!(
                    "Sam {}: R-00 rules (fixed {} hit points), taunts until {:.0} s, finish due at {:.0} s, flinch after {} hits",
                    info.object_name(),
                    s.hp,
                    s.taunt_until / 60.0,
                    s.finish_at / 60.0,
                    assets::param_hp(&s.params, 0x60, difficulty)
                );
                (Brain::Sam(Box::new(s)), Vec::new())
            }
        };
        let mut wassets = Vec::new();
        for (id, bone) in weapon_ids {
            let w = weapons
                .entry(id)
                .or_insert_with(|| match WeaponAsset::load(vfs, id) {
                    Ok(w) => Some(Arc::new(w)),
                    Err(e) => {
                        warn!("{e:#}");
                        None
                    }
                })
                .clone();
            if let Some(w) = w {
                wassets.push((w, bone));
            }
        }
        // Sam's linked parts (`0x00430F60`): hair `0x20021` (body bone 5 → 0),
        // scabbard `0x20024` (`0x7F0` → 0, motion `em0024_0000`), blade
        // `0x30100` (`0x700` → 0), face `0x20026` (0..6, 10 to the same ids),
        // R-00's mask `0x20022` (5 → 5).
        let mut parts = Vec::new();
        if class == Class::Sam {
            use mgrr_anim::BoneLink as L;
            let face: Vec<L> = [0, 1, 2, 3, 4, 5, 6, 10].iter().map(|&b| L::new(b, b)).collect();
            for (id, links) in [(0x20021, vec![L::new(5, 0)]), (0x20024, vec![L::new(0x7F0, 0)]), (0x30100, vec![L::new(0x700, 0)]), (0x20026, face), (0x20022, vec![L::new(5, 5)])] {
                let name = set::object_name(id);
                let path = format!("{}/{name}.dat", &name[..2]);
                match mgrr_vfs::object::ObjectFiles::load(vfs, &path) {
                    Ok(f) => parts.push((name, f, links)),
                    Err(e) => warn!("Sam part {path}: {e:#}"),
                }
            }
        }
        spawn_enemy(commands, up, stage, &body, brain, &wassets, info, i, *wave, shared_set.as_ref(), inv_bind, &parts)?;
        if *wave != HELD_WAVE {
            waves = waves.max(*wave + 1);
        }
        n += 1;
    }
    // The Gekko's wire model (`wp030b`, `Em0030Wire`).
    if let Some(c) = &gekko_class {
        match gekko_wire::load_asset(up, stage, vfs, c, shared_set.as_ref(), inv_bind) {
            Ok(a) => commands.insert_resource(a),
            Err(e) => warn!("Gekko wire: {e:#}"),
        }
    }
    commands.insert_resource(EnemyStats { spawned: n, alive: n, ..default() });
    commands.insert_resource(Waves { current: 0, count: waves });
    Ok(n)
}

/// Mesh visibility of a soldier body (`Em0010` startup and the weapon
/// functions): a weapon in the hand shows the gripping hands (`hand_mac`:
/// the blade `0x00B3A190`, a gun `0x00B3A3A0`), the open hands (`hand_gun`)
/// otherwise (`0x00B3A290` / `0x00B3A480`); no spare grip (`hand_mac2`), no
/// double scabbards (`saya_Double`, hidden unless weapon type 6), no rifle
/// attachments; `*_DEC` are the cut-section caps of severed limbs (shown
/// for the limbs in `severed`, whose own meshes are hidden).
pub fn soldier_mesh_visible(name: &str, held: bool) -> bool {
    soldier_mesh_visible_cut(name, held, false, &[])
}

/// As `soldier_mesh_visible` with the severed limbs. `severed` holds limb
/// prefixes (`R_arm_`: the whole arm) or segments (`R_arm_B` forearm and
/// hand, `R_leg_B` shin and foot, `R_leg_C` foot; `enemy::cutinfo::SEGMENTS`).
/// A severed segment shows its cap: `<limb>A_DEC` for a whole limb,
/// `<segment>_DEC` for a segment (`R_arm_B_DEC`, `head_DEC`).
pub fn soldier_mesh_visible_cut(name: &str, drawn: bool, gun: bool, severed: &[&str]) -> bool {
    let held = drawn || gun;
    let covers = |s: &str| -> bool {
        if name.starts_with(s) {
            return true;
        }
        // A lost shin takes the foot.
        if let Some(limb) = s.strip_suffix('B') {
            if s.contains("_leg_") && name.starts_with(&format!("{limb}C")) {
                return true;
            }
        }
        false
    };
    if let Some(s) = severed.iter().find(|s| covers(s)) {
        if name.ends_with("_DEC") {
            return name == format!("{s}A_DEC") || name == format!("{s}_DEC");
        }
        return false;
    }
    if name.contains("_DEC") || name.contains("saya_Double") || name.contains("rifle_ATT") {
        return false;
    }
    if name.contains("hand_mac2") {
        return false;
    }
    // The hands' grips go with the arm or the forearm.
    let lost = |side: &str| severed.iter().any(|s| *s == format!("{side}_arm_") || *s == format!("{side}_arm_B"));
    if (name.starts_with("RM_") || name.starts_with("RG_")) && lost("R") {
        return false;
    }
    if (name.starts_with("LM_") || name.starts_with("LG_")) && lost("L") {
        return false;
    }
    if name.contains("hand_mac") {
        return held;
    }
    if name.contains("hand_gun") {
        return !held;
    }
    true
}

/// A gun soldier holds its gun in battle (drawn `0x00B3A3A0`: bone 9) and
/// carries it on the back before (`0x00B3A480`: bone `0x520`).
pub fn gun_held(s: &em0010::Soldier) -> bool {
    s.gun().is_some() && s.caution == em0010::Caution::Battle
}

/// The back holder of a gun (`0x00B3A480`).
pub const BACK_BONE: i16 = 0x520;

/// The Gekko's meshes: the body parts, the leg-damage overlays (`_EFD02` /
/// `_EFD03` legs, `_EFD01` the rest, `0x00B67A90`) once damaged, the cut
/// caps (`*_decal_*_DEC`) of severed legs.
pub fn gekko_mesh_visible(name: &str, g: &em0030::Gekko, cut_legs: &[&str]) -> bool {
    for leg in cut_legs {
        if name.starts_with(leg) && !name.contains("_DEC") {
            return false;
        }
    }
    if name.contains("decal") && name.ends_with("_DEC") {
        // `leg_a_decal_r_DEC` caps the stump of a cut `leg_b_r`.
        return cut_legs.iter().any(|l| {
            let side = if l.ends_with("_r") { "_r_DEC" } else { "_l_DEC" };
            name.ends_with(side) && ((l.starts_with("leg_b") && name.starts_with("leg_a_decal")) || (l.starts_with("leg_a") && name.starts_with("hip_decal")))
        });
    }
    if name.contains("_EFD") {
        // `0x00B67A90`: part 0 `_EFD01` (body), 1 `_EFD03` (right leg), 2
        // `_EFD02` (left leg); the death breaks them all.
        let dying = !g.alive();
        return (name.contains("_EFD01") && (g.armour[0] || dying)) || (name.contains("_EFD03") && (g.armour[1] || dying)) || (name.contains("_EFD02") && (g.armour[2] || dying));
    }
    !name.contains("_DEC")
}

/// RAY's meshes (`0x00AFFFF0` / the QTE `0x00B00770` toggle them by
/// name): the inner `in_*` parts and the cut caps `qterh` / `qtelh` stay
/// hidden until a part is destroyed / an arm is cut (the roof body has no
/// right arm: its cap shows).
/// Sam's meshes: everything but the damage / cut variants (`_dam*`, `_DEC`).
pub fn sam_mesh_visible(name: &str) -> bool {
    !(name.contains("_DEC") || name.contains("_dam"))
}

pub fn ray_mesh_visible(name: &str, r: &ray::Ray) -> bool {
    if r.hidden.iter().any(|h| name.starts_with(h)) {
        return false;
    }
    if name.starts_with("in_") {
        // The inner meshes show once their armour is cut off (`0x00AFB7A0`).
        return r.shown.iter().any(|s| name.starts_with(s));
    }
    // The cut scars (`sc`, `srl`, `srr`) show after the part's cut
    // (`0x00AFFFF0`); hidden before (*inferred*: RAY's startup gives them
    // the mesh value 0.2, not traced further).
    if matches!(name, "sc" | "srl" | "srr") || name.starts_with("srl") || name.starts_with("srr") {
        return r.shown.iter().any(|s| name.starts_with(s));
    }
    // `0x00AF6E90` / `0x00AFA5D0` hide the `eye` meshes while RAY's effect
    // 2 draws the eyes (off in motions with `Flag1` bit 0x35).
    if r.kind == ray::RayBody::Ray01 && name.contains("eye") {
        return !r.eye_fx;
    }
    match name {
        "qterh" => r.kind == ray::RayBody::Ray02 || r.hidden.contains(&"right_arm"),
        "qtelh" => r.hidden.contains(&"left_arm"),
        _ => true,
    }
}

/// The Gekko legs cut off (mesh prefixes), from its cut state.
pub fn gekko_cut_legs(state: u32, sides: (bool, bool)) -> Vec<&'static str> {
    // `sides` = (right cut, left cut); lower / upper by the state.
    let upper = matches!(state, 9 | 10 | 0xD | 0xE | 0xF);
    let mut v = Vec::new();
    if sides.0 {
        v.push("leg_b_r");
        if upper {
            v.push("leg_a_r");
        }
    }
    if sides.1 {
        v.push("leg_b_l");
        if upper {
            v.push("leg_a_l");
        }
    }
    v
}

/// The far end of a weapon model along its +Z (the muzzle).
fn muzzle_of(wmb: &mgrr_formats::wmb::Wmb) -> Vec3 {
    let mut best = Vec3::ZERO;
    for b in &wmb.batches {
        if let Some(vs) = wmb.batch_vertices(b) {
            for v in vs {
                let p = Vec3::from(v.position);
                if p.z > best.z {
                    best = p;
                }
            }
        }
    }
    Vec3::new(0.0, best.y, best.z)
}

#[allow(clippy::too_many_arguments)]
fn spawn_enemy(
    commands: &mut Commands,
    up: &mut Uploads,
    stage: &StageInfo,
    body: &EnemyBody,
    brain: Brain,
    weapons: &[(Arc<WeaponAsset>, i16)],
    info: &SetInfo,
    index: usize,
    wave: usize,
    shared: Option<&TextureSet>,
    inv_bind: &mut Assets<SkinnedMeshInverseBindposes>,
    parts: &[(String, mgrr_vfs::object::ObjectFiles, Vec<mgrr_anim::BoneLink>)],
) -> Result<()> {
    let (wmb, tex) = body.files.model()?;
    let mut sets: Vec<&TextureSet> = vec![&tex];
    sets.extend(shared);
    // DEVIATION (inferred): characters' light category (the player's).
    let model = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &body.name, &wmb, &sets, true);
    let transform = Transform::from_translation(info.trans).with_rotation(Quat::from_rotation_y(info.rotation));
    let active = wave == 0;
    let root = commands
        .spawn((
            transform,
            if active { Visibility::Visible } else { Visibility::Hidden },
            StageEntity,
            DespawnOnExit(AppState::InGame),
            Name::new(format!("{} #{index}", body.name)),
        ))
        .id();
    let joints: Vec<Entity> = (0..=wmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
    let mut animator = Animator::controlled(Skeleton::from_wmb(&wmb));
    animator.joints = joints.clone();
    let skin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(&wmb))), joints };
    let mut draws = Vec::new();
    for d in &model.draws {
        let name = model.mesh_names.get(d.mesh_index).cloned().unwrap_or_default();
        let visible = d.visible
            && match &brain {
                Brain::Soldier(s) => soldier_mesh_visible_cut(&name, s.drawn, gun_held(s), &[]),
                Brain::Gekko(g) => gekko_mesh_visible(&name, g, &[]),
                Brain::Ray(r) => ray_mesh_visible(&name, r),
                Brain::Sam(_) => sam_mesh_visible(&name),
            };
        let mut e = commands.spawn((
            Mesh3d(d.mesh.clone()),
            MeshMaterial3d(model.materials[d.material].clone()),
            Transform::IDENTITY,
            if visible { Visibility::Inherited } else { Visibility::Hidden },
            ChildOf(root),
        ));
        if d.skinned {
            e.insert(skin.clone());
        }
        crate::render::cull_draw(&mut e, d, Some(&skin));
        draws.push((e.id(), name, d.visible));
    }
    // Linked part models (Sam: hair, scabbard, blade, face, mask), as the
    // player's (`0x00A8C5F0` links, `crate::player::PartState`).
    let mut part_states = crate::player::PlayerParts::default();
    let part_models = parts.iter().map(|(_, f, _)| f.model()).collect::<std::result::Result<Vec<_>, _>>()?;
    for (i, (pname, files, links)) in parts.iter().enumerate() {
        let (pwmb, ptex) = &part_models[i];
        let mut psets: Vec<&TextureSet> = vec![ptex, &tex];
        psets.extend(part_models.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, (_, t))| t));
        psets.extend(shared);
        let skinned = !pwmb.bone_sets.is_empty();
        let pmodel = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), pname, pwmb, &psets, skinned);
        let mut part = mgrr_anim::AttachedPart::new(Skeleton::from_wmb(pwmb), links);
        if let Some(m) = crate::player::default_motion(&files.dat, pname, &part.skeleton) {
            part.apply_motion(&m, 0.0);
        }
        let holder = commands.spawn((Transform::IDENTITY, Visibility::Inherited, ChildOf(root), StageEntity, Name::new(format!("part {pname}")))).id();
        let pjoints: Vec<Entity> = (0..=pwmb.bones.len()).map(|_| commands.spawn((GlobalTransform::default(), StageEntity, DespawnOnExit(AppState::InGame))).id()).collect();
        if skinned {
            let pskin = SkinnedMesh { inverse_bindposes: inv_bind.add(SkinnedMeshInverseBindposes::from(inverse_bindposes(pwmb))), joints: pjoints.clone() };
            crate::render::spawn_model_draws(commands, holder, &pmodel, Some(&pskin));
        } else {
            crate::render::spawn_model_draws(commands, holder, &pmodel, None);
        }
        part_states.0.push(crate::player::PartState { name: pname.clone(), part, joints: pjoints, holder, world: Vec::new(), sheath_root: None, cloth: None });
    }
    if !part_states.0.is_empty() {
        commands.entity(root).insert(part_states);
    }
    let mut cut_source = cut::CutSource::new(&wmb, &model, body.name.clone());
    cut_source.cut_info = body.cut_info.clone();
    // The base init's cut control (`0x00AC7C10` → `0x009FD240`, only with
    // cut data) and the class init's gate words (`cut_permit`). inferred:
    // the Gekko model carries cut data (its body cut info is not loaded).
    let cut_permit = match brain.class() {
        Class::Soldier if cut_source.cut_info.is_some() => Some(cut_permit::soldier_startup(info.set_type)),
        Class::Gekko => Some(cut_permit::gekko_startup()),
        _ => None,
    };
    let cut_source = Arc::new(cut_source);
    let mut mounts = Vec::new();
    for (w, bone) in weapons {
        let (wwmb, wtex) = w.files.model()?;
        let mut wsets: Vec<&TextureSet> = vec![&wtex];
        wsets.extend(shared);
        let wmodel = upload_model(&mut up.upload(&stage.lighting, Some(&stage.scene), Category::Player), &w.name, &wwmb, &wsets, false);
        let e = commands
            .spawn((
                EnemyWeapon,
                Transform::IDENTITY,
                if active { Visibility::Visible } else { Visibility::Hidden },
                StageEntity,
                DespawnOnExit(AppState::InGame),
                Name::new(format!("{} of #{index}", w.name)),
            ))
            .id();
        crate::render::spawn_model_draws(commands, e, &wmodel, None);
        let fixed = matches!(brain, Brain::Gekko(_));
        mounts.push(Mount {
            entity: e,
            drawn: (*bone, w.drawn),
            sheathed: (if fixed { *bone } else if w.id == 0x30030 { HIP_BONE } else { BACK_BONE }, if fixed { w.drawn } else { w.sheathed }),
            muzzle: muzzle_of(&wwmb),
            fixed,
        });
    }
    let class = brain.class();
    let n = draws.len();
    commands.entity(root).insert((
        Enemy {
            info: info.clone(),
            index,
            class,
            object: ENEMY_OBJECT_BASE + index as mgrr_audio::GameObject,
            hit_bodies: Arc::new(body.hit_bodies.clone()),
            draws,
            weapons: mounts,
            body: cut_source,
            wave,
            active,
            shots: 0,
            vis_state: vec![true; n],
            gut_taken: false,
            kill_counted: false,
            fade: Default::default(),
            cut_permit,
        },
        brain,
        animator,
    ));
    info!(
        "spawned {} #{index} at {:.2?} yaw {:.2} (SetRtn {}, SetType {}, SetFlag {:#x}, PathNo {}, wave {wave})",
        body.name, info.trans, info.rotation, info.set_rtn, info.set_type, info.set_flag, info.path_no
    );
    Ok(())
}

/// `0x00B2E440`: the point projects inside the screen with a depth above 1.
pub fn on_screen(cam: &GlobalTransform, proj: &Projection, p: Vec3) -> bool {
    let v = cam.to_matrix().inverse().transform_point3(p);
    let depth = -v.z;
    if depth <= 1.0 {
        return false;
    }
    let (fov, aspect) = match proj {
        Projection::Perspective(pp) => (pp.fov, pp.aspect_ratio),
        _ => return false,
    };
    let h = (fov * 0.5).tan() * depth;
    v.y.abs() < h && v.x.abs() < h * aspect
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

/// Fixed step: every active enemy's tick (`Em0010` update `0x00B60310` →
/// `0x00B5F290`, `Em0030` `0x00B741F0`), skeleton pose, transform, effects,
/// sounds, shots; group alerts; the BGM director's view of the enemies.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn enemy_tick(
    clock: Res<GameClock>,
    status: Res<crate::player::PlayerStatus>,
    combat: Res<crate::combat::Combat>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    time: Res<crate::blade::TimeScale>,
    mut cooldown: ResMut<AttackCooldown>,
    mut q: Query<(Entity, &mut Enemy, &mut Brain, &mut Animator, &mut Transform)>,
    weapons: Query<&Transform, (With<EnemyWeapon>, Without<Enemy>)>,
    (mut queue, audio): (ResMut<crate::audio::SoundQueue>, Option<Res<crate::audio::GameAudio>>),
    (mut presence, mut stats, mut work): (ResMut<EnemyPresence>, ResMut<EnemyStats>, ResMut<crate::gamework::GameWork>),
    (mut fx, packs, cams): (Option<ResMut<crate::fx::Effects>>, Option<Res<EnemyPacks>>, Query<(&GlobalTransform, &Projection), With<Camera3d>>),
    game_cam: Query<&GlobalTransform, With<crate::camera::GameCamera>>,
    (mut gun_stats, mut item_drops, mut em_msgs): (ResMut<gun::GunStats>, ResMut<item::ItemDrops>, ResMut<EnemyMessages>),
    (mut alert_state, mut radar_marks): (ResMut<alert::AlertState>, ResMut<crate::ui::radar_icons::RadarMarks>),
    mut commands: Commands,
) {
    let empty = crate::collision::CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let dt = time.world;
    // The alert director (`0x00C49270`, from `0x00A54490`) over last tick's
    // soldier levels: it feeds the radar's ALERT / CAUTION counter.
    {
        let soldiers: Vec<(Entity, alert::SoldierView)> = q
            .iter()
            .filter(|(_, en, ..)| en.active)
            .filter_map(|(e, _, b, ..)| match b {
                Brain::Soldier(s) => Some((
                    e,
                    alert::SoldierView {
                        level: if s.alive() { s.caution_mgr.level } else { 0 },
                        suspicious: s.caution_mgr.suspicious,
                        pos: b.body().pos.to_array(),
                    },
                )),
                _ => None,
            })
            .collect();
        let commands = alert_state.tick(&soldiers, status.active.then(|| status.position.to_array()));
        // The director's entries go to every soldier in the list (`0x00A87EA0`).
        for cmd in commands {
            for (_, en, mut b, ..) in &mut q {
                if let (true, Brain::Soldier(s)) = (en.active, &mut *b) {
                    // The global event bit (`DAT_01BEA060 & 0x2000000`) has no source here: clear.
                    s.director_command(cmd, false);
                }
            }
        }
        // The radar's markers (`0x00C46690` walks the object list): every active, living enemy
        // with its object id `+0x4B0` and caution level `+0x814` (soldiers).
        radar_marks.0.clear();
        let mut marks: Vec<(Entity, crate::ui::radar_icons::RadarMark)> = q
            .iter()
            .filter(|(_, en, b, ..)| en.active && b.alive())
            .map(|(e, en, b, ..)| {
                let (level, action) = match b {
                    Brain::Soldier(s) => (s.caution_mgr.level as i32, s.action),
                    _ => (-1, 0),
                };
                (e, crate::ui::radar_icons::RadarMark { id: en.info.id, pos: b.body().pos, level, set_type: en.info.set_type, action })
            })
            .collect();
        marks.sort_by_key(|(e, _)| e.to_bits());
        radar_marks.0.extend(marks.into_iter().map(|(_, m)| m));
    }
    let camera_yaw = game_cam.iter().next().map_or(0.0, |g| {
        let f = g.forward();
        f.x.atan2(f.z)
    });
    if cooldown.1 > 0.0 {
        cooldown.1 -= dt;
    }
    if cooldown.0 > 0.0 {
        cooldown.0 -= dt;
    }
    // Who holds the attack: the enemies attacking now.
    let attackers: Vec<Entity> = q.iter().filter(|(_, en, b, _, _)| en.active && b.attacking()).map(|(e, ..)| e).collect();
    let now = clock.seconds();
    let mut nearest = f32::MAX;
    let mut nearest_combat = f32::MAX;
    let mut alive = 0;
    // Separation: other bodies (capsules) this tick.
    // RAY's 18 m world proxy keeps it in the arena only; Raiden is pushed
    // off its legs by `crate::boss`.
    let positions: Vec<(Entity, Vec3, f32, bool)> =
        q.iter().filter(|(_, en, ..)| en.active && en.class != Class::Ray).map(|(e, _, b, _, _)| (e, b.body().pos, b.capsule().radius, b.alive())).collect();
    // The message queue's frame (`0x00C61D10`, after the alert director in
    // `0x00A54490`'s order): the frame's seconds are the time scale / 60.
    let delivered = {
        let mut t = QueueTables {
            list: q
                .iter()
                .filter(|(_, en, ..)| en.active && en.info.corps != usize::MAX)
                .map(|(e, en, b, ..)| (e, en.info.corps, en.info.group, en.info.set_no as usize, b.body().pos, b.alive(), matches!(b, Brain::Gekko(_))))
                .collect(),
            got: Vec::new(),
        };
        em_msgs.0.update(dt / 60.0, &mut t);
        t.got
    };
    // Sight sharing (`0x00A88C40`): the corps members in battle (*inferred*
    // for their flag `+0xDD8` 0x200000), and one sharing a frame
    // (`DAT_01D64270`).
    let in_battle: Vec<(Entity, usize, Vec3)> = q
        .iter()
        .filter(|(_, en, b, ..)| en.active && b.alive() && b.caution() == em0010::Caution::Battle && en.info.corps != usize::MAX)
        .map(|(e, en, b, ..)| (e, en.info.corps, b.body().pos))
        .collect();
    // Every live enemy's feet (the gun's line-of-fire check, `0x00B34080`).
    let everyone: Vec<(Entity, Vec3)> = q.iter().filter(|(_, en, b, ..)| en.active && b.alive()).map(|(e, _, b, ..)| (e, b.body().pos)).collect();
    let mut shared = false;
    for (e, mut enemy, mut brain, mut anim, mut t) in &mut q {
        if !enemy.active {
            continue;
        }
        let pos = brain.body().pos;
        let yaw = brain.yaw();
        let target = if status.active {
            let to = status.position - pos;
            let d2 = to.length_squared();
            let rel = wrap(to.x.atan2(to.z) - yaw);
            em0010::TargetInfo {
                present: true,
                pos: status.position,
                dist2: d2,
                hdist2: to.x * to.x + to.z * to.z,
                dy: to.y,
                rel_yaw: rel,
                abs_rel_yaw: rel.abs(),
                attacking_me: combat.player_attacking && {
                    let back = pos - status.position;
                    let fwd = Vec3::new(status.yaw.sin(), 0.0, status.yaw.cos());
                    back.length() < 4.0 && back.normalize_or_zero().dot(fwd) > 0.5
                },
                yaw: status.yaw,
                attacking: combat.player_attacking,
                ninja_run: status.state == "NinjaRun",
            }
        } else {
            em0010::TargetInfo::default()
        };
        let other_attacking = attackers.iter().any(|&o| o != e);
        let comrades: Vec<Vec3> =
            if shared { Vec::new() } else { in_battle.iter().filter(|c| c.0 != e && c.1 == enemy.info.corps).map(|c| c.2).collect() };
        // The queue's messages this enemy took (vt+0x268: `0x00B403F0`
        // soldiers, `0x00B675F0` Gekko).
        for &(_, id, at) in delivered.iter().filter(|d| d.0 == e) {
            let o = brain.group_message(id as u8, at);
            for s in o.sounds {
                queue.post(s.1, enemy.object, now);
            }
        }
        let others: Vec<Vec3> = everyone.iter().filter(|o| o.0 != e).map(|o| o.1).collect();
        let input = em0010::TickIn { target, other_attacking, global_cooldown: cooldown.0, leg_cooldown: cooldown.1, world, time: time.channel(brain.time_channel()) * brain.time_scale(), comrades: &comrades, target_life: status.life, camera_yaw, others: &others, blade_mode: status.blade.is_some(), on_screen: cams.iter().next().is_some_and(|(g, proj)| on_screen(g, proj, pos)) };
        // No floor under it at all (a set position over a room whose
        // collision the port does not load): it would fall forever, so it
        // keeps its height until there is one (*inferred*; found by the
        // playtests: a Revengeance Gekko of pa10 corps 10).
        let floorless = !brain.body().grounded && world.raycast(pos + Vec3::Y, Vec3::NEG_Y, 400.0).is_none();
        let out = brain.tick(&input);
        if floorless {
            let b = brain.body_mut();
            b.pos.y = pos.y;
            b.vel_y = 0.0;
        }
        shared |= out.shared_sight;
        if let (Some(msg), true) = (out.group_msg, enemy.info.corps != usize::MAX) {
            // The point sent: the target's last position (`+0xD30`).
            let at = if status.active { status.position } else { pos };
            // `0x00A85670`: the corps; message 2 (the level-4 entry
            // `0x00A87550`) also goes round through `0x00A85780` with the
            // caution manager's `+0x138` as the radius.
            em_msgs.0.send(Some(e), msg_queue::Target::corps_alarm(enemy.info.corps as i32), msg_queue::Message::at(msg as u32, at, -1));
            if let (2, Brain::Soldier(s)) = (msg, &*brain) {
                em_msgs.0.send(Some(e), msg_queue::Target::broadcast(), msg_queue::Message::around(2, brain.body().pos, s.caution_mgr.wait, at));
            }
        }
        if let Some(sec) = out.arm_cooldown {
            cooldown.0 = sec * 60.0;
        }
        // `0x00C272A0`: the second cooldown (`+0x48`).
        if let Some(sec) = out.arm_leg_cooldown {
            cooldown.1 = sec * 60.0;
        }
        // Push apart from Raiden and the other enemies (the Havok proxies
        // collide; *inferred* as a horizontal separation of the capsules).
        let cap = brain.capsule();
        let gravity = brain.gravity();
        if brain.alive() && enemy.class != Class::Ray && !matches!(brain.action(), em0030::action::JUMP_SLAM) {
            let mut push = Vec3::ZERO;
            let bpos = brain.body().pos;
            if status.active {
                let d = Vec3::new(bpos.x - status.position.x, 0.0, bpos.z - status.position.z);
                let min = cap.radius + crate::player::physics::RADIUS;
                if d.length() < min && d.length() > 1e-4 {
                    push += d.normalize() * (min - d.length());
                }
            }
            for &(o, p, r, a) in &positions {
                if o == e || !a {
                    continue;
                }
                let d = Vec3::new(bpos.x - p.x, 0.0, bpos.z - p.z);
                let min = cap.radius + r;
                if d.length() < min && d.length() > 1e-4 {
                    push += d.normalize() * (min - d.length()) * 0.5;
                }
            }
            if push != Vec3::ZERO {
                crate::player::physics::move_shape(world, &cap, brain.body_mut(), push, 1.0 / 60.0, gravity);
            }
        }
        // Pose.
        let a = &mut *anim;
        brain.motion_mut().pose(&a.skeleton, &mut a.pose);
        a.set_pose();
        let pos = brain.body().pos;
        *t = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(brain.yaw()));
        let root = t.to_matrix();
        let chest = a.bone_world(CHEST_BONE).map(|b| root.transform_point3(b.w_axis.truncate())).unwrap_or(pos + Vec3::Y * 1.2);
        // Sounds at the chest.
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(enemy.object, chest);
        }
        for (frac, name) in out.sounds {
            queue.post(name, enemy.object, now + frac / GameClock::HZ);
        }
        // Effects: the motion's `EffectTrack`, the class's own (vtable +0x358).
        // Their records follow the character's bones (`PART` bone, or the
        // track's `PartsNo`); `ControlType` 1 / 9 keep following while the
        // effect plays, 0 keeps the bones of the moment it started.
        if let (Some(fx), Some(packs)) = (fx.as_mut(), packs.as_ref()) {
            let owner = crate::fx::owner_of(e);
            let fired = brain.motion().effects_fired.clone();
            for &(id, fade) in &out.effects_stop {
                fx.stop_id(owner, id, fade, 0.0);
            }
            // The class's member controllers (`0x00EAA6E0(fade, 0)`).
            for &(ctl, fade) in &out.ctl_stops {
                fx.stop_all(crate::fx::controller::controller_of(e, ctl), fade, 0.0);
            }
            // The gun's effects follow the held weapon (`0x00B46C90`).
            let gun = enemy.weapons.first().and_then(|m| weapons.get(m.entity).ok()).map(|wt| wt.to_matrix());
            let gun_pack = match brain.soldier().and_then(|s| s.gun()) {
                Some(em0010::ShotKind::Rifle) => packs.rifle,
                Some(_) => packs.rpg,
                None => None,
            };
            if let Some(m) = gun {
                fx.set_owner_transform(crate::fx::controller::controller_of(e, em0010::ctl::GUN), m);
            }
            let mkey = crate::fx::motion_key(brain.motion());
            fx.release_motion(owner, mkey);
            if let Some(&pack) = packs.by_object.get(&enemy.class.effect_data()) {
                for &(id, p) in &out.effects_at {
                    fx.spawn(pack, id, Mat4::from_translation(p));
                }
            }
            if !fired.is_empty() || !out.effects.is_empty() || !out.ctl_fx.is_empty() || fx.owns_character(owner) {
                let attach = crate::fx::attach_of(root, a);
                if fx.owns_character(owner) {
                    fx.update_attach_character(owner, attach.clone());
                }
                for es in fired {
                    let Some(&pack) = packs.by_object.get(&es.data_id) else { continue };
                    if std::env::var_os("MGRR_ENEMY_LOG").is_some() {
                        info!("effect {:#x}:{} part {:#x} control {} scale {} at tick {}", es.data_id, es.eff_no, es.parts, es.control, es.scale, clock.tick);
                    }
                    let bone = (es.parts >= 0).then_some(es.parts as i16);
                    let frame = bone.and_then(|b| attach.bone(b)).unwrap_or(root);
                    let local = Mat4::from_translation(es.offset) * Mat4::from_scale(Vec3::splat(es.scale.max(0.01)));
                    let (_, rot, p) = frame.to_scale_rotation_translation();
                    let m = Mat4::from_rotation_translation(rot, p) * local;
                    if fx.spawn_attached(pack, es.eff_no, m, attach.clone(), bone, local, (es.control != 0).then_some(owner)) {
                        fx.tag_track(owner, mkey);
                    }
                }
                if let Some(&pack) = packs.by_object.get(&enemy.class.effect_data()) {
                    for id in &out.effects {
                        // The class's own effects (em0010 EST 2 at death: electric glows
                        // on bones 2..20, sparks, core 322) follow the falling body.
                        // Its attribute calls (the vanish EST 3: call `0x7204` →
                        // core 131) run as the EST's type-104 objects.
                        let ok = fx.spawn_attached(pack, *id, Mat4::from_translation(chest), attach.clone(), None, Mat4::IDENTITY, Some(owner));
                        if std::env::var_os("MGRR_ENEMY_LOG").is_some() {
                            info!("class effect {:#x}:{id} spawned {ok} at tick {}", enemy.class.effect_data(), clock.tick);
                        }
                    }
                }
                // vtable `+0x358(id, controller)`: on the member controller
                // (none = linked nowhere); the gun's on the weapon.
                for c in &out.ctl_fx {
                    let key = (c.ctl != 0).then(|| crate::fx::controller::controller_of(e, c.ctl));
                    let ok = if c.weapon {
                        match (gun_pack, gun) {
                            (Some(pack), Some(m)) => fx.spawn_owned(pack, c.id, m, key),
                            _ => false,
                        }
                    } else if let Some(&pack) = packs.by_object.get(&enemy.class.effect_data()) {
                        match c.bone {
                            Some((bone, off)) => {
                                let at = attach.bone(bone).unwrap_or(root);
                                fx.spawn_attached(pack, c.id, at, attach.clone(), Some(bone), Mat4::from_translation(off), key)
                            }
                            None => fx.spawn_attached(pack, c.id, Mat4::from_translation(chest), attach.clone(), None, Mat4::IDENTITY, key),
                        }
                    } else {
                        false
                    };
                    if std::env::var_os("MGRR_ENEMY_LOG").is_some() {
                        info!("class effect {:#x}:{} on controller {:#x} spawned {ok} at tick {}", enemy.class.effect_data(), c.id, c.ctl, clock.tick);
                    }
                }
            }
            if out.explode {
                fx.spawn(mgrr_fx::CORE_PACK, 333, Mat4::from_translation(chest) * Mat4::from_scale(Vec3::splat(0.8)));
            }
        }
        // Shots from the weapon's muzzle along its barrel (the gun's bone-0
        // +Z, which the aim node points; description flag bit 1).
        for kind in out.shots {
            let Some(m) = enemy.weapons.first() else { continue };
            let Ok(wt) = weapons.get(m.entity) else { continue };
            // `0x00B38210` / `0x00B38500`: the gun's bone 0 + (0, 0.01, 0.39).
            let muzzle = wt.to_matrix().transform_point3(gun::MUZZLE_OFFSET);
            let damage = match kind {
                em0010::ShotKind::Rifle => gun::RIFLE_DAMAGE,
                em0010::ShotKind::Rocket | em0010::ShotKind::Pod => assets::param_damage(brain.params(), gun::ROCKET_PARAM, enemy_difficulty(&brain)).unwrap_or(30).max(1),
            };
            enemy.shots += 1;
            let seq = enemy.index as u32 * 1000 + enemy.shots;
            // `+0x18E8` (`0x00B2E440`): the soldier's root on screen, in
            // front of the camera by more than 1 m.
            let on_screen = cams.iter().next().is_some_and(|(g, proj)| on_screen(g, proj, pos));
            let mut r = em0010::Rng(u64::from(seq) * 0x9E37_79B9 + 1);
            let rand = (r.float(-1.0, 1.0), r.float(-1.0, 1.0));
            let barrel = wt.to_matrix().z_axis.truncate().normalize_or_zero();
            let aim_at = if barrel == Vec3::ZERO { status.position + Vec3::Y * 1.2 } else { muzzle + barrel * 50.0 };
            let to_raiden = (status.position + Vec3::Y * 1.2 - muzzle).normalize_or_zero();
            debug!("shot {kind:?}: barrel {:.1}° off Raiden's chest (yaw {:.1}°, pitch {:.1}°)", barrel.angle_between(to_raiden).to_degrees(), (barrel.x.atan2(barrel.z) - to_raiden.x.atan2(to_raiden.z)).to_degrees(), (barrel.y.asin() - to_raiden.y.asin()).to_degrees());
            gun::fire(&mut commands, kind, muzzle, aim_at, damage, rand, on_screen, seq, &mut queue, audio.as_deref(), now, &mut gun_stats, Some(e));
            if let (Some(fx), Some(packs)) = (fx.as_mut(), packs.as_ref()) {
                let pk = if kind == em0010::ShotKind::Rifle { packs.rifle } else { packs.rpg };
                if let Some(pk) = pk {
                    let dir = (status.position + Vec3::Y * 1.2 - muzzle).normalize_or_zero();
                    let rot = Quat::from_rotation_arc(Vec3::Z, dir);
                    fx.spawn(pk, 0, Mat4::from_rotation_translation(rot, muzzle));
                }
            }
        }
        // The class drop (`0x00ACF6E0`, `enemy::item`): at the enemy's root
        // (DEVIATION: the bone `0x009F8B40` picks was not traced).
        if out.drop_item {
            item_drops.requests.push(item::DropRequest {
                class: enemy.class,
                slot: (enemy.info.corps != usize::MAX).then_some((enemy.info.corps, enemy.info.set_no)),
                id: enemy.info.id,
                set_flag: enemy.info.set_flag,
                item_alias: enemy.info.item_alias,
                late: false,
                gut_taken: enemy.gut_taken,
                pos,
            });
        }
        // The kill registration (vtable, `0x00AC8710`, `kill_reg`): the game
        // work's `+0x44` once per enemy (the set-slot check is not wired).
        if out.retreat {
            work.retreat();
        }
        if let Some(g) = brain.gekko() {
            // Em0030: only its own registration calls (`0x00AC8710(3, kind,
            // notify)`, class 3); a hit death without the record's `+0x90`
            // bit 0x800 is registered but never counted.
            if let Some((kind, notify)) = g.kill_reg {
                if !enemy.kill_counted {
                    enemy.kill_counted = true;
                    if notify {
                        work.kill_as(3, kind);
                    }
                }
            }
        } else if !brain.alive() && !enemy.kill_counted {
            enemy.kill_counted = true;
            work.kill();
        }
        if out.remove {
            stats.killed += 1;
            // The object's destructor: its effect controllers die
            // (`0x00EAA9B0` on each).
            if let Some(fx) = fx.as_mut() {
                fx.destroy_character(crate::fx::owner_of(e));
            }
            commands.entity(e).despawn();
            for m in &enemy.weapons {
                commands.entity(m.entity).despawn();
            }
            enemy.weapons.clear();
            enemy.active = false;
            continue;
        }
        if brain.alive() {
            alive += 1;
            let d = pos.distance(status.position);
            nearest = nearest.min(d);
            if brain.caution() == em0010::Caution::Battle {
                nearest_combat = nearest_combat.min(d);
            }
        }
    }
    stats.alive = alive;
    presence.0 = (alive > 0).then_some(mgrr_audio::bgm::EnemyInfo { nearest, combat: (nearest_combat < f32::MAX).then_some(nearest_combat) });
    // `MGRR_ENEMY_LOG=1`: every enemy twice a second.
    if clock.tick.is_multiple_of(30) && std::env::var_os("MGRR_ENEMY_LOG").is_some() {
        for (_, enemy, brain, _, _) in &q {
            if !enemy.active {
                continue;
            }
            info!(
                "t {:.2} {:?} #{} action {:#x} motion {} pos {:.2?} yaw {:.2} hp {}/{} caution {:?} dist {:.1}",
                now,
                enemy.class,
                enemy.index,
                brain.action(),
                brain.motion().name(),
                brain.body().pos,
                brain.yaw(),
                brain.hp(),
                brain.max_hp(),
                brain.caution(),
                brain.body().pos.distance(status.position)
            );
        }
        info!("t {:.2} raiden {} pos {:.2?} yaw {:.2} cam {:.2} life {:.2} locked {}", now, status.state, status.position, status.yaw, status.cam_yaw, status.life, status.locked);
    }
}

fn enemy_difficulty(b: &Brain) -> u32 {
    match b {
        Brain::Soldier(s) => s.difficulty,
        Brain::Gekko(_) => 1,
        Brain::Ray(r) => r.difficulty,
        Brain::Sam(s) => s.difficulty,
    }
}

/// Fixed step: the next wave starts when every enemy of the current one is
/// down.
fn waves(mut w: ResMut<Waves>, mut q: Query<(&mut Enemy, &Brain, &mut Visibility)>, mut vis: Query<&mut Visibility, Without<Enemy>>) {
    if w.current + 1 >= w.count {
        return;
    }
    let cur = w.current;
    if q.iter().any(|(e, b, _)| e.wave == cur && e.active && b.alive()) {
        return;
    }
    w.current += 1;
    let next = w.current;
    for (mut e, _, mut v) in &mut q {
        if e.wave == next {
            e.active = true;
            *v = Visibility::Visible;
            for m in &e.weapons {
                if let Ok(mut wv) = vis.get_mut(m.entity) {
                    *wv = Visibility::Visible;
                }
            }
        }
    }
    info!("wave {next} starts");
}

/// Fixed step (after the poses): the weapons in the hand or in the holder.
fn pose_weapons(enemies: Query<(&Enemy, &Brain, &Animator, &Transform)>, mut weapons: Query<&mut Transform, (With<EnemyWeapon>, Without<Enemy>)>) {
    for (enemy, brain, anim, t) in &enemies {
        let drawn = brain.soldier().is_none_or(|s| s.drawn || gun_held(s));
        for m in &enemy.weapons {
            let Ok(mut wt) = weapons.get_mut(m.entity) else { continue };
            let (bone, pose) = if drawn || m.fixed { m.drawn } else { m.sheathed };
            let Some(b) = anim.bone_world(bone) else { continue };
            *wt = Transform::from_matrix(t.to_matrix() * b * pose);
        }
    }
}

/// Fixed step: the enemies' mesh alpha on screen (`Brain::mesh_alpha`),
/// also on their weapons.
fn fade_enemies(
    mut enemies: Query<(&mut Enemy, &Brain)>,
    children: Query<&Children>,
    mut draws: Query<&mut MeshMaterial3d<crate::render::material::D3dMaterial>>,
    mut materials: ResMut<Assets<crate::render::material::D3dMaterial>>,
) {
    for (mut enemy, brain) in &mut enemies {
        let alpha = brain.mesh_alpha();
        if alpha >= 1.0 && !enemy.fade.active() {
            continue;
        }
        let mut entities: Vec<Entity> = enemy.draws.iter().map(|d| d.0).collect();
        for m in &enemy.weapons {
            entities.extend(children.get(m.entity).into_iter().flatten().copied());
        }
        enemy.fade.apply(entities, alpha, &mut draws, &mut materials);
    }
}

/// Fixed step: mesh visibility rules per class (weapons in hand, severed
/// limbs and their caps, the Gekko's damage overlays); only changes are
/// written.
fn mesh_visibility(mut enemies: Query<(&mut Enemy, &Brain)>, mut vis: Query<&mut Visibility, Without<Enemy>>, mut dropped: Local<Vec<Entity>>) {
    for (mut enemy, brain) in &mut enemies {
        if !enemy.active {
            continue;
        }
        let gekko_legs = brain.gekko().map(|g| gekko_cut_legs(g.cut_state, g.cut_sides)).unwrap_or_default();
        let mut changes = Vec::new();
        for (i, (e, name, default)) in enemy.draws.iter().enumerate() {
            let v = *default
                && match brain {
                    Brain::Soldier(s) => soldier_mesh_visible_cut(name, s.drawn, gun_held(s), &s.severed),
                    Brain::Gekko(g) => gekko_mesh_visible(name, g, &gekko_legs),
                    Brain::Ray(r) => ray_mesh_visible(name, r),
                    Brain::Sam(_) => sam_mesh_visible(name),
                };
            if enemy.vis_state.get(i) != Some(&v) {
                changes.push((i, *e, v));
            }
        }
        for (i, e, v) in changes {
            if let Ok(mut vv) = vis.get_mut(e) {
                *vv = if v { Visibility::Inherited } else { Visibility::Hidden };
            }
            enemy.vis_state[i] = v;
        }
        // A soldier that lost its weapon arm drops the weapon.
        if let Some(s) = brain.soldier() {
            if s.weapons[0] == 0 && s.severed.iter().any(|l| l.starts_with("R_arm_")) {
                for m in &enemy.weapons {
                    if !dropped.contains(&m.entity) {
                        dropped.push(m.entity);
                        if let Ok(mut vv) = vis.get_mut(m.entity) {
                            *vv = Visibility::Hidden;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::soldier_mesh_visible_cut as vis;

    #[test]
    fn severed_segments_and_caps() {
        // The whole right arm: its meshes and grips go, the shoulder cap shows.
        let arm = ["R_arm_"];
        assert!(!vis("R_arm_A", true, false, &arm) && !vis("R_arm_B", true, false, &arm) && !vis("RM_hand_mac", true, false, &arm));
        assert!(vis("R_arm_A_DEC", true, false, &arm) && !vis("R_arm_B_DEC", true, false, &arm));
        // The forearm: the upper arm stays, the elbow cap shows.
        let fore = ["R_arm_B"];
        assert!(vis("R_arm_A", true, false, &fore) && !vis("R_arm_B", true, false, &fore) && !vis("RM_hand_mac", true, false, &fore));
        assert!(vis("R_arm_B_DEC", true, false, &fore) && !vis("R_arm_A_DEC", true, false, &fore));
        // The shin takes the foot.
        let shin = ["L_leg_B"];
        assert!(vis("L_leg_A", true, false, &shin) && !vis("L_leg_B", true, false, &shin) && !vis("L_leg_C", true, false, &shin));
        // Uncut: no caps.
        assert!(!vis("head_DEC", true, false, &[]) && vis("head", true, false, &[]));
        assert!(vis("head_DEC", true, false, &["head"]));
    }
}
