//! Raiden's small state helpers at the end of the enemies' range
//! (`0x00B7C530..0x00B7FD70`, `docs/re/r00_level.md`): the life figures,
//! "can he take damage", the damage scale, the ground / air tests and the
//! choices the jump and fall states make. Pure functions over the fields
//! the exe reads, so the controller and the tests share them.

/// The life figures (`Pl0000 +0x870` life, `+0x874` base maximum, `+0x1E40`
/// life added per life-up item; the player manager's count, vt+0x98).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    /// `+0x870`.
    pub current: i32,
    /// `+0x874`.
    pub base_max: i32,
    /// `+0x1E40`.
    pub per_item: i32,
    /// The life-up items the player manager reports (`None`: no manager).
    pub items: Option<i32>,
    /// `DAT_01BEA090` bit 31 (the prologue): the items do not count.
    pub prologue: bool,
}

impl Life {
    /// Original: 0x00B7C980 (Raiden: maximum life)
    pub fn max(&self) -> i32 {
        match self.items {
            Some(n) if !self.prologue => n * self.per_item + self.base_max,
            _ => self.base_max,
        }
    }

    /// Original: 0x00B7C9C0 (Raiden: set life) -- stores the value, then
    /// clamps it to the maximum.
    pub fn set(&mut self, value: i32) {
        self.current = value;
        let m = self.max();
        if m <= self.current {
            self.current = m;
        }
    }

    /// Original: 0x00B7CA60 (Raiden: refill life) -- the maximum. (The exe
    /// first calls the player manager's refill, vt+0x88: not ported, its
    /// effect is the manager's own state.)
    pub fn refill(&mut self) {
        self.current = self.max();
    }

    /// Original: 0x00B7CB80 (Raiden: life below 10 %)
    pub fn below_tenth(&self) -> bool {
        (self.max() as f32) * 0.1 > self.current as f32
    }

    /// Original: 0x00B7CC20 (Raiden: life below 30 %)
    pub fn below_third(&self) -> bool {
        (self.max() as f32) * 0.3 > self.current as f32
    }
}

/// The quick-item gate's inputs (`0x00BE7F50`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct QuickItemInput {
    /// `DAT_01BEA060`: no item while any of [`QUICK_ITEM_BLOCK_060`] is set.
    pub flags_060: u32,
    /// `DAT_01BEA070`: no item while [`QUICK_ITEM_BLOCK_070`] is set.
    pub flags_070: u32,
    /// `0x00416D50(1)` non-zero.
    pub check_416d50: bool,
    /// `+0x4E4` non-zero.
    pub busy_4e4: bool,
    /// The item button (`+0xCFC & +0xE58`).
    pub pressed: bool,
    /// The item manager's selection (vt+0x78).
    pub selected: u32,
    /// The energy total (`0x00BDA020`).
    pub energy: f32,
    /// The energy capacity (`0x00BC2F00`).
    pub energy_capacity: f32,
}

/// `DAT_01BEA060` bits that block the quick item.
pub const QUICK_ITEM_BLOCK_060: u32 = 0x6A00_0000;
/// `DAT_01BEA070` bit that blocks the quick item.
pub const QUICK_ITEM_BLOCK_070: u32 = 0x20_0000;
/// The item that refills life.
pub const ITEM_LIFE: u32 = 1;
/// The item that refills energy.
pub const ITEM_ENERGY: u32 = 2;
/// The HUD message (vt+0x14) shown when the item was used.
#[allow(dead_code)] // tested pure port; R-00 has no item manager / item button yet
pub const HUD_ITEM_USED: u32 = 0xF;

/// Original: 0x00BE7F50 (Raiden: quick item) -- the item to use (the item
/// manager's `0x00B7C7B0`; the caller shows [`HUD_ITEM_USED`] when that
/// reports a use): the life item only below the maximum, the energy item only
/// below the capacity.
#[allow(dead_code)] // tested pure port; R-00 has no item manager / item button yet
pub fn quick_item(i: &QuickItemInput, life: &Life) -> Option<u32> {
    if i.flags_060 & QUICK_ITEM_BLOCK_060 != 0
        || i.flags_070 & QUICK_ITEM_BLOCK_070 != 0
        || i.check_416d50
        || i.busy_4e4
        || !i.pressed
    {
        return None;
    }
    match i.selected {
        ITEM_LIFE if life.current < life.max() => Some(ITEM_LIFE),
        ITEM_ENERGY if i.energy < i.energy_capacity => Some(ITEM_ENERGY),
        _ => None,
    }
}

/// Original: 0x00BE8060 (Raiden: life / energy set-up, the life half) --
/// `+0x874` = `base_max` (the value `0x00FDBC60` returns), and the life
/// starts at the maximum: plus the manager's items (vt+0x98) × `+0x1E40`
/// outside the prologue when there is a manager. The energy half is
/// `energy::setup`.
#[allow(dead_code)] // tested pure port; the controller keeps hit points (`hp` / `MAX_HP`), not `Life`
pub fn initial_life(base_max: i32, per_item: i32, items: Option<i32>, prologue: bool) -> Life {
    let mut l = Life { current: 0, base_max, per_item, items, prologue };
    l.current = l.max();
    l
}

/// The damage `0x00B7CE20` deals (vt+0x30C).
pub const KILL_DAMAGE: i32 = 30000;
/// The action `0x00B7CE20` starts (death).
pub const KILL_ACTION: u32 = 0xDA;

/// Original: 0x00B7CE20 (Pl0000 vt+0x38C: kill) -- the damage to deal and the
/// action to start; the hit points are then set to 0.
pub fn kill(current: &mut i32) -> (i32, u32) {
    *current = 0;
    (KILL_DAMAGE, KILL_ACTION)
}

/// Original: 0x00B7CDB0 (Pl0000 vt+0x348: can take damage) -- `mode` is
/// vt+0x32C, `slow_rate` the float at `+0x341C`, `flag_3184` the word at
/// `+0x3184`.
pub fn can_take_damage(mode: i32, slow_rate: f32, flag_3184: i32) -> bool {
    mode != 1 && slow_rate <= 0.0 && flag_3184 != 1
}

/// Original: 0x00B7F4E0 (Pl0000 vt+0x3B4: damage scale) -- `motion_flag_3b`
/// is the `+0x27A0` factor while motion flag 0x3B is set (`None`: it is not,
/// 1.0); `costume_col` the float at `+0x1CA0 + costume * 0x14`, `diff_col`
/// the float at `+0x1DF4 + (difficulty & 3) * 0x14`.
pub fn damage_scale(motion_flag_3b: Option<f32>, costume_col: f32, diff_col: f32) -> f32 {
    motion_flag_3b.unwrap_or(1.0) * costume_col * diff_col
}

/// The table offsets of [`damage_scale`]: the costume column and the
/// difficulty column (`DAT_01BEA010 & 3`), both with a stride of 0x14.
pub const DAMAGE_SCALE_COSTUME_BASE: u32 = 0x1CA0;
pub const DAMAGE_SCALE_DIFFICULTY_BASE: u32 = 0x1DF4;
pub const DAMAGE_SCALE_STRIDE: u32 = 0x14;

/// Original: 0x00B7E410 (Raiden: jump pressed) -- `record` is `+0x41E0`
/// (a ground record exists), `held` the pad word `+0xCFC`, `mask` `+0xE24`,
/// `fallback` the word at `+0x5084`.
pub fn jump_pressed(record: bool, held: u32, mask: u32, fallback: bool) -> bool {
    if !record && held & mask != 0 {
        true
    } else {
        fallback
    }
}

/// Original: 0x00B7E4F0 (Raiden: airborne) -- not grounded (the proxy,
/// `0x008E2740`) and either no ground record (`+0x41E0`) or the record's
/// distance (`+0x41E4`) at least the constant `kNeedHeightFreeFall`
/// (`+0x160` of the table at `+0x40D4`).
pub fn airborne(grounded: bool, ground_dist: Option<f32>, need_height: f32) -> bool {
    !grounded && ground_dist.map_or(true, |d| need_height <= d)
}

/// The distance under which a ground record counts as standing
/// (`0x00B7E530`).
pub const STAND_HEIGHT: f32 = 0.36;

/// Original: 0x00B7E530 (Raiden: on the ground)
pub fn on_ground(grounded: bool, ground_dist: Option<f32>) -> bool {
    ground_dist.map_or(false, |d| d <= STAND_HEIGHT) || grounded
}

/// The left stick's y (`+0xD0C`; the pad update `0x00B93790` copies the
/// sticks to `+0xD08` / `+0xD0C`), never below -1000. The tower actions
/// read it, not a vertical speed (`+0x894`): pulled back is positive.
fn stick_y(y: f32) -> f32 {
    y.max(-1000.0)
}

/// An action request: the action number and its sub-state (second argument
/// of `0x00A8CAF0`).
pub type ActionRequest = (u32, u32);

/// Original: 0x00B7FCB0 (input of action `0x38`, the tower brake) -- only
/// after step 2 (`step` = `+0x61C`): the jump button (pressed `+0xCFC` &
/// mask `+0xE18`) starts action `0x39` (the tower jump); with the stick's y
/// (`+0xD0C`) below 300 and more than 8 frames in the loop (`+0x92C`), `0x3A`
/// (the tower run).
pub fn air_dash_input(step: i32, pressed: u32, mask: u32, stick: f32, loop_frames: f32) -> Option<ActionRequest> {
    if step <= 2 {
        return None;
    }
    if pressed & mask != 0 {
        return Some((0x39, 0));
    }
    if stick_y(stick) < 300.0 && loop_frames > 8.0 {
        return Some((0x3A, 0));
    }
    None
}

/// Original: 0x00B7FD70 (input of action `0x3A`, the tower run) -- with the
/// jump button action `0x39`; without it, the stick's y above 400 (pulled
/// back) action `0x38` at sub-state 4 (the brake's stop unit).
pub fn fall_choice(pressed: u32, mask: u32, stick: f32) -> Option<ActionRequest> {
    if pressed & mask != 0 {
        Some((0x39, 0))
    } else if stick_y(stick) > 400.0 {
        Some((0x38, 4))
    } else {
        None
    }
}

/// Original: 0x00B7FD30 (input of action `0x39`, the tower jump) --
/// `ground_test` is vt+0x320 at 1/30 s (the landing test `0x00B86EA0`:
/// descending and the proxy standing or its sweep hitting); on landing
/// `+0x8A0` = 1 and action `0x38` at sub-state 2.
pub fn land_into_38(ground_test: bool) -> Option<ActionRequest> {
    ground_test.then_some((0x38, 2))
}

/// Original: 0x00B7C830 (Pl0000 vt+0x368: in the cut actions)
pub fn in_cut_actions(action: i32) -> bool {
    (0x8A..=0x93).contains(&action) && action != 0x8E
}

/// Original: 0x00B7D5B0 (Pl0000 vt+0x398: can be interrupted) -- false only
/// while the motion flags 0x3B, 0x3C, 0x40 and 0x41 are all set.
pub fn can_be_interrupted(flags_3b_3c_40_41: [bool; 4]) -> bool {
    !flags_3b_3c_40_41.iter().all(|&f| f)
}

/// Original: 0x00B7E1F0 (Pl0000 vt+0x330: in action 0x47)
pub fn in_action_47(action: i32) -> bool {
    action == 0x47
}

/// Original: 0x00B7E200 (Pl0000 vt+0x334: in action 0x7A)
pub fn in_action_7a(action: i32) -> bool {
    action == 0x7A
}

/// The player-manager flag masks tested by `0x00B7C530` (0x800), `0x00B7C550`
/// (0x200) and `0x00B7C570` (0x400) through its vt+0xAC.
pub const PLAYER_FLAG_800: u32 = 0x800;
pub const PLAYER_FLAG_200: u32 = 0x200;
pub const PLAYER_FLAG_400: u32 = 0x400;

/// Original: 0x00B7C530 / 0x00B7C550 / 0x00B7C570 -- a mask test on the
/// manager's flag word.
pub fn player_flag(flags: u32, mask: u32) -> bool {
    flags & mask != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn life(items: Option<i32>, prologue: bool) -> Life {
        Life { current: 500, base_max: 500, per_item: 100, items, prologue }
    }

    #[test]
    fn quick_item_gate() {
        let mut l = life(Some(0), false);
        let mut i = QuickItemInput { pressed: true, selected: ITEM_LIFE, energy: 960.0, energy_capacity: 960.0, ..Default::default() };
        assert_eq!(quick_item(&i, &l), None);
        l.current = 499;
        assert_eq!(quick_item(&i, &l), Some(ITEM_LIFE));
        i.selected = ITEM_ENERGY;
        assert_eq!(quick_item(&i, &l), None);
        i.energy = 959.0;
        assert_eq!(quick_item(&i, &l), Some(ITEM_ENERGY));
        for m in [0x0200_0000, 0x0800_0000, 0x2000_0000, 0x4000_0000] {
            assert_eq!(quick_item(&QuickItemInput { flags_060: m, ..i }, &l), None);
        }
        assert_eq!(quick_item(&QuickItemInput { flags_060: 0x0400_0000, ..i }, &l), Some(ITEM_ENERGY));
        assert_eq!(quick_item(&QuickItemInput { flags_070: 0x20_0000, ..i }, &l), None);
        assert_eq!(quick_item(&QuickItemInput { busy_4e4: true, ..i }, &l), None);
        assert_eq!(quick_item(&QuickItemInput { check_416d50: true, ..i }, &l), None);
        assert_eq!(quick_item(&QuickItemInput { pressed: false, ..i }, &l), None);
        assert_eq!(quick_item(&QuickItemInput { selected: 3, ..i }, &l), None);
    }

    #[test]
    fn initial_life_is_the_maximum() {
        assert_eq!(initial_life(500, 100, Some(3), false).current, 800);
        assert_eq!(initial_life(500, 100, Some(3), true).current, 500);
        assert_eq!(initial_life(500, 100, None, false).current, 500);
    }

    #[test]
    fn maximum_counts_items_outside_the_prologue() {
        assert_eq!(life(Some(2), false).max(), 700);
        assert_eq!(life(Some(2), true).max(), 500);
        assert_eq!(life(None, false).max(), 500);
    }

    #[test]
    fn set_clamps_and_refill_fills() {
        let mut l = life(Some(1), false);
        l.set(900);
        assert_eq!(l.current, 600);
        l.set(120);
        assert_eq!(l.current, 120);
        l.refill();
        assert_eq!(l.current, 600);
    }

    #[test]
    fn thresholds_are_strict() {
        let mut l = life(None, true);
        l.current = 50;
        assert!(!l.below_tenth());
        l.current = 49;
        assert!(l.below_tenth());
        l.current = 150;
        assert!(!l.below_third());
        l.current = 149;
        assert!(l.below_third());
    }

    #[test]
    fn damage_gates_and_kill() {
        assert!(can_take_damage(0, 0.0, 0));
        assert!(!can_take_damage(1, 0.0, 0));
        assert!(!can_take_damage(0, 0.5, 0));
        assert!(!can_take_damage(0, 0.0, 1));
        let mut hp = 300;
        assert_eq!(kill(&mut hp), (30000, 0xDA));
        assert_eq!(hp, 0);
        assert_eq!(damage_scale(None, 0.5, 2.0), 1.0);
        assert_eq!(damage_scale(Some(0.5), 0.5, 2.0), 0.5);
    }

    #[test]
    fn ground_and_jump_tests() {
        assert!(jump_pressed(false, 0x10, 0x10, false));
        assert!(!jump_pressed(true, 0x10, 0x10, false));
        assert!(jump_pressed(true, 0, 0x10, true));
        assert!(airborne(false, None, 1.0));
        assert!(!airborne(false, Some(0.5), 1.0));
        assert!(airborne(false, Some(1.0), 1.0));
        assert!(!airborne(true, None, 1.0));
        assert!(on_ground(false, Some(0.36)));
        assert!(!on_ground(false, Some(0.5)));
        assert!(on_ground(true, None));
    }

    #[test]
    fn air_choices() {
        assert_eq!(air_dash_input(2, 1, 1, 0.0, 0.0), None);
        assert_eq!(air_dash_input(3, 1, 1, 0.0, 0.0), Some((0x39, 0)));
        assert_eq!(air_dash_input(3, 0, 1, 299.0, 9.0), Some((0x3A, 0)));
        assert_eq!(air_dash_input(3, 0, 1, 300.0, 9.0), None);
        assert_eq!(air_dash_input(3, 0, 1, -5000.0, 8.0), None);
        assert_eq!(air_dash_input(3, 0, 1, -5000.0, 8.5), Some((0x3A, 0)));
        assert_eq!(fall_choice(1, 1, 0.0), Some((0x39, 0)));
        assert_eq!(fall_choice(0, 1, 401.0), Some((0x38, 4)));
        assert_eq!(fall_choice(0, 1, 400.0), None);
        assert_eq!(land_into_38(true), Some((0x38, 2)));
        assert_eq!(land_into_38(false), None);
    }

    #[test]
    fn action_predicates() {
        assert!(in_cut_actions(0x8A) && in_cut_actions(0x93) && !in_cut_actions(0x8E) && !in_cut_actions(0x94) && !in_cut_actions(0x89));
        assert!(!can_be_interrupted([true; 4]));
        assert!(can_be_interrupted([true, true, false, true]));
        assert!(in_action_47(0x47) && in_action_7a(0x7A) && !in_action_7a(0x47));
        assert!(player_flag(0x900, PLAYER_FLAG_800) && !player_flag(0x900, PLAYER_FLAG_200));
    }
}
