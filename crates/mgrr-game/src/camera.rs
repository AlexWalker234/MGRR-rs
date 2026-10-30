//! The game camera entity and its controllers. In game the camera is one of
//!
//! * the gameplay follow camera (`follow_cam.rs`: the game's camera factor
//!   data, mouse / right stick, wall avoidance) when Raiden is played (no
//!   `--anim`) and no camera is scripted, stepped in the fixed step's
//!   `Camera` set from the tick's pad;
//! * a scripted path (`--camera-path`, the viewer's syntax and Catmull-Rom
//!   interpolation, relative to the player start; `--anim` captures without
//!   a path use the viewer's default fly-through), evaluated in the fixed
//!   step's `Camera` set so the sound listener of a tick sees the same view;
//! * a fixed view (`--camera ex,ey,ez,tx,ty,tz`);
//! * interactively with `--anim`, an orbit camera around Raiden (left drag /
//!   right stick orbit, wheel / triggers zoom); `F1` toggles a free fly
//!   camera (WASD, Q/E, Shift, right drag to look) in every mode.
//!
//! Projection: the factor's `Fovy` (50° for most), near 0.1 m, Bevy's
//! reversed-Z infinite perspective (the viewer's `ViewParams`).

use crate::cli::{parse_vec3, Cli};
use crate::game::{AppState, GameClock, GameSet};
use crate::stage::StageInfo;
use anyhow::{bail, Result};
use bevy::camera::{CameraMainTextureUsages, Exposure};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::render::render_resource::TextureUsages;
use bevy::render::sync_world::RenderEntity;
use bevy::render::{Extract, RenderApp};

/// The main-world camera the game renders through.
#[derive(Component)]
pub struct GameCamera;

/// Render-world marker of the game camera's view (our passes draw there).
#[derive(Component)]
pub struct GameCameraView;

/// The viewer's default stage fly-through (tuned on pa10).
pub const DEFAULT_PATH: &str = "0:2.2,1.5,3.2:0,1.1,0; 3:-2.8,1.9,2.4:0,1.1,0; 5.5:-2.5,2.6,-3.5:0,1.3,4; 8:1,6,-2:0,2,25; 11:10,20,24:0,0,42; 15:4,8,11:0,1,0";

pub const FOV_Y_DEGREES: f32 = 50.0;
pub const NEAR: f32 = 0.1;

/// One key of a camera path (player-relative coordinates).
#[derive(Debug, Clone, Copy)]
pub struct PathKey {
    pub t: f32,
    pub eye: Vec3,
    pub target: Vec3,
}

pub fn parse_path(spec: &str) -> Result<Vec<PathKey>> {
    let mut keys = Vec::new();
    for part in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let f: Vec<&str> = part.split(':').collect();
        if f.len() != 3 {
            bail!("camera path key must be t:eye:target, got {part:?}");
        }
        keys.push(PathKey { t: f[0].trim().parse()?, eye: parse_vec3(f[1])?, target: parse_vec3(f[2])? });
    }
    if keys.is_empty() {
        bail!("empty camera path");
    }
    keys.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(keys)
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, s: f32) -> Vec3 {
    let s2 = s * s;
    let s3 = s2 * s;
    0.5 * ((2.0 * p1) + (p2 - p0) * s + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * s3)
}

/// (eye, target) on the path at `t` (clamped to the key range), with
/// smoothstep timing per segment (the viewer's `sample_path`).
pub fn sample_path(keys: &[PathKey], t: f32) -> (Vec3, Vec3) {
    let n = keys.len();
    if n == 1 || t <= keys[0].t {
        return (keys[0].eye, keys[0].target);
    }
    if t >= keys[n - 1].t {
        return (keys[n - 1].eye, keys[n - 1].target);
    }
    let i = keys.windows(2).position(|w| t >= w[0].t && t < w[1].t).unwrap_or(n - 2);
    let s = (t - keys[i].t) / (keys[i + 1].t - keys[i].t).max(1e-6);
    let s = s * s * (3.0 - 2.0 * s);
    let k = |j: isize| keys[(i as isize + j).clamp(0, n as isize - 1) as usize];
    (catmull(k(-1).eye, k(0).eye, k(1).eye, k(2).eye, s), catmull(k(-1).target, k(0).target, k(1).target, k(2).target, s))
}

/// How the in-game camera moves.
#[derive(Resource, Debug, Clone)]
pub enum CameraControl {
    /// The gameplay camera following the played Raiden.
    Follow(Box<crate::follow_cam::FollowCam>),
    /// Player-relative keys, sampled at the stage time.
    Path(Vec<PathKey>),
    /// World-space eye and target.
    Fixed(Vec3, Vec3),
    /// Around a world point: yaw / pitch (radians), distance.
    Orbit { target: Vec3, yaw: f32, pitch: f32, distance: f32 },
    /// Free flight: position, yaw (0 = −Z), pitch, speed.
    Fly { position: Vec3, yaw: f32, pitch: f32, speed: f32 },
}

impl CameraControl {
    fn from_cli(cli: &Cli) -> Result<Option<CameraControl>> {
        if cli.camera.len() == 6 {
            let c = &cli.camera;
            return Ok(Some(CameraControl::Fixed(Vec3::new(c[0], c[1], c[2]), Vec3::new(c[3], c[4], c[5]))));
        }
        if !cli.camera.is_empty() {
            bail!("--camera needs ex,ey,ez,tx,ty,tz");
        }
        match (&cli.camera_path, cli.capture()) {
            (Some(p), _) => Ok(Some(CameraControl::Path(parse_path(p)?))),
            (None, _) if cli.play_mode() && !cli.no_player => Ok(None),
            (None, true) => Ok(Some(CameraControl::Path(parse_path(DEFAULT_PATH)?))),
            (None, false) => Ok(None),
        }
    }
}

fn look(eye: Vec3, target: Vec3) -> Transform {
    Transform::from_translation(eye).looking_at(target, Vec3::Y)
}

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera)
            .add_systems(OnEnter(AppState::InGame), init_control)
            .add_systems(FixedUpdate, scripted_camera.in_set(GameSet::Camera).run_if(in_state(AppState::InGame)))
            .add_systems(Update, interactive_camera.run_if(in_state(AppState::InGame)));
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, extract_game_camera);
        }
    }
}

pub fn spawn_camera(mut commands: Commands, cli: Res<Cli>) {
    let msaa = if cli.msaa > 1 { Msaa::Sample4 } else { Msaa::Off };
    commands.spawn((
        GameCamera,
        Camera3d {
            // Our effects pass samples the scene depth (soft particles).
            depth_texture_usages: (TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).into(),
            ..default()
        },
        Camera { clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
        Projection::Perspective(PerspectiveProjection { fov: FOV_Y_DEGREES.to_radians(), near: NEAR, far: 100_000.0, ..default() }),
        // The UI pass copies the frame into its gamma-space canvas and back.
        CameraMainTextureUsages::default().with(TextureUsages::COPY_SRC | TextureUsages::COPY_DST),
        msaa,
        // DEVIATION: no tone mapping / dithering: the frame is written as the
        // viewer writes it (linear colour into an sRGB target).
        Tonemapping::None,
        DebandDither::Disabled,
        Exposure::default(),
        Transform::from_xyz(0.0, 2.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
        Name::new("game camera"),
    ));
}

fn extract_game_camera(mut commands: Commands, cams: Extract<Query<RenderEntity, With<GameCamera>>>) {
    for e in &cams {
        commands.entity(e).insert(GameCameraView);
    }
}

fn init_control(mut commands: Commands, cli: Res<Cli>, vfs: Res<crate::game::GameVfs>, stage: Option<Res<StageInfo>>, mut cams: Query<&mut Transform, With<GameCamera>>) {
    let control = match CameraControl::from_cli(&cli) {
        Ok(Some(c)) => c,
        Ok(None) if cli.play_mode() && !cli.no_player => {
            let factors = crate::follow_cam::CamFactors::load(&vfs).unwrap_or_else(|e| {
                warn!("camera factors: {e:#}; using defaults");
                crate::follow_cam::CamFactors::default()
            });
            info!("follow camera: {} camera factor entries", factors.entries.len());
            let (pos, yaw) = stage.as_ref().map_or((Vec3::ZERO, 0.0), |s| (s.start.position, s.start.yaw_degrees.to_radians()));
            CameraControl::Follow(Box::new(crate::follow_cam::FollowCam::new(factors, pos, yaw)))
        }
        Ok(None) => {
            // Interactive: orbit Raiden's chest from the default path's first key.
            let (eye, target) = match &stage {
                Some(s) => (s.to_world(Vec3::new(2.2, 1.5, 3.2)), s.to_world(Vec3::new(0.0, 1.1, 0.0))),
                None => (Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO),
            };
            let d = eye - target;
            CameraControl::Orbit { target, yaw: d.x.atan2(d.z), pitch: (d.y / d.length()).asin(), distance: d.length() }
        }
        Err(e) => {
            error!("camera: {e:#}");
            CameraControl::Fixed(Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO)
        }
    };
    if let (Ok(mut t), Some(s)) = (cams.single_mut(), stage.as_deref()) {
        *t = control_transform(&control, s, 0.0);
    }
    commands.insert_resource(control);
}

/// World eye and target of a scripted (path / fixed) camera at stage time
/// `t`; `None` for the interactive controls.
pub fn eye_target(control: &CameraControl, stage: &StageInfo, t: f32) -> Option<(Vec3, Vec3)> {
    match control {
        CameraControl::Path(keys) => {
            let (e, tg) = sample_path(keys, t);
            Some((stage.to_world(e), stage.to_world(tg)))
        }
        CameraControl::Fixed(e, tg) => Some((*e, *tg)),
        _ => None,
    }
}

/// Camera transform of a control at stage time `t`.
pub fn control_transform(control: &CameraControl, stage: &StageInfo, t: f32) -> Transform {
    let (eye, target) = match control {
        CameraControl::Follow(f) => {
            if f.eye == f.target_point {
                (stage.to_world(Vec3::new(0.0, 1.6, -2.6)), stage.to_world(Vec3::new(0.0, 1.4, 0.0)))
            } else {
                (f.eye, f.target_point)
            }
        }
        CameraControl::Orbit { target, yaw, pitch, distance } => {
            let dir = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            (*target + dir * *distance, *target)
        }
        CameraControl::Fly { position, yaw, pitch, .. } => {
            let fwd = Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
            (*position, *position + fwd)
        }
        CameraControl::Path(_) | CameraControl::Fixed(..) => eye_target(control, stage, t).unwrap_or((Vec3::Z, Vec3::ZERO)),
    };
    look(eye, target)
}

/// Fixed step: scripted / fixed cameras follow the stage clock; the follow
/// camera steps with this tick's pad and the player's state, and tells the
/// player the view yaw its stick is relative to.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
pub(crate) fn scripted_camera(
    clock: Res<GameClock>,
    control: Option<ResMut<CameraControl>>,
    stage: Option<Res<StageInfo>>,
    input: Res<crate::input::PlayerInput>,
    status: Res<crate::player::PlayerStatus>,
    world: Option<Res<crate::collision::CollisionWorld>>,
    mut yaw_out: ResMut<crate::player::CameraYaw>,
    mut cams: Query<(&mut Transform, &mut Projection), With<GameCamera>>,
    (combat, event_cam, cutscene): (Option<Res<crate::combat::Combat>>, Option<Res<crate::boss::EventCamera>>, Option<Res<crate::cutscene::CutsceneCamera>>),
    cam_block: Option<ResMut<crate::radio::CameraBlock>>,
    battle: Option<Res<crate::boss::BossBattle>>,
    mut tower: Local<crate::tower_cam::TowerCam>,
    mut sway_rng: Local<u32>,
    radio: Option<Res<crate::radio::Radio>>,
) {
    let (Some(mut control), Some(stage), Ok((mut t, mut proj))) = (control, stage, cams.single_mut()) else { return };
    match &mut *control {
        CameraControl::Path(_) | CameraControl::Fixed(..) => *t = control_transform(&control, &stage, clock.seconds()),
        CameraControl::Follow(f) => {
            if !status.active {
                return;
            }
            let phase = stage.desc.phase.as_deref().and_then(mgrr_stage::costume::phase_number).unwrap_or(0);
            // The entry selection's sub-phase table (`0x00D45980`): the running sub-phase is the
            // trigger system's, else the one the stage started in.
            let running = radio.as_ref().and_then(|r| r.triggers.as_ref()).map(|t| t.subphase().to_string()).or_else(|| stage.desc.subphase.clone()).unwrap_or_default();
            if f.subs.current != running {
                f.subs = crate::phase_order::SubPhaseTable::new(&stage.desc.subphases, &running);
            }
            // Blade Mode: the right stick / mouse aim the cuts, the view
            // stays behind Raiden (the aim camera).
            let mut pad = input.pad;
            if status.blade.is_some() {
                pad.right = Vec2::ZERO;
                f.yaw = status.yaw;
            }
            f.enemies_near = combat.as_ref().map_or(0, |c| c.enemies_near);
            // `Camera::StateLockOn` while locked on (`crate::lockon_cam`),
            // else `Camera::StateNormal`.
            let target = combat.as_ref().and_then(|c| c.lock_target).filter(|_| status.blade.is_none()).map(|t| {
                let params = f.factors.lock_on.for_object(t.id);
                let default = f.factors.lock_on.default;
                // `+0x160` (*inferred* from the capsule), y × `BoundRateY`.
                let rate = if params.has(0) { params.bound_rate_y } else { default.bound_rate_y };
                let rate = if rate > 0.0 { rate } else { 1.0 };
                let ext = Vec3::new(t.radius, t.height * 0.5 * rate, t.radius);
                // `0x00DB5A00`: a Gekko is aimed 1 m behind its root.
                let aim = if t.id == 0x20030 { t.pos + Quat::from_rotation_y(t.yaw) * Vec3::new(0.0, 0.0, -1.0) } else { t.pos };
                crate::lockon_cam::Target { pos: t.pos, ext, aim, params, default, id: t.entity }
            });
            let player = crate::lockon_cam::Body { pos: status.position, ext: Vec3::new(0.35, 0.9, 0.35) };
            f.lock = None;
            f.subject_ground = (status.grounded, status.vel_y);
            f.walk_flag = status.walk_flag;
            // `0x00C775F0`: the trigger manager's camera block → slot 2:
            // pitch (`0x00DA9760`), distance (`0x00DA9790`), focus pitch +
            // point (`0x00DA9660`), in that order.
            if let Some(b) = cam_block.map(|mut b| b.frame()) {
                if let Some(p) = b.pitch {
                    f.slot_req[2].flags |= 2;
                    f.slot_req[2].pitch = p;
                }
                if let Some(d) = b.dist {
                    f.slot_req[2].flags |= 4;
                    f.slot_req[2].dist = d;
                }
                if let Some(c) = b.focus {
                    f.slot_req[2].flags |= 2;
                    f.slot_req[2].pitch = c.pitch;
                    // The angle gate needs the camera's angles `+0x1E0` and
                    // frame `+0x390` (`0x00DA0690`), which the follow camera
                    // does not keep: only the ungated request is made. Not
                    // reachable in R-00 (no `CameraFocus` act).
                    if c.gate <= 0.0 {
                        f.slot_req[2].point_at(c.point, c.gate, Vec3::ZERO, Vec3::Z);
                    }
                }
            }
            // `cCameraGame` mode 4 on RAY's tower (`crate::tower_cam`): the
            // input `0x00DB9880(1)`, then `0x00DC1AB0` instead of the states.
            let feed = battle.as_ref().map(|b| b.tower.cam).filter(|c| c.mode == crate::tower_cam::MODE_TOWER);
            let mut view_up = Vec3::Y;
            let mut normal = false;
            let view = if let Some(feed) = feed {
                if !tower.active {
                    crate::tower_cam::request(f, &mut tower);
                }
                if feed.run_starts != tower.run_seen {
                    tower.run_seen = feed.run_starts;
                    crate::tower_cam::run_start(f, &mut tower, &feed.subject);
                }
                f.input(&pad, status.yaw);
                let (eye, target, up, fov) = crate::tower_cam::tick(f, &mut tower, &feed.subject, 1.0);
                view_up = up;
                (eye, target, fov)
            } else {
                tower.active = false;
                tower.run_seen = 0;
                if status.camera_reset {
                    f.request_reset();
                }
                let locked = f.tick_lock(player, target, &pad, world.as_deref());
                if locked.is_none() {
                    f.tick(status.position, status.yaw, status.motion_no, phase, &pad, world.as_deref());
                    normal = true;
                }
                let aim = status.blade.map(|_| crate::player::blade::aim_view(status.position, status.yaw));
                locked.unwrap_or_else(|| f.aim_view(aim))
            };
            // The *inferred* Zandatsu close-up only where no motion camera
            // track plays (the exe's Zandatsu states use the motion's).
            let zan = status.state == "Zandatsu" && status.motion_cam.is_none();
            let view = f.zandatsu_view(zan.then_some((status.position, status.yaw)), view);
            let view = f.event_view(event_cam.as_ref().and_then(|c| c.view), view);
            // The direct view (the motion camera track) or the state's with
            // the timed override and the state blend (`0x00DA8810`) last.
            let view = f.apply_blends(status.camera_req, view, status.motion_cam, normal, (status.position, status.yaw));
            // `0x00DD03E0`'s tail (the state camera only: the direct view
            // skips the end step): the sway, drawn by `0x00DDE300(-1, 1)`
            // over the game's LCG (`0x01DD0814`).
            let view = if normal && status.motion_cam.is_none() {
                f.end_sway(view, || {
                    *sway_rng = sway_rng.wrapping_mul(0x0019_660D).wrapping_add(0x3C6E_F35F);
                    let r = (*sway_rng >> 8) as f32 / 16_777_215.0;
                    (1.0 - r) * 1.0 + -1.0 * r
                })
            } else {
                view
            };
            // In-engine cutscenes (`crate::cutscene`) override everything.
            let (eye, target, fov) = cutscene.as_ref().map_or(view, |c| c.apply(view));
            let up = cutscene.as_ref().map_or(view_up, |c| c.up(eye, target));
            *t = Transform::from_translation(eye).looking_at(target, up);
            yaw_out.0 = f.yaw;
            if let Projection::Perspective(p) = &mut *proj {
                if (p.fov - fov).abs() > 1e-6 {
                    p.fov = fov;
                }
            }
        }
        _ => {}
    }
}

/// Mouse / keyboard / gamepad camera (real time, every frame).
#[allow(clippy::too_many_arguments)]
fn interactive_camera(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    control: Option<ResMut<CameraControl>>,
    stage: Option<Res<StageInfo>>,
    player: Query<&GlobalTransform, With<crate::player::Player>>,
    mut cams: Query<&mut Transform, With<GameCamera>>,
    mut saved: Local<Option<CameraControl>>,
    mut player_input: ResMut<crate::input::PlayerInput>,
) {
    let (Some(mut control), Some(stage), Ok(mut cam)) = (control, stage, cams.single_mut()) else { return };
    let dt = time.delta_secs().min(0.1);
    let pad = pads.iter().next();
    let rs = pad.map(|p| p.right_stick()).unwrap_or_default();
    let ls = pad.map(|p| p.left_stick()).unwrap_or_default();
    // F1: a free fly camera (dev); F1 again returns to the previous camera.
    if keys.just_pressed(KeyCode::F1) {
        let fwd = cam.forward().as_vec3();
        *control = match &*control {
            CameraControl::Fly { .. } => match saved.take() {
                Some(prev) => prev,
                None => {
                    let target = player.single().map(|p| p.translation() + Vec3::Y * 1.1).unwrap_or(cam.translation + fwd * 4.0);
                    let d = cam.translation - target;
                    CameraControl::Orbit { target, yaw: d.x.atan2(d.z), pitch: (d.y / d.length().max(1e-3)).asin(), distance: d.length().max(0.5) }
                }
            },
            other => {
                *saved = Some(other.clone());
                CameraControl::Fly { position: cam.translation, yaw: (-fwd.x).atan2(-fwd.z), pitch: fwd.y.clamp(-1.0, 1.0).asin(), speed: 8.0 }
            }
        };
        // Raiden does not take the fly camera's WASD (scripts still play).
        let flying = matches!(*control, CameraControl::Fly { .. });
        if player_input.script.is_none() {
            player_input.enabled = !flying;
        }
    }
    match &mut *control {
        CameraControl::Orbit { target, yaw, pitch, distance } => {
            if mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right) {
                *yaw -= motion.delta.x * 0.008;
                *pitch = (*pitch + motion.delta.y * 0.008).clamp(-1.5, 1.5);
            }
            *yaw -= rs.x * 2.0 * dt;
            *pitch = (*pitch - rs.y * 1.5 * dt).clamp(-1.5, 1.5);
            *distance = (*distance * 0.9f32.powf(scroll.delta.y)).clamp(0.5, 500.0);
            if let Some(p) = pad {
                let zoom = p.get(GamepadButton::RightTrigger2).unwrap_or(0.0) - p.get(GamepadButton::LeftTrigger2).unwrap_or(0.0);
                *distance = (*distance * (1.0 - zoom * dt)).clamp(0.5, 500.0);
            }
            if let Ok(p) = player.single() {
                *target = p.translation() + Vec3::Y * 1.1;
            }
        }
        CameraControl::Fly { position, yaw, pitch, speed } => {
            if mouse.pressed(MouseButton::Left) || mouse.pressed(MouseButton::Right) {
                *yaw -= motion.delta.x * 0.003;
                *pitch = (*pitch - motion.delta.y * 0.003).clamp(-1.55, 1.55);
            }
            *yaw -= rs.x * 2.0 * dt;
            *pitch = (*pitch + rs.y * 1.5 * dt).clamp(-1.55, 1.55);
            *speed = (*speed * 1.25f32.powf(scroll.delta.y)).clamp(0.5, 500.0);
            let fwd = Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
            let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
            let mut mv = Vec3::ZERO;
            for (k, v) in [(KeyCode::KeyW, fwd), (KeyCode::KeyS, -fwd), (KeyCode::KeyD, right), (KeyCode::KeyA, -right), (KeyCode::KeyE, Vec3::Y), (KeyCode::KeyQ, -Vec3::Y)] {
                if keys.pressed(k) {
                    mv += v;
                }
            }
            mv += fwd * ls.y + right * ls.x;
            let fast = if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) { 4.0 } else { 1.0 };
            *position += mv.clamp_length_max(1.0) * *speed * fast * dt;
        }
        _ => return,
    }
    *cam = control_transform(&control, &stage, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_path_interpolates() {
        let keys = parse_path(DEFAULT_PATH).unwrap();
        assert!(keys.len() >= 4);
        assert!(sample_path(&keys, 0.0).0.distance(keys[0].eye) < 1e-5);
        assert!(sample_path(&keys, keys[1].t).0.distance(keys[1].eye) < 1e-4);
        assert!(sample_path(&keys, 100.0).0.distance(keys.last().unwrap().eye) < 1e-5);
    }
}
