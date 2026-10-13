//! AR Mode: Raiden's side (the press `+0x53E8`, the allowance `+0x53EC`,
//! the glow sphere `+0x39E8..`) and the game work's toggle (`0x00C2C1B0`,
//! `DAT_01BEA090` bit `0x40`). See `docs/ar_mode.md`.
//!
//! * The pad update (`Pl0000` slot 240 `0x00B93790`) clears the press
//!   every frame; unless `DAT_01BEA060 & 0x68000000`, Raiden's `vtable
//!   +0x354` / `+0x1FC` or flag 6 (`DAT_01BEA060` bit `0x2000000`), it
//!   flips it on a D-pad up press (`+0xCFC` bit 8) when the last frame's
//!   action input allowed AR (`+0x53EC`), and flips it once more while AR
//!   is on without that allowance (so AR turns off when an action that
//!   does not allow it runs). Then `+0x53EC` = 0.
//! * The allowance: `vtable +0x3F0` (`0x00AC0D80`, `+0x53EC` = 1), called
//!   by the inputs of the idle `0x00C0EB60`, walk `0x00C0ED60` (action 2,
//!   with its stops), run `0x00C0EEF0` (3, with its stops), jump
//!   `0x00BBF3B0` (4 / 5), fall `0x00BC02D0` (`0xB` / `0xD`), landing
//!   `0x00C0F180` (`0xC` / `0xE`), action 10 `0x00BC0180`, `0xF` / `0x10`
//!   `0x00C0F330`, `0x11` / `0x12` `0x00C0F520` and the codec walk
//!   `0x21`..`0x26` (`0x00B8C600` / `0x00B8C630` / `0x00B8C660` /
//!   `0x00B8C730` / `0x00B8C800`). The port maps the first six to its
//!   states; actions 10 / `0xF`..`0x12` and the codec walk have no port
//!   state.
//! * The toggle (`0x00C2C1B0`, from the game work's frame `0x00C2C580`):
//!   skipped whole in the prologue (`DAT_01BEA090` bit 31: R-00, so AR
//!   Mode never turns on there); otherwise a held gate clears the bit
//!   (and sets `DAT_01DC136C`), else the press flips it; a change calls
//!   the player's `+0x1E8` (glow start `0x00B7D9E0`) or `+0x1EC` (glow
//!   stop `0x00B7DA00`).
//!
//! Not modelled (the port has none of them): the toggle's gates
//! `DAT_01BEA060 & 0x4A000000`, flag 9 (`DAT_01BEA060` bit `0x400000`),
//! the UI manager's `+0x98` object `vtable +0x32C` (`0x00CAAD00`),
//! `DAT_01BEA094` bits `0x100000` / `0x100` / `0x8000000`, the event
//! registry `0x00EB4300(DAT_01BE8E4C)`, `DAT_01DC1364`, phase `0xEF1`,
//! `DAT_01DC1368`; the pad part's gates.

use super::*;
use crate::player::glow::Glow;

/// The ninja-run deflect's `cEspControler` (`+0x3730`, `0x00B7D1B0`).
pub const DEFLECT_CTL: u16 = 0x3730;
/// The duel arm's (`+0xC40`, `0x00C064C0`).
pub const DUEL_ARM_CTL: u16 = 0xC40;
/// The glow sphere's `cEspControler` (`+0x39F0`).
pub const GLOW_CTL: u16 = 0x39F0;
/// Its stop on the glow stop: `vtable +8(30, 0, 0)` (`0x009D4750`).
pub const GLOW_STOP_FADE: f32 = 30.0;

/// The game work's AR state (`DAT_01BEA090` bit `0x40` and the last value
/// it acted on, `+4` of the work).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArToggle {
    pub on: bool,
    pub last: bool,
}

impl ArToggle {
    /// One frame. `prologue` = `DAT_01BEA090` bit 31, `gated` = any of the
    /// toggle's gates (none modelled: false), `press` = the player's
    /// `+0x53E8`. Returns `Some(true)` for the glow start, `Some(false)` for
    /// its stop.
    /// Original: 0x00C2C1B0 (GameWork_arToggle)
    pub fn tick(&mut self, prologue: bool, gated: bool, press: bool) -> Option<bool> {
        if !prologue {
            if gated {
                self.on = false;
            } else if press {
                self.on = !self.on;
            }
        }
        if self.on == self.last {
            return None;
        }
        self.last = self.on;
        Some(self.on)
    }
}

impl Controller {
    /// The AR part of the pad update: the press of this frame (`+0x53E8`).
    /// Original: 0x00B93790 (the `+0x53E8` / `+0x53EC` part)
    pub(super) fn ar_pad(&mut self, pad: &PadState, ar_on: bool) {
        let allowed = std::mem::take(&mut self.ar_allowed);
        let mut press = false;
        if allowed && pad.pressed(crate::input::pad::DPAD_UP) {
            press = !press;
        }
        if ar_on && !allowed {
            press = !press;
        }
        self.ar_press = press;
    }

    /// `vtable +0x3F0` from the action inputs that allow AR Mode.
    /// Original: 0x00AC0D80 (Pl0000_allowAr)
    pub(super) fn ar_allow(&mut self) {
        if matches!(self.act, Act::Idle | Act::Walk | Act::Run | Act::Stop | Act::Jump | Act::Fall { .. } | Act::Land) {
            self.ar_allowed = true;
        }
    }

    /// The press the game work's toggle reads (`+0x53E8`).
    pub fn ar_press(&self) -> bool {
        self.ar_press
    }

    /// The toggle's change: `+0x1E8` (glow start) / `+0x1EC` (glow stop:
    /// phase 0 and the fader's `vtable +8(30, 0, 0)`).
    /// Original: 0x00B7D9E0, 0x00B7DA00 (Pl0000 glow start / stop)
    pub fn ar_changed(&mut self, on: bool) {
        if on {
            self.glow.start();
        } else {
            self.stop_ctl(GLOW_CTL, GLOW_STOP_FADE);
            self.glow.stop();
        }
    }

    /// The glow machine of the pre-update (`0x00BC3DC0`): effect 7 at
    /// Raiden in the fader `+0x39F0` (`0x00DFFB20`, `0x00A8C930`).
    pub(super) fn glow_tick(&mut self, frames: f32) {
        let in_blade = self.act == Act::Blade;
        if self.glow.tick(frames, in_blade).effect {
            self.effect_at_raiden_ctl(crate::player::glow::EFFECT, GLOW_CTL);
        }
    }

    /// The main update's duel arm (`0x00C064C0`, prologue only, unless
    /// `DAT_01BEA094 & 0x20000`): Sam's duel (`DAT_01BEA090` bit 0x10) on
    /// with `+0xCF0` clear → the `cut-L-arm` meshes shown (their `+0x38`
    /// bit 0 cleared), effect `0x1BD` in the controller `+0xC40`
    /// (`vtable +0x3E0`), `+0xCF0` = 1; off with `+0xCF0` set → the meshes
    /// hidden, `+0xC40` stopped over 1 frame, `+0xCF0` = 0 (both also
    /// `0x00B7B440`). The mesh switch is not drawn by the port.
    /// Original: 0x00C064C0 (the duel arm part)
    pub(super) fn duel_arm_tick(&mut self) {
        if !self.prologue {
            return;
        }
        if self.duel && !self.duel_arm {
            self.effect_at_raiden_ctl(0x1BD, DUEL_ARM_CTL);
            self.duel_arm = true;
        } else if !self.duel && self.duel_arm {
            self.stop_ctl(DUEL_ARM_CTL, 1.0);
            self.duel_arm = false;
        }
    }

    /// `+0xCF0`: the duel's `cut-L-arm` meshes are shown.
    pub fn duel_arm(&self) -> bool {
        self.duel_arm
    }

    /// The glow sphere (`+0x39E8..`).
    pub fn glow(&self) -> &Glow {
        &self.glow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_skipped_in_the_prologue() {
        let mut t = ArToggle::default();
        assert_eq!(t.tick(true, false, true), None);
        assert!(!t.on);
        assert_eq!(t.tick(false, false, true), Some(true));
        assert_eq!(t.tick(false, false, false), None);
        assert_eq!(t.tick(false, true, false), Some(false));
        assert!(!t.on);
    }
}
