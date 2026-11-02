//! The event QTE's return (`0x00B95140`) and its after-unit, `Pl0000` action
//! `0x49` (`0x00BC14E0`, handler table entry `0x00C055F8` → thunk
//! `0x00C050EF`).
//!
//! `0x00B7DF20` (the free-run Zangeki jump's and the vault Zangeki's start)
//! writes its unit argument to `+0x10A8` (`0x2AA` / `0x52A`); the event QTE
//! start `0x00B7DBE0` writes −1. When the event ends, action `0x46`'s input
//! (`0x00BC3FA0`, context `+0x32C` set) runs `0x00B95140`: with `+0x10A8` ≥ 1
//! it asks for action `0x49` (step 0) and keeps `+0x10A8`, else for the
//! return action `+0x3DF4` / step `+0x3DF8`.
//!
//! Action `0x49`: on step 0 the proxy's gravity goes off (`vtable +0x314` =
//! `0x00AC0C90`) and `+0x10A8` plays (`0x00AA4080(unit, 0, blend 0, 1.0,
//! 0x8000000, 0, speed 1.5)`), step 1; then each frame (the first one too)
//! once no motion slot plays or slot 0 has ended (`0x00E36060(0)`):
//! `+0x10A8` = −1, `vtable +0x388(0)` (`0x00B87BD0`: idle), the QTE exit
//! `0x00BA6810(1, event != 8)`, the camera calls `0x00DA8810(0)` and
//! `0x00DB3E80(0, 1, &DAT_01BEA1D0)`.
//!
//! The port enters the action on the event's last frame instead of the next
//! one (as its other event ends do). The two camera calls go through
//! `CamRequest::both(0, snap)`. Of the QTE exit `0x00BA6810` the cue is made;
//! its velocities and restores have no port state left at this point, and the
//! port keeps no `DAT_01BEA060` 0x2000000 bit. Step 1's engine calls are the motion player's own
//! per-frame work, which the port's player does in its tick: `0x00E26E90`
//! tests the motion node's valid bit (`+0x94` & 1; the engine's error print
//! otherwise), `0x00E22F10(0)` sets the player's play state `+4` = 1 (3 with
//! a non-zero argument), `0x00AA36F0` refreshes the object's motion-event
//! list `+0x774` (each entry's speed from `0x00E36970`, −1 without a node). The `+0x40B8` write of `0x00B95140` (return action 0xB with
//! `DAT_01BEA060 & 0x2000000`) only follows event types 0xD / 0xE
//! (`0x00B66210` / `0x00B660AD`), which R-00 never starts.

use super::*;

/// `0x00BC14E0`: the unit's playback speed (`0x00AA4080`'s last argument).
pub const SPEED: f32 = 1.5;

impl Controller {
    /// Original: 0x00B95140 (event QTE return)
    ///
    /// The branch on `+0x10A8`: above 0, action `0x49`. Otherwise the port's
    /// events keep their own exit (the fall), which R-00 does not reach:
    /// both events that end here set `+0x10A8` first.
    pub(super) fn event_qte_return(&mut self, pad: &PadState, cam_yaw: f32) {
        if self.unit_10a8 >= 1 {
            self.enter(Act::EventUnit, pad, cam_yaw);
        } else {
            self.enter(Act::Fall { ninja: false }, pad, cam_yaw);
        }
    }

    /// Original: 0x00BC14E0 (action 0x49, step 0)
    pub(super) fn event_unit_enter(&mut self) {
        self.body.vel_y = 0.0;
        self.play_id_fade(self.unit_10a8 as u32, 0.0);
    }

    /// Original: 0x00BC14E0 (action 0x49, step 1)
    pub(super) fn event_unit_frame(&mut self, pad: &PadState, cam_yaw: f32) {
        if event_unit_done(self.player.cur.is_none(), self.player.finished()) {
            self.unit_10a8 = -1;
            // `0x00DA8810(0)` and `0x00DB3E80(0, 1, &DAT_01BEA1D0)`.
            self.cam_req.both(0.0, true);
            // The QTE exit `0x00BA6810(1, ..)`: its cue. The rest has nothing
            // to act on in the port (`Controller::neutral_camera`).
            self.qte_out_cue = true;
            self.enter(Act::Idle, pad, cam_yaw);
        }
    }
}

/// `0x00BC14E0`'s end test: no motion slot playing (`+0xB8 + +0xC4 + +0xD0`
/// = 0) or slot 0 ended (`0x00E36060(0)`).
pub(crate) fn event_unit_done(no_slot: bool, slot0_ended: bool) -> bool {
    no_slot || slot0_ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_test_and_units() {
        assert!(!event_unit_done(false, false));
        assert!(event_unit_done(true, false));
        assert!(event_unit_done(false, true));
        assert_eq!(super::super::zangeki_jump::AFTER_UNIT, 0x2AA);
        assert_eq!(super::super::zangeki_vault::AFTER_UNIT, 0x52A);
        assert_eq!(exe_inputs::exe_of_act(Act::EventUnit), 0x49);
        assert_eq!(exe_inputs::act_of_exe(0x49, Act::Idle), Some(Act::EventUnit));
    }
}
