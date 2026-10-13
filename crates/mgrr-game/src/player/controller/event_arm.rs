//! RAY's left-arm event QTE, event `0x24`'s execute (`0x00BFDBD0`), run by
//! `ZangekiEventQte` (0x34) every frame while its target `Et000d` has not
//! set `+0x87C`:
//! * `_DAT_01BEA9A0` = 1 (not read by the port), the character proxy
//!   teleported to Raiden (`0x008E4580(pos, 1)`; the port's body is the
//!   proxy, held by `pinned`);
//! * the motion player's sound node weight / speed 0 (`0x00E36AC0(0, 0)`,
//!   when `0x00E26E90` has one): *not ported*;
//! * the aim and Raiden's placement (`0x00BCF3E0(1, 1, 30, 30)`,
//!   `player::event_aim`);
//! * the frame count `+0xCC` += 1 (not read here), invincibility 2 frames
//!   (`vtable +0x220(2.0)`), the Zandatsu check `0x00BE6620(…, 100)` and
//!   the drain `0x00BF24F0(1.0)` (`blade_pre` / `blade_post` as for every
//!   Blade Mode), the aim pitch 0 (`0x00B8BB40(0)`);
//! * the context's `+0x378` = 0 (not read by the port);
//! * `Et0006`'s placement `0x00BBB050` while the context's `+0x2F4` is 0
//!   (`blade_pre`, after the placement, as for every Blade Mode);
//! * the sword's reach 5 m on `+0x38C` / `+0x390` (`0x005EDC60(5.0)`;
//!   `CUTTER_REACH_WIDE` in `blade_post`).
//!
//! The end (once `+0x87C` is set; `end_event_blade`): the context's `+0x500`
//! = 0, `_DAT_01BEA9A0` = 0, Raiden's rotation set to `Et000d`'s (0, yaw, 0)
//! at his own position (`vtable +0x7C`), the proxy on again (`0x008E6D00`),
//! layer 6 (`0x008E5C50(6)`), its `+0x1C0` = 1 (`0x008E0B70(1)`), the slow
//! off (`0x00B7AA80`, `0x00B85350(0, 1, 1, 0, 0, 0.1)`), Fall (`0x00D82510(0xB,
//! 100)`), the context's `+0x32C` = 1, the camera blend 0 (`0x00DA8810(0)`)
//! and shake off (`0x00DB3E80(0, 1, …)`; `cam_req`), `Et0006 +0x8D0` = 0, the R3 camera reset (`0x00DA0D70`) and the prompt
//! global `DAT_01D61384` = −1.
//!
//! The set-up (`0x00BB4A90`): the target = `Et000d` (`0x01D61AB8`), the
//! proxy cleared (`0x008E3C10`), sub-layer 0x1F (`0x008E5C50(0x1F)`; a
//! collision layer, not a camera mode), its `+0x1C0` = 0 (`0x008E0B70(0)`),
//! the state's `+0x1B4` = Raiden's yaw; in the prologue with `0x009C4BF0()`
//! < 3 the prompt globals `DAT_01D61384` = 0x10, `+4` = 0, `+8` = 1. The
//! port holds Raiden through `pinned` (`boss::arm_window`).

use super::*;
use crate::player::event_aim::{self, EventAim};

impl Controller {
    /// The event's aim stick turned into Raiden's placement.
    /// DEVIATION: the exe writes the rotation `+0x90..+0x98` (Euler, the
    /// look-at frame's); the port carries the same frame as the up vector
    /// (`up`) and the yaw about it (`body_rotation`).
    /// Original: 0x00BFDBD0 (event 0x24 execute, per frame), 0x00BCF3E0
    pub(super) fn event_arm_frame(&mut self, stick: Vec2) {
        let Some(a) = self.event_aim.as_mut() else { return };
        a.steer(stick, event_aim::ARM_LIMITS);
        let (pos, up, dir) = a.place();
        self.body.pos = pos;
        self.body.vel_y = 0.0;
        self.set_up(up);
        let f = Quat::from_rotation_arc(Vec3::Y, self.up).inverse() * dir;
        self.yaw = f.x.atan2(f.z);
        self.roll = 0.0;
        // `vtable +0x220(2.0)`.
        self.invincible = 2.0;
    }

    /// `Et000d`'s placement for the event (`0x00B7DBE0`: Raiden's position,
    /// rotation (0, his yaw, 0)), the target's bone 0 of `0x00BCF3E0`.
    pub(super) fn event_arm_start(&mut self, event: u32) {
        self.event_aim = (event == crate::player::blade::event_qte::ARM).then(|| EventAim::new(self.body.pos, self.yaw));
    }

    /// The end's placement and camera (see the module notes).
    /// Original: 0x00BFDBD0 (event 0x24 execute, the end)
    pub(super) fn event_arm_end(&mut self) {
        if let Some(a) = self.event_aim.take() {
            self.set_up(Vec3::Y);
            self.yaw = a.base_yaw;
            self.roll = 0.0;
            self.camera_reset_due = true;
            // `Et0006 +0x8D0` = 0.
            self.et0006.on = false;
        }
    }
}
