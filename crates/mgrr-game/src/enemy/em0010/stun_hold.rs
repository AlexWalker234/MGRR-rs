//! The held stun, action `0xA000D` (`0x00B3E180`).
//!
//! Every tick the enemy-state mark is set to 4 for 120 frames (`+0x824`,
//! `+0x828`) and `+0xDB4` bit 8 is raised (no Rust field: its readers are
//! not ported). The steps (a step that ends falls into the next one in the
//! same tick):
//!
//! * 0: `0x1BE` (blend 8 frames, mirrored by `+0x1748` bit 0), the held
//!   item is released (`0x00B30B70`), the stun effect starts on the stun
//!   controller; 1: the loop's end -> 2.
//! * 2: `0x1BF` (no blend), the timer is 300 frames; 3: when it runs out the
//!   stun controller stops, the effect id 200 becomes 202 and 201 becomes
//!   203 and it starts again with no controller -> 4.
//! * 4: `0x1C0` (blend 10 frames); 5: the loop's end -> `SetWait`.
//! * 6 (set elsewhere): `0x1C2` (blend 5 frames), the timer 300, the stun
//!   effect; 7: when the timer runs out the stun controller stops and the
//!   get-up `0x00B3B400` runs.
//!
//! Not ported: the gun motion `0x00B34FD0` (step 0, only for the classes
//! with `0x20170`), `0x00C27F40(5, 1800.0)` (step 0, unknown), and
//! `+0x1748` bit 0 (the mirror: no writer ported, taken clear).

use super::*;

impl Soldier {
    /// Original: 0x00B3E180 (Em0010 exec 0xA000D)
    pub(super) fn exec_stun_hold(&mut self, input: &TickIn, out: &mut TickOut) {
        self.mark = 4;
        self.mark_frames = 120.0;
        let mirrored = false;
        if self.step == 0 {
            self.play_flags(0x1BE, 8.0 / 60.0, 1.0, mirrored);
            self.step = 1;
            self.release_item();
            out.ctl_fx.push(CtlFx::new(self.stun_effect, ctl::STUN));
        }
        if self.step == 1 {
            self.root_scale(1.0);
            if self.loop_done() {
                self.step = 2;
            }
            return;
        }
        if self.step == 2 {
            self.play_flags(0x1BF, 0.0, 1.0, mirrored);
            self.timer = 300.0;
            self.step = 3;
        }
        if self.step == 3 {
            self.root_scale(1.0);
            let before = self.timer;
            self.timer -= input.time;
            if before - input.time < 0.0 {
                out.ctl_stops.push((ctl::STUN, 1.0));
                if self.stun_effect == 200 {
                    self.stun_effect = 202;
                }
                if self.stun_effect == 201 {
                    self.stun_effect = 203;
                }
                out.ctl_fx.push(CtlFx::new(self.stun_effect, 0));
                self.step = 4;
            }
            return;
        }
        if self.step == 4 {
            self.play_flags(0x1C0, 10.0 / 60.0, 1.0, mirrored);
            self.step = 5;
        }
        if self.step == 5 {
            self.root_scale(1.0);
            if self.loop_done() {
                self.set_wait();
            }
            return;
        }
        if self.step == 6 {
            self.play_flags(0x1C2, 5.0 / 60.0, 1.0, false);
            self.timer = 300.0;
            out.ctl_fx.push(CtlFx::new(self.stun_effect, ctl::STUN));
            self.step = 7;
        }
        if self.step == 7 {
            self.root_scale(1.0);
            let before = self.timer;
            self.timer -= input.time;
            if before - input.time < 0.0 {
                out.ctl_stops.push((ctl::STUN, 1.0));
                self.reaction_end(false);
            }
        }
    }
}
