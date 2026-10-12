//! Raiden's side of Sam's finish grab: `Pl0000` action `0xF5`, started by
//! the message `0x21` (`0x00BF5690`) and run by `0x0041A530` with the
//! per-frame pre-think `0x0041A4D0` (both live in Sam's code range).
//!
//! Raiden plays his half of the paired motions out of `em0020.dat`
//! (`Pl0010_a680` .. `a69f`, map units `0x1A4`..): the grab `0x1A4`, the
//! struggle `0x1A5` (step 3), then, when Sam's action becomes `0x200006`
//! (Raiden wins) or `0x200007` (Sam wins), the matching outcome units
//! `0x1AC` → `0x1AD` → `0x1B1` → `0x1B2` / `0x1A7` → `0x1A8` → `0x1B1` →
//! `0x1B2`, and back to the ground (`vtable +0x388(0)`). In the struggle
//! (step 3) his motion time is Sam's (`0x00A958C0` → `0x00A95E60`); the
//! placement comes from Sam's side (`Sam::finish_placement`).
//!
//! Not built: the camera / HUD calls of the start (`0x00A92F90`
//! `0x00E22F10` `0x00DA8810` `0x00DB3E80`), the per-frame `vtable +0x318`,
//! the weapon calls (`0x008E3C10` / `0x008E6D00`), `0x00DC1270(0, 0)` and
//! the bit 1 of the global set `0x01BEA060` cleared at the end
//! (`0x004168F0`); the layer flags `0x8038000` of the motion calls.

use super::*;

/// Raiden's step in the action (`+0x61C`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StruggleSide {
    pub step: u32,
}

/// What a frame of `0xF5` asks of Raiden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    /// Play this animation-map unit (no blend).
    Play(u32),
    /// The action is over: back to the ground.
    End,
}

/// Sam's `0x200006` / `0x200007` ids, read by the pre-think.
const RAIDEN_WINS: u32 = 0x200006;
const SAM_WINS: u32 = 0x200007;

/// Raiden's units → `em0020.dat` motions (its animation map, units with
/// `other` = Raiden).
pub fn unit_motion(unit: u32) -> Option<&'static str> {
    Some(match unit {
        0x1A4 => "Pl0010_a680",
        0x1A5 => "Pl0010_a681",
        0x1A7 => "Pl0010_a698",
        0x1A8 => "Pl0010_a699",
        0x1AC => "Pl0010_a690",
        0x1AD => "Pl0010_a691",
        0x1B1 => "Pl0010_a69e",
        0x1B2 => "Pl0010_a69f",
        _ => return None,
    })
}

impl StruggleSide {
    /// `0x0041A4D0` (the pre-think): in the struggle (step 3) Sam's action
    /// `0x200006` takes the step to 4, `0x200007` to 0xC.
    /// Original: 0x0041A4D0
    pub fn pre_think(&mut self, sam_action: Option<u32>) {
        if self.step == 3 {
            match sam_action {
                Some(RAIDEN_WINS) => self.step = 4,
                Some(SAM_WINS) => self.step = 0xC,
                _ => {}
            }
        }
    }

    /// Whether his motion time follows Sam's this frame (step 3).
    pub fn follows_sam(&self) -> bool {
        self.step == 3
    }

    /// `0x0041A530`: one frame. `finished` is his motion's end
    /// (`0x00A94CE0`). The odd steps wait for the unit they play, the even
    /// ones start the next (step 3 waits for Sam).
    /// Original: 0x0041A530
    pub fn step(&mut self, finished: bool) -> Option<Cmd> {
        // (step it plays a unit in, unit): the rest wait for the end.
        let play = |s: &mut u32, unit: u32| {
            *s += 1;
            Some(Cmd::Play(unit))
        };
        match self.step {
            0 => play(&mut self.step, 0x1A4),
            2 => play(&mut self.step, 0x1A5),
            4 => play(&mut self.step, 0x1AC),
            6 => play(&mut self.step, 0x1AD),
            8 => play(&mut self.step, 0x1B1),
            10 => play(&mut self.step, 0x1B2),
            0xC => play(&mut self.step, 0x1A7),
            0xE => play(&mut self.step, 0x1A8),
            0x10 => play(&mut self.step, 0x1B1),
            0x12 => play(&mut self.step, 0x1B2),
            1 | 5 | 7 | 9 | 0xD | 0xF | 0x11 if finished => {
                self.step += 1;
                None
            }
            0xB | 0x13 if finished => Some(Cmd::End),
            _ => None,
        }
    }
}

impl Controller {
    /// Raiden takes the finish grab (message `0x21`): the scripted act,
    /// the action's step 0.
    /// Original: 0x00BF5690
    pub fn start_struggle(&mut self) -> (StruggleSide, Vec<(f32, String)>) {
        (StruggleSide::default(), self.start_scripted(Act::Event))
    }

    /// One frame of `0xF5` (`0x0041A4D0` then `0x0041A530`): `sam_action`
    /// and `sam_frame` are Sam's current action and motion frame, `up`
    /// whether Raiden's motion is to follow Sam's frame. Returns true when
    /// the action ended (the caller hands Raiden back to the ground).
    /// Original: 0x0041A530
    pub fn struggle_tick(&mut self, side: &mut StruggleSide, sam_action: Option<u32>, sam_frame: f32) -> bool {
        side.pre_think(sam_action);
        if side.follows_sam() {
            if let Some(t) = self.player.cur.as_mut() {
                t.frame = sam_frame;
            }
        }
        match side.step(self.player.finished()) {
            Some(Cmd::Play(u)) => {
                if let Some(name) = unit_motion(u) {
                    self.script_motion(name, 0.0, false);
                }
                false
            }
            Some(Cmd::End) => true,
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the machine, each played unit ending `len` frames later.
    fn run(sam: &[(usize, u32)]) -> (Vec<u32>, bool) {
        let mut side = StruggleSide::default();
        let (mut played, mut left) = (vec![], 0usize);
        let mut sam_action = 0;
        for t in 0..400 {
            if let Some(&(_, a)) = sam.iter().find(|s| s.0 == t) {
                sam_action = a;
            }
            side.pre_think(Some(sam_action));
            let finished = left == 0 && !played.is_empty();
            if left > 0 {
                left -= 1;
            }
            match side.step(finished) {
                Some(Cmd::Play(u)) => {
                    played.push(u);
                    left = 5;
                }
                Some(Cmd::End) => return (played, true),
                None => {}
            }
        }
        (played, false)
    }

    #[test]
    fn the_struggle_waits_for_sam() {
        let (played, ended) = run(&[]);
        assert_eq!(played, vec![0x1A4, 0x1A5]);
        assert!(!ended);
    }

    #[test]
    fn raiden_winning_plays_the_1ac_chain() {
        let (played, ended) = run(&[(100, 0x200006)]);
        assert!(ended);
        assert_eq!(played, vec![0x1A4, 0x1A5, 0x1AC, 0x1AD, 0x1B1, 0x1B2]);
    }

    #[test]
    fn sam_winning_plays_the_1a7_chain() {
        let (played, ended) = run(&[(100, 0x200007)]);
        assert!(ended);
        assert_eq!(played, vec![0x1A4, 0x1A5, 0x1A7, 0x1A8, 0x1B1, 0x1B2]);
    }

    #[test]
    fn only_the_struggle_listens_to_sam() {
        let mut side = StruggleSide { step: 1 };
        side.pre_think(Some(0x200006));
        assert_eq!(side.step, 1);
    }

    #[test]
    fn units_map_to_the_paired_motions() {
        assert_eq!(unit_motion(0x1AC), Some("Pl0010_a690"));
        assert_eq!(unit_motion(0x1A7), Some("Pl0010_a698"));
        assert_eq!(unit_motion(0x1FF), None);
    }
}
