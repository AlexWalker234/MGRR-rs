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
//!   (`9050`..`9083`, `Stage::ArmQte`) → the tower (`tower.rs`) → the last QTE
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
//!   `_3_start` (vocal, QTE2: the end), `bgm_MG_Ray_Disappeared` (Outro).
//!   The part QTEs' Blade Mode posts `bgm_Zangeki_SP_Ray1_Enter` / `_Exit`
//!   (`0x00BCFF40`: target `0x20200`; `0x2020A` would post `_Ray2_`).
//! * Lasers (`0xBA` bullets): a beam from the head bone `0x00A` to the aim
//!   point / along the head, drawn by the bullet's EST 5 (`esp28` beams) on
//!   the bullet's effect controller `+0x1130` (`LASER_CTL`), damage on
//!   contact; missiles: `missile.rs`; RAY's legs push Raiden away.

pub mod lookat;
pub mod missile;
pub mod stream_missile;
pub mod props;
pub mod battery;
pub mod hand_break;
pub mod newtower;
pub mod tower;
pub mod laser;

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
    pub cameras: std::collections::HashMap<String, crate::event_camera::CamCurves>,
    pub missile: Option<crate::render::model::GameModel>,
    pub arm_missile: Option<crate::render::model::GameModel>,
    /// The shoulder missile's collision (`wpb002_col.hkx`, one convex body)
    /// bounds in its own frame: what a cut has to reach.
    pub missile_bounds: Option<(Vec3, Vec3)>,
    /// The shoulder missile cut as a piece source: its model baked at the
    /// bind pose, centred, and the centre (model space).
    pub missile_cut: Option<(std::sync::Arc<crate::blade::objects::CutModel>, Vec3)>,
    /// The armour debris objects (`RayArmorDebris`) by object id.
    pub debris: Vec<RayDebrisAsset>,
    pub weapons: Vec<RayWeaponAsset>,
}

/// RAY's separately attached cRayBattery objects (`0x00AF6E90`).
#[derive(Clone)]
pub struct RayWeaponAsset {
    pub region: u32,
    pub bone: i16,
    pub model: std::sync::Arc<crate::blade::objects::CutModel>,
}

/// An armour debris object (`em0209` head, `em0202` tail, `em0207` left
/// foot, `em0206` right foot): rigid parts riding one RAY bone, whose
/// name its init `0x00AEF8F0` gives the cut parts (`_01e_1` …).
#[derive(Clone)]
pub struct RayDebrisAsset {
    pub object: u32,
    pub source: std::sync::Arc<crate::enemy::cut::CutSource>,
    /// The meshes are in this bone's space.
    pub bone: i16,
}

/// The free cut: Blade Mode cuts reach RAY while armed (`combat::resolve`).
/// Never armed since the end follows the exe (`90a4` / `90ac`, `Stage::End`);
/// kept for `crate::combat`.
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
    /// A part QTE on RAY's armour (`ZangekiOnParts`).
    PartQte,
    Qte1,
    ToRoof,
    /// Between the phases: `btl_ray01_end` .. `waterway_end`, run by the
    /// phase's triggers (`pa15.trg` #35 on); RAY's director waits for the
    /// roof's sub-phase.
    Walk,
    Roof,
    ArmQte,
    /// The tower after the left-arm QTE (`tower.rs`).
    Tower,
    Final,
    /// RAY's scripted end (`90a4` / the halves' `90ac`).
    End,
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
    /// The run up the arm's press windows (`RUNSLASH`).
    pub slash: hand_break::RunSlash,
    /// The left-arm QTE's Blade Mode window (Raiden's `0xF8`, `0x00548800`).
    pub arm: ArmWindow,
}

/// Raiden's side of RAY's left-arm QTE (`Pl0000` action `0xF8`,
/// `0x00548800`, steps 1..4) and the event camera `Et000d` it starts.
#[derive(Debug, Clone, Default)]
pub struct ArmWindow {
    /// `+0x944`: the window was opened (motion flag 0x20 of `Pl0010_9050`).
    pub opened: bool,
    /// `+0x40A4`: the window's count (−1 when over).
    pub count: f32,
    /// Raiden reached step 4 (`0x6F`), which sets RAY's step 4.
    pub step4: bool,
    /// `Et000d` in action 0x1E (from `0x00B7DBE0(0x24)`), while Raiden is in
    /// the event's Blade Mode.
    pub cam: Option<EtCam>,
}

/// `Et000d` action 0x1E (`0x005CEA30`): its motion `9051` (13 frames); the
/// step 2 count (`0x005CBEF0`: 15 frames for this action); then action
/// 0x37, which sets `+0x87C` (the event QTE's end).
#[derive(Debug, Clone, Copy, Default)]
pub struct EtCam {
    pub step: u32,
    pub frame: f32,
    pub count: f32,
}

/// `Et000d`'s `9051` (`et000d_9051.mot`: 13 frames, last frame 12).
const ET_9051_LAST: f32 = 12.0;
/// `0x005CBEF0` for action 0x1E (`DAT_0163BCD4`).
const ET_END_FRAMES: f32 = 15.0;

/// Raiden's part QTE (`ZangekiOnParts`, enter `0x00BB75F0`, execute
/// `0x00BFFF20`): jump to the part, Blade Mode on it, kick off, back down.
#[derive(Debug, Clone, Default)]
pub struct PartRun {
    pub step: u32,
    /// RAY's QTE area kind and the cut event it sends (`0x00BF75D0`).
    pub kind: u32,
    /// The state's part type `+0x38` (`zangeki_writers::on_parts_type`).
    pub part_type: u32,
    pub event: u32,
    /// The part's bone (the stand point).
    pub bone: i16,
    pub from: Vec3,
    pub from_yaw: f32,
    pub stand: Vec3,
    /// The debris object's model id and whether a cut went through it.
    pub debris: Option<String>,
    pub cut: bool,
    /// The debris's bone (world) when last placed: the armour rides RAY's
    /// bone until kicked off (`0x00ACA990` copies RAY's bones into it).
    pub debris_bone: Option<(i16, Mat4)>,
    /// The landing's slow was started (motion flag 0x20, `0x00BFFF20`).
    pub slowed: bool,
    /// Phase 6's first frame ran (its camera call).
    pub blade_cam: bool,
}

/// `ZangekiOnParts`' camera calls (`0x00BFFF20`): the state blend
/// `0x00DA8810` and the direct view's entry `0x00DB3E80(frames, snap)`.
/// The timed overrides it also asks for (`0x00DC1270`: 60 in phase 6, 15 in
/// 9, 0 in 8 and 25 / 5 at the end, those two with the end frames `+0x770`
/// = the same; 10 in the unreached 0xB) go through `CamRequest::timed` to
/// the override step `0x00DC1410` (`crate::camera_state::OverrideTimer`).
mod part_cam {
    /// Phase 1's first frame (the jump): 20, snap (`DAT_0163CCD8`).
    pub const JUMP: f32 = 20.0;
    /// Phase 4 → 6 (the landing's end): 60, snap; phase 6's first frame
    /// again 60 (state blend only) when the target is there (`DAT_0163B958`).
    pub const BLADE: f32 = 60.0;
    /// Phase 9's first frame (the kick): 15, snap (`DAT_0163BCD4`).
    pub const KICK: f32 = 15.0;
    /// Phase 0xC (back to the player): 5 for the part type `+0x38` = 0xC
    /// (no part bone: never for RAY's parts), else 25, snap.
    pub fn end(part_type: u32) -> f32 {
        if part_type == 0xC { 5.0 } else { 25.0 }
    }
}

/// How far out from the part's bone Raiden stands (m, away from RAY's
/// centre). *Inferred*: the exe places him on its target's root
/// (`0x00BFFF20` phases 1 / 4), which was not resolved for RAY's debris.
const PART_STAND_OUT: f32 = 3.5;

/// Raiden's units of the part QTE (pl0010 map): jump `0x52E` (`90F8`),
/// land on the part `0x52C` (`90F3`), kick `0x530` (`90FC`), fall `0x531`
/// (`90FD`), land back `0x52D` (`90F4`).
mod part_unit {
    pub const JUMP: u32 = 0x52E;
    pub const LAND_ON: u32 = 0x52C;
    pub const KICK: u32 = 0x530;
    pub const FALL: u32 = 0x531;
    pub const LAND: u32 = 0x52D;
}

/// The jump's and the fall's arc height (m). *Inferred*: the exe's stand-point
/// path in `0x00BFFF20` decompiles garbled.
const PART_ARC: f32 = 3.0;

/// The QTE area's kind → (stand bone, RAY's cut event) (`0x00BF75D0`).
fn part_target(kind: u32) -> Option<(i16, u32)> {
    Some(match kind {
        0xC => (6, 0x12),
        0x12 => (0x110, 0x14),
        0x13 => (0x111, 0x13),
        0xD => (0x3A, 0x15),
        0xE => (0x20, 0x16),
        0xF => (0x112, 0x17),
        0x10 => (0x2B, 0x18),
        0x11 => (0x26, 0x19),
        _ => return None,
    })
}

/// Bakes an armour debris object at RAY's pose and spawns it as a fixed,
/// cuttable piece (`RayArmorDebris`).
fn spawn_debris(commands: &mut Commands, meshes: &mut Assets<Mesh>, physics: &mut crate::blade::physics::PiecePhysics, asset: &RayDebrisAsset, r: &Ray) -> Option<Entity> {
    let m = r.bone_world(asset.bone)?;
    let mut mesh = asset.source.bake(&[], |_| true);
    for v in &mut mesh.vertices {
        v.position = m.transform_point3(v.position);
        v.normal = m.transform_vector3(v.normal).normalize_or_zero();
        let t = m.transform_vector3(v.tangent.truncate()).normalize_or_zero();
        v.tangent = t.extend(v.tangent.w);
    }
    let (lo, hi) = mesh.bounds()?;
    let c = (lo + hi) * 0.5;
    info!("RAY armour debris {}: {} vertices, centre {c:.2?}, size {:.2?}, bone {:#x} at {:.2?}", asset.source.name, mesh.vertices.len(), hi - lo, asset.bone, r.bone_pos(asset.bone));
    for v in &mut mesh.vertices {
        v.position -= c;
    }
    let model = asset.source.cut_model(mesh.clone());
    let cap = crate::blade::pieces::piece_cap(&model, &mesh);
    crate::blade::pieces::spawn_piece(commands, meshes, physics, &model, mesh, cap, (c, Quat::IDENTITY), (Vec3::ZERO, Vec3::ZERO), true, 1)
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
    pub part: PartRun,
    /// The QTE prompt shown (button mask).
    pub prompt: Option<u32>,
    /// Full-screen black 0..1 (the stubbed cutscenes).
    pub fade: f32,
    pub run: Run,
    /// The tower (`tower.rs`).
    pub tower: tower::TowerFlow,
    /// The stream's missiles (entity, position) and RAY's chest (the last
    /// hop's goal), from `fly_missiles`.
    run_candidates: Vec<(Entity, Vec3)>,
    run_goal: Option<Vec3>,
    run_reached: bool,
    beams: Vec<BeamState>,
    pub stats: BossStats,
    stream_music: bool,
    /// Raiden's B / Y press windows (`+0xE7C` / `+0xE78`, 15 frames from a
    /// press while held) and the B + Y window (`+0xE74`, 12 frames) the
    /// QTE area type 9 reads (pad update `0x00A9A4C0`, `0x00B90770`).
    by_b: u32,
    by_y: u32,
    by_window: u32,
}

impl BossBattle {
    /// `btl_ray02_2_start`'s script (`0x00D59630`) runs: from phase event 2
    /// (the run) until the left-arm QTE.
    pub fn run_script(&self) -> bool {
        self.stage == Stage::Roof && self.stream_music
    }
}

/// One RAY's beam.
struct BeamState {
    owner: Entity,
    on: bool,
    hit_cd: f32,
    fx_cd: f32,
    /// The roof laser's capsule tip (its −Y end) last frame, for the
    /// sweep (`laser::sweep`).
    last_tip: Option<Vec3>,
    /// The head laser's line at its start in RAY's frame (yaw only): the
    /// beam turns with RAY from there.
    head_line: Option<Vec3>,
}

/// The laser bullet's effect controller (bullet `+0x1130`; RAY holds the
/// bullet at `+0x1540`, one at a time): the bullet's shot EST starts on it
/// (`0x00ACFE20` / `0x00AC59F0`: request controller = bullet `+0x1130`) and
/// `0x00AD0A90` stops it (virtual `+8` = `0x009D4750(30, 0, 0)` → stop all
/// but movement flag 0x8000, fade 30). Owner key
/// `controller_of(RAY, LASER_CTL)`.
pub const LASER_CTL: u32 = 0x1540;

/// em0200's laser EST (BulletId 20's `ShotEstId`).
const LASER_EST: u32 = 5;
/// `em0200` EST 4: the laser's charge, started by the tower's actions (`0x005511C0`, `0x005515F0`).
const CHARGE_EST: u32 = 4;
/// BulletId 20's `AttrCallId`.
const LASER_ATTR_CALL: u32 = 1283;

pub struct BossPlugin;

impl Plugin for BossPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BossBattle>()
            .init_resource::<FreeCut>()
            .init_resource::<BossGauge>()
            .init_resource::<EventCamera>()
            .init_resource::<props::RayPropCmds>()
            .add_systems(
                FixedUpdate,
                (boss_tick.after(crate::enemy::enemy_tick).before(crate::combat::resolve), fly_missiles.after(boss_tick).before(crate::combat::resolve), props::bell_tick.after(boss_tick), newtower::tick.after(boss_tick), props::ray_prop_tick.after(boss_tick), battery::tick.after(boss_tick), ray_fog.after(boss_tick))
                    .in_set(GameSet::Objects)
                    .run_if(in_state(AppState::InGame)),
            )
            .add_systems(OnExit(AppState::InGame), |mut b: ResMut<BossBattle>, mut f: ResMut<FreeCut>, mut g: ResMut<BossGauge>, mut c: ResMut<EventCamera>| {
                *b = BossBattle::default();
                *f = FreeCut::default();
                *g = BossGauge::default();
                *c = EventCamera::default();
                crate::render::set_ray_fight(false);
            });
    }
}

/// Thins the fog only while the fight runs (`render::fog_range`).
fn ray_fog(b: Res<BossBattle>) {
    crate::render::set_ray_fight(!matches!(b.stage, Stage::Off | Stage::Done));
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
/// Raiden's `0xF8` around the partner motions (`0x00548800`): step 1's
/// Blade Mode window and the event QTE it starts, then step 4 setting RAY's
/// step (`FUN_00A8CB60(4)`). Returns true while Raiden is in the event's
/// Blade Mode (nothing else of the stage runs for him).
///
/// * Step 1 (`Pl0010_9050`): at its flag 0x20 (`Flag1` bit 0, frames
///   68..71) the window opens once (`+0x944`): the count `+0x40A4` = f1
///   (100) and a slow of 140 frames to f0 (0.01) for player and world, ease
///   0.3, with the 斬 display (`0x00B89DB0`). Each frame after, the slow's
///   timer is held at 5 while the count is above 0, else set to 0 and the
///   count to −1 (`0x00B7AB30`). While the slow's player target is at most
///   f0 the count drops by 1; with it in `(f1 − f3, f1 − f2)` = (1, 90) and
///   LT held (`+0xCF8 & +0xE50`), `0x00B7DBE0(0x24)` starts `Et000d`'s
///   action 0x1E and `0x00B89C20(0xF8, 4, 0x24, RAY, 100, 30, 30, 0)` the
///   event QTE (`Controller::start_event_blade`).
/// * The event QTE runs until `Et000d` sets `+0x87C` (`0x00BFDBD0`):
///   `Et000d` waits for its motion's end while Raiden holds LT (or is not
///   in the event's Blade Mode), goes straight on when he lets go; then 15
///   frames, then action 0x37 (`+0x87C` = 1). Raiden goes back to `0xF8`
///   step 4 (`0x00B95140`), which sets RAY's step 4.
/// * Without a press, step 1's motion ends → step 4 (`0x6F`), RAY's step 4.
///
/// DEVIATION (*inferred*): `Et000d`'s motion runs at the world rate (its
/// time group was not traced); `Et000d`'s camera is not placed.
#[allow(clippy::too_many_arguments)]
fn arm_window(q: &mut Qte, ctl: &mut Controller, r: &mut Ray, pad: &crate::input::PadState, world_rate: f32, queue: &mut SoundQueue, now: f32, clock: &GameClock) -> bool {
    use crate::input::action as ia;
    use crate::player::blade::event_qte;
    let w = ctl.blade_params.event_window;
    if let Some(cam) = q.arm.cam.as_mut() {
        let in_event = ctl.act == Act::Blade && ctl.blade.as_ref().is_some_and(|b| b.event.is_some());
        let mut done = false;
        match cam.step {
            1 => {
                cam.frame += world_rate;
                if !in_event || pad.held(ia::BLADE_MODE) {
                    if cam.frame >= ET_9051_LAST {
                        cam.step = 2;
                        cam.count = ET_END_FRAMES;
                    }
                } else {
                    cam.step = 2;
                    cam.count = ET_END_FRAMES;
                }
            }
            _ => {
                cam.count -= 1.0;
                if cam.count < 0.0 {
                    done = true;
                }
            }
        }
        if !done {
            return in_event;
        }
        q.arm.cam = None;
        ctl.pinned = false;
        for (_, s) in ctl.end_event_blade() {
            queue.post(s, PLAYER_OBJECT, now);
        }
        info!("RAY left-arm QTE: the event's Blade Mode ends at tick {}", clock.tick);
        q.arm.step4 = true;
        r.step = event_qte::ARM_RETURN.1;
        q.follow.clear();
        return false;
    }
    if q.arm.step4 || ctl.act != Act::Event {
        return false;
    }
    if !ctl.player.name().eq_ignore_ascii_case("Pl0010_9050") {
        return false;
    }
    let (_, f1) = ctl.player.flags();
    if f1 & 1 != 0 && !q.arm.opened {
        q.arm.count = w.count;
        q.arm.opened = true;
        ctl.slow.timer = 0.0;
        if ctl.slow.start_chance(event_qte::WINDOW_SLOW_FRAMES, w.rate, w.rate, event_qte::WINDOW_SLOW_EASE) {
            queue.post("core_se_btl_char_zan", PLAYER_OBJECT, now);
        }
        info!("RAY left-arm QTE: the Blade Mode window opens at tick {}", clock.tick);
    }
    if q.arm.opened {
        let keep = if q.arm.count <= 0.0 {
            q.arm.count = -1.0;
            0.0
        } else {
            event_qte::WINDOW_KEEP
        };
        if ctl.slow.timer > 0.0 {
            ctl.slow.timer = keep;
        }
        if w.rate >= ctl.slow.target_player {
            q.arm.count -= 1.0;
            let c = q.arm.count;
            if c < w.count - w.open_after && w.count - w.close_after < c && pad.held(ia::BLADE_MODE) {
                q.arm.cam = Some(EtCam { step: 1, frame: 0.0, count: 0.0 });
                q.arm.count = -1.0;
                for (_, s) in ctl.start_event_blade(event_qte::ARM) {
                    queue.post(s, PLAYER_OBJECT, now);
                }
                // Held where the partner motion left him (action 0x46 does
                // not move him).
                ctl.pinned = true;
                info!("RAY left-arm QTE: Blade Mode at tick {}", clock.tick);
                return true;
            }
        }
    }
    if ctl.player.finished() {
        q.arm.step4 = true;
        r.step = event_qte::ARM_RETURN.1;
    }
    false
}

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
    (mut gauge, mut event_cam): (ResMut<BossGauge>, ResMut<EventCamera>),
    (clock, cli, vfs, stage, input, time, radio): (Res<GameClock>, Res<crate::cli::Cli>, Res<GameVfs>, Option<Res<crate::stage::StageInfo>>, Res<crate::input::PlayerInput>, Res<crate::blade::TimeScale>, Res<crate::radio::Radio>),
    world: Option<Res<CollisionWorld>>,
    mut player: Query<(&mut Controller, &mut Transform, &crate::anim::Animator), With<Player>>,
    mut enemies: Query<(Entity, &mut Enemy, &mut Brain, &mut Transform, &mut Visibility), Without<Player>>,
    (mut queue, audio, mut cutscenes): (ResMut<SoundQueue>, Option<Res<GameAudio>>, Option<ResMut<crate::cutscene::Cutscenes>>),
    (mut fx, packs, assets): (Option<ResMut<crate::fx::Effects>>, Option<Res<EnemyPacks>>, Option<Res<RayAssets>>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    (mut physics, pieces, mut prop_cmds, mut game_work): (Option<ResMut<crate::blade::physics::PiecePhysics>>, Query<(Entity, &crate::blade::pieces::Piece)>, ResMut<props::RayPropCmds>, ResMut<crate::gamework::GameWork>),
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
            Some(k @ ("qte" | "slam")) => {
                // "slam" exercises the real QTE area/input entry; "qte"
                // skips straight to the parried event for sequence captures.
                if let Some(e) = b.ray01 {
                    if let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) {
                        if let Some(r) = br.ray_mut() {
                            r.weak = true;
                            r.hp = 1;
                            r.request(ra::BLADE_SLAM, 0);
                            if k == "qte" { r.parried(0x10); }
                        }
                    }
                }
            }
            Some(k @ ("missile-cut" | "missile-ninja")) => {
                // Dev fixture: one planted missile in reach, independent of
                // RAY's attack selection, for slash/drop integration captures.
                let distance = if k == "missile-ninja" { 8.0 } else { 1.5 };
                let at = ctl.body.pos + Vec3::new(ctl.yaw.sin(), 0.0, ctl.yaw.cos()) * distance;
                let req = ray::MissileReq { from: at, dir: -Vec3::Y, target: at, param: 0x14,
                    speed: 1.0, kind: MissileKind::Shoulder, range: 100.0, damage: None };
                let e = missile::spawn(&mut commands, assets.as_deref(), &req, 50);
                let mut m = Missile::new(&req, 50);
                m.stick(at);
                commands.entity(e).insert((m.transform(), m));
            }
            Some(k @ ("part" | "part-head" | "part-r" | "part-weapon-l" | "part-weapon-r")) => {
                // Dev: a part-QTE window open from the start (left leg, head,
                // right leg).
                let kind = match k {
                    "part-head" => 0xC,
                    "part-r" => 0x10,
                    "part-weapon-l" => 0xF,
                    "part-weapon-r" => 0x11,
                    _ => 0xE,
                };
                if let Some(e) = b.ray01 {
                    if let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) {
                        if let Some(r) = br.ray_mut() {
                            r.force_part_qte(kind);
                        }
                    }
                }
            }
            Some(other) => warn!("--boss-start {other}: expected qte / slam / roof / run / arm / final / part / part-head / part-r / part-weapon-l / part-weapon-r / missile-cut / missile-ninja"),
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
    // Raiden's stagger (`0xD0`, his `vtable +0x354`) for RAY's salvo.
    let stagger = ctl.act == Act::Damage && ctl.damage_action == 0xD0;
    for (e, en, mut brain, _, _) in &mut enemies {
        let object = en.object;
        let active = en.active;
        let Some(r) = brain.ray_mut() else { continue };
        r.raiden_stagger = stagger;
        // The objects its events drive (`props::ray_prop_tick`).
        prop_cmds.0.extend(r.props_out.drain(..).map(|(id, m)| (id, m, e)));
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
        // The roof stream (`0x00551D10` / `0x00552BE0`): kind 9 along its curve.
        for shot in std::mem::take(&mut r.stream_shots) {
            let damage = crate::enemy::assets::param_damage(&r.params, ray::stream::PARAM, r.difficulty).unwrap_or(ray::DEFAULT_DAMAGE).max(1);
            if let Some(from) = shot.path.as_ref().and_then(|p| p.first().copied()) {
                if stream_missile::spawn_shot(&mut commands, assets.as_deref(), &shot, damage).is_some() {
                    b.stats.missiles += 1;
                    if let Some(a) = audio.as_ref() {
                        a.lock().set_position(object, from);
                    }
                    queue.post("em0200_se_atk_missile_fire", object, now);
                }
            }
        }
        // The roof's pod bullets (`0x00556010` / `0x00557130`, damage param
        // `0x18`).
        for pod in std::mem::take(&mut r.pods) {
            let damage = crate::enemy::assets::param_damage(&r.params, 0x18, r.difficulty).unwrap_or(ray::DEFAULT_DAMAGE).max(1);
            b.stats.missiles += 1;
            crate::enemy::gun::spawn_pod(&mut commands, pod.from, pod.dir, pod.speed, damage, b.stats.missiles, Some(e));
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
                b.beams.push(BeamState { owner: e, on: false, hit_cd: 0.0, fx_cd: 0.0, last_tip: None, head_line: None });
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
                    let drawn = fx.as_ref().and_then(|f| f.beam_of(crate::fx::controller::controller_of(e, LASER_CTL), LASER_EST));
                    info!("t {now:.2} RAY beam {param:#x} from {origin:.1?} to {end:.1?} (aim {aim:.1?}) hit {body}; drawn {drawn:.1?}; look {:?}", r.look.iter().map(|c| (c.bone, c.pitch, c.yaw)).collect::<Vec<_>>());
                }
                if !bs.on {
                    // A new shot: it may hit Raiden once (`0x00A8F040`: a
                    // record whose attack id `+0x88` is among the last 8
                    // that hit does nothing).
                    bs.hit_cd = 0.0;
                    bs.fx_cd = 0.0;
                    // The beam is one bullet carried on bone 6
                    // (`0x00AD09E0` → `0x00ACAF30`, kind `0x37`) whose
                    // attack collision (`0x00ACB780`) is the damage
                    // (`boss::laser`).
                    bs.last_tip = None;
                    // The bullet's look: `EffectBullet.bxm` BulletId 20's
                    // `ShotEstId` = em0200 EST 5 (zoom blur, local blur, two
                    // glows and the two `esp28` beams on bone `0x114`, 2.56 m
                    // ahead of the head), started on the bullet's controller
                    // `+0x1130` (`0x00ACFE20`) until `0x00AD0A90` stops it.
                    // DEVIATION: the bullet object is not modelled; the
                    // effect follows RAY's bones.
                    if let (Some(fx), Some(&pack)) = (fx.as_mut(), packs.as_ref().and_then(|p| p.by_object.get(&ray::RAY01))) {
                        let owner = crate::fx::controller::controller_of(e, LASER_CTL);
                        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(r.yaw), r.body.pos);
                        fx.spawn_attached(pack, LASER_EST, root, r.attach(), None, Mat4::IDENTITY, Some(owner));
                    }
                    info!("RAY laser shot {param:#x} from {origin:.1?} along {dir:.2?} (Raiden at {:.1?}) at tick {}", ctl.body.pos, clock.tick);
                    queue.post("em0200_se_atk_laser_fire_start", object, now);
                }
                // The carried laser's attack collision (`boss::laser`,
                // `0x00ACB780` / `0x00ACC6E0`: group `0xE`, radius 1)
                // against Raiden's body `DefenseCol` (group 1, set 0; pair
                // table `0x00D791E0`; RAY's own hit bodies share the
                // bullet's key). The head laser's and laser 2's capsule
                // runs along the drawn beam (start, the "esp103" ray's hit
                // or the end) and 1.2 m past it; the roof laser's 20 m
                // along bone 6's +Z, swept from last frame's tip.
                let hurt = crate::player::attack_collision::body_hurtbox(panim.bone_world(0).map(|m| ptf.to_matrix() * m), ctl.body.pos);
                let kind = laser::kind_of_param(param);
                let carrier = r.bone_world(laser::CARRY_BONE).unwrap_or_else(|| Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, dir), origin));
                // DEVIATION: without the effect system (headless) the port's
                // own ray from the head stands in for the drawn beam.
                let beam = fx
                    .as_ref()
                    .and_then(|f| f.beam_of(crate::fx::controller::controller_of(e, LASER_CTL), LASER_EST))
                    .map(|(a0, b0)| {
                        let d = b0 - a0;
                        let len = d.length();
                        let hit = (len > 1e-4).then(|| world.raycast_except(a0, d / len, len + 0.01, CollisionWorld::invisible_wall)).flatten();
                        (a0, hit.map_or(b0, |h| h.point))
                    })
                    .or(Some((origin, end)));
                let (c0, c1) = laser::capsule(kind, carrier, beam);
                let mut struck = laser::touches(c0, c1, hurt.0, hurt.1, hurt.2);
                if kind == laser::ROOF_KIND {
                    if let Some((s0, s1)) = laser::sweep(bs.last_tip, c0) {
                        struck |= laser::touches(s0, s1, hurt.0, hurt.1, hurt.2);
                    }
                    bs.last_tip = Some(c1);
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
                // `0x00ACC6E0`: the beam's start / end from the bullet's
                // effect controller (`0x00EA9EC0` / `0x00EA9F00`), an
                // "esp103" ray between them; on a hit, every 3 frames, the
                // bullet's `EffectAttr` call (`vtable +0x318` → `0x00C76DB0`:
                // `AttrCallId` 1283 of BulletId 20) on the surface hit.
                if let Some(fx) = fx.as_mut() {
                    let drawn = fx.beam_of(crate::fx::controller::controller_of(e, LASER_CTL), LASER_EST);
                    let surf = drawn.and_then(|(a0, b0)| {
                        let d = b0 - a0;
                        let len = d.length();
                        (len > 1e-4).then(|| world.raycast_except(a0, d / len, len + 0.01, CollisionWorld::invisible_wall)).flatten().map(|h| (h, d / len))
                    });
                    // The ray's hit goes back on the controller (`0x00EA9E60`;
                    // a miss clears it, `0x00EA9FC0`): the `esp28` beams
                    // (FWK `use_target`) end there, so the drawn laser stops
                    // at what it hits instead of running on past the map.
                    let key = crate::fx::controller::controller_of(e, LASER_CTL);
                    match surf {
                        Some((h, _)) => fx.set_controller_hit(key, h.point),
                        None => fx.clear_controller_hit(key),
                    }
                    if let Some((h, d)) = surf {
                        if bs.fx_cd <= 0.0 {
                            bs.fx_cd = 3.0;
                            let attr = world.tris.get(h.tri as usize).and_then(|t| world.bodies.get(t.body as usize)).and_then(|b| b.material).unwrap_or(0) as u32;
                            let call = fx.attrs.as_ref().and_then(|t| t.hit(LASER_ATTR_CALL, attr, "EffectAttrHit_All").map(|(d, i)| (d.to_string(), i)));
                            if let Some((data, id)) = call {
                                let pack = if data == "core" { Some(mgrr_fx::CORE_PACK) } else { fx.lib.packs.iter().position(|p| p.name.contains(data.as_str())) };
                                if let Some(pack) = pack {
                                    let rot = Quat::from_rotation_arc(Vec3::Z, -d);
                                    fx.spawn(pack, id, Mat4::from_rotation_translation(rot, h.point));
                                }
                            }
                        }
                        // DEVIATION (*inferred*): the hit sound's timing.
                        if clock.tick.is_multiple_of(15) {
                            if let Some(a) = audio.as_ref() {
                                a.lock().set_position(object + 50, h.point);
                            }
                            queue.post("em0200_se_atk_laser_hit_ground", object + 50, now);
                        }
                    }
                }
                true
            }
            None => false,
        };
        if !shown {
            if bs.on {
                queue.post("em0200_se_atk_laser_fire_end", object, now);
                // `0x00AD0A90`: the bullet controller's virtual `+8`
                // (`0x009D4750(30, 0, 0)`): its effects fade over 30 frames.
                if let Some(fx) = fx.as_mut() {
                    let key = crate::fx::controller::controller_of(e, LASER_CTL);
                    fx.controller_stop(key, 30.0, 0.0, false);
                    fx.clear_controller_hit(key);
                }
            }
        }
        bs.on = shown;
        if !shown {
            bs.last_tip = None;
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
    // The boss's pre-update feeds the gauge each frame only while it has hit
    // points left: `Em0200` (`0x00AEAFE0`) while `+0x870 > 0` and
    // `+0x4A0 != 2`, `Em020a` (`0x0054A0A0`) while `+0x870 > 0` and
    // `+0x4A0 == 0`; the gauge (`0x00D2E1B0` / `0x00D2DFE0`) hides on the
    // first frame without a feed. `Em020a`'s `+0x4A0` is 1 from the run on
    // (`0x00547EB0`, hit points below 11) and 2 after the arm-cut restore
    // (`0x0054AAD0`); only the phase scripts (`0x00547E70` / `0x00547E90`)
    // put it back to 0. So the defeated RAY (the run, the arm QTE, the
    // tower, the finale) has no gauge. `Em0200`'s `+0x4A0` is not tracked
    // (its only R-00 write found is 3, `0x00B0FA80`).
    let shown_ray = match b.stage {
        Stage::Fight1 | Stage::Qte1 => b.ray01,
        Stage::Roof => b.ray02,
        _ => None,
    };
    let feeds = |r: &Ray| r.hp > 0 && !(r.kind == RayBody::Ray02 && r.run);
    *gauge = match shown_ray.and_then(|e| enemies.get(e).ok()).and_then(|(_, _, br, ..)| br.ray().filter(|r| feeds(r)).map(|r| (r.hp, r.max_hp, r.weak))) {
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
            } else if let Some(e) = b.ray01 {
                // `0x00A9A4C0`: the windows count down; a press of B / Y opens
                // its 15 (`0x00B93790`'s value; *inferred* the same here),
                // a released button closes it, both open → B + Y for 12 frames.
                b.by_window = b.by_window.saturating_sub(1);
                b.by_b = b.by_b.saturating_sub(1);
                b.by_y = b.by_y.saturating_sub(1);
                if pad.pressed(ia::INTERACT) {
                    b.by_b = 15;
                }
                if pad.pressed(ia::STRONG_ATTACK) {
                    b.by_y = 15;
                }
                if !pad.held(ia::INTERACT) {
                    b.by_b = 0;
                }
                if !pad.held(ia::STRONG_ATTACK) {
                    b.by_y = 0;
                }
                // PC's dedicated execution key is already gathered separately
                // from the virtual pad; accept it for the same execution QTE.
                if (b.by_b > 0 && b.by_y > 0)
                    || pad.extra_pressed & crate::input::PadState::EXTRA_EXECUTION != 0 {
                    b.by_b = 0;
                    b.by_y = 0;
                    b.by_window = 12;
                }
                if let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) {
                    if let Some(r) = br.ray_mut() {
                        // The blade slam's area (`0x00AF2B30`, kind 0x14, type 9,
                        // radius 14, height 2.5 around the blade 8.7 m out on
                        // `0xF00`): B + Y in it → event 0x10, the QTE
                        // (`0x00BF75D0`). Containment as the part areas
                        // (*inferred*: the area test was not located).
                        let free = !ctl.act.scripted() && !matches!(ctl.act, Act::Damage | Act::Zandatsu);
                        if let (Some(c), true) = (r.blade_area, free) {
                            let d = ctl.body.pos - c;
                            if Vec2::new(d.x, d.z).length() <= 14.0 && d.y.abs() <= 2.5 {
                                b.prompt = Some(0x2 | 0x8); // B + Y, using the existing QTE button masks.
                                if b.by_window > 0 {
                                    b.by_window = 0;
                                    r.start_qte1();
                                    info!("RAY blade slam QTE area (execution) at tick {}", clock.tick);
                                }
                            }
                        }
                        // The part QTEs (`0x00BF75D0`): RAY's area (type 4,
                        // radius 200, height 100) and LT pressed this frame.
                        let free = !ctl.act.scripted() && !matches!(ctl.act, Act::Damage | Act::Zandatsu);
                        let d = ctl.body.pos - r.body.pos;
                        let near = Vec2::new(d.x, d.z).length() <= 200.0 && d.y.abs() <= 100.0;
                        if let (Some(kind), true, true) = (r.qte_area(), free, near) {
                            b.prompt = Some(HOLD_LT);
                            // Raiden's `+0xF4C` (`0x00B7A500`: Blade Mode
                            // only after 15 frames of LT in an area).
                            ctl.qte_area = true;
                            if let (true, Some((bone, event))) = (pad.pressed(ia::BLADE_MODE), part_target(kind)) {
                                r.part_cut(event);
                                for (_, s) in ctl.start_scripted(Act::Event) {
                                    queue.post(s, PLAYER_OBJECT, now);
                                }
                                let stand = r.bone_pos(bone).unwrap_or(r.body.pos);
                                let part_type = crate::player::zangeki_writers::on_parts_type(bone as i32, crate::enemy::ray::RAY01);
                                b.part = PartRun { kind, part_type, event, bone, from: ctl.body.pos, from_yaw: ctl.yaw, stand, ..default() };
                                // `ZangekiOnParts`' enter `0x00BB75F0`.
                                let _ = ctl.on_parts_ctx();
                                b.stage = Stage::PartQte;
                                info!("RAY part QTE kind {kind:#x} (event {event:#x}, bone {bone:#x} at {stand:.2?}, Raiden at {:.2?}, RAY at {:.2?}) at tick {}", ctl.body.pos, r.body.pos, clock.tick);
                            }
                        }
                    }
                }
            }
        }
        Stage::PartQte => {
            let Some(e) = b.ray01 else { return };
            let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) else { return };
            let Some(r) = br.ray_mut() else { return };
            let p = &mut b.part;
            // The armour comes off as its own object (RAY's sever step).
            if let Some(object) = r.debris.take() {
                match (physics.as_deref_mut(), assets.as_deref().and_then(|a| a.debris.iter().find(|d| d.object == object))) {
                    (Some(ph), Some(asset)) => {
                        if spawn_debris(&mut commands, &mut meshes, ph, asset, r).is_some() {
                            p.debris = Some(asset.source.name.clone());
                            p.debris_bone = r.bone_world(asset.bone).map(|m| (asset.bone, m));
                            info!("RAY armour debris {} at tick {}", asset.source.name, clock.tick);
                        }
                    }
                    _ => warn!("RAY armour debris {object:#x}: no asset / piece world"),
                }
            }
            // The weapon follow-up targets are separate wp0200/wp0201 objects,
            // not RayArmorDebris. Until their full cRayBattery animation is
            // ported, use their authored bind geometry as a fixed cut target.
            if p.step == 0 && p.debris.is_none() {
                if let (Some(ph), Some(asset)) = (physics.as_deref_mut(), assets.as_ref().and_then(|a| a.weapons.iter().find(|w| w.region == p.event))) {
                    if let Some(m) = r.bone_world(asset.bone) {
                        let mut mesh = asset.model.mesh.clone();
                        for v in &mut mesh.vertices {
                            v.position = m.transform_point3(v.position);
                            v.normal = m.transform_vector3(v.normal).normalize_or_zero();
                            v.tangent = m.transform_vector3(v.tangent.truncate()).normalize_or_zero().extend(v.tangent.w);
                        }
                        if let Some((lo, hi)) = mesh.bounds() {
                            let centre = (lo + hi) * 0.5;
                            for v in &mut mesh.vertices { v.position -= centre; }
                            let cap = crate::blade::pieces::piece_cap(&asset.model, &mesh);
                            if crate::blade::pieces::spawn_piece(&mut commands, &mut meshes, ph, &asset.model, mesh, cap,
                                (centre, Quat::IDENTITY), (Vec3::ZERO, Vec3::ZERO), true, 1).is_some() {
                                p.debris = Some(asset.model.id.clone());
                                p.debris_bone = Some((asset.bone, m));
                                info!("RAY weapon target {} at tick {}", asset.model.id, clock.tick);
                            }
                        }
                    }
                }
            }
            // The armour still on the leg follows it.
            if let (Some((bone, last)), Some(name), Some(ph)) = (p.debris_bone, &p.debris, physics.as_deref_mut()) {
                if let Some(now_m) = r.bone_world(bone) {
                    let delta = now_m * last.inverse();
                    for (_, pc) in pieces.iter().filter(|(_, pc)| &pc.model.id == name && pc.fixed) {
                        if let Some((pos, rot)) = ph.pose(pc.body) {
                            let (_, r2, t2) = (delta * Mat4::from_rotation_translation(rot, pos)).to_scale_rotation_translation();
                            ph.set_pose(pc.body, (t2, r2));
                        }
                    }
                    p.debris_bone = Some((bone, now_m));
                }
            }
            let mut inward = None;
            if let Some(s) = r.bone_pos(p.bone) {
                // The battery's attachment locator is inside its housing.
                // DEVIATION: until the authored OnParts stand transform is
                // ported, place Raiden outside its actual hull, facing its
                // centre, instead of inside it at a fixed locator offset.
                let weapon_bounds = assets.as_ref().and_then(|a| a.weapons.iter().find(|w| w.region == p.event))
                    .and_then(|w| Some(crate::blade::objects::world_bounds(w.model.mesh.bounds()?, r.bone_world(w.bone)?)));
                let target = weapon_bounds.map_or(s, |(lo, hi)| (lo + hi) * 0.5);
                let out = (target - r.body.pos).with_y(0.0).normalize_or_zero();
                let distance = weapon_bounds.map_or(PART_STAND_OUT, |(lo, hi)| ((hi - lo) * 0.5).dot(out.abs()) + 1.0);
                p.stand = target + out * distance;
                if out != Vec3::ZERO {
                    inward = Some((-out.x).atan2(-out.z));
                }
            }
            let to_part = p.stand - p.from;
            let approach = if to_part.x * to_part.x + to_part.z * to_part.z > 1e-4 { to_part.x.atan2(to_part.z) } else { p.from_yaw };
            // On the way up Raiden faces the stand point, on it the part.
            let face = if p.step <= 1 { approach } else { inward.unwrap_or(approach) };
            let arc = |k: f32| PART_ARC * 4.0 * k * (1.0 - k);
            let mut place: Option<Vec3> = None;
            let mut done = false;
            // The motion's camera track (`0x00E22F10(0)` every frame of
            // phases 1, 4, 9 and 8: the port's steps 0..2, 4 and 6).
            let cam_track = matches!(p.step, 0 | 1 | 2 | 4 | 6);
            match p.step {
                0 => {
                    if !ctl.script_id(part_unit::JUMP, 5.0) {
                        warn!("part QTE: Raiden's unit {:#x} missing", part_unit::JUMP);
                    }
                    ctl.cam_req.both(part_cam::JUMP, true);
                    p.step = 1;
                }
                1 => {
                    let k = ctl.player.progress();
                    place = Some(p.from.lerp(p.stand, k) + Vec3::Y * arc(k));
                    if ctl.player.finished() {
                        ctl.script_id(part_unit::LAND_ON, 2.0);
                        p.step = 2;
                    }
                }
                2 => {
                    place = Some(p.stand);
                    // Phase 4: the landing's flag 0x20 (`Flag1` bit 0) starts
                    // the Blade Mode slow while Raiden still lands.
                    if !p.slowed && ctl.player.flags().1 & 1 != 0 {
                        p.slowed = true;
                        ctl.start_part_slow();
                        info!("RAY part QTE: the slow starts at tick {}", clock.tick);
                    }
                    if ctl.player.finished() {
                        // Phase 4 → 6.
                        ctl.cam_req.both(part_cam::BLADE, true);
                        // Phase 6: Blade Mode on the part.
                        ctl.yaw = face;
                        ctl.pinned = true;
                        for (_, s) in ctl.start_part_blade() {
                            queue.post(s, PLAYER_OBJECT, now);
                        }
                        p.step = 3;
                    }
                }
                3 => {
                    if !p.blade_cam {
                        // Phase 6's first frame: `0x00DA8810(60)` with the
                        // target (`0x00A81330`, always RAY here).
                        p.blade_cam = true;
                        ctl.cam_req.state_blend = Some(part_cam::BLADE);
                        ctl.cam_req.timed = Some(part_cam::BLADE);
                    }
                    ctl.body.pos = p.stand;
                    *ptf = Transform::from_translation(p.stand).with_rotation(Quat::from_rotation_y(ctl.yaw));
                    if let Some(name) = &p.debris {
                        p.cut |= pieces.iter().any(|(_, pc)| &pc.model.id == name && pc.generation > 1);
                    }
                    // DEVIATION (inferred): the free cut ends when Blade Mode
                    // does (the exe waits on its target's `+0x87C`).
                    if ctl.act != Act::Blade {
                        ctl.pinned = false;
                        for (_, s) in ctl.start_scripted(Act::Event) {
                            queue.post(s, PLAYER_OBJECT, now);
                        }
                        ctl.yaw = face;
                        ctl.script_id(part_unit::KICK, 2.0);
                        // Phase 9's first frame.
                        ctl.cam_req.both(part_cam::KICK, true);
                        ctl.cam_req.timed = Some(part_cam::KICK);
                        queue.post("core_se_hit_kick_mg", PLAYER_OBJECT, now);
                        // The armour left on RAY falls (*inferred*: kicked off
                        // away from Raiden).
                        p.debris_bone = None;
                        if let (Some(name), Some(ph)) = (&p.debris, physics.as_deref_mut()) {
                            let push = Vec3::new(face.sin(), 0.5, face.cos()) * 3.0;
                            for (_, pc) in pieces.iter().filter(|(_, pc)| &pc.model.id == name && pc.fixed) {
                                ph.release(pc.body, push, Vec3::ZERO);
                            }
                        }
                        p.step = 4;
                    }
                }
                4 => {
                    place = Some(p.stand);
                    if ctl.player.finished() {
                        ctl.script_id(part_unit::FALL, 2.0);
                        p.step = 5;
                    }
                }
                5 => {
                    let k = ctl.player.progress();
                    place = Some(p.stand.lerp(p.from, k) + Vec3::Y * arc(k));
                    if ctl.player.finished() {
                        ctl.script_id(part_unit::LAND, 2.0);
                        p.step = 6;
                    }
                }
                _ => {
                    place = Some(p.from);
                    // Phase 8 (the landing): every frame a cut, no snap.
                    ctl.cam_req.both(0.0, false);
                    ctl.cam_req.timed = Some(0.0);
                    ctl.cam_req.timed_end = Some(0.0);
                    if ctl.player.finished() {
                        // Phase 0xC (one frame later in the exe).
                        ctl.cam_req.both(part_cam::end(p.part_type), true);
                        ctl.cam_req.timed = Some(part_cam::end(p.part_type));
                        ctl.cam_req.timed_end = Some(part_cam::end(p.part_type));
                        ctl.end_scripted(Vec3::ZERO, world);
                        let hp_before = r.hp;
                        r.part_done(p.cut);
                        info!("RAY part QTE {:#x} done (cut {}, HP {} -> {}) at tick {}", p.event, p.cut, hp_before, r.hp, clock.tick);
                        done = true;
                    }
                }
            }
            if cam_track || p.step == 4 {
                ctl.motion_cam.enable();
            }
            if let Some(pos) = place {
                if !done {
                    ctl.yaw = face;
                }
                ctl.body.pos = pos;
                ctl.body.vel_y = 0.0;
                *ptf = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(ctl.yaw));
            }
            if done {
                // `ZangekiOnParts`' exit `0x00BD0590`.
                if ctl.on_parts_exit_ctx() {
                    queue.post(String::from("core_se_btl_slow_out"), PLAYER_OBJECT, now);
                }
                b.stage = Stage::Fight1;
                b.part = PartRun::default();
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
                                "9067" => {
                                    q.slash = hand_break::RunSlash::default();
                                    // The `RUNSLASH` node (`0x00AEDDA0` step 0xE).
                                    if !ctl.script_blend(hand_break::RUNSLASH_MOTIONS[1]) {
                                        debug!("no motion {}", hand_break::RUNSLASH_MOTIONS[1]);
                                    }
                                }
                                // The arm cut in slow motion (`TimeManager_setGroupScale(0, 0.0421)`).
                                "90c6" => ctl.slow.start_scripted(11.0 / 0.0421, 0.0421),
                                "90c7" => {
                                    ctl.slow.end();
                                }
                                _ => {}
                            }
                            info!("RAY QTE: {name} at tick {}", clock.tick);
                        }
                    }
                    // The run up the arm (`RUNSLASH`, 8 X windows, `0x00AEDDA0`
                    // steps 0xE / 0xF): a press inside a window sets its bit; the
                    // slash sound plays as the frame passes its marks. The bits
                    // go to the right hand (`props::RayPropCmds`).
                    if name.ends_with("9067") {
                        b.prompt = Some(MASH_X);
                        let pressed = pad.pressed(ia::LIGHT_ATTACK);
                        let slash = q.slash.tick(ctl.player.frame(), pressed, dt);
                        ctl.script_blend_param(q.slash.weight);
                        if pressed {
                            q.presses += 1;
                        }
                        if slash.hit {
                            game_work.hit(0);
                        }
                        for _ in 0..slash.sounds {
                            queue.post("em0200_se_dmg_arm_slash", object, now);
                            if let (Some(fx), Some(p)) = (fx.as_mut(), r.bone_pos(0x017)) {
                                fx.spawn(mgrr_fx::CORE_PACK, 52, Mat4::from_translation(p));
                            }
                        }
                        prop_cmds.1 = q.slash.bits;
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
                // The trigger list goes on by itself: `btl_ray01_end`
                // (#35, once the result screen ended), the city, the
                // waterway; Raiden plays on from where the event left him.
                info!("RAY: the first body is down; the phase goes on through the city");
                // `btl_ray01_end` retires the first body: nothing of RAY
                // stays in the city or the waterway until the roof.
                if let Some((_, mut en, _, _, mut v)) = b.ray01.and_then(|e| enemies.get_mut(e).ok()) {
                    en.active = false;
                    *v = Visibility::Hidden;
                }
                b.stage = Stage::Walk;
                b.time = 0.0;
            }
        }
        Stage::Walk => {
            // `btl_ray02_1_start` (`pa15.trg` #500, reached from
            // `waterway_end`): the roof's rooms, RAY's second body on its
            // lane. The trigger's own RoomEvent 0x100 (#502) plays the
            // entrance.
            if radio.triggers.as_ref().is_some_and(|t| t.subphase().starts_with("btl_ray02")) {
                let start = stage.as_ref().and_then(|s| s.desc.subphase_starts.iter().find(|(n, _)| n == ROOF_SUBPHASE).map(|(_, p)| *p));
                to_roof(b, &mut ctl, &mut ptf, &mut enemies, start, world, &mut queue, now);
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
                Some(RayEvent::Final) => start_final(b, &mut ctl, r, &mut queue, now, true),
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
            if arm_window(q, &mut ctl, r, pad, time.world, &mut queue, now, &clock) {
                return;
            }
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
                // Phase event 3: the tower (`tower.rs`).
                info!("RAY left arm off at tick {}", clock.tick);
                tower::begin(b, &mut ctl, &mut ptf, r, world, &vfs, &mut queue, now);
            } else {
                place_on_partner(&mut ctl, &mut ptf, r, q, 1.0);
            }
        }
        Stage::Tower => {
            let Some(e) = b.ray02 else { return };
            let Ok((_, _, mut br, _, _)) = enemies.get_mut(e) else { return };
            let Some(r) = br.ray_mut() else { return };
            let done = tower::step(b, &mut ctl, &mut ptf, r, world, &mut queue, now);
            // The laser's charge (`0x00E00FB0(id, 4)`, `em0200` EST 4 on
            // bone 276) on RAY's effect controller `+0x1640`, stopped with
            // fade 60 (`vtable +8`); *inferred*: it follows RAY's bones like
            // the laser's own effect.
            let charge = std::mem::take(&mut b.tower.charge_fx);
            if let Some(fx) = fx.as_mut() {
                let owner = crate::fx::owner_of(e);
                for (start, fade) in charge {
                    info!("RAY charge effect {} at tick {}", if start { "start" } else { "stop" }, clock.tick);
                    if !start {
                        fx.stop_id(owner, CHARGE_EST, fade, 0.0);
                    } else if let Some(&pack) = packs.as_ref().and_then(|p| p.by_object.get(&ray::RAY01)) {
                        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(r.yaw), r.body.pos);
                        fx.spawn_attached(pack, CHARGE_EST, root, r.attach(), None, Mat4::IDENTITY, Some(owner));
                    }
                }
            }
            if done {
                start_final(b, &mut ctl, r, &mut queue, now, false);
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
                // `0x0054C9B0` step 8 (and Raiden's `0x005495E0` step 8,
                // `0x94` `90a4`): RAY (action 0x17) plays `0x8B` `90a4` at
                // (305.5, ·, 224.5) and hides (`+0x58D`); the halves `Em020b`
                // (made hidden at step 0) show and play `0x8F` `90ac`. Phase
                // event 4 (the ending) at frame 490 of `90a4` or on its
                // `Flag0` bit 10.
                r.speed = 1.0;
                r.body.pos.x = 305.5;
                r.body.pos.z = 224.5;
                r.script_play(0x8B, 0.0, 1.0);
                if !r.hidden.contains(&"") {
                    r.hidden.push("");
                }
                if let Some(e) = b.ray02 {
                    prop_cmds.0.push((0x2020B, "90ac", e));
                }
                info!("RAY: the end `90a4` at tick {}", clock.tick);
                queue.post("bgm_MG_Ray_Disappeared", 0, now);
                // Raiden's `90a4` and the event camera (the built event,
                // `crate::cutscene`), from RAY's locator.
                if let (Some(cs), false) = (cutscenes.as_deref_mut(), cli.no_movies) {
                    let (pos, yaw) = match r.bone_world(ray::PARTNER_BONE) {
                        Some(m) => {
                            let z = m.z_axis.truncate();
                            (m.w_axis.truncate(), if z.x * z.x + z.z * z.z > 1e-6 { z.x.atan2(z.z) } else { r.yaw })
                        }
                        None => (r.body.pos, r.yaw),
                    };
                    cs.play_built(0x90A4, crate::cutscene::ray_end_event(pos, yaw));
                } else {
                    ctl.script_motion("Pl0010_90a4", 0.0, false);
                }
                b.stage = Stage::End;
                b.time = 0.0;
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
        Stage::End => {
            // `0x0054C9B0` step 9: phase event 4 at `90a4` frame 490 (or its
            // `Flag0` bit 10) → the ending.
            let event = cutscenes.as_deref().is_some_and(|c| c.busy() || c.requests.iter().any(|r| r.0 == 0x90A4));
            if !event {
                // Without the built event Raiden plays `Pl0010_90a4` on RAY's
                // locator himself.
                if let Some(e) = b.ray02 {
                    if let Ok((_, _, br, _, _)) = enemies.get(e) {
                        if let Some(r) = br.ray() {
                            place_on_partner(&mut ctl, &mut ptf, r, &mut b.qte, 1.0);
                        }
                    }
                }
            }
            let over = b.ray02.and_then(|e| enemies.get(e).ok()).and_then(|(_, _, br, _, _)| br.ray().map(|r| r.motion_frame() >= 490.0 || r.flag(10) || r.motion_finished()));
            if over.unwrap_or(true) {
                info!("RAY: phase event 4 at tick {}", clock.tick);
                b.stage = Stage::Outro;
                b.time = 0.0;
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
        Stage::PartQte => {
            // DEVIATION (inferred framing): the exe plays `Et000d`'s part
            // camera (`90E0` + part type) on the target's root, which was
            // not resolved; behind Raiden, away from RAY's chest.
            if b.part.step == 3 {
                // Until Et000d's camera is ported, use the same aim camera
                // as the cutting plane and guide during the playable cut.
                event_cam.clear();
            } else if let Some(f) = focus(b.ray01) {
                event_cam.frame(hips, f, 9.0, 3.0, 35.0, 55.0);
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
        Stage::End | Stage::Outro => {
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
    // The paired player MOTs carry the authored eye/target/FOV tracks.
    // Sample the same animation frame as Raiden, including mash pauses and
    // Blade Mode slow motion, in his placement frame.
    if matches!(b.stage, Stage::Qte1 | Stage::ArmQte | Stage::Final) {
        if let (Some(a), Some(track)) = (assets.as_deref(), ctl.player.cur.as_ref()) {
            if let Some(camera) = a.cameras.get(&track.name.to_ascii_lowercase()) {
                let (eye, target, fov) = camera.at(track.frame);
                let root = ptf.to_matrix();
                event_cam.view = Some((root.transform_point3(eye), root.transform_point3(target),
                    fov.unwrap_or(crate::event_camera::DEFAULT_FOV)));
            }
        }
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
/// (`0x00547250`), Raiden's `0xF8`; it also clears the run camera's look point (`+0x3F04` = 0,
/// read by the run camera `0x00DAD840`).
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
fn start_final(b: &mut BossBattle, ctl: &mut Controller, r: &mut Ray, queue: &mut SoundQueue, now: f32, music: bool) {
    for (_, s) in ctl.start_scripted(Act::Event) {
        queue.post(s, PLAYER_OBJECT, now);
    }
    r.beam = None;
    r.request(ra::R2_FINAL, 0);
    b.qte = Qte { from: ctl.body.pos, from_yaw: ctl.yaw, ..default() };
    b.stage = Stage::Final;
    b.time = 0.0;
    b.run = Run::default();
    // `btl_ray02_3_start`: vocal on, QTE2 (after the tower it already ran).
    if music {
        queue.post("bgm_pstart_pa15_btl_ray02_3_start", 0, now);
    }
    info!("RAY: the end begins (Raiden at {:.2?})", ctl.body.pos);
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
    (assets, _item_assets, _item_drops): (Option<Res<RayAssets>>, Option<Res<crate::enemy::item::ItemAssets>>, ResMut<crate::enemy::item::ItemDrops>),
    recent_cuts: Res<crate::blade::RecentCuts>,
    mut commands: Commands,
    (mut meshes, mut physics, piece_alive): (ResMut<Assets<Mesh>>, Option<ResMut<crate::blade::physics::PiecePhysics>>, Query<&crate::blade::pieces::Piece>),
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
        let near = m.pos.distance(raiden + Vec3::Y * 0.9) < missile::CONTACT;
        if near && !ridden && !ctl.act.scripted() && (m.kind != MissileKind::Stream || m.path.is_some()) && m.stuck.is_none() {
            boom = true;
        }
        // A stuck missile is cuttable (`0x00AE5AD0` state 4 arms its cut
        // object `+0x7B0`; once that reports a cut, `0x008F5990` removes
        // the missile: no blast). A cut of this or the last tick
        // (`blade::RecentCuts`) through its hull (`wpb002_col.hkx`) cuts it.
        // Its model stands as a cuttable piece (`missile::plant_piece`); the
        // cut object's cut is the piece's: it is gone once a cut took it.
        let cut_asset = assets.as_ref().and_then(|a| a.missile_cut.as_ref());
        if m.stuck.is_some() && m.piece.is_none() && !boom {
            if let (Some(asset), Some(ph)) = (cut_asset, physics.as_deref_mut()) {
                m.piece = missile::plant_piece(&mut commands, &mut meshes, ph, asset, &m);
                if m.piece.is_some() {
                    commands.entity(e).insert(Visibility::Hidden);
                }
            }
        }
        let mut piece_cut = false;
        if let Some(pe) = m.piece {
            match piece_alive.get(pe) {
                Ok(_) => m.piece_seen = true,
                Err(_) => piece_cut = m.piece_seen,
            }
        }
        if m.stuck.is_some() && !boom && m.piece.is_none() || piece_cut {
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
            let cut = piece_cut || hull.is_some_and(|h| clock.tick.saturating_sub(recent_cuts.tick) <= 1 && recent_cuts.cuts.iter().any(|c| c.reaches(h)));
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
            if let Some(pe) = m.piece.take() {
                if let (Ok(p), Some(ph)) = (piece_alive.get(pe), physics.as_deref_mut()) {
                    ph.remove_piece(p.body);
                }
                commands.entity(pe).despawn();
            }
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
            let blast = if m.kind == MissileKind::Stream && m.path.is_some() { missile::CONTACT } else { missile::BLAST };
            if at.distance(raiden + Vec3::Y * 0.9) < blast && !ctl.act.scripted() {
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
