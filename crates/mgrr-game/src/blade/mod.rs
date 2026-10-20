//! Blade Mode and cutting (subsystem 12, `docs/blademode.md`).
//!
//! * `player::blade` — Raiden's Blade Mode states (the exe's
//!   `Zangeki*StatePl0010`): enter / exit on the held binding, the slow, the
//!   button and free-angle cuts, energy;
//! * `slow` — the player's slow motion (`0x00B85350` / `0x00BC27A0`);
//! * `objects` — what is cuttable (`DRInfo`, `css` cut surfaces);
//! * `pieces` — slicing (`mgrr-cut`) and the pieces' meshes;
//! * `physics` — the pieces' rigid bodies (DEVIATION: Rapier for Havok).
//!
//! Per tick (`GameSet::Objects`, after the player): the cuts the player made
//! (Blade Mode, or a sword swing through an object) slice every object and
//! piece they reach; then the piece world steps at the world time scale.
//! Cuts through enemies, the exposed spine and the Zandatsu are
//! `crate::combat` / `crate::enemy::cut` (subsystem 13).

pub mod cut_gate;
pub mod cutter_object;
pub mod datsu_gut;
pub mod datsu_gut_ops;
pub mod datsu_gut_updates;
pub mod datsu_live;
pub mod datsu_table;
pub mod debris;
pub mod debris_budget;
pub mod debris_object;
pub mod debris_objects;
pub mod damage_rigid;
pub mod debris_slots;
pub mod effect_helpers;
pub mod em_debris;
pub mod radial_push;
pub mod objects;
pub mod physics;
pub mod pieces;
pub mod slow;

use crate::collision::CollisionWorld;
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::player::{PlayerStatus, Sword};
use crate::stage::StageInfo;
use bevy::prelude::*;
use objects::{world_bounds, Cuttables};
use physics::PiecePhysics;
use pieces::{anchors, cut_mesh_faces, face_push, piece_cap, spawn_piece, CutCommand, CutFaces, Piece, MAX_PIECES, MIN_PIECE_RADIUS};
use std::collections::HashSet;

/// Cuts requested this tick (player Blade Mode / sword swings).
#[derive(Resource, Default)]
pub struct CutQueue(pub Vec<CutCommand>);

/// The cuts of this tick that are sword swings (`sword_cuts`): they reach by
/// the blade's sweep; the others are Blade Mode's cutter (`CutCommand::in_cutter`).
#[derive(Resource, Default)]
pub struct SwordCuts(pub Vec<CutCommand>);

/// A Blade Mode cut cut something this tick (the `EntryCutTarget` slot,
/// `DAT_01D61AC4`): read by the player next tick.
#[derive(Resource, Debug, Default)]
pub struct CutEntered(pub bool);

/// The cuts `apply_cuts` made last, with their tick (for things outside
/// the cuttables that a cut can reach: RAY's stuck missiles).
#[derive(Resource, Debug, Default)]
pub struct RecentCuts {
    pub tick: u64,
    pub cuts: Vec<CutCommand>,
}

/// Time scale of this tick: the world (everything but Raiden) and Raiden.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct TimeScale {
    pub world: f32,
    pub player: f32,
}

impl Default for TimeScale {
    fn default() -> Self {
        TimeScale { world: 1.0, player: 1.0 }
    }
}

/// The time-group channel enemies are bound to (`BehaviorEmBase`).
pub const ENEMY_CHANNEL: u32 = 2;

impl TimeScale {
    /// Original: 0x00E087F0 (time manager: refresh the channels): each
    /// channel is its scale times the previous channel's product, so with
    /// the slow's scales (group 0 = world, 1 = player / world, 2 = its
    /// inverse) channel 0 = world, 1 = player, 2 and 3 = world again.
    pub fn channel(&self, n: u32) -> f32 {
        match n {
            1 => self.player,
            _ => self.world,
        }
    }
}

/// Counters for logs and captures.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BladeStats {
    pub cuts: usize,
    pub objects_cut: usize,
    pub pieces: usize,
}

/// The wait of a cut stage object's explosion (`CutModel::explosion`).
/// DEVIATION (*inferred*): the exe registers only enemies' pieces with the
/// debris manager (`debris`, `0x00A964F0`); how a cut car's `DRInfo`
/// explosion is timed is not traced. Here unit 0 of
/// `debrisExplodeParameter` (`Em0030`'s): `waitFrame` 80 + up to `addFrame`
/// 30 frames, paused in Blade Mode, at the world rate.
pub const DEBRIS_WAIT: f32 = 80.0;
pub const DEBRIS_ADD: f32 = 30.0;
pub const DEBRIS_INTERVAL: f32 = 30.0;

/// A destroyed object's explosion waiting to go off (`CutModel::explosion`).
#[derive(Debug, Clone)]
pub struct PendingExplosion {
    /// The object's DAT (its effect pack), e.g. `bm/bm0080.dat`.
    pub dat: String,
    pub est: u32,
    pub sound: String,
    pub at: Vec3,
    pub timer: f32,
}

/// Explosions of destroyed objects waiting for the debris timer.
#[derive(Resource, Default)]
pub struct Explosions(pub Vec<PendingExplosion>);

/// Sound objects of cut objects' break sounds and the blade's hits.
pub const BREAK_OBJECT: mgrr_audio::GameObject = 40;
pub const HIT_OBJECT: mgrr_audio::GameObject = 41;

pub struct BladePlugin;

impl Plugin for BladePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CutQueue>()
            .init_resource::<SwordCuts>()
            .init_resource::<RecentCuts>()
            .init_resource::<CutEntered>()
            .init_resource::<Explosions>()
            .init_resource::<TimeScale>()
            .init_resource::<BladeStats>()
            .init_resource::<debris::DebrisManager>()
            .init_resource::<ObjectHits>()
            .add_systems(OnEnter(AppState::InGame), setup_blade)
            .add_systems(
                FixedUpdate,
                (apply_cuts, object_damage, step_pieces, debris::debris_tick, debris_object::debris_object_tick, step_explosions).chain().in_set(GameSet::Objects).after(crate::player::player_tick).run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, sword_cuts.in_set(GameSet::Motion).after(crate::player::attach_sword).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, (cut_guide, final_pass_variant).in_set(GameSet::Camera).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut commands: Commands, mut q: ResMut<CutQueue>, mut ts: ResMut<TimeScale>, mut dm: ResMut<debris::DebrisManager>| {
                commands.remove_resource::<Cuttables>();
                *dm = debris::DebrisManager::default();
                commands.remove_resource::<PiecePhysics>();
                q.0.clear();
                *ts = TimeScale::default();
            });
    }
}

/// The cut line shown in Blade Mode.
#[derive(Component)]
pub struct CutGuide;

/// The stage's cuttable objects and the piece world.
#[allow(clippy::too_many_arguments)]
fn setup_blade(
    mut commands: Commands,
    stage: Option<Res<StageInfo>>,
    collision: Option<Res<CollisionWorld>>,
    vfs: Res<GameVfs>,
    children: Query<&Children>,
    mut vis: Query<&mut Visibility>,
    mut stats: ResMut<BladeStats>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // DEVIATION: the game draws Blade Mode's blade plane with an effect on
    // `zangekiEffectDiskDummy` (`0x00BF1BA0`); here a thin glowing bar along
    // the cut's screen line.
    commands.spawn((
        CutGuide,
        Mesh3d(meshes.add(Rectangle::new(1.0, 1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.45, 0.85, 1.0, 0.55),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            cull_mode: None,
            double_sided: true,
            ..default()
        })),
        Transform::IDENTITY,
        Visibility::Hidden,
        bevy::camera::visibility::NoFrustumCulling,
        crate::stage::StageEntity,
        DespawnOnExit(AppState::InGame),
        Name::new("blade cut guide"),
    ));
    let (Some(stage), Some(collision)) = (stage, collision) else { return };
    let t0 = std::time::Instant::now();
    let mut hide = Vec::new();
    let cuttables = objects::load_cuttables(&vfs, &stage, &mut hide);
    for (e, di) in hide {
        if let Some(c) = children.get(e).ok().and_then(|c| c.get(di).copied()) {
            if let Ok(mut v) = vis.get_mut(c) {
                *v = Visibility::Hidden;
            }
        }
    }
    commands.insert_resource(cuttables);
    commands.insert_resource(debris::load_params(&vfs));
    commands.insert_resource(PiecePhysics::new(&collision));
    *stats = BladeStats::default();
    info!("blade mode: ready ({:.2} s)", t0.elapsed().as_secs_f32());
}

/// Fixed step: every cut of this tick through the objects and pieces it
/// reaches.
#[allow(clippy::too_many_arguments)]
pub fn apply_cuts(
    mut commands: Commands,
    mut queue: ResMut<CutQueue>,
    cuttables: Option<ResMut<Cuttables>>,
    physics: Option<ResMut<PiecePhysics>>,
    mut collision: Option<ResMut<CollisionWorld>>,
    mut meshes: ResMut<Assets<Mesh>>,
    pieces: Query<(Entity, &Piece, Option<&debris::DebrisHandle>, Option<&CutFaces>)>,
    mut vis: Query<&mut Visibility>,
    mut sounds: ResMut<crate::audio::SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    clock: Res<GameClock>,
    mut stats: ResMut<BladeStats>,
    mut explosions: ResMut<Explosions>,
    (mut recent, mut entered, mut phase): (ResMut<RecentCuts>, ResMut<CutEntered>, Option<ResMut<crate::radio::trigger::PhaseFlags>>),
    mut swords: ResMut<SwordCuts>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
) {
    let sword_cmds = std::mem::take(&mut swords.0);
    if !queue.0.is_empty() {
        *recent = RecentCuts { tick: clock.tick, cuts: queue.0.clone() };
    }
    let (Some(mut cuttables), Some(mut physics)) = (cuttables, physics) else {
        queue.0.clear();
        return;
    };
    let cmds: Vec<CutCommand> = std::mem::take(&mut queue.0);
    if cmds.is_empty() {
        return;
    }
    let mut alive = pieces.iter().count();
    let mut gone: HashSet<Entity> = HashSet::new();
    for cmd in &cmds {
        let sword = sword_cmds.contains(cmd);
        // Blade Mode's cutter reaches by the cut boxes (`mgrr_cut::cutter`);
        // a sword swing by its sweep (*inferred*).
        let reaches = |b: (Vec3, Vec3), boxes: &[mgrr_cut::cutter::Obb]| if sword { cmd.reaches(b) } else { cmd.in_cutter_boxes(boxes) };
        debug!("cut command at tick {}: origin {:.2?} normal {:.2?}, {alive} pieces", clock.tick, cmd.origin, cmd.plane.normal);
        stats.cuts += 1;
        // One hit sound per cut and material (`HIT_OBJECT`, at the first
        // thing cut).
        let mut hit: Option<(&'static str, Vec3)> = None;
        // Placed objects cut for the first time.
        for inst in cuttables.instances.iter_mut().filter(|i| !i.cut && !i.work.hidden) {
            // `CutZanMode` (`0x00A8F780`): only forced requests cut it; Blade
            // Mode's cutter forces, a sword swing does not (*inferred*).
            if alive + 2 > MAX_PIECES || (sword && inst.model.param.cut_zan_mode) || !inst.permits_cut(!sword) || !reaches(inst.bounds, &inst.boxes) {
                continue;
            }
            let (scale, rot, pos) = inst.transform.to_scale_rotation_translation();
            let mut baked = inst.model.mesh.clone();
            baked.transform(Mat4::from_scale(scale));
            let cap = piece_cap(&inst.model, &baked);
            let pose = (pos, rot);
            let Some((above, below, faces)) = cut_mesh_faces(&baked, &cap, pose, &cmd.plane, Some(&cmd.frame())) else { continue };
            inst.cut = true;
            cut_face_effects(fx.as_deref_mut(), &inst.model.id, &faces, cmd.plane.normal);
            stats.objects_cut += 1;
            entered.0 = true;
            if let Ok(mut v) = vis.get_mut(inst.entity) {
                *v = Visibility::Hidden;
            }
            if let Some(c) = collision.as_mut() {
                c.disable_instance(inst.index);
            }
            physics.remove_object(inst.index);
            let (lo, hi) = inst.bounds;
            let size = hi - lo;
            let tall = size.y > 1.5 * size.x.max(size.z);
            let base = Vec3::new((lo.x + hi.x) * 0.5, lo.y, (lo.z + hi.z) * 0.5);
            let m = Mat4::from_rotation_translation(rot, pos);
            let face = CutFaces::fresh(&cmd.plane.to_local(m));
            for (half, face) in [(above, face[0]), (below, face[1])] {
                let faces = CutFaces(vec![face]);
                let fixed = anchors(&half, m, base, tall);
                let v = if fixed { (Vec3::ZERO, Vec3::ZERO) } else { (face_push(&faces, rot), Vec3::ZERO) };
                if let Some(n) = spawn_piece(&mut commands, &mut meshes, &mut physics, &inst.model, half, cap.clone(), pose, v, fixed, 1) {
                    commands.entity(n).insert(faces);
                    alive += 1;
                }
            }
            if let (Some(se), Some(audio)) = (inst.model.break_sound(), audio.as_ref()) {
                audio.lock().set_position(BREAK_OBJECT, (lo + hi) * 0.5);
                sounds.post(se, BREAK_OBJECT, clock.seconds());
            }
            hit.get_or_insert((inst.model.hit_sound(), (lo + hi) * 0.5));
            if let Some((est, sound)) = inst.model.explosion() {
                let id = inst.model.id.to_ascii_lowercase();
                let add = (clock.tick.wrapping_mul(2_654_435_761) % 31) as f32;
                explosions.0.push(PendingExplosion { dat: format!("{}/{id}.dat", &id[..2.min(id.len())]), est, sound, at: (lo + hi) * 0.5, timer: DEBRIS_WAIT + add.min(DEBRIS_ADD) });
            }
            // Original: 0x00A1C910 sets phase flag 0x38 (0x00C81E40) when the cut object's
            // id is 0xD024F (`sd024f`).
            // DEVIATION: its achievement unlock 0x009C6540(0xD) is skipped (achievements are
            // replaced, see functions.md).
            if inst.model.id.eq_ignore_ascii_case("sd024f") {
                if let Some(f) = phase.as_mut() {
                    f.set(0x38);
                }
            }
            info!("cut {} (instance {}) at tick {}", inst.model.id, inst.index, clock.tick);
        }
        // Pieces cut again.
        for (e, p, handle, old_faces) in &pieces {
            if gone.contains(&e) || alive + 1 > MAX_PIECES {
                continue;
            }
            let Some(pose) = physics.pose(p.body) else { continue };
            let m = Mat4::from_rotation_translation(pose.1, pose.0);
            let wb = world_bounds(p.bounds, m);
            if p.ghost || (wb.1 - wb.0).max_element() * 0.5 < MIN_PIECE_RADIUS || !reaches(wb, &[mgrr_cut::cutter::Obb::from_aabb(p.bounds, m)]) {
                continue;
            }
            let Some((above, below, faces)) = cut_mesh_faces(&p.mesh, &p.cap, pose, &cmd.plane, Some(&cmd.frame())) else { continue };
            cut_face_effects(fx.as_deref_mut(), &p.model.id, &faces, cmd.plane.normal);
            debug!("cut a {} piece (generation {}) at tick {}", p.model.id, p.generation, clock.tick);
            entered.0 = true;
            hit.get_or_insert((p.model.hit_sound(), (wb.0 + wb.1) * 0.5));
            let parent = physics.velocity(p.body);
            physics.remove_piece(p.body);
            commands.entity(e).despawn();
            gone.insert(e);
            alive -= 1;
            let new_face = CutFaces::fresh(&cmd.plane.to_local(m));
            let old_faces = old_faces.cloned().unwrap_or_default();
            // A fixed stump stays fixed in the half that keeps its bottom.
            let lowest_above = above.bounds().map(|b| world_bounds(b, m).0.y).unwrap_or(f32::MAX);
            let lowest_below = below.bounds().map(|b| world_bounds(b, m).0.y).unwrap_or(f32::MAX);
            for (k, half) in [above, below].into_iter().enumerate() {
                let faces = old_faces.for_half(&half, new_face[k]);
                let v = (parent.0 + face_push(&faces, pose.1), parent.1);
                let keeps = if k == 0 { lowest_above <= lowest_below } else { lowest_below < lowest_above };
                let fixed = p.fixed && keeps;
                let v = if fixed { (Vec3::ZERO, Vec3::ZERO) } else { v };
                if let Some(n) = spawn_piece(&mut commands, &mut meshes, &mut physics, &p.model, half, p.cap.clone(), pose, v, fixed, p.generation + 1) {
                    commands.entity(n).insert(faces);
                    alive += 1;
                    // A debris cut again stays its owner's (*inferred*).
                    if let Some(h) = handle {
                        commands.entity(n).insert(h.clone());
                    }
                }
            }
        }
        if let (Some((se, at)), Some(audio)) = (hit, audio.as_ref()) {
            audio.lock().set_position(HIT_OBJECT, at);
            sounds.post(se, HIT_OBJECT, clock.seconds());
        }
    }
    stats.pieces = alive;
}

/// Fixed step: Raiden's capsule, one step of the piece world at the world
/// time scale, piece transforms.
#[allow(clippy::too_many_arguments)]
fn step_pieces(
    physics: Option<ResMut<PiecePhysics>>,
    time: Res<TimeScale>,
    status: Res<PlayerStatus>,
    mut pieces: Query<(Entity, &mut Piece, &mut Transform, Option<&debris::SelfExplode>)>,
    mut commands: Commands,
    children: Query<&Children>,
    mut draws: Query<&mut MeshMaterial3d<crate::render::material::D3dMaterial>>,
    mut materials: ResMut<Assets<crate::render::material::D3dMaterial>>,
) {
    let Some(mut physics) = physics else { return };
    if pieces.is_empty() && !physics.has_extra() {
        return;
    }
    if status.active {
        physics.set_player(status.position);
    }
    physics.step(time.world / GameClock::HZ);
    for (e, mut p, mut t, self_explode) in &mut pieces {
        let Some((pos, rot)) = physics.pose(p.body) else { continue };
        // `0x005DDA00`: the debris's clock at the world rate (`0x00A93060`).
        // A self-exploding piece (`+0x890`) takes the other branch: its clock
        // runs but it has no life limit and no fade; [`debris::SelfExplode`]
        // explodes it and deletes it 7 s later.
        let lives = !p.fixed && self_explode.is_none();
        if !p.fixed {
            p.age += time.world / GameClock::HZ;
        }
        if lives && !p.ghost && p.alpha() <= pieces::DEBRIS_SOLID_ALPHA {
            p.ghost = true;
            physics.disable_collisions(p.body);
        }
        if pos.y < -200.0 || (lives && p.age > p.life) {
            physics.remove_piece(p.body);
            commands.entity(e).despawn();
            continue;
        }
        // The fade (`0x005DDA00`): the mesh alpha into `prefogcolor_enhance.w`
        // of the piece's own blended copies of its materials.
        let alpha = if lives { p.alpha() } else { 1.0 };
        if alpha < 1.0 {
            let draw_entities: Vec<Entity> = children.get(e).into_iter().flatten().copied().collect();
            p.fading.apply(draw_entities, alpha, &mut draws, &mut materials);
        }
        *t = Transform::from_translation(pos).with_rotation(rot);
    }
}

/// A hit on stage objects for their `DRInfo` (`0x0092B680` reads the hits
/// of the current level's bodies): every uncut object whose cut boxes the
/// sphere touches takes `damage`. Sources push here; R-00's own sources
/// (the sword's hit records on stage bodies, explosions) are not wired.
#[derive(Debug, Clone, Copy)]
pub struct ObjectHit {
    pub at: Vec3,
    pub radius: f32,
    pub damage: f32,
    /// The attack id and hit flags `0x0092B680` filters on (`0x00915860`).
    pub id: u32,
    pub flags: u32,
}

#[derive(Resource, Default)]
pub struct ObjectHits(pub Vec<ObjectHit>);

/// Fixed step: the stage objects' `DRInfo` works (`0x0092B680` damage,
/// `0x0092BCD0` update): level effects / sounds, hidden and deleted objects.
#[allow(clippy::too_many_arguments)]
fn object_damage(
    mut hits: ResMut<ObjectHits>,
    cuttables: Option<ResMut<Cuttables>>,
    time: Res<TimeScale>,
    vfs: Res<GameVfs>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    mut sounds: ResMut<crate::audio::SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    mut vis: Query<&mut Visibility>,
    mut collision: Option<ResMut<CollisionWorld>>,
    mut physics: Option<ResMut<PiecePhysics>>,
    clock: Res<GameClock>,
    children: Query<&Children>,
) {
    let hits = std::mem::take(&mut hits.0);
    let Some(mut cuttables) = cuttables else { return };
    let rand = (clock.tick.wrapping_mul(2_654_435_761) >> 7) as u32;
    for inst in cuttables.instances.iter_mut().filter(|i| !i.cut && !i.work.deleted) {
        let mut events = Vec::new();
        // inferred: a hit sphere touching the object's cut boxes stands in
        // for a hit on a current-level body (`0x00915860`).
        let body_hits: Vec<objects::BodyHit> = hits
            .iter()
            .filter(|h| {
                let c = mgrr_cut::cutter::Cutter::new(h.at, Vec3::Y, h.radius);
                inst.boxes.iter().any(|b| c.touches(b))
            })
            .map(|h| objects::BodyHit { damage: h.damage, id: h.id, flags: h.flags, at: h.at })
            .collect();
        inst.work.damage(&body_hits, time.world, rand, &mut events);
        inst.work.update(time.world, rand, &mut events);
        // `CUTOFF` (`0x0092AEB0`): the cut control's word 0 = 1, so the
        // permission `0x00A1B020` refuses every later cut of the object.
        if inst.work.cut_off {
            inst.permit.cut_off_command();
            inst.draw_flag = false;
        }
        let centre = (inst.bounds.0 + inst.bounds.1) * 0.5;
        let child = |di: usize| children.get(inst.entity).ok().and_then(|c| c.get(di).copied());
        for ev in events {
            match ev {
                objects::DamageEvent::Broke { level, effect, sound, at, .. } => {
                    info!("{} (instance {}) broke level {level} at tick {}", inst.model.id, inst.index, clock.tick);
                    let id = inst.model.id.to_ascii_lowercase();
                    let point = at.unwrap_or(centre);
                    // `CORE<n>` effects (the −1 pack of `0x004039A0`) are
                    // not resolved; the object's own pack plays the rest.
                    if let (Some(objects::LevelEffect::Own(est)), Some(fx)) = (effect, fx.as_mut()) {
                        if let Ok(Some(pack)) = fx.lib.add_dat(&vfs, &format!("{}/{id}.dat", &id[..2.min(id.len())])) {
                            fx.spawn(pack, est, Mat4::from_translation(point));
                        }
                    }
                    if let Some(se) = sound {
                        if let Some(a) = audio.as_ref() {
                            a.lock().set_position(BREAK_OBJECT, centre);
                        }
                        sounds.post(&se, BREAK_OBJECT, clock.seconds());
                    }
                }
                objects::DamageEvent::LevelShown { level } => {
                    for (l, draws) in inst.level_draws.iter().enumerate() {
                        for &di in draws {
                            if let Some(mut v) = child(di).and_then(|c| vis.get_mut(c).ok()) {
                                *v = if l == level { Visibility::Inherited } else { Visibility::Hidden };
                            }
                        }
                    }
                }
                objects::DamageEvent::AllOff | objects::DamageEvent::Hidden | objects::DamageEvent::Deleted => {
                    if let Ok(mut v) = vis.get_mut(inst.entity) {
                        *v = Visibility::Hidden;
                    }
                    if let Some(c) = collision.as_mut() {
                        c.disable_instance(inst.index);
                    }
                    if let Some(p) = physics.as_mut() {
                        p.remove_object(inst.index);
                    }
                }
                // Not modelled: per-level Havok bodies (`ColList`); the
                // object keeps its one static collision instance.
                objects::DamageEvent::CopyBodies { .. }
                | objects::DamageEvent::BodiesFixed
                | objects::DamageEvent::Reconst { .. }
                | objects::DamageEvent::CommandBodies { .. }
                | objects::DamageEvent::BodiesDynamic { .. }
                | objects::DamageEvent::BodiesWord1fe { .. } => {}
            }
        }
    }
}

/// Original: 0x00A1C790, 0x00A1C5B0 (ModelCutCtrl_callCutFaceEffect), 0x009F26B0
///
/// Each piece's cut faces get an attribute request (`0x009F26B0`) with the
/// record reset by `0x009DBCF0` but its **call id set to `0x100`** (not 0),
/// the face's point and normal, the face's attribute (`+0x64`) and value
/// (`+0x60`) and the object's id. `EffectAttr.bxm` call 256 answers: for the
/// soldiers `EM0142` / the Gekko / RAY the `_Em` entry (kind 2, no effect),
/// for `EM0010` core 70, for placed objects `_All` core 71. Both pieces have
/// the face, looking opposite ways.
/// DEVIATION (*inferred*): the face's attribute and value are not traced
/// (`AttrAll` is used and the entry's `Radius` test passes), +Y along the
/// face normal.
fn cut_face_effects(fx: Option<&mut crate::fx::Effects>, object: &str, faces: &[mgrr_cut::CutFace], normal: Vec3) {
    let Some(fx) = fx else { return };
    // One request per face side (`0x009F26B0` through `Effects::cut_face_effect`;
    // the `FrameCallBan` of call 256 is counted per request).
    for f in faces {
        for n in [-normal, normal] {
            fx.cut_face_effect(CUT_FACE_CALL, None, object, None, Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, n), f.point));
        }
    }
}

/// The call id of a cut face's effect request (`0x00A1C5B0`: request `+0x2C`).
pub const CUT_FACE_CALL: u32 = 0x100;

/// Fixed step: destroyed objects' explosions after the debris wait (paused in
/// Blade Mode, at the world rate): the object's own EST + its explosion sound;
/// no damage.
#[allow(clippy::too_many_arguments)]
fn step_explosions(
    mut explosions: ResMut<Explosions>,
    status: Res<PlayerStatus>,
    time: Res<TimeScale>,
    vfs: Res<GameVfs>,
    fx: Option<ResMut<crate::fx::Effects>>,
    mut sounds: ResMut<crate::audio::SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    clock: Res<GameClock>,
) {
    if explosions.0.is_empty() || status.blade.is_some() {
        return;
    }
    let mut fx = fx;
    let mut due = Vec::new();
    explosions.0.retain_mut(|e| {
        e.timer -= time.world;
        if e.timer <= 0.0 {
            due.push(e.clone());
            false
        } else {
            true
        }
    });
    for e in due {
        if let Some(fx) = fx.as_mut() {
            match fx.lib.add_dat(&vfs, &e.dat) {
                Ok(Some(pack)) => {
                    fx.spawn(pack, e.est, Mat4::from_translation(e.at));
                }
                _ => warn!("explosion of {}: no effect pack", e.dat),
            }
        }
        if let Some(a) = audio.as_ref() {
            a.lock().set_position(BREAK_OBJECT, e.at);
        }
        sounds.post(&e.sound, BREAK_OBJECT, clock.seconds());
        info!("{} exploded at tick {} (EST {})", e.dat, clock.tick, e.est);
    }
}

// No screen tone of its own: Blade Mode's look in the exe is the core
// effect 000 / 002 its state's enter starts (`0x00BF1210` → `0x00BD9220`,
// `crate::screen`), the starburst, vignette and hexagon frame. The blue
// `filter00` tone that stood here was *inferred* (no exe source) and was
// removed on the owner's report (2026-10-13): it tinted every Blade Mode.

/// Fixed step: the final pass runs without its noise while Raiden is in
/// Blade Mode (`0x00A20B10`: the player's `vtable +0x32C`).
fn final_pass_variant(status: Res<PlayerStatus>, mut filter: ResMut<crate::render::filter::FilterFrame>) {
    let plain = status.blade.is_some();
    if filter.plain != plain {
        filter.plain = plain;
    }
}

/// Fixed step: the cut line through the aim point at the blade's angle,
/// facing the aim camera.
fn cut_guide(status: Res<PlayerStatus>, mut q: Query<(&mut Transform, &mut Visibility), With<CutGuide>>) {
    let Ok((mut t, mut v)) = q.single_mut() else { return };
    let Some(angle) = status.blade else {
        *v = Visibility::Hidden;
        return;
    };
    let (eye, target) = crate::player::blade::aim_view(status.position, status.yaw);
    let fwd = (target - eye).normalize();
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let (a, b) = crate::player::blade::screen_line(angle, false);
    let l = (b - a).normalize();
    let dir = (right * l.x + up * l.y).normalize();
    let normal = -fwd;
    let side = normal.cross(dir);
    // 6 m long, 1.2 cm wide, 1.5 m in front of the aim point.
    let rot = Quat::from_mat3(&Mat3::from_cols(dir, side, normal));
    *t = Transform { translation: target - fwd * 1.5, rotation: rot, scale: Vec3::new(6.0, 0.012, 1.0) };
    *v = Visibility::Visible;
}

/// Sword swings cut too (the prologue's attacks carry the cut flag,
/// `0x00BE6E90`: battle parameter bit 0 → hit flag 0x10000): while the
/// blade's hit window is open, the plane it sweeps between ticks cuts what
/// the blade passes through (inferred geometry).
#[allow(clippy::too_many_arguments)]
fn sword_cuts(
    status: Res<PlayerStatus>,
    swords: Query<&Sword>,
    controllers: Query<&crate::player::controller::Controller>,
    missiles: Query<&crate::boss::missile::Missile>,
    ray_assets: Option<Res<crate::boss::RayAssets>>,
    fx: Option<Res<crate::fx::Effects>>,
    cuttables: Option<Res<Cuttables>>,
    mut queue: ResMut<CutQueue>,
    pieces: Query<&Piece>,
    physics: Option<Res<PiecePhysics>>,
    mut sword_queue: ResMut<SwordCuts>,
    mut last: Local<Option<(Vec3, Vec3, u32)>>,
    mut done: Local<bool>,
) {
    let Some(s) = swords.iter().next() else { return };
    let overlay = controllers.iter().next().and_then(|c| c.player.overlay_name());
    let ninja_slash = status.state == "NinjaRun" && overlay.is_some_and(|n| n.ends_with("_3f60") || n.ends_with("_3f61"));
    let active = (status.state == "Attack" || status.state == "FreeStrong" || ninja_slash) && fx.as_ref().is_some_and(|f| f.sword_trail == Some(true));
    // Ninja slashes alternate upper-body tracks while the run track stays the same.
    let motion = if ninja_slash { if overlay.unwrap().ends_with("_3f60") { 0x3f60 } else { 0x3f61 } } else { status.motion_no };
    let prev = last.replace((s.base, s.tip, motion));
    if !active {
        *done = false;
        return;
    }
    let Some((b0, t0, previous_motion)) = prev else { return };
    if previous_motion != motion {
        *done = false;
    }
    // One cut per swing: the first tick the blade reaches something.
    if *done {
        return;
    }
    let sweep = s.tip - t0;
    if sweep.length() < 0.02 {
        return;
    }
    let normal = (t0 - b0).cross(sweep).normalize_or_zero();
    if normal == Vec3::ZERO {
        return;
    }
    let cmd = CutCommand {
        plane: mgrr_cut::Plane::from_point_normal(s.tip, normal),
        origin: (s.base + s.tip) * 0.5,
        reach: (s.tip - s.base).length() * 0.75 + 0.3,
        swing: sweep.normalize(),
        forward: Vec3::new(status.yaw.sin(), 0.0, status.yaw.cos()),
    };
    let objects = cuttables.is_some_and(|c| c.instances.iter().any(|i| i.permits_cut(false) && cmd.reaches(i.bounds)));
    let piece = physics.is_some_and(|ph| {
        pieces.iter().any(|p| ph.pose(p.body).is_some_and(|(t, r)| cmd.reaches(world_bounds(p.bounds, Mat4::from_rotation_translation(r, t)))))
    });
    let missile = ray_assets.as_ref().and_then(|a| a.missile_bounds).is_some_and(|bounds| {
        missiles.iter().any(|m| m.stuck.is_some() && !m.exploded && cmd.reaches(world_bounds(bounds, m.transform().to_matrix())))
    });
    if objects || piece || missile {
        *done = true;
        queue.0.push(cmd);
        sword_queue.0.push(cmd);
    }
}

#[cfg(test)]
mod sword_cut_tests {
    use super::*;

    #[test]
    fn isolated_stuck_missile_receives_sword_cut_once_per_swing() {
        use crate::boss::{missile::Missile, RayAssets};
        use crate::enemy::ray::{MissileKind, MissileReq};
        let mut app = App::new();
        let mut fx = crate::fx::Effects::new(mgrr_fx::EffectLibrary::default());
        fx.sword_trail = Some(true);
        app.insert_resource(fx)
            .insert_resource(PlayerStatus { state: "Attack", motion_no: 0x2100, ..default() })
            .insert_resource(RayAssets { missile_bounds: Some((Vec3::splat(-0.5), Vec3::splat(0.5))), ..default() })
            .init_resource::<CutQueue>()
            .init_resource::<SwordCuts>()
            .add_systems(Update, sword_cuts);
        let mut missile = Missile::new(&MissileReq {
            from: Vec3::Z, dir: Vec3::Y, target: Vec3::Z,
            param: 0, speed: 1.0, kind: MissileKind::Shoulder, range: 100.0, damage: None,
        }, 1);
        missile.stuck = Some(300.0);
        let missile_entity = app.world_mut().spawn(missile).id();
        let sword = app.world_mut().spawn(Sword { base: Vec3::ZERO, tip: Vec3::Z }).id();
        app.update();
        app.world_mut().get_mut::<Sword>(sword).unwrap().tip += Vec3::X * 0.1;
        app.update();
        assert_eq!(app.world().resource::<CutQueue>().0.len(), 1, "no scenery or pieces exist");
        assert_eq!(app.world().resource::<SwordCuts>().0.len(), 1);
        app.world_mut().get_mut::<Sword>(sword).unwrap().tip += Vec3::X * 0.1;
        app.update();
        assert_eq!(app.world().resource::<CutQueue>().0.len(), 1, "same swing must not recut");
        app.world_mut().resource_mut::<PlayerStatus>().motion_no += 1;
        app.world_mut().get_mut::<Missile>(missile_entity).unwrap().stuck = None;
        app.world_mut().get_mut::<Sword>(sword).unwrap().tip += Vec3::X * 0.1;
        app.update();
        assert_eq!(app.world().resource::<CutQueue>().0.len(), 1, "flying missile must not enable cuts");
        app.world_mut().get_mut::<Missile>(missile_entity).unwrap().stuck = Some(300.0);
        app.world_mut().get_mut::<Sword>(sword).unwrap().tip += Vec3::X * 0.1;
        app.update();
        assert_eq!(app.world().resource::<CutQueue>().0.len(), 2, "a miss must not consume the next swing");
    }
}
