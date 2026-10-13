//! The free-run strong's Zangeki jump: event QTE 8 (`ZangekiEventQte`,
//! enter `0x00BCDBC0` case 8, set-up `0x00BCF000`, execute `0x00BF9C40`)
//! with `Et000d` in action 4 (`player::et000d`).
//!
//! The input of `0x7A` (`0x00C0B9F0`) starts it: Blade Mode wanted
//! (`0x00B89F30`) inside the motion's `Flag0` bit-11 window, with not
//! `0x00BC32B0`, not `0x00BDA140`, not `0x00416D50(0)`. `Et000d` is put at
//! Raiden (`0x00B7DF20(0x2AA, "7500")`) and Raiden enters the event's Blade
//! Mode (`0x00B89C20(0x79, 0, 8, Et000d, 0, 30, 30, 0)` → action 0x46 → kind
//! 8 → `ZangekiEventQte`). Raiden stays where he is; `Et000d` runs its `7500`
//! (6 m forward over 300 frames at the world rate) while he holds LT with
//! energy left, then 15 frames, then ends the event: Raiden is put at its
//! last position 0.1 m up, facing as at the start, and falls.
//!
//! Raiden's Blade Mode effect object `Et0006` is `player::et0006` (its
//! effects' size 2 / 0.65 / 1 set here).
//!
//! Not ported: the target drift (`0x00BF9C40`: Raiden moves 1 % toward a
//! live target whose screen box holds the view centre; the box comes from
//! the target's `+0x330`, not traced for `Et000d`), the Zandatsu branch's
//! placement (bone 5's x / z, Raiden's height, radius 1.9: there is no bone
//! pose in the controller; Zandatsu itself leaves the jump), `+0x10A8` = `0x2AA` (its reader not found), the proxy layers
//! (`0x20` / `0x1F` / 6), `0x00A92F90(0, 1)` → `0x00546E40`, the camera reset
//! `0x00DA0D70`, the prompt `0x00C5BBB0(0x2000)`.

use super::*;
use crate::player::et000d::{EtMotion, Et000d};

/// The event (`+0x3DF0`) and the return action (`+0x3DF4`).
pub const EVENT: u32 = 8;
/// The enter's unit (`0x00AA4080(0x2AB, 6, .., flag 0x10)`: `7503` from
/// frame 6).
pub const UNIT: u32 = 0x2AB;
const UNIT_START: f32 = 6.0;
/// The end puts the proxy this far above the kept position.
const END_LIFT: f32 = 0.1;
/// `0x00A8CA50(0xE, 1, 0)`: EST `0xE` faded out over 1 frame.
const END_FX_STOP: u32 = 0xE;

/// The jump's state: `Et000d` and the event's kept values. Also event 9's
/// (`zangeki_vault.rs`), with `Et000d` in action 9.
#[derive(Debug, Clone)]
pub struct ZangekiJump {
    /// The event: 8 (this module) or 9 (`zangeki_vault`).
    pub event: u32,
    pub et: Et000d,
    pub(super) motion: std::sync::Arc<EtMotion>,
    /// `+0x1F0`: `Et000d`'s position, taken every frame without Zandatsu.
    pub keep_pos: Vec3,
    /// `+0x1C0`: Raiden's rotation at the set-up.
    pub keep_yaw: f32,
    /// `ZangekiIdle`'s enter is still due (the frame after the event's enter).
    pub(super) stance_due: bool,
    /// Event 9: the slow's timer kept by the enter (`0x00BBC2A0`, `+0x524`).
    pub(super) held_slow: f32,
    /// Event 9: the event state's aim angles (`0x00BCF3E0`).
    pub(super) aim: crate::player::event_aim::EventAim,
}

impl Controller {
    /// Original: 0x00BC32B0, 0x00BDA140, 0x00416D50
    ///
    /// The jump's gates in `0x00C0B9F0`, all off under `DAT_01BEA090` bit 31
    /// (the prologue, which `0x00416D50(0)` tests and refuses):
    /// `0x00BC32B0` refuses when at most one cell holds energy (`+4` > 0;
    /// the lock `+0x14` is not modelled) and cell 0 is partly filled
    /// (`0x00B878B0`); `0x00BDA140` refuses when the energy is at most
    /// `PTR_0163B564` (0).
    pub(super) fn zangeki_jump_allowed(&self) -> bool {
        if self.prologue || self.energy.prologue {
            return false;
        }
        let holding = self.energy.cells.iter().filter(|c| c.0 > 0.0).count();
        let partly = self.energy.cells.first().is_some_and(|c| c.0 > 0.0 && c.0 < c.1);
        let one_cell = holding <= 1 && partly;
        !one_cell && self.energy.total() > 0.0
    }

    /// Original: 0x00B7DF20, 0x00B89C20, 0x00BCDBC0 (case 8), 0x00BCF000
    ///
    /// * `0x00B7DF20`: Raiden's motion is `7500`, so no slow reset; `Et000d`
    ///   at his position and yaw, action 4.
    /// * `0x00B89C20` keeps the return action `0x79` and the event 8 and
    ///   sets action 0x46 (kind 8, `ZangekiEventQte`).
    /// * The enter, case 8: the Blade Mode slow (`0x00BBC0E0`: 180 frames,
    ///   ease 0.3) and its timer kept (`0x00BBC2A0`); unit `0x2AB` from frame
    ///   6 (flag 0x10); `+0xDC` / `+0xE0` = 1, so the stance `ZangekiIdle`.
    /// * The set-up `0x00BCF000`: `Et000d` the target, the QTE-safety start
    ///   `+0x3E60` = Raiden's position, `+0x1C0` = his rotation, the BGM
    ///   (`0x00B92D70` then `bgm_Zangeki_Enter` when one played),
    ///   `DAT_01BEA060 |= 8`.
    ///
    /// Returns false (nothing starts) without `Et000d`'s motion.
    pub(super) fn start_zangeki_jump(&mut self, out: &mut TickOut) -> bool {
        let Some(motion) = self.et000d_jump.clone() else {
            warn!("Zangeki jump: et000d_7500 not loaded");
            return false;
        };
        let et = Et000d::start_action4(self.body.pos, self.yaw);
        let yaw = self.yaw;
        // `Et0006`'s effect size: 2 at the set-up (`0x00BCF000`), 0.65 at the
        // event's enter (`0x00BCDBC0`), both this frame.
        self.et0006.set_size_scale(2.0);
        self.enter_blade(yaw, out);
        self.et0006.set_size_scale(0.65);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.event = Some(EVENT);
            b.arm_slow(&self.blade_params, &mut self.slow, blade::event_qte::ENTER_EASE);
            b.phase = Phase::Idle;
            b.stroke_cuts = 0;
            b.cut_count = 0;
        }
        if let Some(u) = self.lib.map.get(UNIT).cloned() {
            self.play_motion_m(&u.motion, u.looping, 0.0, UNIT_START, Vec3::ONE, u.mirror);
        } else {
            warn!("Zangeki jump unit {UNIT:#x} missing");
        }
        // Held where he is: `0x00BF9C40` puts the proxy on Raiden every
        // frame; nothing moves him.
        self.pinned = true;
        info!("Zangeki jump: Et000d at {:?}", et.pos);
        let aim = crate::player::event_aim::EventAim::new(et.pos, yaw);
        self.zangeki_jump = Some(ZangekiJump { event: EVENT, keep_pos: et.pos, keep_yaw: yaw, et, motion, stance_due: true, held_slow: 0.0, aim });
        true
    }

    /// Original: 0x005CCB80, 0x00BF9C40, 0x005CC060, 0x00BFA4F0
    ///
    /// One frame of the jump (event 8) or the vault's Zangeki (event 9)
    /// while Raiden is in its Blade Mode (`Et000d` first, then the event's
    /// execute). Returns true when the event ended (Raiden falls).
    pub(super) fn zangeki_jump_tick(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) -> bool {
        let Some(ev) = self.zangeki_jump.as_ref().map(|j| j.event) else { return false };
        let in_event = self.act == Act::Blade && self.blade.as_ref().is_some_and(|b| b.event == Some(ev));
        let lt = pad.held(action::BLADE_MODE);
        let energy = self.energy.total();
        let rate = self.slow.world_rate();
        let Some(j) = self.zangeki_jump.as_mut() else { return false };
        if !in_event {
            // Raiden left the event (Zandatsu, a hit): the event's execute no
            // longer runs.
            self.zangeki_jump = None;
            self.pinned = false;
            if ev == super::zangeki_vault::EVENT {
                // *inferred*: the event's placement turned him; its own end
                // levels him (the other exits were not traced).
                self.level_rotation();
                self.set_up(Vec3::Y);
            }
            return false;
        }
        let stance = std::mem::take(&mut j.stance_due);
        let motion = j.motion.clone();
        if ev == EVENT {
            j.et.action4_tick(&motion, rate, in_event, lt, energy);
        } else {
            j.et.action9_tick(&motion, in_event, lt);
        }
        if !j.et.end {
            if ev == EVENT {
                // `+0x1F0` = `Et000d`'s position (the frames without Zandatsu).
                j.keep_pos = j.et.pos;
            } else {
                self.zangeki_vault_frame();
            }
            if stance {
                // `ZangekiIdle`'s enter (`0x00BE3E60` → `0x00BD6370`): in kind
                // 8 with a target (`0x00BBC850`) the air stance `0x13E`,
                // blend 0 (*inferred*: one frame after the event's enter).
                self.play_id_fade(blade::anim::AIR_IDLE, 0.0);
            }
            return false;
        }
        if ev == EVENT {
            self.end_zangeki_jump(pad, cam_yaw, out);
        } else {
            self.end_zangeki_vault(pad, cam_yaw, out);
        }
        true
    }

    /// Original: 0x00BF9C40 (the end)
    ///
    /// `Et000d`'s `+0x87C`: Raiden faces `+0x1C0` and stands at `+0x1F0`,
    /// the proxy 0.1 m above it; the slow stops (`0x00B7AA80`); Blade Mode
    /// is left with the fall (`0x00D82510(0xB, 100)`, `+0x32C` = 1; the
    /// Blade Mode exit fades EST `0x5F` over 10 frames as in
    /// `end_event_blade`); EST `0xE` stops (`0x00A8CA50(0xE, 1, 0)`); `+0x200` = 1, `DAT_01BEA060 &=
    /// ~8`.
    fn end_zangeki_jump(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        let Some(j) = self.zangeki_jump.take() else { return };
        self.pinned = false;
        self.yaw = j.keep_yaw;
        self.body.pos = j.keep_pos + Vec3::Y * END_LIFT;
        self.body.vel_y = 0.0;
        self.body.grounded = false;
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0, ctl: None });
        self.fx_stops.push(FxStop { est: END_FX_STOP, fade: 1.0, delay: 0.0, ctl: None });
        // `0x00BF9C40`'s end: `Et0006`'s effect size back to 1.
        self.et0006.set_size_scale(1.0);
        self.blade = None;
        self.player.angle_pose = None;
        self.player.rings.clear();
        out.sounds.extend(self.bgm_exit());
        self.air.vel = Vec3::ZERO;
        info!("Zangeki jump ends at {:?}", self.body.pos);
        self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
    }
}
