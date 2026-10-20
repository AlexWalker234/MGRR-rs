//! The player manager (`PlayerManagerImplement`, vtable `0x016A6BDC`, the
//! object `0x00C13920` returns from `DAT_01BEA100`; created by `0x00C56DA0`
//! → constructor `0x00C4CD10`), as far as Raiden's rows read it: the
//! equipped weapons (`+0xE0..+0xEC`), the owned skills (`+0xF0`), the
//! weapon upgrade records in the save, and the two counters `+0xD4` / `+0xD8`
//! and the battle points `+0xDC`.
//!
//! The upgrade records and the skill items live in the save image's
//! possession block (the live save `DAT_01B6EFE0`, `save_work::SaveImage`).
//! The port's own save file has no possession block (`save.rs`, DEVIATION),
//! so the live image is the new-game one: every record cleared (level 0)
//! and no skill item bought.

use crate::save_work::SaveImage;
use mgrr_stage::costume::{weapon_slots, SaveLoadout};

/// The live save `DAT_01B6EFE0`: exe addresses below are image offsets.
const SAVE_BASE: u32 = 0x01B6_EFE0;

/// The manager's loadout words `+0xE0..+0xF0` (the five-word block
/// `0x009C7E10` fills) and the counters.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PlayerManager {
    /// `+0xE0`: the main weapon (blade index, `vtable +0x54` / `+0x58`).
    pub weapon: i32,
    /// `+0xE4`: weapon slot 2, the custom weapon (`vtable +0x60` / `+0x68`).
    pub sub_weapon: i32,
    /// `+0xE8`: weapon slot 3 (`vtable +0x64` / `+0x6C`).
    pub slot3: i32,
    /// `+0xEC`: the fourth saved word (`vtable +0x74` / `+0x78`).
    pub fec: i32,
    /// `+0xF0`: owned skill bits (`vtable +0xAC` / `+0xB0`).
    pub skills: u32,
    /// `+0xD4` (0..=10) and `+0xD8` (0..=5): the two stock counters.
    pub fd4: i32,
    pub fd8: i32,
    /// `+0xDC`: battle points (0..=9 999 999).
    pub points: i32,
    /// The live save image the record lookups read.
    pub save: SaveImage,
    /// The phase (`DAT_018B9174`, `0x00932720`).
    pub phase: u32,
}

/// Skill items (possession ids `0x25..0x32`) and the `+0xF0` bit each sets
/// (`0x009C7E10`, in the exe's test order).
pub const SKILL_ITEMS: [(u32, u32); 14] = [
    (0x2B, 0x10),
    (0x25, 0x1000),
    (0x2C, 0x4),
    (0x29, 0x2),
    (0x27, 0x1),
    (0x28, 0x8),
    (0x2D, 0x20),
    (0x26, 0x800),
    (0x2A, 0x2000),
    (0x2F, 0x40),
    (0x2E, 0x80),
    (0x30, 0x100),
    (0x31, 0x200),
    (0x32, 0x400),
];

/// The phase checks the manager uses (`render::gfx_sys`): `0x00A4AE60`
/// (`0x00A4A350` on the current phase: no upgrade records), `0x00A4AE30` and
/// `0x00A4A3D0` (no skill items).
use crate::render::gfx_sys::{current_phase_a320, current_phase_check, phase_a3d0};

/// Original: 0x009C47F0 (the upgrade record of main weapon `kind`: 0x20-byte
/// records at `0x01B73A10`, kinds 0..5 in order, 7 before 6), as a save-image
/// offset.
pub fn weapon_record(kind: i32) -> Option<usize> {
    let addr = match kind {
        0..=5 => 0x01B7_3A10 + kind as u32 * 0x20,
        6 => 0x01B7_3AF0,
        7 => 0x01B7_3AD0,
        _ => return None,
    };
    Some((addr - SAVE_BASE) as usize)
}

/// Original: 0x009C48B0 (the upgrade record of slot-2 weapon `kind`: only 2,
/// 3 and 4 have one, at `0x01B73B30` / `0x01B73B50` / `0x01B73B70`).
pub fn sub_weapon_record(kind: i32) -> Option<usize> {
    let addr = match kind {
        2 => 0x01B7_3B30,
        3 => 0x01B7_3B50,
        4 => 0x01B7_3B70,
        _ => return None,
    };
    Some((addr - SAVE_BASE) as usize)
}

/// Original: 0x009C4930 (an item `0x25..0x32` is owned: its record at
/// `0x01B73860 + id · 0x20` has state byte 3 and a nonzero byte `+1`).
pub fn item_owned(save: &SaveImage, id: u32) -> bool {
    if id.wrapping_sub(0x25) >= 0xE {
        return false;
    }
    let o = (0x01B7_3860 + id * 0x20 - SAVE_BASE) as usize;
    save.bytes[o] == 3 && save.bytes[o + 1] != 0
}

impl PlayerManager {
    /// Original: 0x00C41040 (vtable +0x08, the stage set-up: unless category
    /// 2, `0x009C7E10` fills `+0xE0..+0xF0` and `+0xF4` is cleared; the DLC
    /// categories' `0x00C40B00` / `0x00C40DA0` and the `+0xF8` list are not
    /// ported) and 0x009C7E10 (the five words).
    ///
    /// `+0xE0`: category 1 → 9, 5 → 5, 6 / 7 → 0, 8 → 10, 9 → 11, else the
    /// saved blade; 8 becomes 0. `+0xE4` / `+0xE8`: `weapon_slots` (without
    /// the bit 31 `0x00C23E90` adds). `+0xEC`: the saved fourth word, 0 for
    /// categories 1 / 6 / 7. `+0xF0`: the skill items, outside categories 1 /
    /// 8 / 9 and the phases of `0x00A4AE30` / `0x00A4A3D0`.
    pub fn setup(&mut self, category: u32, save: &SaveLoadout, saved_fec: i32) {
        if category == 2 {
            return;
        }
        let weapon = match category {
            1 => 9,
            5 => 5,
            6 | 7 => 0,
            8 => 10,
            9 => 11,
            _ => save.blade as i32,
        };
        self.weapon = if weapon == 8 { 0 } else { weapon };
        let (w2, w3) = weapon_slots(category, save);
        self.sub_weapon = w2 & 0x7FFF_FFFF;
        self.slot3 = w3 & 0x7FFF_FFFF;
        self.fec = if matches!(category, 1 | 6 | 7) { 0 } else { saved_fec };
        self.skills = 0;
        if !matches!(category, 1 | 8 | 9) && !current_phase_a320(|| self.phase) && !phase_a3d0(self.phase as i32) {
            for (id, bit) in SKILL_ITEMS {
                if item_owned(&self.save, id) {
                    self.skills |= bit;
                }
            }
        }
    }

    /// Original: 0x00C135D0 (vtable +0x58: `+0xE0`).
    pub fn weapon_kind(&self) -> i32 {
        self.weapon
    }

    /// Original: 0x00C13600 (vtable +0x68: `+0xE4`).
    pub fn sub_weapon_kind(&self) -> i32 {
        self.sub_weapon
    }

    /// Original: 0x00C13610 (vtable +0x6C: `+0xE8`).
    pub fn slot3_kind(&self) -> i32 {
        self.slot3
    }

    /// Original: 0x00C138E0 (vtable +0x5C(kind): none in the phases of
    /// `0x00A4AE60`, else `0x009C47F0`). Returns the record's byte `+1`, the
    /// upgrade level the multipliers index with.
    pub fn weapon_upgrade(&self, kind: i32) -> Option<u8> {
        if current_phase_check(|| self.phase) {
            return None;
        }
        weapon_record(kind).map(|o| self.save.bytes[o + 1])
    }

    /// Original: 0x00C13900 (vtable +0x70(kind): as `+0x5C` with `0x009C48B0`).
    pub fn sub_weapon_upgrade(&self, kind: i32) -> Option<u8> {
        if current_phase_check(|| self.phase) {
            return None;
        }
        sub_weapon_record(kind).map(|o| self.save.bytes[o + 1])
    }

    /// Original: 0x00C138B0 (vtable +0xAC(mask): `+0xF0 & mask` nonzero).
    pub fn has_skill(&self, mask: u32) -> bool {
        self.skills & mask != 0
    }

    /// Original: 0x00C138D0 (vtable +0xB0(mask): `+0xF0 |= mask`).
    pub fn add_skill(&mut self, mask: u32) {
        self.skills |= mask;
    }

    /// Original: 0x00C13810 (`+0xD4` up to 10; false when full).
    pub fn inc_d4(&mut self) -> bool {
        step(&mut self.fd4, 1, 10)
    }

    /// Original: 0x00C13830 (`+0xD4` down to 0; false when empty).
    pub fn dec_d4(&mut self) -> bool {
        step(&mut self.fd4, -1, 10)
    }

    /// Original: 0x00C13850 (`+0xD8` up to 5).
    pub fn inc_d8(&mut self) -> bool {
        step(&mut self.fd8, 1, 5)
    }

    /// Original: 0x00C13870 (`+0xD8` down to 0).
    pub fn dec_d8(&mut self) -> bool {
        step(&mut self.fd8, -1, 5)
    }

    /// Original: 0x00C13780 (add battle points, clamped to 0..=9 999 999;
    /// the exe's interlocked compare-exchange loop is one store here). Returns
    /// the old value when it changed, else the clamped sum.
    pub fn add_points(&mut self, n: i32) -> i32 {
        let old = self.points;
        let new = old.wrapping_add(n).clamp(0, crate::save_work::COUNTER_CAP);
        if new == old {
            return new;
        }
        self.points = new;
        old
    }
}

/// `DAT_01BEA010`, whose `% 4` picks the `+0x1DF8` row: not live in the port;
/// 0 is taken (inferred: the row the multiplier tables leave at 1.0).
pub const DAT_01BEA010: u32 = 0;

impl super::controller::Controller {
    /// `0x00BDA230`'s factor for a hit record with `+0x8C = f8c`: Raiden's
    /// `0x00B8DCC0` / `0x00B8DD50` over the player manager and the costume word.
    pub fn hit_energy_scale(&self, f8c: u32) -> f32 {
        let m = &self.manager;
        let t = &self.work.inputs.tables;
        let w = m.weapon_kind();
        let s = m.sub_weapon_kind();
        let mult = t.attack_mult(w, m.weapon_upgrade(w), self.costume_id, DAT_01BEA010);
        let mult2 = t.attack_mult2(s, m.sub_weapon_upgrade(s), self.costume_id, DAT_01BEA010);
        super::energy::hit_scale(f8c, s, self.work.f1400 != 0, mult, mult2)
    }
}

fn step(v: &mut i32, d: i32, max: i32) -> bool {
    if (d > 0 && *v >= max) || (d < 0 && *v < 1) {
        return false;
    }
    *v += d;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_gates() {
        assert_eq!(weapon_record(0), Some(0x4A30));
        assert_eq!(weapon_record(6), Some(0x4B10));
        assert_eq!(weapon_record(7), Some(0x4AF0));
        assert_eq!(weapon_record(8), None);
        assert_eq!(weapon_record(9), None);
        assert_eq!(sub_weapon_record(3), Some(0x4B70));
        assert_eq!(sub_weapon_record(0), None);
    }

    #[test]
    fn setup_and_upgrades() {
        let save = SaveLoadout { blade: 3, wep2: 3, wep3: 2, ..Default::default() };
        let mut m = PlayerManager { phase: 0x200, ..Default::default() };
        m.save.bytes[weapon_record(3).unwrap() + 1] = 2;
        m.save.bytes[sub_weapon_record(3).unwrap() + 1] = 1;
        let o = (0x01B7_3860 + 0x27 * 0x20 - SAVE_BASE) as usize;
        m.save.bytes[o] = 3;
        m.save.bytes[o + 1] = 1;
        m.setup(0, &save, 7);
        assert_eq!((m.weapon_kind(), m.sub_weapon_kind(), m.slot3_kind(), m.fec), (3, 3, 2, 7));
        assert_eq!(m.weapon_upgrade(3), Some(2));
        assert_eq!(m.sub_weapon_upgrade(3), Some(1));
        assert!(m.has_skill(1) && !m.has_skill(2));
        // The prologue: blade 9 (no record), slot 2 cleared, no skills.
        m.setup(1, &save, 7);
        assert_eq!((m.weapon, m.sub_weapon, m.fec, m.skills), (9, 0, 0, 0));
        assert_eq!(m.weapon_upgrade(m.weapon), None);
        // Blade 8 becomes 0; upgrade-free phases have no record.
        m.setup(0, &SaveLoadout { blade: 8, ..save }, 0);
        assert_eq!(m.weapon, 0);
        m.phase = 0xD20;
        assert_eq!(m.weapon_upgrade(0), None);
    }

    #[test]
    fn counters() {
        let mut m = PlayerManager::default();
        assert!(!m.dec_d4());
        for _ in 0..10 {
            assert!(m.inc_d4());
        }
        assert!(!m.inc_d4());
        assert_eq!(m.add_points(5), 0);
        assert_eq!(m.points, 5);
        assert_eq!(m.add_points(-10), 5);
        assert_eq!(m.add_points(-1), 0);
    }
}
