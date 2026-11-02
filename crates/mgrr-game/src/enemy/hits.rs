//! The enemies' hit records *(exe)*: each class's attack builder (vtable
//! +0x130, called by the attack collision `0x00A9F960` with the
//! `AttackTrack` `Seq`) makes a `CollisionAttackData` whose level byte starts
//! at 5 (`0x004105D0`) and sets the level and the flag words `+0x8C` /
//! `+0x90` by the attack's `No`. Only the bits Raiden's handler reads
//! (`0x00C04430`, `player::damage`) are kept.

use super::brain::Class;
use crate::player::damage::HitSpec;

/// `+0x90` bit 25: at least the knock-back (reaction level 4).
const KNOCK: u32 = 0x200_0000;

const fn spec(level: u8, f90: u32) -> Option<HitSpec> {
    Some(HitSpec { level, f8c: 0, f90 })
}

/// The hit record of an attack of `class` with battle parameter `no`;
/// `None` when Raiden's handler ignores it (`+0x8C` bit 22, or the record
/// type `0x147` its hit selection skips).
pub fn hit_spec(class: Class, no: u32) -> Option<HitSpec> {
    match class {
        // `0x00B36ED0`.
        Class::Soldier => match no {
            4 | 8 | 0xC | 0x10 | 0x12 | 0x1A | 0x2A | 0x2B | 0x30 | 0x33..=0x36 | 0x38..=0x3A => spec(7, 0),
            0x16 | 0x18 | 0x32 | 0x37 => spec(5, 0),
            0x1C | 0x1E | 0x20 => spec(7, KNOCK),
            0x21 => spec(7, 0),
            0xA => spec(10, KNOCK),
            0x24..=0x26 | 0x28 | 0x2C | 0x2E => spec(10, 0),
            _ => spec(5, 0),
        },
        // `0x00B63500`.
        Class::Gekko => match no {
            0xC => spec(3, KNOCK),
            6 | 0xE => spec(10, KNOCK),
            // `+0x90` bit 24 (knocked down in the air, `0xD3`): not ported.
            8 => spec(7, 0x100_0000),
            4 | 0xA | 0x10 | 0x12 | 0x14 | 0x15 | 0x17 => spec(7, KNOCK),
            _ => spec(5, 0),
        },
        // `0x00AEBA00`.
        Class::Ray => match no {
            // `+0x8C` bit 22: no damage, `0x00BE9590` pushes Raiden with
            // action 0x4D instead (not ported, see `parry_check`); `0x18` is
            // a record of type `0x147`, which its hit selection skips.
            0x12 | 0x18 => None,
            4 | 6 => spec(10, 0),
            8 => spec(7, KNOCK),
            0xA | 0xC | 0xE | 0x10 | 0x14 | 0x16 => spec(10, KNOCK),
            _ => spec(5, 0),
        },
        // `0x0041EE70` (the R-00 branch). DEVIATION: the extra knock-back
        // of `DAT_01BEA090` bit 4 with `+0x123C` past `DAT_0163D158` is not
        // ported.
        Class::Sam => match no {
            8 | 0xC | 0x10 | 0x31 => spec(7, 0),
            // `0x22` adds the knock-back only when `+0x1084` is `0x3000E`
            // (not tracked: without).
            0x22 => spec(7, 0),
            0xA | 0x24 | 0x28 => spec(7, KNOCK),
            0xE | 0x1C | 0x20 => spec(5, KNOCK),
            _ => spec(5, 0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_overrides() {
        assert_eq!(hit_spec(Class::Soldier, 0x3B), spec(5, 0));
        assert_eq!(hit_spec(Class::Soldier, 8).unwrap().level, 7);
        assert_eq!(hit_spec(Class::Sam, 0x10).unwrap().level, 7);
        assert_eq!(hit_spec(Class::Sam, 0x1C).unwrap().f90, KNOCK);
        assert_eq!(hit_spec(Class::Ray, 0x18), None);
        assert_eq!(hit_spec(Class::Ray, 0x12), None);
    }
}
