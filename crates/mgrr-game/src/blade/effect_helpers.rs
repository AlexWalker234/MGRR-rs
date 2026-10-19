//! The blade object's slash effect: the EST id a slash kind plays, and the
//! `+0x870` latch that keeps it to one effect until it is stopped.

/// The slash effects the stop clears, in the exe's order (`0x2B2` follows
/// when the alternate flag `DAT_00D467A0` is set).
pub const STOP_EFFECTS: [u32; 3] = [0x10D, 0x10C, 0x107];
/// The alternate slash effect.
pub const ALT_EFFECT: u32 = 0x2B2;

/// The EST id for slash kind `kind` (0x1A / 0x1B / 0x1C); with `alt`
/// (`DAT_00D467A0`) the first two play `0x2B2` instead. Other kinds play
/// nothing.
///
/// Original: 0x005D7710 (blade effect: kind to id)
pub fn blade_effect_id(kind: u32, alt: bool) -> Option<u32> {
    let id = match kind {
        0x1A => 0x10D,
        0x1B => 0x10C,
        0x1C => 0x107,
        _ => return None,
    };
    Some(if alt && (id == 0x10D || id == 0x10C) { ALT_EFFECT } else { id })
}

/// The `+0x870` latch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BladeEffect {
    pub latched: bool,
}

impl BladeEffect {
    /// Start the slash effect: when latched only the latch is kept;
    /// otherwise the id to play (if any) and the latch is set. The exe's
    /// two vfunc reads (`+0x6C`, `+0x88`) and the play (`0x004039A0`) are
    /// the caller's.
    ///
    /// Original: 0x005D7710 (blade effect: start)
    pub fn start(&mut self, kind: u32, alt: bool) -> Option<u32> {
        if self.latched {
            return None;
        }
        let id = blade_effect_id(kind, alt);
        self.latched = true;
        id
    }

    /// Stop: the ids to stop and the latch is cleared.
    ///
    /// Original: 0x005D75A0 (blade effect: stop)
    pub fn stop(&mut self, alt: bool) -> Vec<u32> {
        let mut out = STOP_EFFECTS.to_vec();
        if alt {
            out.push(ALT_EFFECT);
        }
        self.latched = false;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_ids() {
        assert_eq!(blade_effect_id(0x1A, false), Some(0x10D));
        assert_eq!(blade_effect_id(0x1B, true), Some(0x2B2));
        assert_eq!(blade_effect_id(0x1C, true), Some(0x107));
        assert_eq!(blade_effect_id(0x19, false), None);
    }

    #[test]
    fn latch() {
        let mut e = BladeEffect::default();
        assert_eq!(e.start(0x1A, false), Some(0x10D));
        assert_eq!(e.start(0x1B, false), None);
        assert_eq!(e.stop(true), vec![0x10D, 0x10C, 0x107, 0x2B2]);
        assert!(!e.latched);
    }
}
