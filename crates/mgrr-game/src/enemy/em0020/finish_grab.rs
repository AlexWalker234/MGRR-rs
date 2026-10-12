//! Sam's finish grab (`0x200004`) and the struggle after it (`0x200005`).
//!
//! The request (`0x00434F00`): a blow of Raiden's while Sam's hit points
//! are below `+0x12B8`, he is not Zandatsu-able (vt +0x1D8) and the record
//! cuts. R-00 sets `+0x12B8` to 0 and holds the hit points at 3000
//! (`0x0041EC40`, `0x004377C0`), so in R-00 the grab never starts; it is
//! ported for the exe's other Sam fights. Raiden's side (his message `0x21`
//! → action `0xF5`) is `player::controller::sam_struggle`, driven by
//! `enemy::sam_finish`, which also places him by Sam's locator bone each
//! frame (`finish_placement`, every handler's tail) and carries the
//! presses and the button prompt; the outcomes `0x200006` / `0x200007` are
//! in `finish_outcome`. Not drawn: the press's hit effect (EST `0x88` at
//! Raiden's bone, only flagged in `Sam::press_effect`).

use super::{action, Sam, TickIn};
use bevy::prelude::*;

/// The X-mash prompt mask (`0x00CBC8F0(0x1000)`).
pub const MASH_X: u32 = 0x1000;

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
                self.struggle = Struggle::default();
                self.play(0x10E, 0.0);
                self.step = 1;
            }
            1 => {
                if self.motion.frame() as i32 > 99 {
                    self.step = 2;
                    self.struggle.frame = 100.0;
                }
            }
            2 => {
                let at = self.motion.frame();
                if let Some(back) = self.struggle.advance(at, input.time) {
                    if let Some(t) = self.motion.cur.as_mut() {
                        t.frame = back;
                    }
                }
            }
            _ => {}
        }
    }

    /// `0x00425760` (think, step 2 with Raiden): asks for the X-mash prompt
    /// (`0x00CBC8F0(0x1000)`); a press of Raiden's (`+0xCFC` bit 0x40) shows
    /// the hit effect and moves the struggle (`Struggle::press`); then the
    /// motion's end → Raiden wins (`0x200006`); 2000 frames of struggle or
    /// the frame back at 0 → Sam wins (`0x200007`).
    /// Original: 0x00425760
    pub(super) fn think_struggle(&mut self, input: &TickIn) {
        if self.step != 2 || !input.target.present {
            return;
        }
        self.prompt = Some(MASH_X);
        if std::mem::take(&mut self.press) {
            self.press_effect = true;
            self.struggle.press();
        }
        if let Some(next) = self.struggle.result(self.finished()) {
            self.request(next);
        }
    }

    /// `0x00A8CE90` on Sam's motion: where Raiden stands and faces while
    /// the finish grab and its struggle play (`0x00425630`, `0x0041A2D0`,
    /// `0x00432D20`, `0x00433120`): Sam's place plus the locator bone's
    /// translation turned by Sam's yaw, Sam's yaw plus the bone's. Zeros
    /// (Raiden on Sam) when the motion has no such bone.
    /// Original: 0x00A8CE90
    pub fn finish_placement(&self) -> Option<(Vec3, f32)> {
        if !matches!(self.action, action::FINISH_GRAB | action::STRUGGLE | action::RAIDEN_WINS | action::SAM_WINS) {
            return None;
        }
        let t = self.motion.cur.as_ref()?;
        let (off, rot) = t.motion.sample_locator(t.frame).unwrap_or((Vec3::ZERO, Vec3::ZERO));
        Some((self.body.pos + Quat::from_rotation_y(self.yaw) * off, super::wrap(self.yaw + rot.y)))
    }
}

/// The struggle's numbers (`0x0041A2D0`, `0x00425760`): the motion frame
/// the struggle holds up (`+0x920`), the frames spent (`+0x924`), the hold
/// after a press (`+0x1394`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Struggle {
    pub frame: f32,
    pub time: f32,
    pub hold: bool,
}

impl Struggle {
    /// Frames a press adds to `+0x920`.
    pub const PRESS_FRAMES: f32 = 10.0;
    /// `+0x924` at which Sam wins.
    pub const TIME_LIMIT: f32 = 2000.0;

    /// A press: `+0x920` += 10 and the hold on.
    pub fn press(&mut self) {
        self.frame += Self::PRESS_FRAMES;
        self.hold = true;
    }

    /// One frame at motion frame `at`: the hold ends once `+0x920` is no
    /// longer past the motion's frame; unless held the frame steps back by
    /// one (returned: the motion plays from there); `+0x924` += `dt`.
    pub fn advance(&mut self, at: f32, dt: f32) -> Option<f32> {
        if self.hold && self.frame <= at {
            self.hold = false;
        }
        let back = (!self.hold).then(|| {
            self.frame -= 1.0;
            self.frame
        });
        self.time += dt;
        back
    }

    /// The think's verdict: the motion ended → `0x200006`; the time up or
    /// the frame back at 0 → `0x200007`.
    pub fn result(&self, motion_ended: bool) -> Option<u32> {
        if motion_ended {
            Some(action::RAIDEN_WINS)
        } else if self.time >= Self::TIME_LIMIT || self.frame <= 0.0 {
            Some(action::SAM_WINS)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sam's motion at one frame a tick, the exe's order: the execute
    /// (`advance`: step back, the motion plays on), then the think.
    fn run(presses: &[usize], len: usize) -> (u32, usize) {
        let mut s = Struggle { frame: 100.0, ..Struggle::default() };
        let mut at = 100.0f32;
        for tick in 0..len {
            if let Some(b) = s.advance(at, 1.0) {
                at = b;
            }
            at += 1.0;
            if presses.contains(&tick) {
                s.press();
            }
            if let Some(r) = s.result(at >= 140.0) {
                return (r, tick);
            }
        }
        (0, len)
    }

    #[test]
    fn no_presses_sam_wins() {
        let (r, t) = run(&[], 1000);
        assert_eq!(r, 0x200007);
        assert!((95..=105).contains(&t), "{t}");
    }

    #[test]
    fn mashing_runs_the_motion_out() {
        let presses: Vec<usize> = (0..200).step_by(3).collect();
        let (r, _) = run(&presses, 400);
        assert_eq!(r, 0x200006);
    }

    #[test]
    fn a_press_holds_the_frame_until_the_motion_catches_up() {
        let mut s = Struggle { frame: 50.0, ..Struggle::default() };
        s.press();
        assert_eq!((s.frame, s.hold), (60.0, true));
        assert_eq!(s.advance(55.0, 1.0), None);
        assert_eq!(s.advance(60.0, 1.0), Some(59.0));
        assert!(!s.hold);
    }

    #[test]
    fn the_time_limit_is_sams() {
        let s = Struggle { frame: 50.0, time: 2000.0, hold: false };
        assert_eq!(s.result(false), Some(0x200007));
        assert_eq!(Struggle::default().result(false), Some(0x200007));
    }
}
