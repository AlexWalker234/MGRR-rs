//! Boss battles (subsystem 14, `docs/bosses.md`): R-00's Metal Gear RAY.
//!
//! The brains are in `crate::enemy::ray` (`Em0200` / `Em020a`); this module
//! is the battle around them:
//!
//! * **The flow** (DEVIATION: the exe runs it from the phase's trigger
//!   scripts and cutscenes, subsystem 15; here a director with the same
//!   beats): the first fight (`pa15:btl_ray01`) until RAY's hit points run
//!   out (weak, `+0x2F90`) → its blade slam parried → the QTE (`0x2F` /
//!   Raiden's `0xDF`): the struggle, the throw, the run up the arm, the arm
//!   cut → fade (the cutscene `btl_ray_ev` stubbed) → the roof
//!   (`btl_ray02_1_start`, RAY's second body `em020a`): missiles and lasers;
//!   below 11 hit points the run (`Ray::start_run`): Raiden hops across the
//!   left-arm pods' missiles (`missile.rs`) to z 182.5 → the left-arm QTE
//!   (`9050`..`9083`, `Stage::ArmQte`) → (the tower skipped) the last QTE
//!   (`90A0`..`90A2`) → the free cut in Blade Mode: RAY cut in half
//!   (`mgrr-cut`) → the outro.
//! * **Paired events**: Raiden plays the partner's `Pl0010_*` motions from
//!   RAY's DAT (map units with `other` = `0x20010`), placed on RAY's
//!   locator bone `0xF00` (blended in over 40 frames), his own root motion
//!   unused (`0x00AEDDA0`); mashing (`QTEButton_request(0x1000)` X /
//!   `0x2000` Y) adds 2 to a push weight that decays 0.1 a frame (−0.6 at
//!   least) and drives both motions.
//! * **The gauge**: `hud0022` (`cEnemyEnergyGauge`) fed from RAY's hit
//!   points (`0x00AEAFE0` writes `DAT_01DC08E4` / `08E8` / `08EC` and the
//!   name `DAT_018B4414`), name "MG RAY <MOD.>" (messcore event
//!   `0x45291AC1`).
//! * **Music**: RAY's banks (`BGM_ra00.bnk`): `bgm_pstart_pa15_btl_ray01`
//!   (Verse) by the director, the motions' `bgm_MG_Ray_QTE_enter` (vocal
//!   on, QTE1) / `_QTE_succeeded` / `_Vo_Off` / `_QTE_exit` (Outro),
//!   `bgm_psub_pa15_btl_ray01_end`, `bgm_MG_Ray_Appeared_02` (the roof),
//!   `bgm_pstart_pa15_btl_ray02_2_start` (vocal on, QTE1: the stream),
//!   `_3_start` (vocal, QTE2: the end), `bgm_Zangeki_SP_Ray2_Enter` /
//!   `_Exit` (the free cut), `bgm_MG_Ray_Disappeared` (Outro).
//! * Lasers (`0xBA` bullets): a beam from the head bone `0x00A` to the aim
//!   point / along the head (DEVIATION: drawn as glowing cylinders), damage
//!   on contact; missiles: `missile.rs`; RAY's legs push Raiden away.

pub mod missile;

use crate::audio::{GameAudio, SoundQueue};
use crate::collision::CollisionWorld;
use crate::enemy::brain::Brain;
use crate::enemy::ray::{self, action as ra, Beam, MissileKind, Ray, RayBody, RayEvent};
use crate::enemy::{Enemy, EnemyPacks};
use crate::game::{AppState, GameClock, GameSet, GameVfs};
use crate::player::controller::{Act, Controller};
use crate::player::{Player, PLAYER_OBJECT};
use bevy::prelude::*;
use missile::{Hop, Missile, Run};

/// RAY's name on the gauge: messcore "MG RAY <MOD.>".
pub const NAME_EVENT: u32 = 0x45291AC1;
/// The roof's start (`btl_ray02_1_start`) and RAY's lane there (`DAT_01881420`).
pub const ROOF_SUBPHASE: &str = "btl_ray02_1_start";
pub const ROOF_RAY: Vec3 = Vec3::new(310.0, 10.31, 116.5);
/// Raiden's depth that starts the left-arm QTE while he rides
/// (`DAT_016BD53C`, the `btl_ray02_2_start` script `0x00D59630`).
pub const RUN_QTE_Z: f32 = 182.5;
/// Frames Raiden is blended onto the partner's locator (`0x00AEDDA0`).
pub const PLACE_FRAMES: f32 = 40.0;
/// The QTE button masks (`cQTEButton_showButtons` `0x00D01B60`: `0x1000` X
/// mash, `0x2000` Y mash, `0x800000` LT hold).
pub const MASH_X: u32 = 0x1000;
pub const MASH_Y: u32 = 0x2000;
pub const HOLD_LT: u32 = 0x80_0000;
/// Seconds of a failed mash before Raiden is thrown off (*inferred*).
pub const MASH_TIMEOUT: f32 = 12.0;

/// The missile models (`wpb002` shoulder, `wpb003` arm).
#[derive(Resource, Default, Clone)]
pub struct RayAssets {
    pub missile: Option<crate::render::model::GameModel>,
    pub arm_missile: Option<crate::render::model::GameModel>,
    /// The shoulder missile's collision (`wpb002_col.hkx`, one convex body)
    /// bounds in its own frame: what a cut has to reach.
    pub missile_bounds: Option<(Vec3, Vec3)>,
}

/// The free cut: Blade Mode cuts reach RAY while armed (`combat::resolve`).
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct FreeCut {
    pub armed: bool,
    pub done: bool,
    pub plane: Option<Vec3>,
}

/// The camera of the scripted events (DEVIATION: the exe's event cameras
/// were not traced; *inferred* framing: behind Raiden, off the line to RAY,
/// looking between them). Read by `camera.rs` over the follow camera.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct EventCamera {
    /// (eye, target, fov radians) this tick.
    pub view: Option<(Vec3, Vec3, f32)>,
    eye: Option<Vec3>,
    look: Option<Vec3>,
    side: f32,
}

impl EventCamera {
    /// Frames Raiden (`raiden`, feet) against `focus`: `back` m behind him,
    /// `angle` off the Raiden → focus line, `up` m high.
    pub fn frame(&mut self, raiden: Vec3, focus: Vec3, back: f32, up: f32, angle: f32, fov_deg: f32) {
        if self.side == 0.0 {
            self.side = 1.0;
        }
        let to = (focus - raiden).with_y(0.0);
        let base = if to.length_squared() > 1e-4 { to.x.atan2(to.z) } else { 0.0 };
        let yaw = base + std::f32::consts::PI + angle.to_radians() * self.side;
        let target = raiden.lerp(focus, 0.3) + Vec3::Y * 1.2;
        let eye = raiden + Vec3::new(yaw.sin(), 0.0, yaw.cos()) * back + Vec3::Y * up;
        let eye = self.eye.map_or(eye, |e| e.lerp(eye, 0.08));
        let look = self.look.map_or(target, |l| l.lerp(target, 0.15));
        self.eye = Some(eye);
        self.look = Some(look);
        self.view = Some((eye, look, fov_deg.to_radians()));
    }

    fn clear(&mut self) {
        self.view = None;
        self.eye = None;
        self.look = None;
    }
}

/// What the boss gauge shows.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct BossGauge {
    pub visible: bool,
    /// Hit points 0..1.
    pub ratio: f32,
    /// The maximum (the prologue gauge slides in hit points).
    pub max_hp: f32,
    pub name_event: u32,
}

/// The battle's beats.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Off,
    Fight1,
    Qte1,
    ToRoof,
    Roof,
    ArmQte,
    Final,
    FreeCut,
    Outro,
    Done,
}

/// Raiden's side of a paired event.
#[derive(Debug, Clone, Default)]
pub struct Qte {
    pub step: u32,
    pub weight: f32,
    pub time: f32,
    pub placed: f32,
    pub from: Vec3,
    pub from_yaw: f32,
    /// The partner motion Raiden follows last.
    pub follow: String,
    pub presses: u32,
}

/// Counters for logs and captures.
#[derive(Debug, Default, Clone, Copy)]
pub struct BossStats {
    pub missiles: u32,
    pub missile_hits: u32,
    pub beam_hits: u32,
    pub mash: u32,
    pub hops: u32,
}

/// The battle.
#[derive(Resource, Default)]
pub struct BossBattle {
    pub stage: Stage,
    /// Seconds in the stage.
    pub time: f32,
    setup: bool,
    pub ray01: Option<Entity>,
    pub ray02: Option<Entity>,
    pub qte: Qte,
    /// The QTE prompt shown (button mask).
    pub prompt: Option<u32>,
    /// Full-screen black 0..1 (the stubbed cutscenes).
    pub fade: f32,
    pub run: Run,
    /// The stream's missiles (entity, position) and RAY's chest (the last
    /// hop's goal), from `fly_missiles`.
    run_candidates: Vec<(Entity, Vec3)>,
    run_goal: Option<Vec3>,
    run_reached: bool,
    beams: Vec<BeamState>,
    pub stats: BossStats,
    stream_music: bool,
}

/// One RAY's beam.
struct BeamState {
    owner: Entity,
    outer: Entity,
    core: Entity,
    on: bool,
    hit_cd: f32,
    fx_cd: f32,
    /// The beam's damaging bullet: (position, velocity in m a frame,
    /// frames left).
    shot: Option<(Vec3, Vec3, f32)>,
    /// The head laser's line at its start in RAY's frame (yaw only): the
    /// beam turns with RAY from there.
    head_line: Option<Vec3>,
}

#[derive(Component)]
pub struct BeamDraw;

pub struct BossPlugin;

impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BossBattle>()
            .init_resource::<FreeCut>()
            .init_resource::<BossGauge>()
            .init_resource::<EventCamera>()
            .add_systems(
                FixedUpdate,
                (boss_tick.after(crate::enemy::enemy_tick).before(crate::combat::resolve), fly_missiles.after(boss_tick).before(crate::combat::resolve))
                    .in_set(GameSet::Objects)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), |mut b: ResMut<BossBattle>, mut f: ResMut<FreeCut>, mut g: ResMut<BossGauge>, mut c: ResMut<EventCamera>| {
                *b = BossBattle::default();
                *f = FreeCut::default();
                *g = BossGauge::default();
                *c = EventCamera::default();
            });
    }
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

/// Raiden on RAY's locator `0xF00` (blended in over `PLACE_FRAMES`).
fn place_on_partner(ctl: &mut Controller, tf: &mut Transform, r: &Ray, qte: &mut Qte, dt: f32) {
    let Some(m) = r.bone_world(ray::PARTNER_BONE) else { return };
    let pos = m.w_axis.truncate();
    let z = m.z_axis.truncate();
    let yaw = if z.x * z.x + z.z * z.z > 1e-6 { z.x.atan2(z.z) } else { r.yaw };
    qte.placed = (qte.placed + dt).min(PLACE_FRAMES);
    let k = qte.placed / PLACE_FRAMES;
    let p = qte.from.lerp(pos, k);
    let y = wrap(qte.from_yaw + wrap(yaw - qte.from_yaw) * k);
    ctl.body.pos = p;
    ctl.body.vel_y = 0.0;
    ctl.yaw = y;
    *tf = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(y));
}

/// The mash weight (`0x00AEDDA0`: +2 a press, −0.1 a frame, ≥ −0.6).
fn mash(qte: &mut Qte, pressed: bool, dt: f32) {
    if pressed {
        qte.weight = (qte.weight + 2.0).min(3.0);
        qte.presses += 1;
    }
    qte.weight = (qte.weight - 0.1 * dt).max(-0.6);
}

/// Fixed step (after the enemies): RAY's shots and beams, the push from its
/// legs, the gauge, the events and the battle's beats.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn boss_tick(
    mut battle: ResMut<BossBattle>,
    (mut gauge, mut free_cut, mut event_cam): (ResMut<BossGauge>, ResMut<FreeCut>, ResMut<EventCamera>),
    (clock, cli, vfs, stage, input, time): (Res<GameClock>, Res<crate::cli::Cli>, Res<GameVfs>, Option<Res<crate::stage::StageInfo>>, Res<crate::input::PlayerInput>, Res<crate::blade::TimeScale>),
    world: Option<Res<CollisionWorld>>,
    mut player: Query<(&mut Controller, &mut Transform, &crate::anim::Animator), With<Player>>,
    mut enemies: Query<(Entity, &mut Enemy, &mut Brain, &mut Transform, &mut Visibility), Without<Player>>,
    mut beam_draws: Query<(&mut Transform, &mut Visibility), (With<BeamDraw>, Without<Player>, Without<Enemy>)>,
    (mut queue, audio, mut cutscenes): (ResMut<SoundQueue>, Option<Res<GameAudio>>, Option<ResMut<crate::cutscene::Cutscenes>>),
    (mut fx, packs, assets): (Option<ResMut<crate::fx::Effects>>, Option<Res<EnemyPacks>>, Option<Res<RayAssets>>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut commands: Commands,
) {
    let Ok((mut ctl, mut ptf, panim)) = player.single_mut() else { return };
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let now = clock.seconds();
    let dt = time.world;
    let b = &mut *battle;

    // --- Setup: find RAY, give Raiden its paired motions ---
    if !b.setup {
        b.setup = true;
        for (e, en, brain, ..) in &enemies {
            if let Some(r) = brain.ray() {
                match r.kind {
                    RayBody::Ray01 => b.ray01 = Some(e),
                    RayBody::Ray02 => b.ray02 = Some(e),
                }
                let _ = en;
            }
        }
        if b.ray01.is_none() && b.ray02.is_none() {
            return;
        }
        for dat in ["em/em0200.dat", "em/em020a.dat"] {
            match vfs.read(dat).map_err(anyhow::Error::from).and_then(|bytes| ctl.lib.add_dat(bytes)) {
                Ok(()) => {}
                Err(e) => warn!("RAY paired motions {dat}: {e:#}"),
            }
        }
        b.stage = if b.ray01.is_some() { Stage::Fight1 } else { Stage::Roof };
        info!("boss battle: RAY ({:?} / {:?}), stage {:?}", b.ray01, b.ray02, b.stage);
        match cli.boss_start.as_deref() {
            Some("roof") | Some("stream") | Some("run") | Some("arm") | Some("final") => {
                let start = stage.as_ref().and_then(|s| s.desc.subphase_starts.iter().find(|(n, _)| n == ROOF_SUBPHASE).map(|(_, p)| *p));
                to_roof(b, &mut ctl, &mut ptf, &mut enemies, start, world, &mut queue, now);
                if cli.boss_start.as_deref() != Some("roof") {
                    if let Some(e) = b.ray02 {
                        if let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) {
                            if let Some(r) = br.ray_mut() {
                                // The run (`start_run`), the left-arm QTE
                                // or the end right away.
                                r.start_run();
                                match cli.boss_start.as_deref() {
                                    Some("final") => r.event = Some(RayEvent::Final),
                                    Some("arm") => b.run_reached = true,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
            Some("qte") => {
                // RAY weak, its blade slam parried: the QTE right away.
                if let Some(e) = b.ray01 {
                    if let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) {
                        if let Some(r) = br.ray_mut() {
                            r.weak = true;
                            r.hp = 1;
                            r.request(ra::BLADE_SLAM, 0);
                            r.parried(0x10);
                        }
                    }
                }
            }
            Some(other) => warn!("--boss-start {other}: expected qte / roof / run / arm / final"),
            None => {}
        }
    }
    if b.stage == Stage::Off {
        return;
    }
    b.time += 1.0 / 60.0;

    // --- RAY's shots, beams and slows ---
    if let Some(fx) = fx.as_mut() {
        fx.beams.clear();
    }
    for (e, en, mut brain, _, _) in &mut enemies {
        let object = en.object;
        let active = en.active;
        let Some(r) = brain.ray_mut() else { continue };
        if !active {
            r.missiles.clear();
            r.pods.clear();
            continue;
        }
        for req in std::mem::take(&mut r.missiles) {
            let damage = req.damage.unwrap_or_else(|| crate::enemy::assets::param_damage(&r.params, req.param, r.difficulty).unwrap_or(ray::DEFAULT_DAMAGE)).max(1);
            missile::spawn(&mut commands, assets.as_deref(), &req, damage);
            b.stats.missiles += 1;
            if let Some(a) = audio.as_ref() {
                a.lock().set_position(object, req.from);
            }
            queue.post("em0200_se_atk_missile_fire", object, now);
        }
        // The roof's pod bullets (`0x00556010` / `0x00557130`, damage param
        // `0x18`).
        for pod in std::mem::take(&mut r.pods) {
            let damage = crate::enemy::assets::param_damage(&r.params, 0x18, r.difficulty).unwrap_or(ray::DEFAULT_DAMAGE).max(1);
            b.stats.missiles += 1;
            crate::enemy::gun::spawn_pod(&mut commands, pod.from, pod.dir, pod.speed, damage, b.stats.missiles);
            debug!("RAY pod bullet from {:?} along {:?} at tick {}", pod.from, pod.dir, clock.tick);
        }
        if let Some((frames, rate)) = r.slow.take() {
            // `FUN_00B7AB80(60, 0.01)`: the world nearly stops (the parry's chance).
            ctl.slow.start(frames, 1.0, rate, true, 0.1);
            info!("RAY: slow {frames} frames at {rate} (blade slam) at tick {}", clock.tick);
        }
        // The beam.
        let idx = match b.beams.iter().position(|s| s.owner == e) {
            Some(i) => i,
            None => {
                let mesh = meshes.add(Cylinder::new(1.0, 1.0));
                let mut spawn_draw = |color: Color| {
                    commands
                        .spawn((
                            BeamDraw,
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(materials.add(StandardMaterial { base_color: color, unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, ..default() })),
                            Transform::IDENTITY,
                            Visibility::Hidden,
                            bevy::camera::visibility::NoFrustumCulling,
                            crate::stage::StageEntity,
                            DespawnOnExit(AppState::InGame),
                            Name::new("RAY laser"),
                        ))
                        .id()
                };
                let outer = spawn_draw(Color::srgba(1.0, 0.18, 0.06, 0.55));
                let core = spawn_draw(Color::srgba(1.0, 0.85, 0.7, 0.9));
                b.beams.push(BeamState { owner: e, outer, core, on: false, hit_cd: 0.0, fx_cd: 0.0, shot: None, head_line: None });
                b.beams.len() - 1
            }
        };
        let bs = &mut b.beams[idx];
        bs.hit_cd -= dt;
        bs.fx_cd -= dt;
        let beam = r.beam.filter(|_| !r.scripted());
        let shown = match beam {
            Some(Beam { param, aim }) => {
                let origin = r.bone_pos(ray::HEAD_BONE).unwrap_or(r.body.pos + Vec3::Y * 28.0);
                let dir = match aim {
                    Some(a) => (a - origin).normalize_or_zero(),
                    None => {
                        // DEVIATION (*inferred*): the exe aims the head at
                        // Raiden by IK (not ported; the bare bone `0x00A`
                        // points over him) and fires along it. The line is
                        // taken at Raiden's chest when the beam starts and
                        // then turns with RAY's body (its turn of at most 1°
                        // a frame while he is beyond 20 m).
                        let rot = Quat::from_rotation_y(r.yaw);
                        if !bs.on || bs.head_line.is_none() {
                            let at = ctl.body.pos + Vec3::Y * 1.0;
                            bs.head_line = Some(rot.inverse() * (at - origin).normalize_or(Vec3::NEG_Y));
                        }
                        (rot * bs.head_line.unwrap_or(Vec3::NEG_Y)).normalize_or_zero()
                    }
                };
                // The beam goes through the placed objects (trees, cars: the
                // exe's bullet cuts them) and the rooms' invisible walls
                // (`<room>_musen_*`); the rooms' ground stops it (*inferred*).
                let hit = world.raycast_except(origin, dir, 250.0, |b| b.instance.is_some() || CollisionWorld::invisible_wall(b));
                let end = hit.map_or(origin + dir * 250.0, |h| h.point);
                if clock.tick.is_multiple_of(20) && std::env::var_os("MGRR_ENEMY_LOG").is_some() {
                    let body = hit.and_then(|h| world.tris.get(h.tri as usize)).and_then(|t| world.bodies.get(t.body as usize)).map_or("", |b| b.name.as_str());
                    info!("t {now:.2} RAY beam {param:#x} from {origin:.1?} to {end:.1?} (aim {aim:.1?}) hit {body}");
                }
                if !bs.on {
                    // A new shot: it may hit Raiden once (`0x00A8F040`: a
                    // record whose attack id `+0x88` is among the last 8
                    // that hit does nothing).
                    bs.hit_cd = 0.0;
                    // The damage is one bullet (`0x00AD09E0`, hit record
                    // `0xBA`, BulletId 20, kind 0 = `0x00AD3E80`) fired from
                    // the head (bone 10) when the beam starts: the default
                    // 1 m a frame for range 100, its "Bullet" sweep between
                    // its last and new position each frame. The drawn beam
                    // sweeps on but does not hurt, so moving off the line
                    // it was fired along (the ninja run) dodges it.
                    bs.shot = Some((origin, dir, 100.0));
                    info!("RAY laser shot {param:#x} from {origin:.1?} along {dir:.2?} (Raiden at {:.1?}) at tick {}", ctl.body.pos, clock.tick);
                    queue.post("em0200_se_atk_laser_fire_start", object, now);
                }
                // Raiden in the bullet's sweep.
                let feet = ctl.body.pos;
                let mut struck = false;
                if let Some((pos, vel, life)) = bs.shot.as_mut() {
                    let prev = *pos;
                    *pos += *vel * dt;
                    *life -= dt;
                    // It stops at the ground the beam ends on.
                    let spent = *life <= 0.0 || (prev - origin).length_squared() > (end - origin).length_squared();
                    let r = crate::player::physics::RADIUS + 0.15;
                    struck = crate::combat::segment_distance2(prev, *pos, feet + Vec3::Y * crate::player::physics::RADIUS, feet + Vec3::Y * (crate::player::physics::HEIGHT - crate::player::physics::RADIUS)) < r * r;
                    if spent || struck {
                        bs.shot = None;
                    }
                }
                if struck && bs.hit_cd <= 0.0 && !ctl.act.scripted() {
                    let damage = crate::enemy::assets::param_damage(&r.params, param, r.difficulty).unwrap_or(100).max(1);
                    let (res, sounds) = ctl.on_enemy_hit(origin, damage, crate::player::damage::PROJECTILE_HEAVY);
                    for (_, s) in sounds {
                        queue.post(s, PLAYER_OBJECT, now);
                    }
                    if res == crate::player::controller::HitResult::Damaged {
                        b.stats.beam_hits += 1;
                        info!("Raiden hit by RAY's laser for {damage} (life {:.2}) at tick {}", ctl.life, clock.tick);
                    }
                    bs.hit_cd = f32::INFINITY;
                }
                if bs.fx_cd <= 0.0 {
                    bs.fx_cd = 4.0;
                    if let Some(fx) = fx.as_mut() {
                        fx.spawn(mgrr_fx::CORE_PACK, 50, Mat4::from_translation(end));
                    }
                    if hit.is_some() && clock.tick.is_multiple_of(15) {
                        if let Some(a) = audio.as_ref() {
                            a.lock().set_position(object + 50, end);
                        }
                        queue.post("em0200_se_atk_laser_hit_ground", object + 50, now);
                    }
                }
                // DEVIATION (*inferred*): the `0xBA` laser bullet's own drawing
                // is not traced; the beam is drawn by the effects pass as two
                // camera-facing glow strips (a red halo and a hot core) in
                // gamma space, like the game's additive effects. The earlier
                // solid additive cylinders filled the screen with flat salmon
                // sheets whenever the camera was near the beam.
                if let Some(fx) = fx.as_mut() {
                    fx.beams.push(crate::fx::Tracer { a: origin, b: end, width: 0.9, color: Vec4::new(1.0, 0.12, 0.08, 0.8) });
                    fx.beams.push(crate::fx::Tracer { a: origin, b: end, width: 0.22, color: Vec4::new(1.0, 0.75, 0.65, 1.0) });
                }
                for ent in [bs.outer, bs.core] {
                    if let Ok((_, mut v)) = beam_draws.get_mut(ent) {
                        *v = Visibility::Hidden;
                    }
                }
                true
            }
            None => false,
        };
        if !shown {
            if bs.on {
                queue.post("em0200_se_atk_laser_fire_end", object, now);
            }
            for ent in [bs.outer, bs.core] {
                if let Ok((_, mut v)) = beam_draws.get_mut(ent) {
                    *v = Visibility::Hidden;
                }
            }
        }
        bs.on = shown;
        if !shown {
            bs.shot = None;
            bs.head_line = None;
        }
    }

    // --- RAY's legs push Raiden away (the Havok proxies; *inferred*) ---
    if !ctl.act.scripted() {
        let feet = ctl.body.pos;
        let (a0, a1) = (feet + Vec3::Y * 0.35, feet + Vec3::Y * 1.45);
        let mut push = Vec3::ZERO;
        for (_, en, brain, _, _) in &enemies {
            let Some(r) = brain.ray() else { continue };
            if !en.active || !r.alive() {
                continue;
            }
            for hb in en.hit_bodies.iter() {
                let Some((ca, cb, rad)) = hb.capsule else { continue };
                let Some(m) = r.bone_world(hb.bone) else { continue };
                let (p, q) = (m.transform_point3(ca), m.transform_point3(cb));
                if p.y.min(q.y) - rad > a1.y {
                    continue;
                }
                let d2 = crate::combat::segment_distance2(a0, a1, p, q);
                let min = rad + crate::player::physics::RADIUS;
                if d2 < min * min {
                    // Away from the segment's nearest point, horizontally.
                    let mid = (p + q) * 0.5;
                    let axis = (q - p).normalize_or_zero();
                    let c = p + axis * (feet - p).dot(axis).clamp(0.0, p.distance(q));
                    let _ = mid;
                    let mut away = (feet - c).with_y(0.0);
                    if away.length_squared() < 1e-6 {
                        away = (feet - r.body.pos).with_y(0.0);
                    }
                    let d = d2.sqrt();
                    push += away.normalize_or_zero() * (min - d);
                }
            }
        }
        if push != Vec3::ZERO {
            crate::player::physics::move_body(world, &mut ctl.body, push.with_y(0.0), 1.0 / 60.0, crate::player::physics::GRAVITY);
            ptf.translation = ctl.body.pos;
        }
    }

    // --- The gauge ---
    let shown_ray = match b.stage {
        Stage::Fight1 | Stage::Qte1 => b.ray01,
        Stage::Roof | Stage::ArmQte | Stage::Final | Stage::FreeCut => b.ray02,
        _ => None,
    };
    *gauge = match shown_ray.and_then(|e| enemies.get(e).ok()).and_then(|(_, _, br, ..)| br.ray().map(|r| (r.hp, r.max_hp, r.weak))) {
        Some((hp, max, weak)) => BossGauge { visible: true, ratio: if weak { 0.0 } else { hp as f32 / max.max(1) as f32 }, max_hp: max.max(1) as f32, name_event: NAME_EVENT },
        None => BossGauge { visible: false, ..*gauge },
    };

    // --- The beats ---
    b.prompt = None;
    let pad = &input.pad;
    use crate::input::action as ia;
    match b.stage {
        Stage::Off | Stage::Done => {}
        Stage::Fight1 => {
            let started = b.ray01.and_then(|e| enemies.get_mut(e).ok()).and_then(|(_, _, mut br, ..)| br.ray_mut().and_then(|r| r.event.take()));
            if started == Some(RayEvent::Qte1) {
                for (_, s) in ctl.start_scripted(Act::Event) {
                    queue.post(s, PLAYER_OBJECT, now);
                }
                b.qte = Qte { from: ctl.body.pos, from_yaw: ctl.yaw, ..default() };
                b.stage = Stage::Qte1;
                b.time = 0.0;
                info!("RAY QTE starts at tick {} (Raiden at {:.2?})", clock.tick, ctl.body.pos);
            }
        }
        Stage::Qte1 => {
            let Some(e) = b.ray01 else { return };
            let Ok((_, en, mut br, _, _)) = enemies.get_mut(e) else { return };
            let object = en.object;
            let Some(r) = br.ray_mut() else { return };
            let q = &mut b.qte;
            q.time += 1.0 / 60.0;
            match q.step {
                0 => {
                    ctl.script_motion("Pl0010_9060", 2.0, false);
                    q.step = 1;
                }
                1 if ctl.player.finished() => q.step = 2,
                2 => {
                    ctl.script_motion("Pl0010_9061", 0.0, false);
                    q.weight = 0.0;
                    q.time = 0.0;
                    q.step = 3;
                }
                3 => {
                    // The struggle: mash X (`QTEButton_request(0x1000)`).
                    b.prompt = Some(MASH_X);
                    mash(q, pad.pressed(ia::LIGHT_ATTACK), 1.0);
                    ctl.event_rate = q.weight.clamp(0.0, 1.0);
                    if ctl.player.finished() {
                        q.step = 4;
                    } else if q.time > MASH_TIMEOUT {
                        fail_qte(b, &mut ctl, &mut ptf, r, world, &mut queue, now);
                        return;
                    }
                }
                4 => {
                    ctl.event_rate = 1.0;
                    ctl.script_motion("Pl0010_9063", 2.0, false);
                    q.step = 5;
                }
                5 if ctl.player.finished() => q.step = 6,
                6 => {
                    ctl.script_motion("Pl0010_9064", 2.0, false);
                    q.weight = 0.0;
                    q.time = 0.0;
                    q.step = 7;
                }
                7 => {
                    // Lifting RAY: mash Y (`0x2000`).
                    b.prompt = Some(MASH_Y);
                    mash(q, pad.pressed(ia::STRONG_ATTACK), 1.0);
                    ctl.event_rate = q.weight.clamp(0.0, 1.0);
                    if ctl.player.finished() {
                        ctl.event_rate = 1.0;
                        q.step = 8;
                    } else if q.time > MASH_TIMEOUT {
                        fail_qte(b, &mut ctl, &mut ptf, r, world, &mut queue, now);
                        return;
                    }
                }
                _ => {
                    // RAY leads: Raiden plays the partner motion of RAY's
                    // current one (`em0200_90c0` → `Pl0010_90c0`).
                    let name = r.motion.name().to_ascii_lowercase();
                    if name != q.follow {
                        q.follow = name.clone();
                        if let Some(n4) = name.strip_prefix("em0200_") {
                            let partner = format!("Pl0010_{n4}");
                            if !ctl.script_motion(&partner, 0.0, false) {
                                debug!("no partner motion {partner}");
                            }
                            match n4 {
                                // The arm cut in slow motion (`TimeManager_setGroupScale(0, 0.0421)`).
                                "90c6" => ctl.slow.start(11.0 / 0.0421, 0.0421, 0.0421, false, 1.0),
                                "90c7" => {
                                    ctl.slow.end();
                                }
                                _ => {}
                            }
                            info!("RAY QTE: {name} at tick {}", clock.tick);
                        }
                    }
                    // The run up the arm (`RUNSLASH`, 8 X windows): each press a slash.
                    if name.ends_with("9067") {
                        b.prompt = Some(MASH_X);
                        if pad.pressed(ia::LIGHT_ATTACK) {
                            q.presses += 1;
                            queue.post("em0200_se_dmg_arm_slash", object, now);
                            if let (Some(fx), Some(p)) = (fx.as_mut(), r.bone_pos(0x017)) {
                                fx.spawn(mgrr_fx::CORE_PACK, 52, Mat4::from_translation(p));
                            }
                        }
                    }
                    if r.action == ra::ARMLESS {
                        info!("RAY QTE done at tick {} ({} presses): the arm is off", clock.tick, q.presses);
                        b.stats.mash += q.presses;
                        queue.post("bgm_psub_pa15_btl_ray01_end", 0, now);
                        b.stage = Stage::ToRoof;
                        b.time = 0.0;
                    }
                }
            }
            r.partner_step = q.step;
            r.partner_weight = q.weight;
            if b.stage == Stage::Qte1 {
                place_on_partner(&mut ctl, &mut ptf, r, q, 1.0);
            }
        }
        Stage::ToRoof if cutscenes.is_some() && !cli.no_movies => {
            // `btl_ray_ev`: its trigger (`pa15.trg` #30) plays the in-engine
            // event 0xCF01 (`crate::cutscene`); then the roof and its
            // entrance, event 0x100 (#502 at `btl_ray02_1_start`).
            let cs = cutscenes.as_deref_mut().unwrap();
            b.fade = 0.0;
            if cs.has_finished(0xCF01) || (b.time > 30.0 && !cs.busy()) {
                let start = stage.as_ref().and_then(|s| s.desc.subphase_starts.iter().find(|(n, _)| n == ROOF_SUBPHASE).map(|(_, p)| *p));
                to_roof(b, &mut ctl, &mut ptf, &mut enemies, start, world, &mut queue, now);
                cs.request(0x100);
            }
        }
        Stage::ToRoof => {
            // Without cutscenes (`--no-movies`): fade out, the roof, fade in.
            b.fade = (b.time / 1.0).min(1.0);
            if b.time >= 1.0 {
                let start = stage.as_ref().and_then(|s| s.desc.subphase_starts.iter().find(|(n, _)| n == ROOF_SUBPHASE).map(|(_, p)| *p));
                to_roof(b, &mut ctl, &mut ptf, &mut enemies, start, world, &mut queue, now);
            }
        }
        Stage::Roof => {
            b.fade = (b.fade - 1.0 / 60.0).max(0.0);
            let Some(e) = b.ray02 else { return };
            let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) else { return };
            let Some(r) = br.ray_mut() else { return };
            if r.run && !b.stream_music {
                b.stream_music = true;
                // Phase event 2 → `btl_ray02_2_start`: vocal on, QTE1.
                queue.post("bgm_pstart_pa15_btl_ray02_2_start", 0, now);
                info!("RAY: the missile run at tick {} (RAY at {:.1?})", clock.tick, r.body.pos);
            }
            match r.event.take() {
                Some(RayEvent::Final) => start_final(b, &mut ctl, r, &mut queue, now),
                _ if std::mem::take(&mut b.run_reached) => start_arm_qte(b, &mut ctl, r, &mut queue, now, &clock),
                _ => {}
            }
        }
        Stage::ArmQte => {
            let Some(e) = b.ray02 else { return };
            let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) else { return };
            let Some(r) = br.ray_mut() else { return };
            let q = &mut b.qte;
            q.time += 1.0 / 60.0;
            // RAY leads (`0x00558D60`); Raiden plays the partner unit of
            // RAY's motion (`Em0200_9050` → `Pl0010_9050`, Raiden's `0xF8`
            // `0x00548800`).
            let name = r.motion.name().to_ascii_lowercase();
            if name != q.follow {
                q.follow = name.clone();
                if let Some(n4) = name.strip_prefix("em0200_") {
                    let partner = format!("Pl0010_{n4}");
                    if !ctl.script_motion(&partner, 0.0, false) {
                        debug!("no partner motion {partner}");
                    }
                    info!("RAY left-arm QTE: {name} at tick {}", clock.tick);
                }
            }
            if r.event.take() == Some(RayEvent::ArmCut) {
                // DEVIATION: the exe goes on with phase event 3 (Raiden's
                // fall `pl0010_908a`, the tower `NEWTOWER`, RAY's actions
                // 0x10..0x14 and the `btl_ray02_2_end` / `_3_start` scripts);
                // not ported yet: straight to the end.
                info!("RAY left arm off at tick {}", clock.tick);
                start_final(b, &mut ctl, r, &mut queue, now);
            } else {
                place_on_partner(&mut ctl, &mut ptf, r, q, 1.0);
            }
        }
        Stage::Final => {
            let Some(e) = b.ray02 else { return };
            let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) else { return };
            let Some(r) = br.ray_mut() else { return };
            let q = &mut b.qte;
            q.time += 1.0 / 60.0;
            // (RAY unit, Raiden's partner motion) of `0x0054C9B0` / `0x005495E0`.
            const SEQ: [(u32, &str); 4] = [(0x88, "Pl0010_90a0"), (0x8D, "Pl0010_90af"), (0x89, "Pl0010_90a1"), (0x8A, "Pl0010_90a2")];
            let i = (q.step / 2) as usize;
            if i >= SEQ.len() {
                // The free cut: RAY held in its last pose.
                r.speed = 0.0;
                start_free_cut(b, &mut ctl, &mut ptf, r, world, &mut free_cut, &mut queue, now);
                return;
            }
            if q.step.is_multiple_of(2) {
                let (unit, partner) = SEQ[i];
                r.script_play(unit, 0.0, if i == 2 { 0.0 } else { 1.0 });
                ctl.script_motion(partner, 2.0, false);
                q.weight = 0.0;
                q.time = 0.0;
                q.step += 1;
            } else if i == 2 {
                // The lift (`0x005495E0` step 5: `QTEButton_request(0x1000)`).
                b.prompt = Some(MASH_X);
                mash(q, pad.pressed(ia::LIGHT_ATTACK), 1.0);
                let k = q.weight.clamp(0.0, 1.0);
                ctl.event_rate = k;
                r.speed = k;
                if r.motion_finished() {
                    ctl.event_rate = 1.0;
                    b.stats.mash += q.presses;
                    q.step += 1;
                }
            } else if r.motion_finished() {
                q.step += 1;
            }
            place_on_partner(&mut ctl, &mut ptf, r, q, 1.0);
        }
        Stage::FreeCut => {
            // Blade Mode: the prompt until Raiden is in it, the slow on.
            if ctl.act != Act::Blade {
                b.prompt = Some(HOLD_LT);
            }
            if free_cut.done {
                info!("RAY cut in half at tick {} (plane normal {:?})", clock.tick, free_cut.plane);
                queue.post("bgm_Zangeki_SP_Ray2_Exit", 0, now);
                queue.post("bgm_MG_Ray_Disappeared", 0, now);
                // RAY's scripted end (`Em0200_90a4` / `Pl0010_90a4` with its
                // camera; `crate::cutscene`) from RAY's frame.
                if let (Some(cs), false) = (cutscenes.as_deref_mut(), cli.no_movies) {
                    if let Some((_, _, br, _, _)) = b.ray02.and_then(|e| enemies.get(e).ok()) {
                        if let Some(r) = br.ray() {
                            // Partner motions are placed on RAY's locator `0xF00`.
                            let (pos, yaw) = match r.bone_world(ray::PARTNER_BONE) {
                                Some(m) => {
                                    let z = m.z_axis.truncate();
                                    (m.w_axis.truncate(), if z.x * z.x + z.z * z.z > 1e-6 { z.x.atan2(z.z) } else { r.yaw })
                                }
                                None => (r.body.pos, r.yaw),
                            };
                            info!("RAY's end from its locator at {pos:.2?}, yaw {:.1}", yaw.to_degrees());
                            cs.play_built(0x90A4, crate::cutscene::ray_end_event(pos, yaw));
                        }
                    }
                }
                b.stage = Stage::Outro;
                b.time = 0.0;
            } else if b.time > 20.0 {
                // DEVIATION: no cut in time → RAY falls apart (`90AC`) without it.
                if let Some((_, _, mut br, _, _)) = b.ray02.and_then(|e| enemies.get_mut(e).ok()) {
                    if let Some(r) = br.ray_mut() {
                        r.script_play(0x8F, 0.0, 1.0);
                    }
                }
                free_cut.armed = false;
                queue.post("bgm_MG_Ray_Disappeared", 0, now);
                b.stage = Stage::Outro;
                b.time = 0.0;
            } else {
                // Keep the world slow while the cut waits (*inferred*).
                ctl.slow.start(30.0, 1.0, 0.25, true, 0.1);
            }
        }
        Stage::Outro if cutscenes.as_deref().is_some_and(|c| c.busy() || c.requests.iter().any(|r| r.0 == 0x90A4)) => {
            // The scripted end plays; the fade follows it.
            b.time = 0.0;
        }
        Stage::Outro => {
            if b.time > 6.0 {
                b.fade = ((b.time - 6.0) / 1.5).min(1.0);
            }
            if b.time > 8.0 {
                b.stage = Stage::Done;
                info!("boss battle over at tick {}", clock.tick);
            }
        }
    }

    // --- The missile run (the roof) ---
    if b.stage == Stage::Roof {
        missile_run(b, &mut ctl, &mut ptf, &mut enemies, world, pad, &mut queue, now, &clock);
    }
    let _ = packs;

    // --- The event camera ---
    // Raiden's hips (`0x000`): the paired motions carry him far above his
    // root (the run up RAY's arm, `9067`: hips 32 → 53 m up).
    let hips = panim.bone_world(0x000).map(|m| ptf.to_matrix().transform_point3(m.w_axis.truncate()) - Vec3::Y).unwrap_or(ctl.body.pos);
    let focus = |e: Option<Entity>| e.and_then(|e| enemies.get(e).ok()).and_then(|(_, _, br, ..)| br.ray().map(|r| r.bone_pos(0x003).unwrap_or(r.body.pos + Vec3::Y * 22.0)));
    match b.stage {
        Stage::Qte1 => {
            if let Some(f) = focus(b.ray01) {
                let (back, up, angle) = if b.qte.step < 8 { (13.0, 2.5, 55.0) } else { (20.0, 5.0, 70.0) };
                event_cam.frame(hips, f, back, up, angle, 50.0);
            }
        }
        Stage::ArmQte => {
            if let Some(f) = focus(b.ray02) {
                event_cam.frame(hips, f, 20.0, 5.0, 70.0, 50.0);
            }
        }
        Stage::Final => {
            if let Some(f) = focus(b.ray02) {
                event_cam.frame(hips, f, 26.0, 6.0, 90.0, 50.0);
            }
        }
        Stage::FreeCut | Stage::Outro => {
            // Looking up at RAY over Raiden's shoulder (the cut and the
            // halves falling).
            if let Some(f) = focus(b.ray02) {
                event_cam.frame(hips, f, 16.0, 3.0, 25.0, 70.0);
            }
        }
        Stage::Roof if ctl.act == Act::MissileRun => {
            if let Some(f) = b.run_goal {
                event_cam.frame(hips, f, 8.0, 2.5, 25.0, 55.0);
            }
        }
        _ => event_cam.clear(),
    }
}

/// To the roof: Raiden at `btl_ray02_1_start`, the first body gone, the
/// second one on its lane facing him (`0x0054A310`: yaw π).
#[allow(clippy::too_many_arguments)]
fn to_roof(
    b: &mut BossBattle,
    ctl: &mut Controller,
    ptf: &mut Transform,
    enemies: &mut Query<(Entity, &mut Enemy, &mut Brain, &mut Transform, &mut Visibility), Without<Player>>,
    start: Option<mgrr_stage::PlayerStart>,
    world: &CollisionWorld,
    queue: &mut SoundQueue,
    now: f32,
) {
    if let Some(s) = start {
        ctl.body.pos = s.position;
        ctl.yaw = s.yaw_degrees.to_radians();
    }
    ctl.end_scripted(Vec3::ZERO, world);
    *ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
    if let Some((_, mut en, _, _, mut v)) = b.ray01.and_then(|e| enemies.get_mut(e).ok()) {
        en.active = false;
        *v = Visibility::Hidden;
    }
    if let Some((_, mut en, mut br, mut tf, mut v)) = b.ray02.and_then(|e| enemies.get_mut(e).ok()) {
        en.active = true;
        *v = Visibility::Visible;
        if let Some(r) = br.ray_mut() {
            r.body = crate::player::physics::Body::new(ROOF_RAY);
            r.yaw = std::f32::consts::PI;
            r.timer = 120.0;
            r.request(ra::R2_WAIT, 0);
            *tf = Transform::from_translation(ROOF_RAY).with_rotation(Quat::from_rotation_y(r.yaw));
        }
    }
    queue.post("bgm_MG_Ray_Appeared_02", 0, now);
    b.stage = Stage::Roof;
    b.time = 0.0;
    info!("RAY: the roof (Raiden at {:.2?})", ctl.body.pos);
}

/// The struggle lost: Raiden is thrown off, RAY goes back to its weak loop
/// (*inferred*).
fn fail_qte(b: &mut BossBattle, ctl: &mut Controller, ptf: &mut Transform, r: &mut Ray, world: &CollisionWorld, queue: &mut SoundQueue, now: f32) {
    let back = -Vec3::new(ctl.yaw.sin(), 0.0, ctl.yaw.cos());
    ctl.end_scripted(back * 8.0 + Vec3::Y * 6.0, world);
    *ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
    r.request(ra::LEAP, 0);
    queue.post("bgm_MG_Ray_QTE_exit", 0, now);
    b.stage = Stage::Fight1;
    b.time = 0.0;
    info!("RAY QTE failed");
}

/// Raiden rode the run's missiles past z 182.5 (`btl_ray02_2_start`'s
/// script `0x00D59630`: `+0x48` > `DAT_016BD53C` with `+0x3EF8` set) →
/// `0x00B8FBA0`: message 0xE to RAY and Raiden — RAY's action 0x16
/// (`0x00547250`), Raiden's `0xF8` — with the radio barred (`+0x3F04` = 0).
fn start_arm_qte(b: &mut BossBattle, ctl: &mut Controller, r: &mut Ray, queue: &mut SoundQueue, now: f32, clock: &GameClock) {
    for (_, s) in ctl.start_scripted(Act::Event) {
        queue.post(s, PLAYER_OBJECT, now);
    }
    r.beam = None;
    r.request(ra::R2_ARM_QTE, 0);
    b.qte = Qte { from: ctl.body.pos, from_yaw: ctl.yaw, ..default() };
    b.stage = Stage::ArmQte;
    b.time = 0.0;
    b.run = Run::default();
    info!("RAY: the left-arm QTE at tick {} (Raiden at {:.2?})", clock.tick, ctl.body.pos);
}

/// Raiden reached RAY on the roof: the last paired event (`Em020a`
/// `0x0054C9B0` / Raiden `0x005495E0`), the vocal's last part.
fn start_final(b: &mut BossBattle, ctl: &mut Controller, r: &mut Ray, queue: &mut SoundQueue, now: f32) {
    for (_, s) in ctl.start_scripted(Act::Event) {
        queue.post(s, PLAYER_OBJECT, now);
    }
    r.beam = None;
    r.request(ra::R2_FINAL, 0);
    b.qte = Qte { from: ctl.body.pos, from_yaw: ctl.yaw, ..default() };
    b.stage = Stage::Final;
    b.time = 0.0;
    b.run = Run::default();
    // `btl_ray02_3_start`: vocal on, QTE2.
    queue.post("bgm_pstart_pa15_btl_ray02_3_start", 0, now);
    info!("RAY: the end begins (Raiden at {:.2?})", ctl.body.pos);
}

/// The free cut (DEVIATION: the exe's end is scripted, `90A4` / `90AC`;
/// here Raiden cuts RAY himself in Blade Mode): Raiden on the ground in
/// front of the held RAY, the special Blade Mode music.
#[allow(clippy::too_many_arguments)]
fn start_free_cut(b: &mut BossBattle, ctl: &mut Controller, ptf: &mut Transform, r: &Ray, world: &CollisionWorld, free_cut: &mut FreeCut, queue: &mut SoundQueue, now: f32) {
    let fwd = Vec3::new(r.yaw.sin(), 0.0, r.yaw.cos());
    let mut p = r.body.pos + fwd * 14.0 + Vec3::Y * 12.0;
    if let Some(h) = world.raycast(p, Vec3::NEG_Y, 40.0) {
        p = h.point;
    }
    ctl.body.pos = p;
    ctl.yaw = wrap((r.body.pos - p).x.atan2((r.body.pos - p).z));
    ctl.end_scripted(Vec3::ZERO, world);
    ctl.drawn = true;
    *ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
    free_cut.armed = true;
    free_cut.done = false;
    queue.post("bgm_Zangeki_SP_Ray2_Enter", 0, now);
    b.stage = Stage::FreeCut;
    b.time = 0.0;
    info!("RAY: the free cut (Raiden at {:.2?})", ctl.body.pos);
}

/// Raiden's run over the stream (`missile.rs`).
#[allow(clippy::too_many_arguments)]
fn missile_run(
    b: &mut BossBattle,
    ctl: &mut Controller,
    ptf: &mut Transform,
    enemies: &mut Query<(Entity, &mut Enemy, &mut Brain, &mut Transform, &mut Visibility), Without<Player>>,
    world: &CollisionWorld,
    pad: &crate::input::PadState,
    queue: &mut SoundQueue,
    now: f32,
    clock: &GameClock,
) {
    let _ = (enemies, world);
    // Candidates are filled by `fly_missiles` (positions of the stream).
    let goal = b.run_goal;
    let cands = std::mem::take(&mut b.run_candidates);
    let ninja = pad.held(crate::input::action::NINJA_RUN);
    let jump = pad.pressed(crate::input::action::JUMP);
    let run = &mut b.run;
    let Some(goal) = goal else { return };
    match (run.hop, run.riding) {
        (None, None) => {
            if ctl.act.scripted() || !ninja {
                return;
            }
            let dir = Vec3::new(ctl.yaw.sin(), 0.0, ctl.yaw.cos());
            if let Some((e, p)) = missile::pick_target(ctl.body.pos, dir, goal, &cands, None) {
                for (_, s) in ctl.start_scripted(Act::MissileRun) {
                    queue.post(s, PLAYER_OBJECT, now);
                }
                let d = ctl.body.pos.distance(p);
                run.hop = Some(Hop { from: ctl.body.pos, to: Some(e), to_pos: p, progress: 0.0, speed: missile::hop_speed(d) });
                ctl.script_id(0xB5, 2.0);
                b.stats.hops += 1;
                info!("missile run: first hop at tick {} ({d:.1} m)", clock.tick);
            }
        }
        (Some(mut hop), _) => {
            // `0x00BF6FB0`: progress `+2 / (25 / speed)` a frame to 2.
            if let Some(e) = hop.to {
                if let Some((_, p)) = cands.iter().find(|c| c.0 == e) {
                    hop.to_pos = *p;
                } else {
                    // The missile is gone: fall.
                    debug!("missile run: hop target gone at tick {}", clock.tick);
                    run.hop = None;
                    run.riding = None;
                    ctl.end_scripted(Vec3::Y * 2.0, world);
                    return;
                }
            } else {
                hop.to_pos = goal;
            }
            hop.progress += 2.0 / (25.0 / hop.speed);
            let k = (hop.progress / 2.0).min(1.0);
            let p = missile::hop_point(hop.from, hop.to_pos + Vec3::Y * 0.6, k);
            let d = (hop.to_pos - hop.from).with_y(0.0);
            if d.length_squared() > 1e-4 {
                ctl.yaw = d.x.atan2(d.z);
            }
            ctl.body.pos = p;
            *ptf = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(ctl.yaw));
            // The first four hops slow the world (`0x02` time, after 4 frames).
            if run.hops < 4 && hop.progress > 2.0 * 4.0 / 25.0 {
                ctl.slow.start(4.0, 1.0, 0.02, false, 1.0);
            }
            if hop.progress >= 2.0 {
                run.hop = None;
                run.hops += 1;
                run.ride_time = 0.0;
                match hop.to {
                    Some(e) => {
                        run.riding = Some(e);
                        ctl.script_id(crate::player::controller::anim::NINJA_LOOP, 3.0);
                        queue.post("pl0010_se_footstep_run", PLAYER_OBJECT, now);
                    }
                    None => {
                        // On RAY: the end.
                        b.run_reached = true;
                        info!("missile run: on RAY after {} hops at tick {}", run.hops, clock.tick);
                    }
                }
            } else {
                run.hop = Some(hop);
            }
        }
        (None, Some(e)) => {
            run.ride_time += 1.0;
            if clock.tick.is_multiple_of(30) {
                let near: Vec<String> = cands.iter().filter(|c| c.0 != e).map(|c| c.1 - ctl.body.pos).filter(|d| d.length() < 30.0).map(|d| format!("{d:.1}")).collect();
                debug!("missile run: riding at {:.1?}, goal {:.1?}, {} near: {}", ctl.body.pos, goal, near.len(), near.join(" "));
            }
            let Some((_, p)) = cands.iter().find(|c| c.0 == e).copied() else {
                debug!("missile run: ridden missile gone at tick {} (z {:.1})", clock.tick, ctl.body.pos.z);
                run.riding = None;
                ctl.end_scripted(Vec3::Y * 2.0, world);
                return;
            };
            // `0x00BA5950`: 0.2 m over the missile (`DAT_0163B7D4`).
            ctl.body.pos = p + Vec3::Y * 0.2;
            *ptf = Transform::from_translation(ctl.body.pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
            let to_goal = (goal - ctl.body.pos).with_y(0.0);
            ctl.yaw = to_goal.x.atan2(to_goal.z);
            // `0x00D59630`: riding past z 182.5 → the left-arm QTE.
            if ctl.body.pos.z > RUN_QTE_Z {
                b.run_reached = true;
                info!("missile run: past z {RUN_QTE_Z} after {} hops at tick {}", run.hops, clock.tick);
                return;
            }
            if run.ride_time > 6.0 && (jump || ninja) {
                let dir = to_goal.normalize_or_zero();
                if let Some((ne, np)) = missile::pick_target(ctl.body.pos, dir, goal, &cands, Some(e)) {
                    let d = ctl.body.pos.distance(np);
                    run.hop = Some(Hop { from: ctl.body.pos, to: Some(ne), to_pos: np, progress: 0.0, speed: missile::hop_speed(d) });
                    run.riding = None;
                    let lateral = dir.cross(Vec3::Y).dot(np - ctl.body.pos);
                    ctl.script_id(if lateral > 1.5 { 0x4BC } else if lateral < -1.5 { 0x4BB } else { 0xB5 }, 2.0);
                    b.stats.hops += 1;
                }
            }
            if run.ride_time > 120.0 && run.hop.is_none() {
                // `0x00BEBD30`: off the missile.
                debug!("missile run: no next hop, off at tick {} (z {:.1})", clock.tick, ctl.body.pos.z);
                run.riding = None;
                ctl.end_scripted(Vec3::Y * 3.0, world);
            }
        }
    }
}

/// Fixed step: the missiles fly, hit Raiden or the ground, explode; the
/// stream's positions for the run.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn fly_missiles(
    mut battle: ResMut<BossBattle>,
    clock: Res<GameClock>,
    time: Res<crate::blade::TimeScale>,
    world: Option<Res<CollisionWorld>>,
    mut player: Query<&mut Controller, With<Player>>,
    enemies: Query<(&Enemy, &Brain)>,
    mut missiles: Query<(Entity, &mut Missile, &mut Transform), Without<Player>>,
    (mut queue, audio): (ResMut<SoundQueue>, Option<Res<GameAudio>>),
    (mut fx, packs): (Option<ResMut<crate::fx::Effects>>, Option<Res<EnemyPacks>>),
    assets: Option<Res<RayAssets>>,
    recent_cuts: Res<crate::blade::RecentCuts>,
    mut commands: Commands,
) {
    let Ok(mut ctl) = player.single_mut() else { return };
    let empty = CollisionWorld::default();
    let world = world.as_deref().unwrap_or(&empty);
    let dt = time.world;
    let now = clock.seconds();
    let raiden = ctl.body.pos;
    if clock.tick.is_multiple_of(15) && std::env::var_os("MGRR_ENEMY_LOG").is_some() {
        for (_, m, _) in missiles.iter().take(3) {
            info!("t {:.2} missile {:?} at {:.1?} vel {:.1?} age {:.0}", now, m.kind, m.pos, m.vel, m.age);
        }
    }
    let riding = battle.run.riding;
    let hop_to = battle.run.hop.and_then(|h| h.to);
    let mut cands = Vec::new();
    for (e, mut m, mut tf) in &mut missiles {
        if m.exploded {
            continue;
        }
        let ridden = Some(e) == riding || Some(e) == hop_to;
        m.ridden = ridden;
        let mut boom = m.step(dt, raiden, world);
        // Raiden in the blast's way (not the one he runs on).
        let near = m.pos.distance(raiden + Vec3::Y * 0.9) < 1.6;
        if near && !ridden && !ctl.act.scripted() && m.kind != MissileKind::Stream && m.stuck.is_none() {
            boom = true;
        }
        // A stuck missile is cuttable (`0x00AE5AD0` state 4 arms its cut
        // object `+0x7B0`; once that reports a cut, `0x008F5990` removes
        // the missile: no blast). A cut of this or the last tick
        // (`blade::RecentCuts`) through its hull (`wpb002_col.hkx`) cuts it.
        if m.stuck.is_some() && !boom {
            let hull = assets.as_ref().and_then(|a| a.missile_bounds).map(|(lo, hi)| {
                let tf = m.transform().to_matrix();
                let (mut a, mut b) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for k in 0..8 {
                    let c = Vec3::new(if k & 1 == 0 { lo.x } else { hi.x }, if k & 2 == 0 { lo.y } else { hi.y }, if k & 4 == 0 { lo.z } else { hi.z });
                    let p = tf.transform_point3(c);
                    a = a.min(p);
                    b = b.max(p);
                }
                (a, b)
            });
            let cut = hull.is_some_and(|h| clock.tick.saturating_sub(recent_cuts.tick) <= 1 && recent_cuts.cuts.iter().any(|c| c.reaches(h)));
            if clock.tick.saturating_sub(recent_cuts.tick) <= 1 && !recent_cuts.cuts.is_empty() && std::env::var_os("MGRR_ENEMY_LOG").is_some() {
                for c in &recent_cuts.cuts {
                    info!("cut from {:.1?} reach {:.1} vs stuck missile hull {hull:.1?}: {}", c.origin, c.reach, hull.is_some_and(|h| c.reaches(h)));
                }
            }
            if cut {
                m.exploded = true;
                let owner = crate::fx::owner_of(e);
                if let Some(fx) = fx.as_mut() {
                    fx.kill_owner(owner);
                    fx.spawn(mgrr_fx::CORE_PACK, 10, Mat4::from_translation(m.pos));
                }
                let obj = crate::enemy::ENEMY_OBJECT_BASE + 60 + (e.to_bits() % 16) as mgrr_audio::GameObject;
                if let Some(a) = audio.as_ref() {
                    a.lock().set_position(obj, m.pos);
                }
                queue.post("core_se_btl_cut_obj", obj, now);
                info!("RAY missile cut at {:.1?} (fuse {:.0}) at tick {}", m.pos, m.stuck.unwrap_or(0.0), clock.tick);
                commands.entity(e).despawn();
                continue;
            }
        }
        if ridden && boom && m.kind == MissileKind::Stream {
            // Do not blow up under Raiden's feet: keep flying a moment.
            boom = m.age > 600.0;
        }
        if ridden && boom && m.kind == MissileKind::Arm {
            // Stopped under Raiden it only ends with its frames.
            boom = m.life < 0.0;
        }
        *tf = m.transform();
        // The missile's own effects (*inferred* use of its pack's ESTs, the
        // bullet objects are not traced): in flight the trail strip + the
        // exhaust glows (`wpb002` 000, the stream's red-tipped 003, `wpb003`
        // 000), moved with the missile; the explosion is `wpb002` 001 (it
        // starts core EST 35: flash, fire, debris, smoke) / `wpb003` 002.
        let owner = crate::fx::owner_of(e);
        let pack = packs.as_ref().and_then(|p| p.by_object.get(&if m.kind == MissileKind::Arm { 0x3B003 } else { 0x3B002 }).copied());
        if let (Some(fx), Some(p)) = (fx.as_mut(), pack) {
            if !m.fx_started {
                m.fx_started = true;
                let flight = match m.kind {
                    MissileKind::Shoulder | MissileKind::Arm => 0,
                    MissileKind::Stream => 3,
                };
                fx.spawn_owned(p, flight, tf.to_matrix(), Some(owner));
            }
            // Stuck (`0x00AE5AD0` state 4): the flight effect ends, the
            // landing effect (`0x004039A0(2)`); the warning (`(4)`) at
            // 120 frames left.
            if let Some(fuse) = m.stuck {
                if m.stuck_fx == 0 {
                    m.stuck_fx = 1;
                    fx.kill_owner(owner);
                    fx.spawn_owned(p, 2, tf.to_matrix(), Some(owner));
                }
                if m.stuck_fx == 1 && fuse <= missile::STUCK_WARN {
                    m.stuck_fx = 2;
                    fx.spawn_owned(p, 4, tf.to_matrix(), Some(owner));
                }
            }
            fx.set_owner_transform(owner, tf.to_matrix());
        }
        if boom {
            m.exploded = true;
            let at = m.pos;
            if let Some(fx) = fx.as_mut() {
                fx.kill_owner(owner);
                let blast = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, Vec3::Y), at);
                let spawned = pack.is_some_and(|p| fx.spawn(p, if m.kind == MissileKind::Arm { 2 } else { 1 }, blast));
                if !spawned {
                    fx.spawn(mgrr_fx::CORE_PACK, 35, blast);
                }
            }
            let obj = crate::enemy::ENEMY_OBJECT_BASE + 60 + (e.to_bits() % 16) as mgrr_audio::GameObject;
            if let Some(a) = audio.as_ref() {
                a.lock().set_position(obj, at);
            }
            queue.post("em0200_se_atk_missile_exp", obj, now);
            if at.distance(raiden + Vec3::Y * 0.9) < missile::BLAST && !ctl.act.scripted() {
                let (res, sounds) = ctl.on_enemy_hit(at, m.damage, crate::player::damage::PROJECTILE_HEAVY);
                for (_, s) in sounds {
                    queue.post(s, PLAYER_OBJECT, now);
                }
                if res == crate::player::controller::HitResult::Damaged {
                    battle.stats.missile_hits += 1;
                    info!("Raiden hit by a RAY missile for {} (life {:.2}) at tick {}", m.damage, ctl.life, clock.tick);
                }
            }
            commands.entity(e).despawn();
            continue;
        }
        // Raiden runs on the roof's missiles: the run's arm missiles
        // (`0x0054B430`) and the stream's.
        if matches!(m.kind, MissileKind::Stream | MissileKind::Arm) && battle.stage == Stage::Roof {
            cands.push((e, m.pos));
        }
    }
    // RAY's body for the last hop (the roof body's chest).
    battle.run_goal = enemies.iter().find(|(en, b)| en.active && b.ray().is_some_and(|r| r.kind == RayBody::Ray02)).and_then(|(_, b)| b.ray()).map(|r| r.bone_pos(0x003).unwrap_or(r.body.pos + Vec3::Y * 22.0));
    battle.run_candidates = cands;
}
