//! The three QTE event objects' updates (`0x0046E870` / `0x0046EC90` /
//! `0x0046ED30`, `docs/re/r00_level.md`): mash tests on the Y prompt and a
//! skip test, ended early by Raiden's `+0x148A` skip bits.
#![allow(dead_code)]

/// Which of the three event objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QteKind {
    /// `0x0046E870`: mash test, skip bit 0x08.
    MashA,
    /// `0x0046EC90`: skip test, skip bit 0x10.
    SkipB,
    /// `0x0046ED30`: mash test, skip bits 0x18.
    MashC,
}

impl QteKind {
    /// The `+0x148A` bits that end the event at once.
    pub fn skip_mask(self) -> u8 {
        match self {
            QteKind::MashA => 0x08,
            QteKind::SkipB => 0x10,
            QteKind::MashC => 0x18,
        }
    }
}

/// The mash prompt button (`0x00CBC8F0(0x4000, 1)`): Y.
pub const MASH_PROMPT: u32 = 0x4000;
/// The mash window ends at this motion frame.
pub const MASH_END_FRAME: f32 = 45.0;
/// A full count only succeeds from this frame on.
pub const MASH_MIN_FRAME: f32 = 35.0;

/// Engine calls.
pub trait QteMashHost {
    /// `0x00B7D8B0`, then vtable `+0x320(1/60)`.
    fn base_update(&mut self);
    /// Raiden's handle resolves (`0x00A81330`).
    fn player_present(&mut self) -> bool;
    /// Raiden's `+0x148A` byte when the object is a `Pl0000`
    /// (`DAT_01B34D50`), else `None`.
    fn player_skip_bits(&mut self) -> Option<u8>;
    /// `0x00A959F0(0)`: the motion frame.
    fn motion_frame(&mut self) -> f32;
    /// `0x00B7C970`: Raiden's life (`+0x870`).
    fn player_life(&mut self) -> i32;
    /// `0x00CBC8F0(button, 1)`.
    fn prompt(&mut self, button: u32);
    /// `0x00B7A7C0`: presses this frame.
    fn presses(&mut self) -> i32;
    /// `0x00B96B30` (Raiden's event end), `0x00DC1270(15.0, 0)` and the
    /// request `0x00A8CAF0(0x11, 0, 0, 0)`.
    fn end_event(&mut self);
    /// vtable `+0x1C`: the success notify.
    fn succeed(&mut self);
}

/// The event object's words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct QteMashWork {
    /// `+0x61C`: the step (0 = not started).
    pub step_61c: i32,
    /// `+0x940`: presses still needed.
    pub count_940: i32,
}

/// What an update did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QteOutcome {
    Running,
    /// Ended without success (skip bits, or Raiden gone).
    Ended,
    /// The full count reached in the window: ended and `+0x1C` called.
    Succeeded,
}

/// Original: 0x0046E870 (mash test A), 0x0046EC90 (skip test B),
/// 0x0046ED30 (mash test C)
pub fn qte_mash_update(kind: QteKind, w: &mut QteMashWork, h: &mut dyn QteMashHost) -> QteOutcome {
    h.base_update();
    let present = h.player_present();
    if present && h.player_skip_bits().is_some_and(|b| b & kind.skip_mask() != 0) {
        h.end_event();
        return QteOutcome::Ended;
    }
    if w.step_61c == 0 {
        return QteOutcome::Running;
    }
    if !present {
        h.end_event();
        return QteOutcome::Ended;
    }
    if kind == QteKind::SkipB || h.motion_frame() >= MASH_END_FRAME || h.player_life() < 1 {
        return QteOutcome::Running;
    }
    h.prompt(MASH_PROMPT);
    w.count_940 -= h.presses();
    if w.count_940 >= 0 || h.motion_frame() < MASH_MIN_FRAME {
        return QteOutcome::Running;
    }
    h.end_event();
    h.succeed();
    QteOutcome::Succeeded
}

#[cfg(test)]
mod tests {
    use super::*;

    struct H {
        present: bool,
        bits: u8,
        frame: f32,
        presses: i32,
        log: Vec<&'static str>,
    }
    impl QteMashHost for H {
        fn base_update(&mut self) {}
        fn player_present(&mut self) -> bool {
            self.present
        }
        fn player_skip_bits(&mut self) -> Option<u8> {
            Some(self.bits)
        }
        fn motion_frame(&mut self) -> f32 {
            self.frame
        }
        fn player_life(&mut self) -> i32 {
            10
        }
        fn prompt(&mut self, _: u32) {
            self.log.push("prompt");
        }
        fn presses(&mut self) -> i32 {
            self.presses
        }
        fn end_event(&mut self) {
            self.log.push("end");
        }
        fn succeed(&mut self) {
            self.log.push("ok");
        }
    }

    fn h(frame: f32) -> H {
        H { present: true, bits: 0, frame, presses: 1, log: vec![] }
    }

    #[test]
    fn mash_counts_down_in_window() {
        let mut w = QteMashWork { step_61c: 1, count_940: 1 };
        let mut hh = h(20.0);
        assert_eq!(qte_mash_update(QteKind::MashA, &mut w, &mut hh), QteOutcome::Running);
        assert_eq!(qte_mash_update(QteKind::MashA, &mut w, &mut hh), QteOutcome::Running);
        assert_eq!(w.count_940, -1); // below 0 but before frame 35
        hh.frame = 40.0;
        assert_eq!(qte_mash_update(QteKind::MashA, &mut w, &mut hh), QteOutcome::Succeeded);
        hh.frame = 45.0;
        assert_eq!(qte_mash_update(QteKind::MashC, &mut w, &mut hh), QteOutcome::Running);
    }

    #[test]
    fn skip_bits_and_absent_player() {
        let mut w = QteMashWork { step_61c: 0, count_940: 5 };
        let mut hh = h(0.0);
        hh.bits = 0x10;
        assert_eq!(qte_mash_update(QteKind::MashA, &mut w, &mut hh), QteOutcome::Running);
        assert_eq!(qte_mash_update(QteKind::SkipB, &mut w, &mut hh), QteOutcome::Ended);
        assert_eq!(qte_mash_update(QteKind::MashC, &mut w, &mut hh), QteOutcome::Ended);
        hh.bits = 0;
        w.step_61c = 1;
        assert_eq!(qte_mash_update(QteKind::SkipB, &mut w, &mut hh), QteOutcome::Running);
        hh.present = false;
        assert_eq!(qte_mash_update(QteKind::SkipB, &mut w, &mut hh), QteOutcome::Ended);
    }
}
