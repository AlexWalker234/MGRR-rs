//! The enemies' cut permission (exe, traced 2026-10-19): the gate words of
//! each enemy's cut control (`mgrr_cut::permit::CutPermit`) and the test
//! the cut entries run before they sever.
//!
//! Init paths (who writes the gate words, `0x00AC8E10` / `0x00AC8EB0`):
//!
//! * Every enemy's base init `0x00AC7C10` (`BehaviorEmBase` +0x40) creates
//!   the cut control (`0x009FD240`): cut off 0, both allow words 1.
//! * Soldiers (`Em0010_startup` `0x00B53390`, after the base init): cut on
//!   (`0x00AC8E10(0)`, `0x00AC8EB0(1, 1)`); then, for `SetType` 0x14 only,
//!   the init visuals `0x00B4DA50` turn it off again (`0x00AC8E10(1)`).
//!   Later writers in Em0010: off in `0x00B2F010`, `0x00B2F940`, the hold
//!   action `0x00B2FA30` and the hide-in-box entry `0x00B3B6F0`; on again
//!   (`0x00AC8E10(0)`, `0x00AC8EB0(1, 1)`) in the box exits `0x00B3BB60`
//!   (motion 0x38F) and `0x00B358D0` step 0 (motions 0x393 / 0x394), once
//!   `0x00A8C760(10)` passes. None of these actions runs in R-00's live
//!   soldier code yet (their step helpers are ported, not dispatched).
//! * Gekko (`Em0030`, from `0x00B63370`): no caller of
//!   `0x00AC8E10` / `0x00AC8EB0`, so the creation words stay.
//! * RAY: no caller of `0x00AC8E10` / `0x00AC8EB0` / `0x00AC8CD0` in its
//!   code; it is cut only by the scripted free cut (`crate::boss`).
//!
//! Both writers and the test go to the owner's cut control when
//! `0x00AC89D0` resolves one (the object's parent process cast to the
//! enemy type `DAT_01BE9CA0`); a stage enemy has none (*inferred*: R-00's
//! enemies are spawned by the enemy set, not attached to a parent enemy).

use mgrr_cut::permit::{cut_test, CutPermit, PermitContext, Selector};

/// `SetType` whose soldier init runs `0x00B4DA50` (cut off).
pub const SOLDIER_SET_TYPE_CUT_OFF: i32 = 0x14;

/// The soldier's gate words after `Em0010_startup`.
///
/// Original: 0x00B53390 (`0x00AC8E10(0)`, `0x00AC8EB0(1, 1)`), 0x00B4DA50
/// (`0x00AC8E10(1)`, only for `SetType` 0x14)
pub fn soldier_startup(set_type: i32) -> CutPermit {
    let mut p = CutPermit::CREATED;
    p.set_cut_off(0);
    p.set_allow(1, 1);
    if set_type == SOLDIER_SET_TYPE_CUT_OFF {
        p.set_cut_off(1);
    }
    p
}

/// The Gekko's gate words: the creation words (no Em0030 writer).
///
/// Original: 0x00AC7C10 (→ 0x009FD240)
pub fn gekko_startup() -> CutPermit {
    CutPermit::CREATED
}

/// The box exits' "cut on" (`0x00B3BB60` / `0x00B358D0` step 0 once
/// `0x00A8C760(10)` passes): word 0 = 0, both allow words 1.
///
/// Original: 0x00B3BB60, 0x00B358D0
pub fn soldier_cut_on(p: &mut CutPermit) {
    p.set_cut_off(0);
    p.set_allow(1, 1);
}

/// `0x00C1D6C0`: a scene event is playing (`DAT_01BE9F94`, the
/// `SceneEvent_task` id, ≠ −1).
///
/// Original: 0x00C1D6C0
pub fn scene_event_playing(event: i32) -> bool {
    event != -1
}

/// `0x00A7C7E0`: the process is live (its `+0x28` low two bits clear).
///
/// Original: 0x00A7C7E0
pub fn process_live(w28: u8) -> bool {
    w28 & 3 == 0
}

/// The owner-ready half of `0x00A1B020`: a process (`+0x4F0`), no scene
/// event, the process live and the object's `+0x4C0` bit 0.
///
/// Original: 0x00A1B020 (owner test)
pub fn owner_ready(has_process: bool, scene_event: i32, live: bool, flags_4c0: u32) -> bool {
    !scene_event_playing(scene_event) && has_process && live && flags_4c0 & 1 != 0
}

/// The enemy cut entries' test (`0x00AC8CD0`): no cut control → refused;
/// else the permission and the box test (`reaches`).
///
/// Live inputs: `alive` stands for the process (`+0x4F0` live, `+0x4C0`
/// bit 0; *inferred*: set for every live enemy); the scene event is −1
/// whenever combat runs (movies are their own app state). The cutter's
/// record selector (`+0xEC`) and id (`+0xF0`) are not traced: both allow
/// words are 1 on every R-00 enemy, so the selector does not change the
/// answer (*inferred* selector 0), and the model data's recorded cutter
/// (`+0xD4`) has no traced writer (−1). The enemy side runs no cut job.
///
/// Original: 0x00AC8CD0, 0x00A9F890
pub fn enemy_cut_test(permit: Option<&CutPermit>, alive: bool, reaches: impl FnOnce() -> bool) -> bool {
    let ctx = PermitContext { owner_ready: owner_ready(alive, -1, alive, 1), has_data: true, job: -1, data_cutter: -1 };
    // inferred: selector 0 (record +0xEC) and cutter id 0 (record +0xF0).
    cut_test(permit, &ctx, Selector::A, 0, reaches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soldier_startup_by_set_type() {
        let p = soldier_startup(0);
        assert_eq!(p, CutPermit { cut_off: 0, allow: [1, 1] });
        let off = soldier_startup(SOLDIER_SET_TYPE_CUT_OFF);
        assert_eq!(off.cut_off, 1);
        assert!(!enemy_cut_test(Some(&off), true, || true));
        assert!(enemy_cut_test(Some(&p), true, || true));
    }

    #[test]
    fn box_exit_turns_cut_on() {
        let mut p = soldier_startup(SOLDIER_SET_TYPE_CUT_OFF);
        soldier_cut_on(&mut p);
        assert!(enemy_cut_test(Some(&p), true, || true));
    }

    #[test]
    fn gate_needs_control_life_and_reach() {
        let g = gekko_startup();
        assert!(!enemy_cut_test(None, true, || true));
        assert!(!enemy_cut_test(Some(&g), false, || true));
        assert!(!enemy_cut_test(Some(&g), true, || false));
        assert!(enemy_cut_test(Some(&g), true, || true));
    }

    #[test]
    fn owner_ready_terms() {
        assert!(owner_ready(true, -1, true, 1));
        assert!(!owner_ready(true, 3, true, 1));
        assert!(!owner_ready(false, -1, true, 1));
        assert!(!owner_ready(true, -1, false, 1));
        assert!(!owner_ready(true, -1, true, 0));
        assert!(process_live(0) && process_live(4) && !process_live(1) && !process_live(2));
    }
}
