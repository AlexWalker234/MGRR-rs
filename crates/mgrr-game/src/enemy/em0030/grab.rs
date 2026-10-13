//! The Gekko's grab chain: starting a grab (`0x00B6DE50`) and the wire tug of
//! war (`0xA0002`, `0x00B6E640`), as pure rules. Raiden's half is driven by
//! the Gekko: it plays the wire's paired units on him (`wire::Cmd`), hurts
//! him and lets him go; the world side (his `Act`, the Y prompt, the hit
//! on him) is not wired yet.

use super::wire::pull_unit;

/// Original: 0x00B6DE50 (Em0030 vt+0x150, "start a hit kind").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartGrab {
    /// The action requested (`0x00B66B20`).
    pub action: u32,
    /// Invincible frames (`vtable +0x220`, `+0x8D8`).
    pub invuln: f32,
    /// Kind `0x32` first moves the Gekko to time group 2 (`0x00A93090`).
    pub time_group: Option<u32>,
    /// Kind `0x32` also sets the wire's action to its pull (action 2,
    /// `0x00A8CAF0`) when the Gekko's link and its link resolve to a wire.
    pub wire_pull: bool,
}

/// Original: 0x00B6DE50 (Em0030 vt+0x150): with an attacker the link is
/// replaced by it (`0x00A7C950` / `0x00A7C960`), the Gekko is invincible 10
/// frames and the kind picks the action: 0 → `0x30001`, `0x24` → `0x30004`,
/// `0x2D` → `0xA0000`, `0x31` → `0xA0001`, `0x32` → `0xA0002`, `0x34` /
/// `0x35` / `0x36` → `0xA0003` / `0xA0004` / `0xA0005`. Without an attacker,
/// or another kind, nothing is requested.
pub fn start_grab(kind: u32, has_attacker: bool) -> Option<StartGrab> {
    if !has_attacker {
        return None;
    }
    let action = match kind {
        0 => 0x30001,
        0x24 => 0x30004,
        0x2D => 0xA0000,
        0x31 => 0xA0001,
        0x32 => 0xA0002,
        0x34 => 0xA0003,
        0x35 => 0xA0004,
        0x36 => 0xA0005,
        _ => return None,
    };
    let rope = kind == 0x32;
    Some(StartGrab { action, invuln: 10.0, time_group: rope.then_some(2), wire_pull: rope })
}

/// The battle parameters the tug of war reads (`0x00AC8660` / `0x00AC84D0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TugParams {
    /// Parameter `0x1E`: the count Raiden has to mash away.
    pub count: i32,
    /// Parameters `0x1F` / `0x20` / `0x21`: the three hits Raiden takes when
    /// the Gekko wins.
    pub hits: [i32; 3],
    /// Parameter `0x22`: the hit the Gekko takes when Raiden wins.
    pub win_damage: i32,
}

/// How the tug of war ends (the Gekko's request and what happens to Raiden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finish {
    /// Raiden gone: wire dropped, kind `0x32` released, back to the wait.
    Aborted,
    /// Raiden won: the Gekko's `0x80000` (dead, flag `0x1000000` set) or
    /// `0x70005`; Raiden back to the ground (`vtable +0x388(0)`).
    RaidenWon { gekko_action: u32, kill_flag: bool },
    /// The Gekko won: Raiden's action `0xDB` (no life left) or `0xCD`.
    GekkoWon { raiden_action: u32 },
}

/// What a frame of `0xA0002` asks of the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cmd {
    /// The shared attack cooldown is armed with the interval (`0x00C27260`).
    ArmAttackCooldown,
    /// Play this unit of the Gekko's map (layer flag `0x8000000`).
    Play(u32),
    /// The motion step with root motion (`0x00AC80A0(1, 1)`).
    RootMotion,
    /// Show the Y prompt for the mash (`0x00CBC8F0(0x4000, 1)`).
    PromptY,
    /// Set this step on the Gekko, on Raiden and on the wire (`0x00A8CB60`).
    SetSteps(u32),
    /// `DAT_018B56B4` = 1: Raiden broke free.
    RaidenBrokeFree,
    /// Invincible frames for the Gekko (`vtable +0x220`).
    Invuln(f32),
    /// Hurt the Gekko with this damage (`vtable +0x30C`).
    HurtGekko(i32),
    /// Hurt Raiden with this damage (his `vtable +0x30C`).
    HurtRaiden(i32),
    /// The effect call `0x00AC4160` at the Gekko's hit (*meaning not traced*).
    HitEffect,
    /// The end: drop the wire, release kind `0x32`, clear the link, the
    /// camera call `0x00DC1270(15.0, 0)` and `0x00BA6810(1, 1)` (not on
    /// `Aborted`), then the Gekko's `vtable +0x314`.
    Finish(Finish),
}

/// The tug of war's own state (the Gekko's `+0x61C` step, `[0x250]` count,
/// `[0x254]` hit index, `[0x255..0x257]` the hits).
#[derive(Debug, Clone, Default)]
pub struct Tug {
    pub step: u32,
    pub count: i32,
    pub hit_index: u32,
    pub hits: [i32; 3],
}

/// What the frame sees of the world.
#[derive(Debug, Clone, Copy)]
pub struct TugIn {
    /// Raiden resolves through the Gekko's link (else the grab aborts).
    pub raiden_present: bool,
    /// The wire is still linked (steps are set on it too).
    pub wire_present: bool,
    /// `0x00A94CE0(0)`: the Gekko's motion finished.
    pub motion_finished: bool,
    /// Motion flag 11 (`0x00A8C760(0xB)`) is up.
    pub flag11: bool,
    /// Raiden's mash this frame (`0x00B7A7C0`: his `+0xCFC` press counts 1,
    /// `+0x2600` another 1).
    pub presses: u32,
    /// Raiden has no life left (`0x00B7C970` < 1).
    pub raiden_dead: bool,
    /// The Gekko's hit points are below 1 (`+0x870`).
    pub gekko_dead: bool,
}

/// Original: 0x00B7A7C0 (Raiden's mash count): one for the press flag
/// `+0xCFC`, one more for `+0x2600`.
pub fn mash_count(press_a: bool, press_b: bool) -> u32 {
    u32::from(press_a) + u32::from(press_b)
}

impl Tug {
    pub fn new(p: &TugParams) -> Tug {
        Tug { step: 0, count: p.count, hit_index: 0, hits: p.hits }
    }

    /// Original: 0x00B6E640 (Em0030 exec 0xA0002: wire tug of war).
    ///
    /// Step 0 plays `0x179`; step 1 follows it with `0x17B`, takes the count
    /// from parameter `0x1E` and moves all three to step 2 (the mash): the
    /// Y prompt, the count down by each press, and when the motion ends
    /// Raiden wins with the count below 0 (`0x17C`, step 4: the Gekko takes
    /// parameter `0x22` at flag 11, then dies `0x80000` / `0x70005`) or the
    /// Gekko wins (`0x17D`, step 6: Raiden takes the three hits, one per
    /// flag 11, then `0xDB` / `0xCD`). Steps 3 and 5 are idle.
    pub fn step(&mut self, p: &TugParams, i: &TugIn) -> Vec<Cmd> {
        let mut out = Vec::new();
        if !i.raiden_present {
            out.push(Cmd::Finish(Finish::Aborted));
            return out;
        }
        out.push(Cmd::ArmAttackCooldown);
        match self.step {
            0 => {
                out.push(Cmd::Play(0x179));
                self.step = 1;
                self.step_one(p, i, &mut out);
            }
            1 => self.step_one(p, i, &mut out),
            2 => {
                out.push(Cmd::PromptY);
                out.push(Cmd::RootMotion);
                self.count -= i.presses as i32;
                if i.motion_finished {
                    if self.count < 0 {
                        out.push(Cmd::RaidenBrokeFree);
                        out.push(Cmd::Play(0x17C));
                        out.push(Cmd::RootMotion);
                        out.push(Cmd::SetSteps(4));
                        self.step = 4;
                    } else {
                        out.push(Cmd::Play(0x17D));
                        out.push(Cmd::RootMotion);
                        self.hit_index = 0;
                        self.hits = p.hits;
                        out.push(Cmd::SetSteps(6));
                        self.step = 6;
                    }
                }
            }
            4 => {
                out.push(Cmd::Invuln(5.0));
                out.push(Cmd::RootMotion);
                if i.flag11 {
                    out.push(Cmd::HurtGekko(p.win_damage));
                    out.push(Cmd::HitEffect);
                }
                if i.motion_finished {
                    out.push(Cmd::Finish(Finish::RaidenWon {
                        gekko_action: if i.gekko_dead { 0x80000 } else { 0x70005 },
                        kill_flag: i.gekko_dead,
                    }));
                }
            }
            6 => {
                out.push(Cmd::RootMotion);
                if i.flag11 {
                    if let Some(h) = self.hits.get(self.hit_index as usize) {
                        out.push(Cmd::HurtRaiden(*h));
                    }
                    self.hit_index += 1;
                }
                if i.motion_finished {
                    out.push(Cmd::Finish(Finish::GekkoWon { raiden_action: if i.raiden_dead { 0xDB } else { 0xCD } }));
                }
            }
            _ => {}
        }
        out
    }

    fn step_one(&mut self, p: &TugParams, i: &TugIn, out: &mut Vec<Cmd>) {
        out.push(Cmd::RootMotion);
        if i.motion_finished {
            out.push(Cmd::Play(0x17B));
            out.push(Cmd::RootMotion);
            self.count = p.count;
            out.push(Cmd::SetSteps(2));
            self.step = 2;
        }
    }
}

/// The wire units the three outcomes play on the linked object are the pull
/// units of `wire::pull_unit` (even steps 2 / 4 / 6); re-exported so a
/// caller can tell which one a step set on the wire starts.
pub fn wire_unit_for_step(step: u32) -> Option<u32> {
    pull_unit(step).map(|(u, _)| u)
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: TugParams = TugParams { count: 3, hits: [10, 20, 30], win_damage: 99 };

    fn input() -> TugIn {
        TugIn { raiden_present: true, wire_present: true, motion_finished: false, flag11: false, presses: 0, raiden_dead: false, gekko_dead: false }
    }

    #[test]
    fn grab_actions() {
        assert_eq!(start_grab(0x2D, true).unwrap().action, 0xA0000);
        assert_eq!(start_grab(0x31, true).unwrap().action, 0xA0001);
        assert_eq!(start_grab(0x34, true).unwrap().action, 0xA0003);
        assert_eq!(start_grab(0x36, true).unwrap().action, 0xA0005);
        assert_eq!(start_grab(0, true).unwrap().action, 0x30001);
        assert_eq!(start_grab(0x24, true).unwrap().action, 0x30004);
        assert!(start_grab(0x2D, false).is_none());
        assert!(start_grab(0x40, true).is_none());
        let rope = start_grab(0x32, true).unwrap();
        assert_eq!((rope.action, rope.invuln, rope.time_group, rope.wire_pull), (0xA0002, 10.0, Some(2), true));
        assert!(!start_grab(0x31, true).unwrap().wire_pull);
    }

    #[test]
    fn mash() {
        assert_eq!(mash_count(false, false), 0);
        assert_eq!(mash_count(true, true), 2);
    }

    #[test]
    fn raiden_wins() {
        let mut t = Tug::new(&P);
        let c = t.step(&P, &input());
        assert!(c.contains(&Cmd::Play(0x179)));
        assert_eq!(t.step, 1);
        let mut i = input();
        i.motion_finished = true;
        let c = t.step(&P, &i);
        assert!(c.contains(&Cmd::Play(0x17B)) && c.contains(&Cmd::SetSteps(2)));
        assert_eq!((t.step, t.count), (2, 3));
        // Mash 4 presses over two frames, then the motion ends.
        let mut i = input();
        i.presses = 2;
        t.step(&P, &i);
        t.step(&P, &i);
        assert_eq!(t.count, -1);
        i.motion_finished = true;
        i.presses = 0;
        let c = t.step(&P, &i);
        assert!(c.contains(&Cmd::RaidenBrokeFree) && c.contains(&Cmd::Play(0x17C)) && c.contains(&Cmd::SetSteps(4)));
        assert_eq!(t.step, 4);
        let mut i = input();
        i.flag11 = true;
        assert!(t.step(&P, &i).contains(&Cmd::HurtGekko(99)));
        i.flag11 = false;
        i.motion_finished = true;
        let c = t.step(&P, &i);
        assert!(c.contains(&Cmd::Finish(Finish::RaidenWon { gekko_action: 0x70005, kill_flag: false })));
        i.gekko_dead = true;
        let c = t.step(&P, &i);
        assert!(c.contains(&Cmd::Finish(Finish::RaidenWon { gekko_action: 0x80000, kill_flag: true })));
    }

    #[test]
    fn gekko_wins_three_hits() {
        let mut t = Tug::new(&P);
        t.step = 2;
        t.count = 0;
        let mut i = input();
        i.motion_finished = true;
        let c = t.step(&P, &i);
        assert!(c.contains(&Cmd::Play(0x17D)) && c.contains(&Cmd::SetSteps(6)));
        assert_eq!(t.step, 6);
        let mut hurt = Vec::new();
        for _ in 0..4 {
            let mut i = input();
            i.flag11 = true;
            for c in t.step(&P, &i) {
                if let Cmd::HurtRaiden(d) = c {
                    hurt.push(d);
                }
            }
        }
        assert_eq!(hurt, vec![10, 20, 30]);
        let mut i = input();
        i.motion_finished = true;
        assert!(t.step(&P, &i).contains(&Cmd::Finish(Finish::GekkoWon { raiden_action: 0xCD })));
        i.raiden_dead = true;
        assert!(t.step(&P, &i).contains(&Cmd::Finish(Finish::GekkoWon { raiden_action: 0xDB })));
    }

    #[test]
    fn aborts_without_raiden() {
        let mut t = Tug::new(&P);
        let mut i = input();
        i.raiden_present = false;
        assert_eq!(t.step(&P, &i), vec![Cmd::Finish(Finish::Aborted)]);
    }

    #[test]
    fn units_by_step() {
        assert_eq!(wire_unit_for_step(2), Some(0x181));
        assert_eq!(wire_unit_for_step(4), Some(0x182));
        assert_eq!(wire_unit_for_step(6), Some(0x183));
        assert_eq!(wire_unit_for_step(3), None);
    }
}
