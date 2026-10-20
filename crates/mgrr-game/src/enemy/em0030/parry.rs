//! The Gekko's parry reaction (`0x00B6B850`, vt slot for the parry hit
//! kinds `0xBE..0xC7`), as a pure decision.

/// What `0x00B6B850` decides.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ParryOut {
    /// The request (action, parameter); also queued in `+0xDF8` / `+0xE00`
    /// for the `0x30002` family.
    pub request: Option<(u32, u32)>,
    pub queue: bool,
    /// `+0xE68` bits OR-ed in.
    pub e68_or: u32,
    /// The yaw turned by π (kind `0xC1` over half its hit points).
    pub turn_around: bool,
    /// Kind `0xC3`: the attacker's held object (`0x00412580`) is asked for
    /// hit kind `0x2D` (vt+0x14C / vt+0x150) and the Gekko takes `0x2D`.
    pub grab_2d: bool,
    /// Kind `0xC4`: vt+0x314 and the cut flag vt+0x1D4(0).
    pub release: bool,
    /// Bit 1 of the mode, kinds `0xC3` / `0xC4` / `0xC5`: `0x00AC8A80` on
    /// the attacker's link; `[0x24A]` = 30 for `0xC3`.
    pub link_call: bool,
    pub f928: Option<f32>,
}

/// Original: 0x00B6B850 (Em0030: parried). `mode` bits 2 / 4 react, bit 1
/// marks. `f8c_10000000` is the record's `[0x23]` bit 0x10000000, `e6c` the
/// armour bits, `dc8_neg` the parameter's bit 31 (mirrored side).
pub fn parry_reaction(kind: u32, mode: u8, f8c_10000000: bool, e6c: u32, hp: i32, max_hp: i32, action: u32, dc8_neg: bool) -> ParryOut {
    let mut o = ParryOut::default();
    if mode & 6 != 0 {
        match kind {
            0xC3 => o.grab_2d = true,
            0xC4 => o.release = true,
            _ if !f8c_10000000 && (mode & 4 == 0 || e6c & 0x38_0000 == 0) => {
                if max_hp / 2 < hp {
                    o.request = Some((0x40003, 0x40002));
                    if kind == 0xC1 {
                        o.e68_or |= 0x10;
                        o.turn_around = true;
                    }
                } else if action != 0x30002 {
                    let p = match kind {
                        0xBE | 0xC6 => Some(if dc8_neg { 4 } else { 3 }),
                        0xBF | 0xC1 | 0xC7 => Some(if dc8_neg { 0x8000_0000 } else { 4 }),
                        0xC0 | 0xC5 => Some(if dc8_neg { 3 } else { 4 }),
                        _ => None,
                    };
                    o.request = Some(match p {
                        Some(p) => (0x30002, p),
                        None => (0x40003, 0x40002),
                    });
                    o.queue = true;
                }
            }
            _ => {}
        }
    }
    if mode & 1 != 0 {
        match kind {
            0xBE => o.e68_or |= 0x2000,
            0xC3 | 0xC4 | 0xC5 => {
                if kind == 0xC3 {
                    o.e68_or |= 0x4000;
                    o.f928 = Some(30.0);
                }
                o.e68_or |= 0x800;
                o.link_call = true;
            }
            _ => {}
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parry_branches() {
        let o = parry_reaction(0xC1, 2, false, 0, 80, 100, 0, false);
        assert_eq!((o.request, o.e68_or, o.turn_around), (Some((0x40003, 0x40002)), 0x10, true));
        let o = parry_reaction(0xBF, 2, false, 0, 50, 100, 0, true);
        assert_eq!((o.request, o.queue), (Some((0x30002, 0x8000_0000)), true));
        assert_eq!(parry_reaction(0xC0, 2, false, 0, 10, 100, 0, false).request, Some((0x30002, 4)));
        assert_eq!(parry_reaction(0xC2, 2, false, 0, 10, 100, 0, false).request, Some((0x40003, 0x40002)));
        assert_eq!(parry_reaction(0xBE, 2, false, 0, 10, 100, 0x30002, false).request, None);
        assert_eq!(parry_reaction(0xBE, 4, false, 0x8_0000, 10, 100, 0, false).request, None);
        assert!(parry_reaction(0xC3, 2, false, 0, 10, 100, 0, false).grab_2d);
        let o = parry_reaction(0xC3, 1, false, 0, 10, 100, 0, false);
        assert_eq!((o.e68_or, o.f928, o.link_call), (0x4800, Some(30.0), true));
        assert_eq!(parry_reaction(0xBE, 1, false, 0, 10, 100, 0, false).e68_or, 0x2000);
    }
}
