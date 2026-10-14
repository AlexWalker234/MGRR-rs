//! The Blade Mode target slot functions `0x00B913D0`..`0x00B91B70`: three identical
//! copies (vtable slot 6 of three event owners) of each of three tiny bodies.
//!
//! All three first call the manager's `vtable +0x28(0)` (`0x00C13920()`); the caller does
//! that call first. The remaining engine lookups come in as booleans.

/// The target lookup the flag slots do (`0x00A7C8A0`, the target's work at `+2000`, the
/// type-id call `(*work)(&DAT_01BE9EF4)` and the cast `0x00DD6D80`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetWork {
    /// `0x00A7C8A0()` returned non-zero (a target exists).
    pub has_target: bool,
    /// `*(target + 2000)` is non-null.
    pub work_present: bool,
    /// `0x00DD6D80` on the type-id result is non-zero.
    pub cast_ok: bool,
}

/// Which Blade Mode work flag a flag slot sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkFlag {
    /// Work `+0x3E0` (word `0xF8`): the first-slash flag (`SlashFirstHitSlot`).
    FirstHit,
    /// Work `+0x3E4` (word `0xF9`): the Zandatsu target-create flag (`DatsuTargetCreateSlot`).
    DatsuTargetCreate,
}

impl WorkFlag {
    /// Byte offset in the target's work.
    pub fn offset(self) -> u32 {
        match self {
            WorkFlag::FirstHit => 0x3E0,
            WorkFlag::DatsuTargetCreate => 0x3E4,
        }
    }
}

/// Result of a flag slot: the work flag to set to 1 (after `vtable +0x28(0)` and the
/// type-id call, which the caller performs), if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlagSlotResult {
    /// Offset in the work set to 1.
    pub set_work_offset: Option<u32>,
}

/// Original: 0x00B913D0 (SlashFirstHitSlot), 0x00B91920, 0x00B91AD0 (flag `+0x3E0`);
/// 0x00B91420 (DatsuTargetCreateSlot), 0x00B91970, 0x00B91B20 (flag `+0x3E4`)
pub fn flag_slot(flag: WorkFlag, t: TargetWork) -> FlagSlotResult {
    let set = t.has_target && t.work_present && t.cast_ok;
    FlagSlotResult { set_work_offset: if set { Some(flag.offset()) } else { None } }
}

/// Original: 0x00B91470 (SlashKogekkoBallSlot), 0x00B919C0, 0x00B91B70
///
/// After `vtable +0x28(0)`: with a target (`0x00A7C8A0`) and the event data cast
/// non-null, `0x00B8BE50` is called with the target's vector (`0x00A7C8B0()`).
pub fn kogekko_ball_slot(has_target: bool, event_cast_ok: bool) -> bool {
    has_target && event_cast_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_slot_needs_all_three() {
        let all = TargetWork { has_target: true, work_present: true, cast_ok: true };
        assert_eq!(flag_slot(WorkFlag::FirstHit, all).set_work_offset, Some(0x3E0));
        assert_eq!(flag_slot(WorkFlag::DatsuTargetCreate, all).set_work_offset, Some(0x3E4));
        for t in [
            TargetWork { has_target: false, ..all },
            TargetWork { work_present: false, ..all },
            TargetWork { cast_ok: false, ..all },
        ] {
            assert_eq!(flag_slot(WorkFlag::FirstHit, t).set_work_offset, None);
        }
    }

    #[test]
    fn kogekko_needs_target_and_event() {
        assert!(kogekko_ball_slot(true, true));
        assert!(!kogekko_ball_slot(true, false));
        assert!(!kogekko_ball_slot(false, true));
    }
}
