//! The finish grab's outcomes: `0x200006` (`0x00432D20`, Raiden's presses
//! ran the struggle's motion out: the blade is Raiden's, Sam is hurt) and
//! `0x200007` (`0x00433120`, Sam held: Raiden is hurt, parameter `0x2F`).
//!
//! Both are the same step machine over different units: `0x115` → `0x116`
//! (Sam wins: `0x110` → `0x111`), then `0x11A` (the sword is re-linked to
//! his root, slot `0x12`; from frame 110 to the bone `0x701`) → `0x11B`;
//! at its end the sword music (`0x0041B200`) and the battle wait. Raiden
//! follows with his own `0x1AC`.. / `0x1A7`.. units (`sam_struggle`) and is
//! placed by Sam's locator bone (`finish_placement`).
//!
//! Not built: the sword's re-links (no sword part in the port), the
//! "damaged C body" part flag (`+0xF70` bit 0 at two thirds of the range),
//! the sword music (`bgm_Samuel_Stage6_Sword_Lost` / `_Pickedup`, a counter
//! `+0x14B8`), the counter flag `+0x1370` (cleared at step 8).

use super::{action, Sam};

/// What one frame of the outcome asks of Sam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// Play a unit (blend 0).
    Play(u32),
    /// Step 4: the sword goes to his root; step 8: to bone `0x701`.
    Relink(u32),
    /// The end: the sword music and back to the battle wait.
    End,
}

/// The step machine of `0x00432D20` / `0x00433120`. `first` is the unit of
/// steps 0..1 (`0x115` / `0x110`, the second is the next id), `finished` the
/// motion's end (`0x00A94CE0`), `frame` its frame (`0x00A959F0`).
/// Returns what the frame asked for.
pub fn step(step: &mut u32, first: u32, finished: bool, frame: i32) -> Vec<Cmd> {
    let mut out = Vec::new();
    // A unit started this frame has not ended and is at its frame 0 when
    // the exe falls through into the next step's check.
    let (mut finished, mut frame) = (finished, frame);
    match *step {
        0 => {
            out.push(Cmd::Play(first));
            *step = 1;
        }
        1 => {
            if finished {
                *step = 2;
            }
        }
        2 | 3 => {
            if *step == 2 {
                out.push(Cmd::Play(first + 1));
                (finished, *step) = (false, 3);
            }
            if finished {
                *step = 4;
            }
        }
        4 | 5 => {
            if *step == 4 {
                out.push(Cmd::Play(0x11A));
                out.push(Cmd::Relink(0x12));
                (finished, frame, *step) = (false, 0, 5);
            }
            if frame > 0x6D {
                *step = 8;
            }
            if finished {
                *step = 6;
            }
        }
        6 | 7 => {
            if *step == 6 {
                out.push(Cmd::Play(0x11B));
                (finished, *step) = (false, 7);
            }
            if finished {
                out.push(Cmd::End);
            }
        }
        8 | 9 => {
            if *step == 8 {
                out.push(Cmd::Relink(0x701));
                *step = 9;
            }
            if finished {
                *step = 6;
            }
        }
        _ => {}
    }
    out
}

impl Sam {
    /// `0x00432D20` (`raiden_wins`: Sam hurt by 50, units from `0x115`) and
    /// `0x00433120` (Raiden hurt by parameter `0x2F`, units from `0x110`).
    /// On motion flag 56 (`0x38`) each frame. Raiden is placed by
    /// `finish_placement`.
    /// Original: 0x00432D20, 0x00433120
    pub(super) fn finish_outcome(&mut self, raiden_wins: bool) {
        if self.flag(0x38) {
            if raiden_wins {
                self.hurt(0x32);
            } else {
                self.raiden_damage = Some(0x2F);
            }
        }
        let first = if raiden_wins { 0x115 } else { 0x110 };
        let (finished, frame) = (self.finished(), self.motion.frame() as i32);
        let mut st = self.step;
        for cmd in step(&mut st, first, finished, frame) {
            match cmd {
                Cmd::Play(u) => {
                    self.play(u, 0.0);
                }
                Cmd::Relink(_) => {}
                Cmd::End => self.request(action::WAIT),
            }
        }
        // `request` resets the step; the machine's own step otherwise stays.
        if self.action == action::RAIDEN_WINS || self.action == action::SAM_WINS {
            self.step = st;
        }
    }

    /// `0x0042C560` (Sam's damage, vt +0x30C), the parts this needs: the
    /// amount scaled by parameter `0x63` (`+0x14E8`, rounded, at least 1)
    /// while his hit points are within `+0x12B8`..`+0x12B4`, taken off and
    /// held at 1 (the counter flag `+0x1370` and the phase flags `+0xDC0`,
    /// `+0xF70..` are not built).
    /// Original: 0x0042C560
    pub(super) fn hurt(&mut self, amount: i32) {
        let in_range = self.hp <= self.max_hp && self.hp_floor <= self.hp;
        let amount = if in_range {
            ((amount as f32 * super::super::assets::param_float(&self.params, 0x63)).round() as i32).max(1)
        } else {
            amount
        };
        self.hp = (self.hp - amount).max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play_ids(cmds: &[Cmd]) -> Vec<u32> {
        cmds.iter().filter_map(|c| if let Cmd::Play(u) = c { Some(*u) } else { None }).collect()
    }

    /// Every unit ends the frame after it starts; returns the played units
    /// and whether the machine ended.
    fn run(first: u32) -> (Vec<u32>, bool) {
        let (mut st, mut played) = (0, vec![]);
        for _ in 0..40 {
            let finished = st != 0;
            let cmds = step(&mut st, first, finished, 0);
            played.extend(play_ids(&cmds));
            if cmds.contains(&Cmd::End) {
                return (played, true);
            }
        }
        (played, false)
    }

    #[test]
    fn raiden_wins_plays_a690_pair_then_the_end() {
        let (p, ended) = run(0x115);
        assert!(ended);
        assert_eq!(p[0], 0x115);
        assert_eq!(p[1], 0x116);
        assert!(p.contains(&0x11A) && p.contains(&0x11B));
    }

    #[test]
    fn sam_wins_uses_the_a698_pair() {
        let (p, ended) = run(0x110);
        assert!(ended);
        assert_eq!(&p[..2], &[0x110, 0x111]);
    }

    #[test]
    fn past_frame_109_the_blade_goes_to_bone_0x701() {
        let mut st = 5;
        let cmds = step(&mut st, 0x115, false, 0x6E);
        assert_eq!(st, 8);
        let cmds2 = step(&mut st, 0x115, false, 0x6E);
        assert_eq!(cmds2, vec![Cmd::Relink(0x701)]);
        assert_eq!(st, 9);
        assert!(cmds.is_empty());
        step(&mut st, 0x115, true, 0x70);
        assert_eq!(st, 6);
    }
}
