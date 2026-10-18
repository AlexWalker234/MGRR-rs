//! The soldier's side of the alert director's entries (`0x00A87EA0`, behind
//! `0x00A88530` / `0x00A885D0` / `0x00A88600`; `enemy/alert.rs`): the gate
//! `0x00B321D0`, the level-drop callbacks (`0x00B2BB20`, `0x00B491F0`,
//! `0x00B490E0`) and the actions they request (`post.rs`).

use super::{action, Caution, Soldier};
use crate::enemy::alert::Command;

/// What the gate `0x00B321D0` reads, as the soldier's state.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GateIn {
    /// `+0x4E4`: dying.
    pub dying: bool,
    /// `+0xDC8`: the hold / cut kind (`0x1E` lets a dying soldier through).
    pub cut_kind: u32,
    /// Motion flag 5 or 6, the guard bits `+0xDD4` 0x400 / 0x200 that
    /// `0x00B5F290` sets and `0x00B60310` clears each frame.
    pub guard_motion: bool,
    /// `+0x1744`: the limbless mode (exactly 1, legless, overrides the guard
    /// bits).
    pub limb_mode: i32,
    /// `+0x618`.
    pub action: u32,
    /// `+0x1B24`: vanishing.
    pub vanishing: bool,
    /// `0x00A85630`: the newest search entry's level.
    pub search_top: Option<u8>,
    /// Motion flag `0x1E` (`0x00A8C760`).
    pub flag_1e: bool,
    /// `+0x19B8`: `SetType` 8.
    pub no_body: bool,
    /// `DAT_01BEA060 & 0x2000000` (`0x00416910(6)`).
    pub event_hold: bool,
    /// `+0xDD8` bit 0x80000 (`SetFlag` 0x8000).
    pub flagged: bool,
    /// `+0xDD4` bit 0x4000: a drop action runs (`entry.rs`).
    pub drop_lock: bool,
}

/// `0x00B321D0` (vtable `+0x2D4`, the last gate of `0x00A87A80`): may the
/// caution level change now. A dying soldier is refused unless its hold kind
/// is `0x1E` (*inferred*: `+0xA48` and the model word `+0xCC`, read by
/// `0x00AC8A50`, are non-zero while it exists); refused while a guard bit is
/// up (unless `+0x1740` is 1), in the path follow `0x100005`, the give-up
/// `0xB000A`, vanishing, with the motion flag `0x1E`, with `SetType` 8, or
/// with the newest search entry at level 2. With the global event bit set only
/// `SetFlag` 0x8000 soldiers outside `0xB0008` / `0xA0020` pass.
///
/// `+0xDD4` 0x4000 is set by the drop actions (`entry.rs`: `drop_lock`).
/// *Not modelled* (nothing sets them here): 0x800 and `+0xDD8` 0x200000 (no writer in
/// the image); `+0xA50` is taken set (the body exists).
/// Original: 0x00B321D0
pub fn may_change(g: &GateIn) -> bool {
    if g.dying && g.cut_kind != 0x1E {
        return false;
    }
    if g.drop_lock {
        return false;
    }
    if g.guard_motion && g.limb_mode != 1 {
        return false;
    }
    if g.action == action::FOLLOW_PATH || g.action == action::GIVE_UP || g.vanishing {
        return false;
    }
    if g.search_top == Some(2) || g.flag_1e || g.no_body {
        return false;
    }
    if !g.event_hold {
        return true;
    }
    g.flagged && g.action != 0xB0008 && g.action != 0xA0020
}

/// What a drop callback asks the soldier to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Return {
    /// Keep the current action.
    Nothing,
    /// `0xB000A`.
    GiveUp,
    /// `0x21`.
    Hold,
    /// `0xC0007`.
    AreaHold,
    /// `0x20`.
    Sheathe,
    /// `7` toward the post.
    WalkPost,
}

/// What the callbacks read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DropIn {
    /// `+0x1744` = 1.
    pub legless: bool,
    /// `+0x618`.
    pub action: u32,
    /// `+0xFA4`.
    pub sheathed: bool,
    /// `+0xDD8` bit 0x80000 (`SetFlag` 0x8000).
    pub flagged: bool,
}

/// `+0xDD4` after the level-3 drop callback: bit 0x40 cleared, 0x20 set.
/// Original: 0x00B2BB20
#[allow(dead_code)] // tested pure port; caller (drop-3 callback) not wired yet
pub fn drop3_dd4_b2bb20(w_dd4: u32) -> u32 {
    (w_dd4 & !0x40) | 0x20
}

/// The request of the callback for the level dropped to: 3 `0x00B2BB20`
/// (none; `+0xDD4` via `drop3_dd4_b2bb20`), 2 `0x00B491F0` (legless -> give up; flagged -> `0xC0007`; else
/// `0x21`), 1 `0x00B490E0` (legless -> give up; not in action 8: not sheathed
/// -> sheathe `0x20`, else walk `7`). Not modelled: `+0xDDC` bit 0x2000 (a
/// partner holds it: none here) and the `+0x4A8` bit 0x100000 flag copy.
/// Original: 0x00B490E0
pub fn drop_return(level: u8, d: &DropIn) -> Return {
    match level {
        2 if d.legless => Return::GiveUp,
        2 if d.flagged => Return::AreaHold,
        2 => Return::Hold,
        1 if d.legless => Return::GiveUp,
        1 if d.action == 8 => Return::Nothing,
        1 if !d.sheathed => Return::Sheathe,
        1 => Return::WalkPost,
        _ => Return::Nothing,
    }
}

/// The head mark (`+0x824` / `+0x828`) the drop to a level sets: the drop to
/// level 1 (`0x00A87680`, unless the manager's bit 27 is up) clears it
/// (0, 120 frames); the other drops leave it.
/// Original: 0x00A87680
pub fn mark_after_drop(level: u8) -> Option<(i16, f32)> {
    (level == 1).then_some((0, 120.0))
}

impl Soldier {
    /// The gate's inputs from this soldier.
    fn gate_in(&self, event_hold: bool) -> GateIn {
        GateIn {
            dying: self.dying,
            cut_kind: self.cut_kind,
            guard_motion: self.flag(5) || self.flag(6),
            limb_mode: i32::from(self.limb.mode),
            action: self.action,
            vanishing: self.action == action::GIVE_UP, // `+0x1B24` is set by the give-up's start `0x00B2F010`
            search_top: self.caution_mgr.search.top(),
            flag_1e: self.flag(0x1E),
            no_body: self.set_type == 8,
            event_hold,
            flagged: self.set_flag & 0x8000 != 0,
            drop_lock: self.drop_lock,
        }
    }

    /// `0x00B321D0`: may the caution level change now (`event_hold` is the
    /// global bit `0x2000000`, which nothing here sets: pass false).
    /// Original: 0x00B321D0
    pub fn may_change_level(&self, event_hold: bool) -> bool {
        self.alive() && may_change(&self.gate_in(event_hold))
    }

    /// One director entry for this soldier (`0x00A88530` / `0x00A885D0` /
    /// `0x00A88600` -> `0x00A87EA0`): the new level (`0x00A85340`, meter
    /// cleared), the calm flags of the drop callbacks (`+0xDD4` 0x20 set, 0x40
    /// clear: `Caution::Normal`), the head mark reset of the drop to level 1
    /// (`0x00A87680`: `+0x824` = 0, `+0x828` = 120; the manager's bit 27 is
    /// clear) and the action the callback requests (`drop_return`). Returns
    /// whether the level changed.
    ///
    /// *Not ported*: the legless give-up's call `0x00AC48E0`, the request
    /// queue of `0x00B39F00` (a request during a reload waits), the manager's
    /// `+0x114` flag the drops to 1 and 2 clear, the dying owner's level 0.
    /// Original: 0x00A87EA0
    pub fn director_command(&mut self, cmd: Command, event_hold: bool) -> bool {
        let Some(target) = cmd.drop_target(self.caution_mgr.level) else { return false };
        if !self.may_change_level(event_hold) {
            return false;
        }
        self.caution_mgr.set_level(target);
        self.caution = Caution::Normal;
        if let Some((m, frames)) = mark_after_drop(target) {
            self.mark = m;
            self.mark_frames = frames;
        }
        let d = DropIn { legless: self.limb.mode == 1, action: self.action, sheathed: self.sheathed, flagged: self.set_flag & 0x8000 != 0 };
        match drop_return(target, &d) {
            Return::Nothing => {}
            Return::GiveUp => {
                // `0x00AC48E0` (the game work's retreat counter) first.
                self.retreat_pending = true;
                self.request(action::GIVE_UP);
            }
            Return::Hold => self.request(action::HOLD_LOST),
            Return::AreaHold => self.request(action::AREA_HOLD),
            Return::Sheathe => self.request(action::SHEATHE),
            Return::WalkPost => {
                self.walk_to = self.post;
                self.request(action::WALK_POST);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calm() -> GateIn {
        GateIn { action: action::COMBAT_WAIT, ..Default::default() }
    }

    #[test]
    fn gate_passes_a_plain_soldier() {
        assert!(may_change(&calm()));
    }

    #[test]
    fn gate_refuses_dying_unless_hold_kind_1e() {
        assert!(!may_change(&GateIn { dying: true, ..calm() }));
        assert!(may_change(&GateIn { dying: true, cut_kind: 0x1E, ..calm() }));
    }

    #[test]
    fn gate_guard_bits_and_the_single_block() {
        assert!(!may_change(&GateIn { guard_motion: true, ..calm() }));
        assert!(may_change(&GateIn { guard_motion: true, limb_mode: 1, ..calm() }));
        assert!(!may_change(&GateIn { guard_motion: true, limb_mode: 2, ..calm() }));
    }

    #[test]
    fn gate_refuses_path_follow_giveup_vanish_flag_search_and_type_8() {
        assert!(!may_change(&GateIn { action: action::FOLLOW_PATH, ..calm() }));
        assert!(!may_change(&GateIn { action: 0xB000A, ..calm() }));
        assert!(!may_change(&GateIn { vanishing: true, ..calm() }));
        assert!(!may_change(&GateIn { flag_1e: true, ..calm() }));
        assert!(!may_change(&GateIn { no_body: true, ..calm() }));
        assert!(!may_change(&GateIn { search_top: Some(2), ..calm() }));
        assert!(may_change(&GateIn { search_top: Some(3), ..calm() }));
    }

    #[test]
    fn gate_event_bit_lets_only_flagged_soldiers_through() {
        assert!(!may_change(&GateIn { event_hold: true, ..calm() }));
        assert!(may_change(&GateIn { event_hold: true, flagged: true, ..calm() }));
        assert!(!may_change(&GateIn { event_hold: true, flagged: true, action: 0xB0008, ..calm() }));
        assert!(!may_change(&GateIn { event_hold: true, flagged: true, action: 0xA0020, ..calm() }));
    }

    #[test]
    fn head_mark_resets_on_the_drop_to_level_one_only() {
        assert_eq!(mark_after_drop(1), Some((0, 120.0)));
        assert_eq!(mark_after_drop(2), None);
        assert_eq!(mark_after_drop(3), None);
    }

    #[test]
    fn drop_callbacks_request_the_return_actions() {
        let d = DropIn { action: action::COMBAT_WAIT, ..Default::default() };
        assert_eq!(drop_return(3, &d), Return::Nothing);
        assert_eq!(drop_return(2, &d), Return::Hold);
        assert_eq!(drop_return(2, &DropIn { flagged: true, ..d }), Return::AreaHold);
        assert_eq!(drop_return(2, &DropIn { legless: true, flagged: true, ..d }), Return::GiveUp);
        assert_eq!(drop_return(1, &d), Return::Sheathe);
        assert_eq!(drop_return(1, &DropIn { sheathed: true, ..d }), Return::WalkPost);
        assert_eq!(drop_return(1, &DropIn { action: 8, ..d }), Return::Nothing);
        assert_eq!(drop_return(1, &DropIn { legless: true, ..d }), Return::GiveUp);
    }
}
