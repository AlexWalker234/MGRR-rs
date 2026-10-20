//! The Sai (`cPl0000SaiWeapon`, object `wp2030`): how the exe equips, creates
//! and attaches it, and its per-frame dispatch (`docs/re/functions.md`,
//! "Sai spawn / equip (batch 14)").
//!
//! * Equip: `0x009C7E10` puts the saved custom weapon in weapon slot 2
//!   (`mgrr_stage::costume::weapon_slots`); `0x00C245E0` channel 0 loads
//!   its object id from `0x018A99F0` (index 3 = `0x32030`).
//! * Create: the object factory row at `0x018A3400` maps `0x32030` to
//!   `0x00ABDA40` ("cPl0000SaiWeapon"): 0xDE0 bytes, 32-byte aligned,
//!   zeroed, constructor `0x00AAF280`.
//! * Spawn: Raiden's vtable slot 246 (`0x00B948D0`) creates "Pl0010_SUBWEP1"
//!   from the loaded slot 2 id, attaches it (slot 5) to his sheath bone
//!   `+0x1424` and points its `+0x518` back at him.
//! * Update: `0x00BEC5A0` (`player::sai_update`) every frame.

use super::sai_update::{sai_update, SaiPhaseCall};
use super::thrown_weapon::ThrownWeapon;

/// The Sai's object id (`wp2030`).
pub const SAI_OBJECT_ID: u32 = 0x32030;
/// The factory row's class name (`0x01664A30`).
pub const SAI_CLASS: &str = "cPl0000SaiWeapon";
/// `0x00ABDA40`: allocation size and alignment.
pub const SAI_SIZE: usize = 0xDE0;
pub const SAI_ALIGN: usize = 0x20;
/// The attach name and slot `0x00B948D0` uses.
pub const SUBWEP1_NAME: &str = "Pl0010_SUBWEP1";
pub const SUBWEP1_SLOT: u32 = 5;

/// The object factory rows of the weapon ids (`0x018A33D0..0x018A3410`:
/// id, create function, 4, class name) read from the exe.
pub fn weapon_class(id: u32) -> Option<&'static str> {
    match id {
        SAI_OBJECT_ID => Some(SAI_CLASS),
        // create `0x00AAAA30`
        0x310B0 | 0x310C0 | 0x32000 | 0x32010 | 0x32020 | 0x32040 => Some("cPl0000Weapon"),
        _ => None,
    }
}

/// A live Sai attached to Raiden.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaiWeapon {
    /// `+0x8A0`, `+0x8A8`, `+0x8B4` (zeroed by the constructor).
    pub f8a0: u32,
    pub f8a8: u32,
    pub f8b4: u32,
    /// `+0x618`: the action (0 idle, 1 flight, 2 carried, 3 swing).
    pub action: u32,
    /// The thrown-weapon work (`+0x61C..+0xDD8`).
    pub work: ThrownWeapon,
    /// The attach: slot and Raiden's bone (`+0x1424` at spawn time).
    pub attach_slot: u32,
    pub bone: u32,
    /// `+0x518` points at Raiden.
    pub owned_by_raiden: bool,
}

impl SaiWeapon {
    /// Original: 0x00ABDA40 (factory create: 0xDE0 bytes, zeroed) and
    /// 0x00AAF280 (constructor: the `cPl0000Weapon` base, `+0x8A0` /
    /// `+0x8A8` / `+0x8B4` = 0, then the member handles).
    pub fn create() -> SaiWeapon {
        SaiWeapon::default()
    }

    /// Original: 0x00BEC5A0 (through `player::sai_update`): the frame step
    /// and the handler for the current action.
    pub fn tick(&mut self, frame_dt: f32) -> Option<SaiPhaseCall> {
        sai_update(&mut self.work, self.action, frame_dt)
    }
}

/// The id `0x00B948D0` creates: slot 2's table head once its load has
/// settled (state 0 and `next == cur`), else −1 (`None`).
pub fn subwep1_id(slot: &crate::game_mgr::LoadSlot) -> Option<u32> {
    if slot.state == 0 && slot.next == slot.cur {
        slot.table.first().copied().filter(|&id| id != -1).map(|id| id as u32)
    } else {
        None
    }
}

/// Original: 0x00B948D0 (Raiden slot 246: sub-weapon 1)
///
/// The object for `id` is created under "Pl0010_SUBWEP1"; only the Sai is
/// built here (the other ids are plain `cPl0000Weapon` objects the port does
/// not model). It is attached at slot 5 to `sheath_bone` (`+0x1424`) and
/// its `+0x518` set to Raiden (after its vtable `+0x20`).
pub fn spawn_subwep1(id: Option<u32>, sheath_bone: u32) -> Option<SaiWeapon> {
    if weapon_class(id?)? != SAI_CLASS {
        return None;
    }
    let mut s = SaiWeapon::create();
    s.attach_slot = SUBWEP1_SLOT;
    s.bone = sheath_bone;
    s.owned_by_raiden = true;
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_mgr::LoadSlot;

    #[test]
    fn spawns_only_the_sai() {
        assert_eq!(weapon_class(0x32030), Some("cPl0000SaiWeapon"));
        assert_eq!(weapon_class(0x32000), Some("cPl0000Weapon"));
        let s = spawn_subwep1(Some(0x32030), 0x700).unwrap();
        assert_eq!((s.attach_slot, s.bone, s.owned_by_raiden), (5, 0x700, true));
        assert!(spawn_subwep1(Some(0x310F0), 0x700).is_none());
        assert!(spawn_subwep1(None, 0x700).is_none());
    }

    #[test]
    fn loaded_id_only_when_settled() {
        let mut l = LoadSlot { table: vec![0x32030], cur: 3, next: 3, state: 0 };
        assert_eq!(subwep1_id(&l), Some(0x32030));
        l.state = 2;
        assert_eq!(subwep1_id(&l), None);
        l.state = 0;
        l.next = 1;
        assert_eq!(subwep1_id(&l), None);
    }

    #[test]
    fn tick_dispatches_by_action() {
        let mut s = SaiWeapon::create();
        s.action = 1;
        assert_eq!(s.tick(1.0), Some(SaiPhaseCall::Bdc370));
        assert_eq!(s.work.dt, 1.0);
    }
}
