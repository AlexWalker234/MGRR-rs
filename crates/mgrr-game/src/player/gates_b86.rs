//! Raiden's skill gates, the costume-8/9 test and small tables of the
//! `0x00B865A0..0x00B88E20` range (`docs/re/functions.md`, raiden pass).
//! Pure functions over the values the exe reads from the player manager
//! (`0x00C13920`: vt+0x68 mode, vt+0x6c costume, vt+0x58 value, vt+0xac skill
//! test) and `Pl0000` fields. Engine handle, bone, effect and sound work of
//! the same range is not modelled and stays documented.

/// The manager state the gates read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// Manager vt+0x68.
    pub mode: i32,
    /// `Pl0000 +0x1400`.
    pub v1400: bool,
}

impl Gate {
    /// Mode 5 with `+0x1400` set shuts the gate.
    fn shut(&self) -> bool {
        self.mode == 5 && self.v1400
    }

    /// Original: 0x00B868A0 (Raiden: skill 1 gate)
    pub fn skill1(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(1)
    }

    /// Original: 0x00B868E0 (Raiden: skill 2 gate)
    pub fn skill2(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(2)
    }

    /// Original: 0x00B86920 (Raiden: skill 4 / 0x40 gate) -- mode 2 asks
    /// for 0x40, any other mode for 4.
    pub fn skill_4_40(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(if self.mode == 2 { 0x40 } else { 4 })
    }

    /// Original: 0x00B86980 (Raiden: skill 8 / 0x80 gate) -- mode 2 asks
    /// for 0x80, any other mode for 8.
    pub fn skill_8_80(&self, has: impl Fn(u32) -> bool) -> bool {
        !self.shut() && has(if self.mode == 2 { 0x80 } else { 8 })
    }

    /// Original: 0x00B86A20 (Raiden: skill 0x20 / 0x100 gate) -- mode 2
    /// asks for 0x100; otherwise 0x20, unless mode 5 with `+0x1400`.
    pub fn skill_20_100(&self, has: impl Fn(u32) -> bool) -> bool {
        if self.mode == 2 {
            has(0x100)
        } else {
            has(0x20) && !self.shut()
        }
    }

    /// Original: 0x00B86A90 (Raiden: skill 0x2000 gate) -- only in mode 0,
    /// or mode 5 with `+0x1400`.
    pub fn skill_2000(&self, has: impl Fn(u32) -> bool) -> bool {
        (self.mode == 0 || self.shut()) && has(0x2000)
    }
}

/// Original: 0x00B87070 (Raiden: can act) -- `flag_1fc` / `flag_230` are
/// vt+0x1FC / vt+0x230 (both must be clear); `+0x7CC` set with the
/// `0x00D82980(0x20)` test true blocks; the action must not be 0x13.
pub fn can_act(flag_1fc: bool, flag_230: bool, v7cc: bool, test_20: bool, action: i32) -> bool {
    if flag_1fc || flag_230 {
        return false;
    }
    if v7cc && test_20 {
        return false;
    }
    action != 0x13
}

/// Original: 0x00B870C0 (Raiden: can act, not in the 0xC9..0xD6 states) --
/// `flag_230` (vt+0x230) and `0x00B7E4C0` must be clear.
pub fn can_act_free(flag_230: bool, b7e4c0: bool, action: i32) -> bool {
    !matches!(action, 0xC9 | 0xCA | 0xCB | 0xD5 | 0xD6) && !flag_230 && !b7e4c0 && action != 0x13
}

/// Original: 0x00B876D0 (Raiden: costume 8/9 special) -- `bit` is
/// `DAT_01BEA090` byte 3 bit 0 (set: false); `hash_owned` is `0x0094E5E0` of
/// [`costume_special_hash`] and `count_nonzero` is `0x00949770 != 0`.
pub fn costume_special(bit: bool, costume: i32, dat_1bea010: u32, hash_owned: bool, count_nonzero: bool) -> bool {
    if bit || (costume != 9 && costume != 8) {
        return false;
    }
    if dat_1bea010 & 0x8000_0003 == 1 {
        return true;
    }
    hash_owned && count_nonzero
}

/// The item hash `0x00B876D0` asks `0x0094E5E0` about.
pub fn costume_special_hash(costume: i32) -> u32 {
    if costume == 9 { 0x4B21_1EB7 } else { 0x2A56_86E6 }
}

/// Original: 0x00B87840 (Raiden: take life) -- with cells present, the life
/// goes down by `n`; the no-death flag (`DAT_01BEA094 & 0x4000`) keeps 1,
/// and it never drops below 0.
pub fn take_life(life: &mut i32, cell_count: i32, n: i32, no_death: bool) {
    if cell_count == 0 {
        return;
    }
    *life -= n;
    if no_death && *life < 2 {
        *life = 1;
    }
    if *life < 0 {
        *life = 0;
    }
}

/// Original: 0x00B88550 (Raiden: manager value is 4 or 8) -- vt+0x58.
pub fn manager58_is_4_or_8(v: i32) -> bool {
    v == 4 || v == 8
}

/// Original: 0x00B87970 (the sound pitch part) -- the pitch the exe passes
/// to `0x00E36720(0, pitch)` for the manager value vt+0x58; skipped when the
/// gate is shut (mode 5 with `+0x1400`). The sound calls themselves are not
/// modelled.
pub fn voice_pitch(gate: Gate, manager58: i32) -> Option<f32> {
    if gate.shut() {
        return None;
    }
    match manager58 {
        3 => Some(0.9),
        7 => Some(1.15),
        5 | 6 => Some(1.1),
        _ => None,
    }
}

/// Sheath bone offsets `0x00B887D0` writes into bone 6's `+0x30..` (position)
/// and `+0x20..` (rotation, radians), by costume (vt+0x6c).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SheathOffset {
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

/// Original: 0x00B887D0 (Raiden: sheath offsets)
pub fn sheath_offset(costume: u32) -> SheathOffset {
    match costume {
        1 => SheathOffset { pos: [-0.027, -0.003, -0.017], rot: [1.3962634, 0.43633232, -0.08726646] },
        2 | 3 => SheathOffset { pos: [-0.009, 0.0, 0.01], rot: [1.7453293, 0.7853982, 0.0] },
        4 => SheathOffset { pos: [-0.01, -0.005, -0.007], rot: [1.3962634, 0.43633232, 0.0] },
        7 => SheathOffset { pos: [0.07, -0.09, 0.024], rot: [-1.9198622, -1.0471976, 1.2217305] },
        _ => SheathOffset::default(),
    }
}

/// Original: 0x00B88710 (the bone-0x710 offset part) -- position written at
/// `+0x50..` and rotation at `+0x90..` of bone 0x710.
pub const BONE_710_POS: [f32; 3] = [0.03664, -0.00781, -0.2008];
pub const BONE_710_ROT: [f32; 3] = [0.0, 0.0, 0.0];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gates() {
        let g = Gate { mode: 5, v1400: true };
        assert!(!g.skill1(|_| true));
        assert!(Gate { mode: 5, v1400: false }.skill1(|s| s == 1));
        let m2 = Gate { mode: 2, v1400: false };
        assert!(m2.skill_4_40(|s| s == 0x40));
        assert!(m2.skill_20_100(|s| s == 0x100));
        assert!(!Gate { mode: 1, v1400: false }.skill_2000(|_| true));
        assert!(g.skill_2000(|_| true));
    }

    #[test]
    fn life_and_pitch() {
        let mut l = 10;
        take_life(&mut l, 1, 20, true);
        assert_eq!(l, 1);
        take_life(&mut l, 1, 20, false);
        assert_eq!(l, 0);
        assert_eq!(voice_pitch(Gate { mode: 0, v1400: false }, 7), Some(1.15));
        assert_eq!(voice_pitch(Gate { mode: 5, v1400: true }, 7), None);
        assert!(can_act_free(false, false, 1));
        assert!(!can_act_free(false, false, 0xCA));
    }
}
