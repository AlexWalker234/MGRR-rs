//! The tower after the left-arm QTE (`docs/re/ray_followups.md` §6,
//! `docs/bosses.md` "The tower"): the scripts `btl_ray02_2_end` (`0x00D60590`)
//! and `btl_ray02_3_start` (`0x00D59E90`), Raiden's fall and run
//! (`Controller::start_tower_fall` / `start_tower_run`) and RAY's side
//! (`enemy/ray/tower.rs`, which asks for things through `TowerCmd`).
//!
//! The `NEWTOWER` objects (`ba0015` `0xF0015`, the tilting `ba0018`
//! `0xF0018`) are `newtower.rs`, driven by [`TowerFlow`]. Not built: Raiden's paired motion of action `0xF9`
//! (`0x83` / `0x84`; its motion names were not found); RAY's effect 4 and
//! stream 2 (`TowerCmd::StreamMode`, only recorded); the
//! script's event-flag writes (`DAT_01BEA094` etc.) and the wait for the
//! third RAY body `0x2020B`. The camera: `btl_ray02_3_start` asks for
//! `cCameraGame` mode 4 and `0xF9` starts its goals (`crate::tower_cam`,
//! fed through [`TowerFlow::cam`]).

use super::*;
use crate::enemy::ray::tower::TowerCmd;

/// `ba0015` (`NEWTOWER`) as placed in the stage (`examples/tower_probe.rs`).
pub const NEWTOWER_POS: Vec3 = Vec3::new(283.70, 17.5, 246.57);
pub const NEWTOWER_YAW: f32 = 135.0 * std::f32::consts::PI / 180.0;
/// Raiden's place in both scripts (`0x00D59630` / `0x00D59E90`: the lowest
/// stack slot holds 259.23, so x 259.23, z 270.53), yaw 135 degrees.
pub const START_POS: Vec3 = Vec3::new(259.23, 191.64, 270.53);
pub const START_YAW: f32 = NEWTOWER_YAW;
/// RAY's yaw in `btl_ray02_3_start` (-45 degrees).
pub const RAY_YAW: f32 = -45.0 * std::f32::consts::PI / 180.0;
/// `btl_ray02_2_end`: the wait before the swap (2 s) and the frames to the
/// next script (120).
pub const END_WAIT: f32 = 120.0;
pub const END_FRAMES: f32 = 120.0;
/// Below this height (`DAT_0163DEC8`) the script sends message 0x11.
pub const END_HEIGHT: f32 = 55.0;
/// Frames the face ray is repeated before the fallback normal is used
/// (*inferred*: the exe repeats it until it hits; our static collision lacks
/// the tower's lean, so it may never).
pub const FACE_TRIES: u32 = 120;
/// The upright tower's face normal (`ba0015`'s collision plane, probe).
pub const FACE_FALLBACK: Vec3 = Vec3::new(-std::f32::consts::FRAC_1_SQRT_2, 0.0, std::f32::consts::FRAC_1_SQRT_2);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// `btl_ray02_2_start`'s end: Raiden falls (`pl0010_908a`), then
    /// `btl_ray02_2_end` waits.
    #[default]
    Fall,
    /// `btl_ray02_3_start`: looking for the face under Raiden.
    Face,
    /// Raiden runs down, RAY's think reads his height.
    Run,
}

/// The tower's state, for the objects not yet drawn.
#[derive(Debug, Clone, Default)]
pub struct TowerFlow {
    pub phase: Phase,
    /// Frames in the phase.
    pub t: f32,
    pub tries: u32,
    /// `NEWTOWER` `_before` hidden / `_after` shown (`btl_ray02_2_end`,
    /// Raiden's frame 40 of the fall; also `0xF9`).
    pub after: bool,
    /// `0xF0018` started its tilt motion (178 m), and the motion scrub
    /// (seconds) of the ramp `0x00548420`.
    pub tilt_started: bool,
    pub scrub: f32,
    /// A scrub value (seconds) the objects have not taken yet.
    pub scrub_new: Option<f32>,
    /// `NEWTOWER` appeared (`newtower.rs`).
    pub visible: bool,
    /// RAY started its effect 4 (`0x00E00FB0(id, 4)`: `em0200` EST 4, the
    /// laser's charge at bone 276; first read as an event camera) this many times.
    pub charge_starts: u32,
    /// The charge effect requests not yet taken by the boss system (`true`
    /// start, `false` stop) with the stop's fade.
    pub charge_fx: Vec<(bool, f32)>,
    /// The camera's mode request and Raiden / the objects it reads
    /// (`crate::tower_cam`; the objects' bones from `newtower.rs`).
    pub cam: crate::tower_cam::Feed,
    /// `NEWTOWER`'s bone 1 matrix while the object is shown (set by
    /// `newtower::tick`, handed to `Ray::newtower` each tick).
    pub newtower: Option<Mat4>,
    /// RAY's stream mode request (`+0x2268`).
    pub stream_mode: u32,
}

/// The QTE ended (phase event 3): `btl_ray02_2_start`'s end puts Raiden on
/// the tower and plays `pl0010_908a`.
#[allow(clippy::too_many_arguments)]
pub(super) fn begin(b: &mut BossBattle, ctl: &mut Controller, ptf: &mut Transform, r: &mut Ray, world: &CollisionWorld, vfs: &GameVfs, queue: &mut SoundQueue, now: f32) {
    match vfs.read("pha/pa15.dat").map_err(anyhow::Error::from).and_then(|bytes| ctl.lib.add_dat(bytes)) {
        Ok(()) => {}
        Err(e) => warn!("tower: pha/pa15.dat: {e:#}"),
    }
    r.tower.xf = Some((NEWTOWER_POS, NEWTOWER_YAW));
    let up = Controller::tower_face_up(world, START_POS);
    for (_, s) in ctl.start_tower_fall(START_POS, START_YAW, up) {
        queue.post(s, PLAYER_OBJECT, now);
    }
    ptf.translation = ctl.body.pos;
    b.tower = TowerFlow { visible: true, ..TowerFlow::default() };
    b.stage = Stage::Tower;
    b.time = 0.0;
    b.run = Run::default();
    info!("RAY: the tower fall (Raiden at {:.2?}, face {:?})", ctl.body.pos, up);
}

/// One tick of the tower. Returns true when Raiden is below 55 m: the
/// caller starts the last event.
#[allow(clippy::too_many_arguments)]
pub(super) fn step(b: &mut BossBattle, ctl: &mut Controller, ptf: &mut Transform, r: &mut Ray, world: &CollisionWorld, queue: &mut SoundQueue, now: f32) -> bool {
    let w = &mut b.tower;
    w.t += 1.0;
    // `0x00547990`: the stream's tower frame.
    r.newtower = w.newtower;
    let sub = &mut w.cam.subject;
    (sub.pos, sub.yaw, sub.up) = (ctl.body.pos, ctl.yaw, ctl.up);
    // The RAY at the tower stands for body `0x2020B` (*inferred*).
    sub.ray_bone6 = r.bone_world(crate::tower_cam::RAY_BONE);
    sub.tower_bone1 = w.newtower;
    for c in std::mem::take(&mut r.tower.cmds) {
        match c {
            TowerCmd::TiltStart => w.tilt_started = true,
            TowerCmd::TiltScrub(v) => {
                w.scrub = v;
                w.scrub_new = Some(v);
            }
            TowerCmd::ChargeStart => {
                w.charge_starts += 1;
                w.charge_fx.push((true, 0.0));
            }
            TowerCmd::ChargeStop(f) => w.charge_fx.push((false, f)),
            TowerCmd::StreamMode(m) => w.stream_mode = m,
        }
    }
    match w.phase {
        Phase::Fall => {
            // DEVIATION: the face under Raiden looked up one tick after the
            // fall starts: `NEWTOWER`'s bodies come on with its appearance
            // (`0x00A99170`, `newtower.rs`), which the exe does at `0xF8`'s step
            // 0x13 before this script; here the objects tick after the flow.
            if w.t == 1.0 {
                if let Some(u) = Controller::tower_face_up(world, START_POS) {
                    ctl.set_up(u);
                }
            }
            // `0x00D60590`: after 2 s (and the third body loaded, not
            // modelled) the meshes swap at the player's frame 40, and 120
            // frames later `btl_ray02_3_start` runs.
            if w.t >= END_WAIT && ctl.player.cur.as_ref().is_some_and(|t| t.frame >= 40.0) {
                w.after = true;
            }
            if w.t >= END_WAIT + END_FRAMES {
                // `0x00D59E90`: `0x00DC1300(4)` after placing Raiden.
                w.cam.mode = crate::tower_cam::MODE_TOWER;
                w.phase = Phase::Face;
                w.t = 0.0;
                w.tries = 0;
            }
        }
        Phase::Face => {
            // `0x00D59E90`: the ray under Raiden is repeated each frame until
            // it hits; then the run starts and RAY is placed at the tower.
            let up = Controller::tower_face_up(world, START_POS).or_else(|| {
                w.tries += 1;
                (w.tries >= FACE_TRIES).then_some(FACE_FALLBACK)
            });
            if let Some(up) = up {
                w.after = true;
                // `0xF9`'s end (its motion is not played): the snap and goals.
                w.cam.run_starts += 1;
                for (_, s) in ctl.start_tower_run(START_POS, START_YAW, up) {
                    queue.post(s, PLAYER_OBJECT, now);
                }
                ptf.translation = ctl.body.pos;
                if let Some(p) = r.tower_point(crate::enemy::ray::tower::TOWER_PLACE) {
                    r.body.pos = p;
                }
                r.yaw = RAY_YAW;
                r.tower_restore();
                queue.post("bgm_pstart_pa15_btl_ray02_3_start", 0, now);
                w.phase = Phase::Run;
                w.t = 0.0;
                info!("RAY: the tower run (up {up:.2?})");
            }
        }
        Phase::Run => {
            if ctl.body.pos.y < END_HEIGHT {
                // The next event takes the camera (*inferred*: the writer that
                // ends mode 4 was not traced).
                w.cam.mode = 0;
                ctl.end_tower();
                r.tower.active = false;
                r.beam = None;
                return true;
            }
        }
    }
    false
}
