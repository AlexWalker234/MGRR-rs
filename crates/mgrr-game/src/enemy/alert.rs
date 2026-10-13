//! The global alert director `cEnemyCautionManager` (`0x01D64250`, ctor
//! `0x00C609A0`, update `0x00C49270`, called from `0x00A54490`). This is where
//! the exe lowers the soldiers' caution: states 1 and 3 count a meter down at
//! a distance-banded rate; at zero the director sends every soldier the drop
//! entry `0x00A885D0`, and once its request flag is up (and the hold bit is
//! clear) it sends `0x00A88600` and goes idle.
//!
//! Only the director's own arithmetic is built. Its queries of the player and
//! the soldiers are taken as [`Inputs`], and the per-soldier drop entries are
//! returned as [`Command`]s (their effect on a soldier, via `0x00A87EA0`, is
//! not ported). The parameters are loaded by `0x00C20290` from the battle
//! parameter table, which only the DLC players (pl1400 / pl1500) call; no
//! loader was found for Raiden, so [`Params::default`] is zero (*not
//! verified*). With zero parameters the director flushes within a frame, so
//! it is deliberately not wired into the live soldier loop.

/// Meter value a countdown starts from (`DAT_016A3AE8`).
pub const METER_START: f32 = 99.99;
/// Added to every countdown rate (`DAT_0163CCE0`).
pub const RATE_BIAS: f32 = 0.01;

/// The director's parameters (`+0x24..+0x60` of the object).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Params {
    /// `+0x24`: seconds a stage lasts before the next one.
    pub stage_time: f32,
    /// `+0x28`: seconds state 2 waits with no soldier in battle.
    pub wait_time: f32,
    /// `+0x34`: near band edge.
    pub near: f32,
    /// `+0x38`: far band edge.
    pub far: f32,
    /// `+0x3C`: soldier-to-player distance that raises the request.
    pub request_dist: f32,
    /// `+0x40..+0x60`: divisors, `[band * 3 + stage]` (band 0 near, 1 mid, 2 far).
    pub div: [f32; 9],
}

/// The per-soldier entries the director calls over its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// `0x00A884F0(0)`.
    A884F0,
    /// `0x00A88530(0)`.
    A88530,
    /// `0x00A885D0(0)`.
    A885D0,
    /// `0x00A88BE0(0)`.
    A88BE0,
    /// `0x00A88600(0)`.
    A88600,
}

/// What the director asks of the world each frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inputs {
    /// `0x00E049B0`: the frame time.
    pub dt: f32,
    /// `0x00C3C970`: nearest soldier-to-player distance (-1.0 with no player).
    pub nearest: f32,
    /// The soldier list is not empty.
    pub has_soldiers: bool,
    /// `0x00C3CA80`: some soldier is in battle.
    pub any_battle: bool,
    /// `0x00C3CC30`.
    pub calm: bool,
    /// `0x00C3CF00`.
    pub can_drop: bool,
    /// `0x00C3CFE0`.
    pub alarm: bool,
    /// `0x00C3D150`.
    pub d150: bool,
    /// `0x00D466F0`.
    pub d466f0: bool,
    /// `DAT_01BEA060 & 0x2000000`.
    pub hold: bool,
}

/// Director state (the object's `+4` is `mode`).
/// Original: 0x00C49270
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Director {
    /// `+4`: 0 idle, 1 and 3 countdown, 2 wait, 4 and 5 hold.
    pub mode: i32,
    /// `+8`.
    pub meter: f32,
    /// `+0x10`.
    pub request: bool,
    /// `+0x14`.
    pub wait: f32,
    /// `+0x2C`: stage 0..2.
    pub stage: usize,
    /// `+0x30`.
    pub stage_clock: f32,
    pub params: Params,
}

impl Director {
    pub fn new(params: Params) -> Self {
        Self { mode: 0, meter: 0.0, request: false, wait: 0.0, stage: 0, stage_clock: 0.0, params }
    }

    /// `0x00C3CCB0`: enter state 2.
    /// Original: 0x00C3CCB0
    pub fn enter_wait(&mut self, out: &mut Vec<Command>, to_soldiers: bool) {
        self.meter = METER_START;
        self.mode = 2;
        if to_soldiers {
            out.push(Command::A884F0);
        }
        self.stage = 0;
        self.request = false;
    }

    /// `0x00C3CDA0`: enter state 3.
    /// Original: 0x00C3CDA0
    pub fn enter_three(&mut self, out: &mut Vec<Command>, to_soldiers: bool) {
        self.mode = 3;
        if to_soldiers {
            out.push(Command::A88530);
        }
        self.request = false;
    }

    /// `0x00C3CDF0`: enter state 1.
    /// Original: 0x00C3CDF0
    pub fn enter_one(&mut self, out: &mut Vec<Command>, to_soldiers: bool, alt: bool) {
        self.meter = METER_START;
        self.mode = 1;
        if to_soldiers {
            out.push(if alt { Command::A88BE0 } else { Command::A885D0 });
        }
        self.request = false;
    }

    /// The countdown rate for the band the nearest soldier is in.
    fn rate(&self, nearest: f32) -> f32 {
        let p = &self.params;
        let band = if nearest < p.far {
            if nearest < p.near {
                0
            } else {
                1
            }
        } else {
            2
        };
        1.0 / p.div[band * 3 + self.stage] + RATE_BIAS
    }

    /// One frame of `0x00C49270` (the soldiers' own update loop it starts
    /// with, `0x00A89560`, is not part of this).
    /// Original: 0x00C49270
    pub fn update(&mut self, i: &Inputs) -> Vec<Command> {
        let mut out = Vec::new();
        match self.mode {
            1 | 3 => {
                if self.stage != 2 {
                    self.stage_clock += i.dt;
                    if self.params.stage_time <= self.stage_clock {
                        self.stage_clock = 0.0;
                        self.stage += 1;
                    }
                }
                self.meter -= self.rate(i.nearest);
                if self.meter <= 0.0 {
                    if self.mode == 3 {
                        self.meter = METER_START;
                        self.mode = 1;
                        out.push(Command::A885D0);
                        self.request = false;
                    } else {
                        self.request = true;
                    }
                }
                if i.d150 {
                    self.request = true;
                }
                if i.alarm {
                    self.enter_wait(&mut out, false);
                }
            }
            2 => {
                if !i.any_battle {
                    self.wait += i.dt;
                    if self.params.wait_time <= self.wait && i.can_drop {
                        self.enter_three(&mut out, true);
                    } else {
                        self.request = false;
                    }
                } else {
                    self.wait = 0.0;
                    self.request = false;
                }
                self.stage_clock = 0.0;
            }
            4 | 5 => self.request = false,
            _ => {
                self.stage = 0;
                self.stage_clock = 0.0;
            }
        }
        if self.mode != 4 && self.mode != 0 {
            let near = i.has_soldiers && self.params.request_dist > i.nearest;
            let raise = if !i.d466f0 {
                near && i.calm
            } else if near && !i.calm {
                false
            } else {
                i.can_drop
            };
            if raise {
                self.request = true;
            }
        }
        if !i.hold && self.request {
            self.mode = 0;
            out.push(Command::A88600);
            self.request = false;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Params {
        Params { stage_time: 5.0, wait_time: 3.0, near: 5.0, far: 15.0, request_dist: 30.0, div: [10.0; 9] }
    }

    fn idle() -> Inputs {
        Inputs { dt: 1.0, nearest: 20.0, ..Default::default() }
    }

    #[test]
    fn countdown_requests_then_clears_all() {
        let mut d = Director::new(params());
        let mut o = Vec::new();
        d.enter_one(&mut o, true, false);
        assert_eq!(o, vec![Command::A885D0]);
        let mut cmds = Vec::new();
        for _ in 0..2000 {
            cmds = d.update(&idle());
            if d.mode == 0 {
                break;
            }
        }
        assert_eq!(d.mode, 0);
        assert_eq!(cmds, vec![Command::A88600]);
    }

    #[test]
    fn hold_keeps_request_pending() {
        let mut d = Director::new(params());
        d.mode = 1;
        d.meter = 0.05;
        let c = d.update(&Inputs { hold: true, ..idle() });
        assert!(c.is_empty() && d.request && d.mode == 1);
    }

    #[test]
    fn zero_params_flush_in_one_frame() {
        let mut d = Director::new(Params::default());
        d.mode = 1;
        d.meter = METER_START;
        assert_eq!(d.update(&idle()), vec![Command::A88600]);
    }

    #[test]
    fn wait_state_moves_on_after_quiet() {
        let mut d = Director::new(params());
        let mut o = Vec::new();
        d.enter_wait(&mut o, false);
        let q = Inputs { can_drop: true, hold: true, ..idle() };
        d.update(&q);
        d.update(&q);
        assert_eq!(d.mode, 2);
        let c = d.update(&q);
        assert_eq!(d.mode, 3);
        assert_eq!(c, vec![Command::A88530]);
    }

    #[test]
    fn battle_resets_the_quiet_clock() {
        let mut d = Director::new(params());
        d.mode = 2;
        d.wait = 2.5;
        d.update(&Inputs { any_battle: true, hold: true, ..idle() });
        assert_eq!(d.wait, 0.0);
    }

    #[test]
    fn rate_bands() {
        let mut d = Director::new(params());
        d.params.div = [1.0, 2.0, 4.0, 5.0, 8.0, 10.0, 20.0, 40.0, 50.0];
        assert!((d.rate(1.0) - 1.01).abs() < 1e-6);
        assert!((d.rate(10.0) - 0.21).abs() < 1e-6);
        d.stage = 1;
        assert!((d.rate(20.0) - 0.035).abs() < 1e-6);
    }
}
