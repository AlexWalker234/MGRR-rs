//! Sam's finish grab (`0x200004`) and the struggle after it (`0x200005`).
//!
//! The request (`0x00434F00`): a blow of Raiden's while Sam's hit points
//! are below `+0x12B8`, he is not Zandatsu-able (vt +0x1D8) and the record
//! cuts. R-00 sets `+0x12B8` to 0 and holds the hit points at 3000
//! (`0x0041EC40`, `0x004377C0`), so in R-00 the grab never starts; it is
//! ported for the exe's other Sam fights. Not ported: Raiden's side (his
//! message `0x21` → action `0xF5`, placed on Sam each frame by the
//! motion's root as in `sam_grab`), the struggle's button prompt and
//! presses (`0x00CBC8F0(0x1000)`, Raiden `+0xCFC` bit 0x40: a hit effect
//! EST `0x88` at his bone, `+0x920` += 10, the hold `+0x1394`), and the
//! outcomes `0x200006` / `0x200007` (`0x00432D20` / `0x00433120`, only
//! documented: the request falls back to the battle wait).

use super::{action, Sam, TickIn};

impl Sam {
    /// `0x00434F00`'s finish-grab test. The record's `+0x94` value is not
    /// carried by `RaidenHit` (taken as 0); `+0x8C` bit 0x40000000 or
    /// `+0x92` bit 0 make it cut, kinds 0x5F / 0x94 never, 0x7E..0x81
    /// always. The attacker's `+0x4C0` bit 0x10 gate is not checked (not
    /// carried either).
    /// Original: 0x00434F00
    pub(super) fn finish_grab_due(&self, hit: &crate::raiden_hits::RaidenHit) -> bool {
        let mut cut = hit.f8c & 0x4000_0000 != 0 || hit.f90 & 0x1_0000 != 0;
        if matches!(hit.kind, 0x5F | 0x94) {
            cut = false;
        }
        if (0x7E..=0x81).contains(&hit.kind) {
            cut = true;
        }
        self.hp > 0 && self.hp < self.hp_floor && !self.zandatsu && cut
    }

    /// `0x00425630`: unit `0x10D` (no blend), then `0x200005`.
    /// Original: 0x00425630
    pub(super) fn finish_grab(&mut self) {
        match self.step {
            0 => {
                self.play(0x10D, 0.0);
                self.step = 1;
            }
            1 if self.finished() => self.request(action::STRUGGLE),
            _ => {}
        }
    }

    /// `0x0041A2D0`: unit `0x10E`; past its frame 99 the struggle (step 2)
    /// starts at frame 100 (`+0x920`); unless held, each frame steps that
    /// frame back by one and plays from there; `+0x924` counts the frames.
    /// Original: 0x0041A2D0
    pub(super) fn struggle(&mut self, input: &TickIn) {
        match self.step {
            0 => {
                self.struggle_frame = 0.0;
                self.struggle_time = 0.0;
                self.struggle_hold = false;
                self.play(0x10E, 0.0);
                self.step = 1;
            }
            1 => {
                if self.motion.frame() as i32 > 99 {
                    self.step = 2;
                    self.struggle_frame = 100.0;
                }
            }
            2 => {
                if self.struggle_hold && self.struggle_frame <= self.motion.frame() {
                    self.struggle_hold = false;
                }
                if !self.struggle_hold {
                    self.struggle_frame -= 1.0;
                    if let Some(t) = self.motion.cur.as_mut() {
                        t.frame = self.struggle_frame;
                    }
                }
                self.struggle_time += input.time;
            }
            _ => {}
        }
    }

    /// `0x00425760` (think, step 2 with Raiden): the motion's end → Raiden
    /// wins (`0x200006`); 2000 frames of struggle or the frame back at 0 →
    /// Sam wins (`0x200007`). The presses are not ported (see the module).
    /// Original: 0x00425760
    pub(super) fn think_struggle(&mut self, input: &TickIn) {
        if self.step != 2 || !input.target.present {
            return;
        }
        if self.finished() {
            self.request(0x200006);
        } else if self.struggle_time >= 2000.0 || self.struggle_frame <= 0.0 {
            self.request(0x200007);
        }
    }
}
