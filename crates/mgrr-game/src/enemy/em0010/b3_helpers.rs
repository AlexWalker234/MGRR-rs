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

/// The effect spawn `0x00B34920` makes once its gate passes: `0x00C59410`
/// on the object's `+0x4F0` handle with bone -1, a zero offset (passed as
/// three words here), scale 1.0, then `DAT_0163B60C` = 1.5,
/// `DAT_0163CFA4` = pi, `DAT_0163DB48` = pi/4, flags 0x1001 and 0.
/// Floats are raw bits. The function then returns 1.
/// Original: 0x00B34920 (effect spawn)
pub fn spawn_b34920(h4f0: i32) -> crate::enemy::em0010::eff::Eff {
    crate::enemy::em0010::eff::Eff::CallN(
        0x00C5_9410,
        vec![h4f0, -1, 0, 0, 0, 0x3F80_0000, 0x3FC0_0000, 0x4049_0FDBu32 as i32, 0x3F49_0FDB, 0x1001, 0],
    )
}

/// The effect spawn `0x00B34B10` makes once its gate passes: `0x00C593A0`
/// on the `+0x4F0` handle with bone -1, a zero offset, `DAT_0163D2A0` = 2.5,
/// `DAT_0163B60C` = 1.5, then 0x24 and 8. The function then returns 1.
/// Original: 0x00B34B10 (effect spawn)
pub fn spawn_b34b10(h4f0: i32) -> crate::enemy::em0010::eff::Eff {
    crate::enemy::em0010::eff::Eff::CallN(
        0x00C5_93A0,
        vec![h4f0, -1, 0, 0, 0, 0x4020_0000, 0x3FC0_0000, 0x24, 8],
    )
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

/// One tick of the `0x00B32C90` / `0x00B32D90` step machine (`+0x61C`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KamaeTick {
    /// New `+0x61C`.
    pub step: i32,
    /// Motion started this tick (step 0: blend `DAT_0163D214`, flag 0x8000000;
    /// step 2 of `0x00B32C90`: blend 0, flag 0).
    pub play: Option<u32>,
    /// `0x00B2D210` ran (step 0).
    pub call_b2d210: bool,
    /// `KamaeTurnSlider` (`0x00A9F4C0`) set up with these motions at weights
    /// 1, 0, -1 (`0x00A9F600`, blend `DAT_0163D214`, flag 0x80000).
    pub slider: Option<[u32; 3]>,
    /// `0x00A947E0(0, 0, +0x1590, 0)` ran (`0x00B32D90` steps 2/3).
    pub call_a947e0: bool,
    /// `0x00AC80A0(1, 1)` motion step ran.
    pub motion_step: bool,
}

/// Original: 0x00B32C90 (`slider_ids = None`) and 0x00B32D90 (`Some`).
/// Step 0 plays `first`, calls `0x00B2D210` and falls into step 1, which
/// steps the motion and advances when it ends (`0x00A94CE0(0)`). Step 2
/// plays `second` (C90) or sets up the slider (D90) and falls into step 3,
/// which only steps the motion (D90 also calls `0x00A947E0` first).
/// Original: 0x00B32D90
pub fn kamae_tick(step: i32, motion_done: bool, first: u32, second: u32, slider_ids: Option<[u32; 3]>) -> KamaeTick {
    let mut t = KamaeTick { step, ..Default::default() };
    match step {
        0 | 1 => {
            if step == 0 {
                t.play = Some(first);
                t.call_b2d210 = true;
                t.step = 1;
            }
            t.motion_step = true;
            if motion_done {
                t.step += 1;
            }
        }
        2 | 3 => {
            if step == 2 {
                match slider_ids {
                    Some(ids) => t.slider = Some(ids),
                    None => t.play = Some(second),
                }
                t.step = 3;
            }
            t.call_a947e0 = slider_ids.is_some();
            t.motion_step = true;
        }
        _ => {}
    }
    t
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
    fn spawns() {
        use crate::enemy::em0010::eff::Eff;
        let Eff::CallN(a, v) = spawn_b34920(7) else { panic!() };
        assert_eq!((a, v.len(), f32::from_bits(v[7] as u32)), (0x00C5_9410, 11, std::f32::consts::PI));
        let Eff::CallN(a, v) = spawn_b34b10(7) else { panic!() };
        assert_eq!((a, f32::from_bits(v[5] as u32)), (0x00C5_93A0, 2.5));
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

    #[test]
    fn kamae_steps() {
        let (a, b) = motions_b32c90(0);
        let t = kamae_tick(0, false, a, b, None);
        assert_eq!((t.step, t.play, t.call_b2d210, t.motion_step), (1, Some(0x3F6), true, true));
        assert_eq!(kamae_tick(0, true, a, b, None).step, 2);
        assert_eq!(kamae_tick(1, false, a, b, None).step, 1);
        assert_eq!(kamae_tick(1, true, a, b, None).step, 2);
        assert_eq!(kamae_tick(2, false, a, b, None).play, Some(0x3F7));
        let (m, ids) = motions_b32d90(0x1000_0013);
        let t = kamae_tick(2, false, m, 0, Some(ids));
        assert_eq!((t.step, t.slider, t.play, t.call_a947e0), (3, Some([0x3B8, 0x404, 0x3B9]), None, true));
        assert!(!kamae_tick(3, false, a, b, None).call_a947e0);
    }
}
