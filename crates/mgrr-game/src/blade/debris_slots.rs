//! The debris manager's per-owner slot flags and the piece-type test.
//!
//! The exe keeps 12 slots of 0xB0 bytes; besides the handle list (ported as
//! `debris::DebrisManager`) each slot has a few owner-keyed words that other
//! systems read and write by owner id. This module holds those words and the
//! pure decisions of the "apply to every handle" loops; the loops themselves
//! are iterations over `Vec`s and the critical sections are not needed (the
//! port is single-threaded), so they live in `debris.rs`'s tick.

/// Slot count (`for (i < 0xC)` in every accessor).
pub const SLOT_COUNT: usize = 12;

/// Life a released light piece is given (`0x0093E740`, `set_life(5.0)`).
pub const RELEASE_LIFE: f32 = 5.0;

/// Entity ids whose pieces the debris manager drives.
const DEBRIS_IDS: [u32; 7] = [0x42000, 0x42005, 0x42070, 0x42300, 0x42380, 0x42220, 0x423A0];
/// The id that counts only when the `0x00D467A0` gate holds.
const GATED_ID: u32 = 0x42131;

/// Original: 0x0093DCD0 (is a debris-driven entity type)
///
/// `gate` is the result of `0x00D467A0` (flags nibble `(flags & 0xF00) == 0xD00`).
pub fn is_debris_type(id: u32, gate: bool) -> bool {
    (gate && id == GATED_ID) || DEBRIS_IDS.contains(&id)
}

/// What `0x0093E740` does with one unqueued handle whose entity resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// Not a debris type, no type field: the handle's `+0x1C` flag is set.
    MarkHandle,
    /// Nothing happens (not a debris type but the type field is set).
    Nothing,
    /// The piece is deleted (`0x009FDDE0`).
    Delete,
    /// The piece gets a short life (`0x005D84F0(5.0)`).
    Life(f32),
}

/// Original: 0x0093E740 (release the slot's pieces; per-handle decision)
///
/// * `debris` — `is_debris_type` of the entity;
/// * `has_type` — handle `+4 != 0`;
/// * `is_piece` — the entity casts to the piece class (tag `0x01B35300`);
/// * `piece_flag` — piece `+0x928` (the hold flag, word 0x24A);
/// * `use_lock` — the slot's `+0x78` word.
pub fn release_decision(debris: bool, has_type: bool, is_piece: bool, piece_flag: bool, use_lock: bool) -> Release {
    if !debris {
        return if has_type { Release::Nothing } else { Release::MarkHandle };
    }
    if !is_piece || piece_flag || !use_lock {
        Release::Delete
    } else {
        Release::Life(RELEASE_LIFE)
    }
}

/// One slot's owner-keyed words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotFlags {
    /// Owner entity id (slot `+0x08`), 0 = free.
    pub owner: u32,
    /// Slot `+0x64`: the piece mode (`0x00940590` / `0x00940A60` / `0x00940B10`).
    pub mode: u32,
    /// Slot `+0x58`: set to 1 when the owner ends (`0x00940450`).
    pub ended: u32,
    /// Slot `+0x6C`: set by `0x0093E3F0`.
    pub flag_6c: bool,
    /// Slot `+0x70`: set by `0x0093E2B0`, reset by `0x0093F1B0`.
    pub flag_70: bool,
    /// Slot `+0x74`: a timer, positive while counting (`0x0093DBD0`).
    pub timer: f32,
}

/// The 12 slots' flags.
#[derive(Clone, Debug, Default)]
pub struct SlotFlagTable {
    pub slots: [SlotFlags; SLOT_COUNT],
}

impl SlotFlagTable {
    /// The first slot of `owner` (the exe's accessors stop at the first match).
    fn first(&self, owner: u32) -> Option<&SlotFlags> {
        self.slots.iter().find(|s| s.owner == owner)
    }

    /// Original: 0x0093DB90 (slot mode of an owner; 0 when none)
    pub fn mode_of(&self, owner: u32) -> u32 {
        self.first(owner).map_or(0, |s| s.mode)
    }

    /// Original: 0x0093DBD0 (the owner's timer is running)
    pub fn timer_running(&self, owner: u32) -> bool {
        self.first(owner).map_or(false, |s| s.timer > 0.0)
    }

    /// Original: 0x0093E3A0 (the owner's `+0x58` word; 0 when none)
    pub fn ended_of(&self, owner: u32) -> u32 {
        self.first(owner).map_or(0, |s| s.ended)
    }

    /// Original: 0x0093E2B0 (set `+0x70` on every slot of the owner)
    pub fn set_flag_70(&mut self, owner: u32) {
        for s in self.slots.iter_mut().filter(|s| s.owner == owner) {
            s.flag_70 = true;
        }
    }

    /// Original: 0x0093E330 (the owner has a slot with `+0x70` set)
    pub fn has_flag_70(&self, owner: u32) -> bool {
        self.slots.iter().any(|s| s.owner == owner && s.flag_70)
    }

    /// Original: 0x0093E370 (true when the entity is missing)
    ///
    /// `owner` is the entity's slot key (`entity + 0x51C`), `None` when the
    /// handle or entity does not resolve.
    pub fn flag_70_or_absent(&self, owner: Option<u32>) -> bool {
        owner.map_or(true, |o| self.has_flag_70(o))
    }

    /// Original: 0x0093E3F0 (set `+0x6C` on every slot of the owner)
    pub fn set_flag_6c(&mut self, owner: u32) {
        for s in self.slots.iter_mut().filter(|s| s.owner == owner) {
            s.flag_6c = true;
        }
    }

    /// Original: 0x00940450 (end an owner: `+0x58 = 1` on its slots)
    ///
    /// Returns the matching slot indices; the exe releases each slot's pieces
    /// (`0x0093E740`) right after.
    pub fn end_owner(&mut self, owner: u32) -> Vec<usize> {
        let mut hit = Vec::new();
        for (i, s) in self.slots.iter_mut().enumerate() {
            if s.owner == owner {
                s.ended = 1;
                hit.push(i);
            }
        }
        hit
    }

    /// Original: 0x00940A60 (set the mode of every slot; `0x00940B10` is 0)
    pub fn set_mode_all(&mut self, mode: u32) {
        for s in self.slots.iter_mut() {
            s.mode = mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_check() {
        assert!(is_debris_type(0x42000, false));
        assert!(is_debris_type(0x423A0, false));
        assert!(!is_debris_type(0x42131, false));
        assert!(is_debris_type(0x42131, true));
        assert!(!is_debris_type(0x42001, true));
    }

    #[test]
    fn release() {
        assert_eq!(release_decision(false, false, true, false, true), Release::MarkHandle);
        assert_eq!(release_decision(false, true, true, false, true), Release::Nothing);
        assert_eq!(release_decision(true, true, false, false, true), Release::Delete);
        assert_eq!(release_decision(true, true, true, true, true), Release::Delete);
        assert_eq!(release_decision(true, true, true, false, false), Release::Delete);
        assert_eq!(release_decision(true, true, true, false, true), Release::Life(5.0));
    }

    #[test]
    fn owner_words() {
        let mut t = SlotFlagTable::default();
        t.slots[3].owner = 7;
        t.slots[3].mode = 2;
        t.slots[3].timer = 0.5;
        t.slots[9].owner = 7;
        assert_eq!(t.mode_of(7), 2);
        assert_eq!(t.mode_of(8), 0);
        assert!(t.timer_running(7));
        assert!(!t.has_flag_70(7));
        t.set_flag_70(7);
        assert!(t.has_flag_70(7) && t.slots[9].flag_70);
        assert!(t.flag_70_or_absent(None));
        assert!(!t.flag_70_or_absent(Some(8)));
        assert_eq!(t.end_owner(7), vec![3, 9]);
        assert_eq!(t.ended_of(7), 1);
        t.set_mode_all(4);
        assert_eq!(t.mode_of(7), 4);
    }
}
