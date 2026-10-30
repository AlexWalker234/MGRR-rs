//! The vault's Zangeki: event QTE 9 (`ZangekiEventQte`, enter `0x00BCDBC0`
//! case 9, set-up `0x00BB39D0`, execute `0x00BFA4F0`) with `Et000d` in
//! action 9 (`player::et000d`, its `6062`). The event's state is the
//! Zangeki jump's (`zangeki_jump::ZangekiJump`, `event` 9).
//!
//! The trigger is the free-run input `0x00C07A90` while Raiden plays the
//! MiddleOverJump down unit `0xAB` (`6062`; MiddleOverJump `0x17` and
//! AvoidMiddleOverJump `6` both play it): Blade Mode held (`+0xCF8 &
//! +0xE50`) in the unit's `Flag0` bit-23 window (frames 2..17), not
//! `0x00BC32B0`, not `0x00BDA140`, a slow running (`0x00416DB0`: `+0x341C` >
//! 0) and not `0x00416D50(0)`. Then `0x00B7DF20(0x52A, "6062")` puts
//! `Et000d` at Raiden (his yaw) with action 9 and resets the slow (`+0x341C`
//! = 5, the four rates 1, `DAT_01DC08D4` / `+0x3458` = 0: the motion is not
//! `7500`), and `0x00B89C20(0, 0, 9, .., 0, 30, 30)` asks for the event.
//!
//! The same branch of `0x00C07A90` starts a chance slow when the avoided
//! enemy (context `+0x90`, set by the ninja run's search `0x00BDD4E0` that
//! requests AvoidMiddleOverJump) has object id `0x20140` and accepts message
//! 0x24, at `Flag1` bit 0 of the unit: `pl0010_6062` has no `Flag1` bits,
//! so that slow never starts in R-00, and event 9 needs a slow started by
//! something else.
//!
//! The placement is `0x00BCF3E0` (`player::event_aim`, RAY's arm event's)
//! on `Et000d`'s moving bone 0.
//!
//! Not ported: context `+0x378` = 0, `0x00E36AC0(0, 0)`, `_DAT_01BEA9A0`,
//! the prompt `0x00C5BBB0(2)`, the proxy's layers (`0x1F`, 6),
//! AvoidMiddleOverJump
//! (`avoid_vault.rs`) reaches `0xAB` as MiddleOverJump does.

use super::*;
use crate::player::et000d::Et000d;
use crate::player::event_aim::EventAim;

/// The event (`+0x3DF0`).
pub const EVENT: u32 = 9;
/// `0x00B7DF20(0x52A, "6062")`: `+0x10A8`, the unit `0x00BC14E0` plays after
/// the event (`6066`).
pub const AFTER_UNIT: i16 = 0x52A;
/// `0x00A8C760(0x17)`: the window of `0xAB` (`Flag0` bit 23).
const WINDOW: u32 = 1 << 23;
/// `0x00B7DF20`'s slow reset for a motion other than `7500`: `+0x341C`.
const RESET_TIMER: f32 = 5.0;
/// The enter's chance slow (`0x00B85350(180, +0x4068, +0x406C, 1, 0, 0.1)`).
const SLOW_FRAMES: f32 = 180.0;
const SLOW_EASE: f32 = 0.1;
/// `0x00B89C20(.., 30, 30, 0)`: the context's `+0x104` / `+0x108`, the aim's
/// limits in degrees.
const AIM_LIMITS: (f32, f32) = (30.0, 30.0);

impl Controller {
    /// Original: 0x00C07A90 (the `0xAB` branch), 0x00416DB0
    ///
    /// Event 9's gate (see the module notes); the energy and prologue tests
    /// are the Zangeki jump's.
    pub(super) fn zangeki_vault_allowed(&self, pad: &PadState) -> bool {
        pad.held(action::BLADE_MODE) && self.player.flags().0 & WINDOW != 0 && self.slow.timer > 0.0 && self.zangeki_jump_allowed()
    }

    /// Original: 0x00B7DF20, 0x00B89C20, 0x00BCDBC0 (case 9), 0x00BB39D0
    ///
    /// * `0x00B7DF20`: `Et000d` at Raiden's position and yaw, action 9; the
    ///   slow reset (timer 5, rates 1, the 斬 display off).
    /// * `0x00B89C20(0, 0, 9, ..)` -> action 0x46, kind 8, `ZangekiEventQte`.
    /// * The enter, case 9: the chance slow `0x00B85350(180, +0x4068,
    ///   +0x406C, 1, 0, 0.1)` (the strong rates, the chance flag on, no 斬
    ///   display), its timer kept (`0x00BBC2A0`), `+0xDC` = 1 (the stance
    ///   `ZangekiIdle`); no unit, no Blade Mode slow (`0x00BBC0E0`), no
    ///   `Et0006` size.
    /// * The set-up `0x00BB39D0`: `Et000d` the target (context `+0x534`),
    ///   the proxy's gravity off (`0x008E0B70(0)`); no BGM (event 8's
    ///   `0x00BCF000` plays one; the port's Blade Mode enter BGM is dropped).
    ///
    /// Returns false (nothing starts) without `Et000d`'s motion.
    pub(super) fn start_zangeki_vault(&mut self, out: &mut TickOut) -> bool {
        let Some(motion) = self.et000d_vault.clone() else {
            warn!("vault Zangeki: et000d_6062 not loaded");
            return false;
        };
        let et = Et000d::start_action9(self.body.pos, self.yaw);
        let yaw = self.yaw;
        // Action 0x46 (`0x00B89C20`), then `Zangeki` (0x44).
        self.set(Act::Blade);
        self.zangeki_enter(yaw, out);
        out.sounds.retain(|(_, s)| s != "bgm_Zangeki_Enter");
        self.bgm_kind = 5;
        self.yaw = yaw;
        // `0x00B7DF20`'s reset, then the enter's slow.
        self.slow.timer = RESET_TIMER;
        self.slow.target_world = 1.0;
        self.slow.target_player = 1.0;
        self.slow.world = 1.0;
        self.slow.player = 1.0;
        self.slow.zan_disp = false;
        let (player, world) = self.blade_params.rates[1];
        self.slow.start(SLOW_FRAMES, player, world, true, SLOW_EASE);
        let held = self.slow.timer;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.event = Some(EVENT);
            b.phase = Phase::Idle;
            b.stroke_cuts = 0;
            b.cut_count = 0;
        }
        self.pinned = true;
        self.body.vel_y = 0.0;
        self.air.vel = Vec3::ZERO;
        info!("vault Zangeki: Et000d at {:?}", et.pos);
        // The enter zeroes the state's angles `+0x60` / `+0x64`.
        let aim = EventAim::new(et.pos, yaw);
        // `0x00B7DF20(0x52A, ..)`: `+0x10A8` = the after-unit (`6066`).
        self.unit_10a8 = AFTER_UNIT;
        self.zangeki_jump = Some(ZangekiJump { event: EVENT, keep_pos: et.pos, keep_yaw: yaw, et, motion, stance_due: true, held_slow: held, aim, drift_count: 0.0 });
        true
    }

    /// Original: 0x00BFA4F0 (while `Et000d` runs), 0x00BBC310
    ///
    /// The execute's first part each frame: the slow's timer held at its
    /// start value (`0x00BBC310`, while one runs). The energy drain
    /// `0x00BF24F0` and `Et0006`'s placement `0x00BBB050` are Blade Mode's
    /// (`blade_pre`), which also runs [`Self::zangeki_vault_aim`].
    pub(super) fn zangeki_vault_frame(&mut self) {
        let Some(j) = self.zangeki_jump.as_ref() else { return };
        if self.slow.timer > 0.0 {
            self.slow.timer = j.held_slow;
        }
    }

    /// Original: 0x00BFA4F0 (aim), 0x00BCF3E0, 0x00B8BB40
    ///
    /// `0x00BCF3E0(1, 1, 30, 30)` as for RAY's arm (`player::event_aim`:
    /// the aim stick turns `+0x60` / `+0x64`, held within 30° each), but
    /// around `Et000d`'s bone 0 (`0x00A12210(0)`), which `6062` moves and
    /// turns: Raiden swings 1.5 m around the point 1.5 m up the bone, his up
    /// toward it, facing the bone's forward turned by `+0x60`; at rest he is
    /// on the bone in its frame, upside down by the motion's end. Also
    /// `vtable +0x220(2.0)` (2 frames of invincibility); the aim pitch
    /// `+0x374` = 0 (`0x00B8BB40(0)`) is `blade_pre`'s.
    /// DEVIATION: the exe writes the look-at frame as Euler angles
    /// (`+0x90..+0x98`); the port carries it as the up vector and the yaw
    /// about it (as `event_arm_frame`).
    pub(super) fn zangeki_vault_aim(&mut self, stick: Vec2) {
        let Some(j) = self.zangeki_jump.as_mut() else { return };
        j.aim.steer(stick, AIM_LIMITS);
        let (bone, frame) = j.et.bone0_world(&j.motion);
        let (pos, up, dir) = j.aim.place_on(bone, frame);
        self.body.pos = pos;
        self.body.vel_y = 0.0;
        self.set_up(up);
        let f = Quat::from_rotation_arc(Vec3::Y, self.up).inverse() * dir;
        self.yaw = f.x.atan2(f.z);
        self.roll = 0.0;
        self.invincible = 2.0;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = self.yaw;
        }
    }

    /// Original: 0x00BFA4F0 (the end)
    ///
    /// `Et000d`'s `+0x87C`: context `+0x500` = 0; Raiden's rotation set to
    /// (0, its y, 0), the y being what the placement's Euler split left
    /// (`asin(-x.z)` of his frame: the yaw when it is within ±90°, else
    /// π − yaw); the slow stops (`0x00B7AA80`); the proxy's gravity back
    /// (`0x008E0B70(1)`); Blade Mode left with the fall (`0x00D82510(0xB,
    /// 100)`, context `+0x32C` = 1; the Blade Mode exit fades EST `0x5F`
    /// over 10 frames as in `end_event_blade`); the R3 camera reset
    /// (`0x00DA0D70`).
    pub(super) fn end_zangeki_vault(&mut self, pad: &PadState, cam_yaw: f32, out: &mut TickOut) {
        if self.zangeki_jump.take().is_none() {
            return;
        }
        self.pinned = false;
        let x = self.body_rotation() * Vec3::X;
        self.yaw = (-x.z).clamp(-1.0, 1.0).asin();
        self.level_rotation();
        self.set_up(Vec3::Y);
        self.body.vel_y = 0.0;
        self.body.grounded = false;
        if self.slow.end() {
            out.sounds.push((0.0, "core_se_btl_slow_out".into()));
        }
        self.fx_stops.push(FxStop { est: 0x5F, fade: 10.0, delay: 0.0, ctl: None });
        self.blade = None;
        self.player.angle_pose = None;
        self.player.rings.clear();
        out.sounds.extend(self.bgm_exit());
        out.camera_reset = true;
        // `Et0006 +0x8D0` is not cleared here (event 0x24's end does).
        self.air.vel = Vec3::ZERO;
        info!("vault Zangeki ends at {:?}", self.body.pos);
        self.event_qte_return(pad, cam_yaw);
    }
}
