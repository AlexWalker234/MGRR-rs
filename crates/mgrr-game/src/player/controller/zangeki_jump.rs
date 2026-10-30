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
//! The execute's target drift (`0x00BF9C40`) is `drift_anchor` /
//! `drift_step` / `drift_on_screen`: the anchor goes out on
//! `TickOut::zangeki_pull`; the target's gates (`+0x330` set with its
//! `+0xCC` clear, `+0x4B0` not `0x20110`), the projection `0x00D9FA80` and
//! the move (the target's `vt+0x70`) are the caller's. The Zandatsu
//! branch's placement is `zangeki_jump_zandatsu_place`.
//!
//! Not ported: the reset of the drift counter `+0xCC` (no write found; it
//! starts at 0 with the jump), the Zandatsu branch's proxy (radius 1.9, its
//! teleport, layer 6), the
//! proxy layers (`0x20` / `0x1F` / 6), `0x00A92F90(0, 1)` → `0x00546E40`,
//! the camera reset `0x00DA0D70`, the prompt `0x00C5BBB0(0x2000)`.

use super::*;
use crate::player::et000d::{EtMotion, Et000d};

/// The event (`+0x3DF0`) and the return action (`+0x3DF4`).
pub const EVENT: u32 = 8;
/// The enter's unit (`0x00AA4080(0x2AB, 6, .., flag 0x10)`: `7503` from
/// frame 6).
pub const UNIT: u32 = 0x2AB;
/// `0x00B7DF20`'s first argument: `+0x10A8`, the unit `0x00BC14E0` plays
/// after the event (`7502`).
pub const AFTER_UNIT: i16 = 0x2AA;
/// `DAT_016A27E0`: the motion name the set-up compares (`0x00A95DF0(0)`).
pub const SETUP_PLACE_MOTION: &str = "60c0";
/// The set-up's `vtable +0x70` vector on the target.
pub const SETUP_PLACE_OFFSET: Vec3 = Vec3::new(0.0, -0.5, 0.0);

/// Original: 0x00BCF000 (the placement): when the motion `0x00A95DF0(0)`
/// names [`SETUP_PLACE_MOTION`], the target `+0x30` takes the x / z of the
/// object `0x00A81330` / `0x00A7C8A0` hands out, its own height kept
/// (`vtable +0x68` / `+0x6C`), then `vtable +0x70` with
/// [`SETUP_PLACE_OFFSET`]. Returns (position, `+0x70` vector).
/// *unresolved*: whose motion slot and which object (R-00's event 8 runs
/// `7500`, so the branch is not taken there and the port does not call it).
pub fn setup_place(motion: &str, from: Vec3, target: Vec3) -> Option<(Vec3, Vec3)> {
    (motion == SETUP_PLACE_MOTION).then(|| (Vec3::new(from.x, target.y, from.z), SETUP_PLACE_OFFSET))
}
const UNIT_START: f32 = 6.0;
/// The end puts the proxy this far above the kept position.
const END_LIFT: f32 = 0.1;
/// `0x00A8CA50(0xE, 1, 0)`: EST `0xE` faded out over 1 frame.
const END_FX_STOP: u32 = 0xE;
/// The drift's anchor: this far up and (less the count's share) forward of
/// `Et000d`, and the share of the gap moved per frame.
const DRIFT_UP: f32 = 1.5;
const DRIFT_FORWARD: f32 = 1.5;
const DRIFT_FORWARD_PER_COUNT: f32 = 0.005;
#[allow(dead_code)]
const DRIFT_RATE: f32 = 0.01;
/// Raiden's bone whose x / z the Zandatsu branch takes (`0x00A12210(5)`).
const ZANDATSU_BONE: i16 = 5;

/// Original: 0x00BF9C40 (the drift's anchor)
///
/// `Et000d`'s root matrix (`0x00A12210(-1)`): its translation plus 1.5 times
/// its up and `1.5 - 0.005 * count` times its forward, both from the
/// matrix's angles rebuilt in order 5 (`0x00DDC1D0`).
pub fn drift_anchor(pos: Vec3, yaw: f32, count: f32) -> Vec3 {
    use crate::camera_core::{euler5, transform_normal};
    let m = euler5(Vec3::new(0.0, yaw, 0.0));
    let up = transform_normal(Vec3::Y, &m);
    let fwd = transform_normal(Vec3::Z, &m);
    pos + up * DRIFT_UP + fwd * (DRIFT_FORWARD - count * DRIFT_FORWARD_PER_COUNT)
}

/// Original: 0x00BF9C40 (the drift's move)
///
/// The target's move this frame (its `vt+0x70`): 1 % of the way from its
/// position (`+0x40`) to the anchor.
#[allow(dead_code)] // the caller's, wired in when combat moves the lock target
pub fn drift_step(anchor: Vec3, target: Vec3) -> Vec3 {
    (anchor - target) * DRIFT_RATE
}

/// Original: 0x00BF9C40 (the drift's screen test)
///
/// The target's projection (`0x00D9FA80`: x, y, _, w) is in front (w > 1)
/// and strictly inside the `width` x `height` screen (`0x00F98A90` /
/// `0x00F98AA0`, as centre ± half size).
#[allow(dead_code)] // the caller's, wired in when combat projects the lock target
pub fn drift_on_screen(clip: Vec4, width: f32, height: f32) -> bool {
    clip.w > 1.0 && 0.0 < clip.x && clip.x < width && 0.0 < clip.y && clip.y < height
}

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
    /// `+0xCC`: the drift's frame count, +1 every running frame (its reset
    /// was not found; 0 at the start).
    pub drift_count: f32,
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
        // Action 0x46 (`0x00B89C20`), then `Zangeki` (0x44).
        self.set(Act::Blade);
        self.zangeki_enter(yaw, out);
        self.et0006.set_size_scale(0.65);
        self.yaw = yaw;
        if let Some(b) = self.blade.as_mut() {
            b.aim_yaw = yaw;
            b.event = Some(EVENT);
            // `0x00BCDBC0`: the slow by the event kind (Blade Mode's, or the
            // fixed `0x00B85350` ones of events 9 / 0x12 / 0x1E..0x20).
            let kind = crate::player::event_qte_state::enter_slow(crate::player::blade_states::event_kind_330(true, EVENT));
            crate::player::zangeki_writers::apply_enter_slow(kind, b, &self.blade_params, &mut self.slow, blade::event_qte::ENTER_EASE);
            b.phase = Phase::Idle;
            b.stroke_cuts = 0;
            b.cut_count = 0;
        }
        // `0x00BCDBC0` case 8: the context's event fields (`+0xDC` / `+0xE0`;
        // the child is `ZangekiIdle`, as set above).
        let _ = crate::player::event_qte_state::event_enter(&mut self.zctx, true, EVENT);
        // The exe's event QTE never enters `ZangekiReady` (its enter asks for
        // the child itself), so the Ready enter flags `zangeki_enter` set are
        // not there (`0x00BF1210` itself writes `+0x300` = 0).
        self.zctx.f2f8 = false;
        self.zctx.f300 = false;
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
        // `0x00B7DF20`: `+0x10A8` = the after-unit `0x2AA` (`7502`).
        self.unit_10a8 = AFTER_UNIT;
        self.zangeki_jump = Some(ZangekiJump { event: EVENT, keep_pos: et.pos, keep_yaw: yaw, et, motion, stance_due: true, held_slow: 0.0, aim, drift_count: 0.0 });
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
                // The drift's anchor (before the count's +1), then `+0x1F0` =
                // `Et000d`'s position (the frames without Zandatsu).
                out.zangeki_pull = Some(drift_anchor(j.et.pos, j.et.yaw, j.drift_count));
                j.drift_count += 1.0;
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

    /// Original: 0x00BF9C40 (the Zandatsu branch)
    ///
    /// When the Zandatsu request (`0x00BE6620(.., 100, 0, 0)`) starts in the
    /// jump (event 8): Raiden stands at his bone 5's x / z with his own
    /// height (`vt+0x6C`) and faces `+0x1C0` (`vt+0x88`); `+0x1C0` / `+0x1F0`
    /// are cleared with the jump. The slow's stop and the rest are
    /// `enter_zandatsu`'s.
    pub(super) fn zangeki_jump_zandatsu_place(&mut self) {
        let Some(keep_yaw) = self.zangeki_jump.as_ref().filter(|j| j.event == EVENT).map(|j| j.keep_yaw) else { return };
        if let Some(b) = self.model_bone(ZANDATSU_BONE) {
            let w = self.body.pos + Quat::from_rotation_y(self.yaw) * b;
            self.body.pos = Vec3::new(w.x, self.body.pos.y, w.z);
        }
        self.yaw = keep_yaw;
        self.zangeki_jump = None;
        self.pinned = false;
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
        self.event_qte_return(pad, cam_yaw);
    }
}

#[cfg(test)]
mod drift_tests {
    use super::*;

    #[test]
    fn drift_anchor_step_screen() {
        let p = Vec3::new(1.0, 2.0, 3.0);
        // Facing +Z: 1.5 up, 1.5 forward at count 0; 100 frames take 0.5 off.
        let a = drift_anchor(p, 0.0, 0.0);
        assert!((a - Vec3::new(1.0, 3.5, 4.5)).length() < 1e-5, "{a:?}");
        let a = drift_anchor(p, 0.0, 100.0);
        assert!((a - Vec3::new(1.0, 3.5, 4.0)).length() < 1e-5, "{a:?}");
        // The forward turns with the yaw (euler order 5).
        let fwd = crate::camera_core::transform_normal(Vec3::Z, &crate::camera_core::euler5(Vec3::new(0.0, 1.0, 0.0)));
        let a = drift_anchor(Vec3::ZERO, 1.0, 0.0);
        assert!((a - (Vec3::Y * 1.5 + fwd * 1.5)).length() < 1e-5);
        let s = drift_step(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO);
        assert!((s - Vec3::new(0.1, 0.0, 0.0)).length() < 1e-6);
        assert!(drift_on_screen(Vec4::new(640.0, 360.0, 0.0, 2.0), 1280.0, 720.0));
        assert!(!drift_on_screen(Vec4::new(640.0, 360.0, 0.0, 1.0), 1280.0, 720.0));
        assert!(!drift_on_screen(Vec4::new(0.0, 360.0, 0.0, 2.0), 1280.0, 720.0));
        assert!(!drift_on_screen(Vec4::new(640.0, 720.0, 0.0, 2.0), 1280.0, 720.0));
    }
}

#[cfg(test)]
mod setup_tests {
    use super::*;

    #[test]
    fn setup_place_by_motion() {
        assert_eq!(setup_place("7500", Vec3::ONE, Vec3::ZERO), None);
        assert_eq!(setup_place("60c0", Vec3::new(1.0, 2.0, 3.0), Vec3::new(0.0, 5.0, 0.0)), Some((Vec3::new(1.0, 5.0, 3.0), Vec3::new(0.0, -0.5, 0.0))));
    }
}
