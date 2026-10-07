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
use pieces::{anchors, cut_mesh, cut_push, piece_cap, spawn_piece, CutCommand, Piece, MAX_PIECES, MIN_PIECE_SIZE};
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

/// Counters for logs and captures.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BladeStats {
    pub cuts: usize,
    pub objects_cut: usize,
    pub pieces: usize,
}

/// `core.dat` `debrisExplodeParameter` unit 0: the debris of a destroyed
/// object / enemy goes off `waitFrame` 80 + up to `addFrame` 30 frames
/// after the cut, waiting while Blade Mode runs (`waitZangeki` 1) and at
/// the world's (slowed) rate (`slowZangeki` 1); further pieces follow every
/// `selfExplodeInterval` 30 + up to 30 frames. The explosion deals no damage
/// (the exe's debris explosion is a `DebrisExplode` effect object only).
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
            .add_systems(OnEnter(AppState::InGame), setup_blade)
            .add_systems(
                FixedUpdate,
                (apply_cuts, step_pieces, step_explosions).chain().in_set(GameSet::Objects).after(crate::player::player_tick).run_if(in_state(AppState::InGame)),
            )
            .add_systems(FixedUpdate, sword_cuts.in_set(GameSet::Motion).after(crate::player::attach_sword).run_if(in_state(AppState::InGame)))
            .add_systems(FixedUpdate, (screen_tone, cut_guide).in_set(GameSet::Camera).run_if(in_state(AppState::InGame)))
            .add_systems(OnExit(AppState::InGame), |mut commands: Commands, mut q: ResMut<CutQueue>, mut ts: ResMut<TimeScale>| {
                commands.remove_resource::<Cuttables>();
                commands.remove_resource::<PiecePhysics>();
                q.0.clear();
                *ts = TimeScale::default();
            });
    }
}

/// The cut line shown in Blade Mode.
#[derive(Component)]
pub struct CutGuide;

/// Frames of the screen tone's fade (inferred).
pub const TONE_FRAMES: f32 = 20.0;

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
    pieces: Query<(Entity, &Piece)>,
    mut vis: Query<&mut Visibility>,
    mut sounds: ResMut<crate::audio::SoundQueue>,
    audio: Option<Res<crate::audio::GameAudio>>,
    clock: Res<GameClock>,
    mut stats: ResMut<BladeStats>,
    mut explosions: ResMut<Explosions>,
    mut recent: ResMut<RecentCuts>,
    mut entered: ResMut<CutEntered>,
    mut swords: ResMut<SwordCuts>,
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
        let reaches = |b: (Vec3, Vec3)| if sword { cmd.reaches(b) } else { cmd.in_cutter(b) };
        debug!("cut command at tick {}: origin {:.2?} normal {:.2?}, {alive} pieces", clock.tick, cmd.origin, cmd.plane.normal);
        stats.cuts += 1;
        // One hit sound per cut and material (`HIT_OBJECT`, at the first
        // thing cut).
        let mut hit: Option<(&'static str, Vec3)> = None;
        // Placed objects cut for the first time.
        for inst in cuttables.instances.iter_mut().filter(|i| !i.cut) {
            if alive + 2 > MAX_PIECES || !reaches(inst.bounds) {
                continue;
            }
            let (scale, rot, pos) = inst.transform.to_scale_rotation_translation();
            let mut baked = inst.model.mesh.clone();
            baked.transform(Mat4::from_scale(scale));
            let cap = piece_cap(&inst.model, &baked);
            let pose = (pos, rot);
            let Some((above, below)) = cut_mesh(&baked, &cap, pose, &cmd.plane) else { continue };
            inst.cut = true;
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
            let push = cut_push(cmd);
            for (half, v) in [(above, push[0]), (below, push[1])] {
                let fixed = anchors(&half, m, base, tall);
                let v = if fixed { (Vec3::ZERO, Vec3::ZERO) } else { (v, Vec3::ZERO) };
                if spawn_piece(&mut commands, &mut meshes, &mut physics, &inst.model, half, cap.clone(), pose, v, fixed, 1).is_some() {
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
            info!("cut {} (instance {}) at tick {}", inst.model.id, inst.index, clock.tick);
        }
        // Pieces cut again.
        for (e, p) in &pieces {
            if gone.contains(&e) || alive + 1 > MAX_PIECES {
                continue;
            }
            let Some(pose) = physics.pose(p.body) else { continue };
            let m = Mat4::from_rotation_translation(pose.1, pose.0);
            let wb = world_bounds(p.bounds, m);
            if p.ghost || (wb.1 - wb.0).max_element() < MIN_PIECE_SIZE || !reaches(wb) {
                continue;
            }
            let Some((above, below)) = cut_mesh(&p.mesh, &p.cap, pose, &cmd.plane) else { continue };
            debug!("cut a {} piece (generation {}) at tick {}", p.model.id, p.generation, clock.tick);
            entered.0 = true;
            hit.get_or_insert((p.model.hit_sound(), (wb.0 + wb.1) * 0.5));
            let parent = physics.velocity(p.body);
            physics.remove_piece(p.body);
            commands.entity(e).despawn();
            gone.insert(e);
            alive -= 1;
            let push = cut_push(cmd);
            let vel = [(parent.0 + push[0], parent.1), (parent.0 + push[1], parent.1)];
            // A fixed stump stays fixed in the half that keeps its bottom.
            let lowest_above = above.bounds().map(|b| world_bounds(b, m).0.y).unwrap_or(f32::MAX);
            let lowest_below = below.bounds().map(|b| world_bounds(b, m).0.y).unwrap_or(f32::MAX);
            for (k, (half, v)) in [(above, vel[0]), (below, vel[1])].into_iter().enumerate() {
                let keeps = if k == 0 { lowest_above <= lowest_below } else { lowest_below < lowest_above };
                let fixed = p.fixed && keeps;
                let v = if fixed { (Vec3::ZERO, Vec3::ZERO) } else { v };
                if spawn_piece(&mut commands, &mut meshes, &mut physics, &p.model, half, p.cap.clone(), pose, v, fixed, p.generation + 1).is_some() {
                    alive += 1;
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
fn step_pieces(
    physics: Option<ResMut<PiecePhysics>>,
    time: Res<TimeScale>,
    status: Res<PlayerStatus>,
    mut pieces: Query<(Entity, &mut Piece, &mut Transform)>,
    mut commands: Commands,
) {
    let Some(mut physics) = physics else { return };
    if pieces.is_empty() && !physics.has_extra() {
        return;
    }
    if status.active {
        physics.set_player(status.position);
    }
    physics.step(time.world / GameClock::HZ);
    for (e, mut p, mut t) in &mut pieces {
        let Some((pos, rot)) = physics.pose(p.body) else { continue };
        // `0x005DDA00`: the debris's clock at the world rate (`0x00A93060`).
        if !p.fixed {
            p.age += time.world / GameClock::HZ;
            if !p.ghost && p.alpha() <= pieces::DEBRIS_SOLID_ALPHA {
                p.ghost = true;
                physics.disable_collisions(p.body);
            }
        }
        if pos.y < -200.0 || (!p.fixed && p.age > pieces::DEBRIS_LIFE) {
            physics.remove_piece(p.body);
            commands.entity(e).despawn();
            continue;
        }
        *t = Transform::from_translation(pos).with_rotation(rot);
    }
}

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

/// Fixed step: the slow's screen tone fades in / out. The exe starts its
/// screen effect with the player's slow (`Pl0000_updateSlow` `0x00BC27A0`
/// spawns it when a slow begins, with `core_se_btl_slow_in`), not with Blade
/// Mode: the prologue's Blade Mode has no slow (`0x0085C0E0` → 0) and keeps
/// the stage's colours, the Custom Body's slows the world to 0.4 and tones
/// the screen; parry and Zandatsu slows tone it too. DEVIATION (*inferred*):
/// the effect itself is not identified, the tone is `filter00` pushed toward
/// a desaturated blue (`render::filter`).
fn screen_tone(status: Res<PlayerStatus>, mut filter: ResMut<crate::render::filter::FilterFrame>) {
    // Footage of the prologue (owner reference, R-00 Blade Mode without
    // energy rules) shows the whole picture toned blue in Blade Mode too:
    // the tone follows Blade Mode or a slow (*inferred*; the exe's overlay
    // part is core 000 / 002, `crate::screen`).
    let target = if status.slowed || status.blade.is_some() { 1.0 } else { 0.0 };
    let step = 1.0 / TONE_FRAMES;
    let v = if target > filter.blade { (filter.blade + step).min(1.0) } else { (filter.blade - step).max(0.0) };
    if v != filter.blade {
        filter.blade = v;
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
    let active = status.state == "Attack" && fx.as_ref().is_some_and(|f| f.sword_trail == Some(true));
    let prev = last.replace((s.base, s.tip, status.motion_no));
    if !active {
        *done = false;
        return;
    }
    let Some((b0, t0, motion)) = prev else { return };
    if motion != status.motion_no {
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
    let objects = cuttables.is_some_and(|c| c.instances.iter().any(|i| !i.cut && cmd.reaches(i.bounds)));
    let piece = physics.is_some_and(|ph| {
        pieces.iter().any(|p| ph.pose(p.body).is_some_and(|(t, r)| cmd.reaches(world_bounds(p.bounds, Mat4::from_rotation_translation(r, t)))))
    });
    if objects || piece {
        *done = true;
        queue.0.push(cmd);
        sword_queue.0.push(cmd);
    }
}
