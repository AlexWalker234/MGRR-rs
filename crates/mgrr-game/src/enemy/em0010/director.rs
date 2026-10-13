//! The soldier's side of the alert director's entries (`0x00A87EA0`, behind
//! `0x00A88530` / `0x00A885D0` / `0x00A88600`; `enemy/alert.rs`).

use super::{action, Caution, Soldier};
use crate::enemy::alert::Command;

impl Soldier {
    /// `0x00B321D0` (vtable `+0x2D4`, the last gate of `0x00A87A80`): may the
    /// caution level change now. Modelled: alive, not in the turning slash
    /// (`0x100005`), no guard bit of the motion (`+0xDD4` 0x200 / 0x400, flags
    /// 5 / 6), and the newest search entry (`0x00A85630`) is not level 2.
    /// *Inferred / not modelled*: `+0xDD4` 0x4000 and 0x800, `+0xDD8`
    /// 0x200000, the action stack's `0x1E` (`0x00A8C760`), `+0x19B8`,
    /// `+0xA50`, and the global bit 6 of `DAT_01BEA060` (taken clear).
    /// Original: 0x00B321D0
    pub fn may_change_level(&self) -> bool {
        self.alive() && self.action != action::TURN_SLASH && !(self.flag(5) || self.flag(6)) && self.caution_mgr.search.top() != Some(2)
    }

    /// One director entry for this soldier (`0x00A88530` / `0x00A885D0` /
    /// `0x00A88600` -> `0x00A87EA0`): the new level (`0x00A85340`, meter
    /// cleared) and the calm flags of the drop callbacks (`+0xDD4` 0x20 set,
    /// 0x40 clear: `0x00B2BB20`, `0x00B491F0`, `0x00B490E0`), which is our
    /// `Caution::Normal`. Returns whether the level changed.
    ///
    /// *Not ported*: the actions those callbacks request (`0x20` / `7` /
    /// `0xB000A` for level 1, `0x21` / `0xC0007` for level 2: the return to
    /// the post, not traced) and the head mark reset (`+0x824` = 0, 120
    /// frames, level 1 only); the soldier keeps its current action.
    /// Original: 0x00A87EA0
    pub fn director_command(&mut self, cmd: Command) -> bool {
        let Some(target) = cmd.drop_target(self.caution_mgr.level) else { return false };
        if !self.may_change_level() {
            return false;
        }
        self.caution_mgr.set_level(target);
        self.caution = Caution::Normal;
        true
    }
}
