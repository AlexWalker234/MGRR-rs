//! Small pure pieces of the Em0010 helper/action block `0x00B32C90..0x00B34C00`.
//!
//! Engine calls (motion starts, effect spawns, vtable calls) are not made
//! here; each function takes the values the original reads and returns what
//! it decides.

/// Inputs shared by the three "can be targeted by a camera/lock effect"
/// gates. Names are the object offsets.
#[derive(Clone, Copy, Debug, Default)]
pub struct GateIn {
    /// `+0xDC8 != 0x1E`
    pub dc8_not_1e: bool,
    /// `0x00AC8A50() != 0 && vt+0x274() != 0` (the early-out pair).
    pub early_out: bool,
    /// `+0x19B8`
    pub w19b8: i32,
    /// `+0xDD4`
    pub w_dd4: u32,
    /// `+0xDD8`
    pub w_dd8: u32,
    /// `+0xDDC` low byte
    pub b_ddc: u8,
    /// `+0x4E4`
    pub w4e4: i32,
    /// `vt+0x1D8()` result
    pub vt1d8: bool,
    /// `+0x870` (health)
    pub w870: i32,
    /// `+0x61C` (step)
    pub step: i32,
    /// `0x00A82E80()`
    pub a82e80: bool,
}

fn early_out(i: &GateIn) -> bool {
    i.dc8_not_1e && i.early_out
}

/// Original: 0x00B34A80 (Em0010 gate)
pub fn gate_b34a80(i: &GateIn) -> bool {
    if early_out(i) {
        return false;
    }
    i.w19b8 == 0
        && i.w_dd4 & 0xE00 == 0
        && i.w_dd8 & 0x20_0000 == 0
        && i.b_ddc & 0x80 == 0
        && i.w4e4 == 0
        && !i.vt1d8
        && i.w870 > 0
        && i.step != 0
        && !i.a82e80
}

/// Extra inputs of `0x00B34920`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate920In {
    pub base: GateIn,
    /// `0x00A8C760(0x3F)`
    pub a8c760_3f: bool,
    /// `+0x618` (action)
    pub action: i32,
    /// `0x00A82E70()` (only read when `+0xDD8` bit 0x80000 is set)
    pub a82e70: bool,
    /// The target object from `0x00AC8120()`: `Some((vt+0x1D8 result, +0x4E4))`.
    pub target: Option<(bool, i32)>,
}

/// Original: 0x00B34920 (Em0010 gate, spawns the effect 0x00C59410)
/// Returns true when the effect is to be spawned.
pub fn gate_b34920(i: &Gate920In) -> bool {
    let b = &i.base;
    if early_out(b) {
        return false;
    }
    if !(b.w_dd4 & 0xE00 == 0
        && b.w_dd8 & 0x20_0000 == 0
        && b.b_ddc & 0x80 == 0
        && b.w4e4 == 0
        && !b.vt1d8
        && b.w870 > 0
        && b.step != 0
        && !b.a82e80
        && !i.a8c760_3f
        && i.action != 0x10_0001)
    {
        return false;
    }
    if b.w_dd8 & 0x8_0000 != 0 && i.a82e70 {
        return false;
    }
    if let Some((vt1d8, w4e4)) = i.target {
        if vt1d8 || w4e4 != 0 {
            return false;
        }
    }
    true
}

/// Inputs of `0x00B34B10`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate10In {
    pub dc8_not_1e: bool,
    pub early_out: bool,
    /// `+0x1744`
    pub w1744: i32,
    pub w4e4: i32,
    /// global `0x01BEA060` bit 0x2000000
    pub global_bit: bool,
    pub vt1d8: bool,
    pub w870: i32,
    pub action: i32,
    pub target: Option<(bool, i32)>,
}

/// Original: 0x00B34B10 (Em0010 gate, spawns the effect 0x00C593A0)
pub fn gate_b34b10(i: &Gate10In) -> bool {
    if i.dc8_not_1e && i.early_out {
        return false;
    }
    if !(i.w1744 != 1
        && i.w4e4 == 0
        && !i.global_bit
        && !i.vt1d8
        && i.w870 > 0
        && i.action == 0xA_0015)
    {
        return false;
    }
    if let Some((vt1d8, w4e4)) = i.target {
        if vt1d8 || w4e4 != 0 {
            return false;
        }
    }
    true
}

/// Motion ids of `0x00B32C90`: `(step 0 motion, step 2 motion)`.
/// Original: 0x00B32C90 (Em0010 exec, motion choice)
pub fn motions_b32c90(action: i32) -> (u32, u32) {
    if action == 0x1000_0011 {
        (0x3FA, 0x3FB)
    } else {
        (0x3F6, 0x3F7)
    }
}

/// Motion ids of `0x00B32D90`: `(step 0 motion, slider motions [a, b, c])`
/// where the slider is `KamaeTurnSlider` with weights 1, 0, -1 on
/// `a`, `middle`, `c` (the middle one is the `0x400` / `0x404` motion).
/// Original: 0x00B32D90 (Em0010 exec, motion choice)
pub fn motions_b32d90(action: i32) -> (u32, [u32; 3]) {
    if action == 0x1000_0013 {
        (0x403, [0x3B8, 0x404, 0x3B9])
    } else {
        (0x3FF, [0x3B5, 0x400, 0x3B6])
    }
}

/// Motion of `0x00B33170` from `+0x4B0`.
/// Original: 0x00B33170 (Em0010 exec, motion choice)
pub fn motion_b33170(w4b0: i32) -> u32 {
    if w4b0 == 0x2_0150 {
        0x461
    } else {
        0x455
    }
}

/// Attack timer written at the end of `0x00B33010` (`+0x1088`):
/// `(+0x18E4 * 60)` truncated, plus 120 when `+0x4A8` bit 0x40 is set.
/// Original: 0x00B33010 (Em0010 exec, attack timer)
pub fn attack_timer_b33010(delay_secs: f32, flag_4a8: u8) -> i32 {
    let f = delay_secs * 60.0;
    if flag_4a8 & 0x40 != 0 {
        (f + 120.0) as i32
    } else {
        f as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_a80() {
        let mut g = GateIn { w870: 5, step: 1, ..Default::default() };
        assert!(gate_b34a80(&g));
        g.a82e80 = true;
        assert!(!gate_b34a80(&g));
        g.a82e80 = false;
        g.dc8_not_1e = true;
        g.early_out = true;
        assert!(!gate_b34a80(&g));
    }

    #[test]
    fn gate_920() {
        let base = GateIn { w870: 5, step: 1, ..Default::default() };
        let mut g = Gate920In { base, ..Default::default() };
        assert!(gate_b34920(&g));
        g.action = 0x10_0001;
        assert!(!gate_b34920(&g));
        g.action = 0;
        g.target = Some((false, 1));
        assert!(!gate_b34920(&g));
    }

    #[test]
    fn gate_b10() {
        let mut g = Gate10In { w870: 1, action: 0xA_0015, ..Default::default() };
        assert!(gate_b34b10(&g));
        g.w1744 = 1;
        assert!(!gate_b34b10(&g));
    }

    #[test]
    fn motions_and_timer() {
        assert_eq!(motions_b32c90(0x1000_0011), (0x3FA, 0x3FB));
        assert_eq!(motions_b32d90(0x1000_0013).0, 0x403);
        assert_eq!(motion_b33170(0x2_0150), 0x461);
        assert_eq!(attack_timer_b33010(2.0, 0), 120);
        assert_eq!(attack_timer_b33010(2.0, 0x40), 240);
    }
}
