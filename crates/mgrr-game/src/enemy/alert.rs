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
//! verified*). With zero parameters (rate = 1 / 0 + 0.01 = infinity) every
//! countdown ends in its first frame. The director is wired into the soldier
//! loop (`enemy_tick`) for the HUD only: its per-soldier [`Command`]s are not
//! applied (their effect, `0x00A87EA0`, is not ported), so the soldiers keep
//! their own caution timers; what it does drive is the ALERT / CAUTION
//! counter ([`HudCall`], `crate::ui::alert`).

/// Meter value a countdown starts from (`DAT_016A3AE8`).
pub const METER_START: f32 = 99.99;
/// Added to every countdown rate (`DAT_0163CCE0`).
pub const RATE_BIAS: f32 = 0.01;

/// The director and the calls waiting for the radar's counter (a resource;
/// `enemy_tick` runs it, `crate::ui::update_hud` drains the calls).
#[derive(bevy::prelude::Resource)]
pub struct AlertState {
    pub director: Director,
    pub calls: Vec<HudCall>,
    /// Each soldier's level last tick (the rises are the entries).
    pub levels: std::collections::HashMap<bevy::prelude::Entity, u8>,
}

impl Default for AlertState {
    fn default() -> Self {
        Self { director: Director::new(Params::default()), calls: Vec::new(), levels: Default::default() }
    }
}

impl AlertState {
    /// One tick: the soldiers' level rises (`0x00A87430` / `0x00A87550`),
    /// then the director's update (`0x00C49270`). `soldiers` is (entity, view).
    pub fn tick(&mut self, soldiers: &[(bevy::prelude::Entity, SoldierView)], player: Option<[f32; 3]>) {
        let mut notice = false;
        let mut alert = false;
        let mut now = std::collections::HashMap::new();
        for (e, v) in soldiers {
            let before = self.levels.get(e).copied().unwrap_or(1);
            if v.level > before {
                if v.level >= 4 {
                    alert = true;
                } else if v.level == 2 {
                    notice = true;
                }
            }
            now.insert(*e, v.level.max(1));
        }
        self.levels = now;
        let views: Vec<SoldierView> = soldiers.iter().map(|s| s.1).collect();
        if notice {
            self.director.soldier_notice();
        }
        if alert {
            self.director.soldier_alert();
        }
        let input = queries(&views, player, self.director.alerted(), 1.0 / 60.0, false);
        // The commands (`A884F0` ..) are not applied to the soldiers.
        let _ = self.director.update(&input);
        self.calls.append(&mut self.director.hud);
    }
}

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

/// What the director asks of the radar's counter (`DAT_01BEA190 + 0xA0`,
/// `cRadarMap`, `crate::ui::alert`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HudCall {
    /// `0x00CBD9A0`: alert (modes 2 and 4, every frame).
    Alert,
    /// `0x00CBD9F0`: caution (mode 5, and the level-2 entry).
    Caution,
    /// `0x00CBDA10`: alert, then count down (mode 2 to 3).
    Countdown,
    /// `0x00CBD9C0(0)`: end.
    End,
    /// `0x00CBDAD0(rate, meter)`: seconds-based rate and meter (modes 1, 3).
    Rate(f32, f32),
}

/// One soldier as the director's queries see it (`cEnemyCautionStateManager`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoldierView {
    /// `+0x3C`: caution level 1..4; 0 for a dead soldier (`0x00A85390`
    /// clears it).
    pub level: u8,
    /// `+0x134` bit 25: the target is (still) in sight.
    pub suspicious: bool,
    pub pos: [f32; 3],
}

/// The director's soldier queries (`0x00C3C970`, `0x00C3CA80`, `0x00C3CC30`,
/// `0x00C3CF00`, `0x00C3CFE0`, `0x00C3D150`) over the soldier list.
///
/// *Inferred / not ported*: the action-id branches (`+0x4B0` = 0x20040,
/// 0x20060, 0x20080, 0x20081, 0x20190, 0x20220, 0x21010: states the R-00
/// soldiers do not enter), the `DAT_01BEA094 & 0x20000` bit, and the
/// `+0x137` bit 0 lock (`0x00A82AC0`, clear unless a trigger sets it), so
/// `0x00A82EC0(4)` is false. `request_dist` (`+0x3C`) is 0 for Raiden, so
/// `0x00C3D150` is false.
pub fn queries(soldiers: &[SoldierView], player: Option<[f32; 3]>, director_active: bool, dt: f32, hold: bool) -> Inputs {
    let nearest = match player {
        None => -1.0,
        Some(p) => {
            let mut best = f32::MAX;
            for s in soldiers.iter().filter(|s| s.level != 0) {
                let d = (0..3).map(|i| (s.pos[i] - p[i]) * (s.pos[i] - p[i])).sum::<f32>();
                best = best.min(d);
            }
            best.sqrt()
        }
    };
    let live = || soldiers.iter().filter(|s| s.level != 0);
    Inputs {
        dt,
        nearest,
        has_soldiers: !soldiers.is_empty(),
        any_battle: soldiers.iter().any(|s| s.level == 4 && s.suspicious),
        calm: soldiers.iter().all(|s| s.level == 1),
        can_drop: true,
        alarm: !director_active && live().any(|s| s.level == 4),
        d150: false,
        d466f0: false,
        hold,
    }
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
#[derive(Debug, Clone, PartialEq)]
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
    /// The counter calls of this frame (drained by the caller).
    pub hud: Vec<HudCall>,
}

impl Director {
    pub fn new(params: Params) -> Self {
        Self { mode: 0, meter: 0.0, request: false, wait: 0.0, stage: 0, stage_clock: 0.0, params, hud: Vec::new() }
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

    /// `0x00C20560`: mode 2 or 4.
    pub fn alerted(&self) -> bool {
        self.mode == 2 || self.mode == 4
    }

    /// A soldier rises to level 4 (`0x00A87550`): enter state 2 unless alerted.
    pub fn soldier_alert(&mut self) {
        if !self.alerted() {
            let mut none = Vec::new();
            self.enter_wait(&mut none, false);
        }
    }

    /// A soldier rises to level 2 (`0x00A87430`): `0x00C3CDF0(0, 1)`.
    pub fn soldier_notice(&mut self) {
        if !self.alerted() {
            let mut none = Vec::new();
            self.enter_one(&mut none, false, true);
        }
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
        if alt {
            self.hud.push(HudCall::Caution);
        }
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
                let rate = self.rate(i.nearest);
                self.hud.push(HudCall::Rate(rate, self.meter));
                self.meter -= rate;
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
                self.hud.push(HudCall::Alert);
                if !i.any_battle {
                    self.wait += i.dt;
                    if self.params.wait_time <= self.wait && i.can_drop {
                        self.enter_three(&mut out, true);
                        self.hud.push(HudCall::Countdown);
                    } else {
                        self.request = false;
                    }
                } else {
                    self.wait = 0.0;
                    self.request = false;
                }
                self.stage_clock = 0.0;
            }
            4 | 5 => {
                self.hud.push(if self.mode == 4 { HudCall::Alert } else { HudCall::Caution });
                self.request = false;
            }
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
            self.hud.push(HudCall::End);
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

    #[test]
    fn soldier_alert_feeds_the_counter_then_ends() {
        use bevy::prelude::Entity;
        let mut st = AlertState::default();
        let view = |level, suspicious| SoldierView { level, suspicious, pos: [0.0, 0.0, 5.0] };
        let e = Entity::from_raw_u32(7).unwrap();
        st.tick(&[(e, view(1, false))], Some([0.0; 3]));
        assert!(st.calls.is_empty());
        // Level 4 in sight: mode 2, the alert call every frame.
        st.tick(&[(e, view(4, true))], Some([0.0; 3]));
        assert_eq!(st.director.mode, 2);
        assert!(st.calls.contains(&HudCall::Alert));
        st.calls.clear();
        // Out of sight: the quiet clock (0 s) passes at once, countdown, flush.
        st.tick(&[(e, view(4, false))], Some([0.0; 3]));
        assert!(st.calls.contains(&HudCall::Countdown));
        // The soldiers are not dropped by the director (not ported), so a
        // soldier still at level 4 sends it back to the wait (`0x00C3CFE0`).
        st.tick(&[(e, view(4, false))], Some([0.0; 3]));
        assert_eq!(st.director.mode, 2);
        // Once no soldier is above level 1 the countdown flushes.
        for _ in 0..4 {
            st.tick(&[(e, view(1, false))], Some([0.0; 3]));
        }
        assert!(st.calls.contains(&HudCall::End) && st.director.mode == 0);
    }
}
