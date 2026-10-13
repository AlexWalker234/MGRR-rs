//! The ALERT / CAUTION counter of `cRadarMap` (ctrl kind `0x37`, ctor
//! `0x00CD5EF0`). The counter is the child layout **`hud0544`**, hung on node
//! id 80 of the radar layout `hud0512` (setup `0x00D3E590` keeps it at
//! `+0xA8`; node slots come from the id table `+0x86 + 2 * id`).
//!
//! Only the display logic is built here (no drawing yet): the flags the alert
//! director `0x00C49270` sets through `DAT_01BEA190 + 0xA0` (the manager's
//! `cRadarMap`), the display state machine `0x00D3E950` with its two entries
//! `0x00D02CD0` (alert) / `0x00D02F20` (caution) and `0x00CBDA30` (end), and
//! the digit strings `0x00CD6290`. Layout states are returned as
//! [`Action`]s; "state finished" queries (`0x00CE4DD0`, on `hud0512`) are
//! asked through a closure.

/// Timer value at or above which the digits read "99.99" (`DAT_016B765C`).
pub const INACTIVE: f32 = 5999.4;
/// Timer the alert entry loads (`0x00D02CD0` passes it to the digits).
pub const RELOAD: f32 = 6000.0;
/// Seconds to frames (`DAT_0163B958`, `0x00CBDAD0`).
pub const FRAMES_PER_SECOND: f32 = 60.0;

/// `HUD_PIECE_12` / `HUD_PIECE_13` (messhud): "ALERT" / "CAUTION".
pub const MSG_ALERT: &str = "HUD_PIECE_12";
pub const MSG_CAUTION: &str = "HUD_PIECE_13";

/// What the state machine asks of the layouts and the sound system.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// `0x00CDEEC0(n)` on the counter `hud0544` (`+0xA8`).
    Counter(u32),
    /// `0x00CDEF90(n, 1)` on the counter.
    CounterEnd(u32),
    /// `0x00CDEEC0(n)` on the radar `hud0512` (`+0x18`).
    Radar(u32),
    /// `0x00CF9770` on the two label nodes (`+0x120` / `+0x124`, ids 2 / 3).
    Label(&'static str),
    /// `0x00E5E050`.
    Sound(&'static str),
}

/// `cRadarMap`'s alert fields.
/// Original: 0x00D3E950
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlertDisplay {
    /// `+0x140`: frames (the director writes seconds x 60).
    pub timer: f32,
    /// `+0x144`: frames per frame.
    pub rate: f32,
    /// `+0x148`: 0..7.
    pub state: u8,
    /// `+0x14C`.
    pub ended: bool,
    /// `+0x150`: last ones digit of the hundredths.
    pub last_ones: i32,
    /// `+0x154`: the counter is enabled.
    pub enabled: bool,
    /// `+0x158` / `+0x15C` / `+0x160` / `+0x164`: requests for this frame.
    pub req_alert: bool,
    pub req_countdown: bool,
    pub req_end: bool,
    pub req_caution: bool,
    /// `+0x168`.
    pub quick_end: bool,
    /// `+0x16C` / `+0x170`.
    pub flag_16c: bool,
    pub block_16c: bool,
    /// Last strings sent to ids 11 / 12 and 13 / 14.
    pub int_text: String,
    pub frac_text: String,
}

impl AlertDisplay {
    pub fn new() -> AlertDisplay {
        AlertDisplay { last_ones: -1, enabled: true, ..Default::default() }
    }

    /// Original: 0x00CBD9A0
    pub fn request_alert(&mut self) {
        (self.req_alert, self.req_countdown, self.req_end, self.req_caution) = (true, false, false, false);
    }
    /// Original: 0x00CBDA10
    pub fn request_countdown(&mut self) {
        (self.req_alert, self.req_countdown, self.req_end, self.req_caution) = (true, true, false, false);
    }
    /// Original: 0x00CBD9C0
    pub fn request_end(&mut self, quick: bool) {
        (self.req_alert, self.req_countdown, self.req_end, self.req_caution) = (false, false, true, false);
        if quick {
            self.quick_end = true;
        }
    }
    /// Original: 0x00CBD9F0
    pub fn request_caution(&mut self) {
        (self.req_alert, self.req_countdown, self.req_end, self.req_caution) = (false, false, false, true);
    }
    /// `0x00CBDAD0(rate, meter)`: seconds to frames; only for rate > 0; the
    /// meter is skipped when it is -1.
    /// Original: 0x00CBDAD0
    pub fn set_rate(&mut self, rate: f32, meter: f32) {
        if rate > 0.0 {
            self.rate = rate * FRAMES_PER_SECOND;
            if meter != -1.0 {
                self.timer = meter * FRAMES_PER_SECOND;
            }
        }
    }

    /// The digit strings (`0x00CD6290`); `roll` is `0x00DDE2A0(0, 9)`.
    /// Original: 0x00CD6290
    pub fn digits(&mut self, value: f32, roll: &mut dyn FnMut() -> i32) {
        if value >= INACTIVE {
            self.int_text = "99".into();
            self.frac_text = ".99".into();
            return;
        }
        let secs = (value * (1.0 / FRAMES_PER_SECOND)).max(0.0);
        let whole = secs as i32;
        self.int_text = format!("{whole:02}");
        let mut h = ((secs - whole as f32) * 100.0) as i32;
        let ones = h % 10;
        if value != 0.0 && ones == self.last_ones {
            h = roll() + (h / 10) * 10;
        }
        self.frac_text = format!(".{h:02}");
        self.last_ones = ones;
    }

    /// Alert entry. Original: 0x00D02CD0
    fn enter_alert(&mut self, out: &mut Vec<Action>, roll: &mut dyn FnMut() -> i32) {
        while self.enabled {
            self.ended = false;
            match self.state {
                0 => {
                    self.state = 1;
                    out.push(Action::Label(MSG_ALERT));
                    out.extend([Action::Counter(3), Action::Counter(1)]);
                    self.digits(RELOAD, roll);
                    out.extend([Action::Radar(5), Action::Radar(1), Action::Sound("core_se_sys_map_alert_on")]);
                    if !self.block_16c {
                        self.flag_16c = true;
                    }
                    self.timer = 360.0;
                    return;
                }
                1 | 2 => {
                    self.timer = 360.0;
                    return;
                }
                3 => {
                    self.timer = 360.0;
                    self.state = 2;
                    self.digits(RELOAD, roll);
                    return;
                }
                4 | 5 => {
                    self.timer = 360.0;
                    self.state = 2;
                    out.push(Action::Label(MSG_ALERT));
                    out.push(Action::Counter(3));
                    self.digits(RELOAD, roll);
                    out.extend([Action::Radar(6), Action::Sound("core_se_sys_map_alert_on")]);
                    return;
                }
                6 => {
                    out.extend([Action::Counter(0), Action::Radar(5)]);
                    self.state = 0;
                }
                _ => return,
            }
        }
    }

    /// Caution entry. Original: 0x00D02F20
    fn enter_caution(&mut self, out: &mut Vec<Action>, roll: &mut dyn FnMut() -> i32) {
        while self.enabled {
            self.ended = false;
            match self.state {
                0 => {
                    self.state = 4;
                    out.push(Action::Label(MSG_CAUTION));
                    out.extend([Action::Counter(0), Action::Counter(1)]);
                    self.timer = INACTIVE;
                    self.digits(RELOAD, roll);
                    out.extend([Action::Radar(5), Action::Radar(3)]);
                    if !self.block_16c {
                        self.flag_16c = true;
                    }
                    return;
                }
                4 | 5 => {
                    self.timer = INACTIVE;
                    self.digits(RELOAD, roll);
                    return;
                }
                6 => {
                    out.extend([Action::Counter(0), Action::Radar(5)]);
                    self.state = 0;
                }
                _ => return,
            }
        }
    }

    /// End request. Original: 0x00CBDA30
    fn end(&mut self) {
        if !self.enabled {
            return;
        }
        match self.state {
            1..=3 => self.state = 7,
            4 | 5 => self.ended = true,
            _ => {}
        }
        self.flag_16c = false;
    }

    /// Whether the counter's locator (id 80) shows: `+0x48` (radar shown)
    /// and not (`+0x3C` boot state < 6 with `+0x58`).
    pub fn counter_visible(radar_on: bool, boot_state: i32, booting: bool) -> bool {
        radar_on && !(boot_state < 6 && booting)
    }

    /// One frame of `0x00D3E950` after the visibility line. `done(n)` is
    /// `0x00CE4DD0(n)`: `hud0512`'s state n has finished.
    /// Original: 0x00D3E950
    pub fn update(&mut self, done: &dyn Fn(u32) -> bool, roll: &mut dyn FnMut() -> i32) -> Vec<Action> {
        let mut out = Vec::new();
        if self.req_alert {
            self.enter_alert(&mut out, roll);
            if self.req_countdown && self.enabled {
                self.state = 3;
                self.timer = INACTIVE;
            }
        } else if self.req_end {
            self.end();
        } else if self.req_caution {
            self.enter_caution(&mut out, roll);
        }
        let blink = |out: &mut Vec<Action>| out.extend([Action::Counter(6), Action::Radar(9)]);
        match self.state {
            1 => {
                self.timer -= 1.0;
                if done(1) {
                    out.push(Action::Counter(6));
                    self.state += 1;
                    out.push(Action::Radar(9));
                }
            }
            2 => {
                if done(6) {
                    blink(&mut out);
                }
                if self.timer < 0.0 {
                    self.state += 1;
                    self.timer = RELOAD;
                }
            }
            3 => {
                self.timer -= self.rate;
                if done(6) {
                    blink(&mut out);
                }
                if self.timer < 0.0 {
                    out.push(Action::Label(MSG_CAUTION));
                    out.push(Action::Counter(4));
                    self.state += 1;
                    self.timer = INACTIVE;
                    out.push(Action::Radar(7));
                }
                self.digits(self.timer, roll);
            }
            4 => {
                self.timer -= self.rate;
                if done(4) {
                    out.push(Action::Counter(5));
                    self.state += 1;
                    out.push(Action::Radar(8));
                }
                self.digits(self.timer, roll);
            }
            5 => {
                self.timer -= self.rate;
                if done(5) {
                    if !self.ended {
                        out.extend([Action::Counter(5), Action::Radar(8)]);
                    } else {
                        out.push(if self.quick_end { Action::CounterEnd(2) } else { Action::Counter(2) });
                        self.state += 1;
                        out.extend([Action::Radar(4), Action::Sound("core_se_sys_map_alert_off")]);
                    }
                }
                if self.timer < 0.0 {
                    self.timer = 0.0;
                    self.ended = true;
                }
                self.digits(self.timer, roll);
            }
            6 => {
                if done(2) {
                    out.push(Action::Counter(0));
                    self.state = 0;
                    out.extend([Action::Radar(5), Action::Radar(0)]);
                    self.quick_end = false;
                }
            }
            7 => {
                if done(6) || self.quick_end {
                    out.push(if self.quick_end { Action::CounterEnd(2) } else { Action::Counter(2) });
                    self.state = 6;
                    out.push(Action::Sound("core_se_sys_map_alert_off"));
                }
            }
            _ => {}
        }
        // `0x00D32910` (icons) is not ported.
        (self.req_alert, self.req_countdown, self.req_end, self.req_caution) = (false, false, false, false);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_inactive_reads_99_99() {
        let mut a = AlertDisplay::new();
        a.digits(RELOAD, &mut || 0);
        assert_eq!((a.int_text.as_str(), a.frac_text.as_str()), ("99", ".99"));
    }

    #[test]
    fn digits_seconds_and_hundredths() {
        let mut a = AlertDisplay::new();
        a.digits(12.5 * 60.0, &mut || 7);
        assert_eq!((a.int_text.as_str(), a.frac_text.as_str()), ("12", ".50"));
        // Same ones digit again: re-rolled.
        a.digits(12.5 * 60.0, &mut || 7);
        assert_eq!(a.frac_text, ".57");
    }

    #[test]
    fn alert_then_end() {
        let mut a = AlertDisplay::new();
        a.request_alert();
        let o = a.update(&|_| false, &mut || 0);
        assert_eq!(a.state, 1);
        assert!(o.contains(&Action::Label(MSG_ALERT)) && o.contains(&Action::Sound("core_se_sys_map_alert_on")));
        assert_eq!(a.int_text, "99");
        a.update(&|n| n == 1, &mut || 0);
        assert_eq!(a.state, 2);
        a.request_end(false);
        a.update(&|_| false, &mut || 0);
        assert_eq!(a.state, 7);
        a.update(&|n| n == 6, &mut || 0);
        assert_eq!(a.state, 6);
        a.update(&|n| n == 2, &mut || 0);
        assert_eq!(a.state, 0);
    }

    #[test]
    fn countdown_turns_to_caution() {
        let mut a = AlertDisplay::new();
        a.request_alert();
        a.update(&|_| false, &mut || 0);
        a.request_countdown();
        a.set_rate(50.0, 99.99);
        a.update(&|_| false, &mut || 0);
        assert_eq!(a.state, 3);
        assert_eq!(a.int_text, "49");
        a.update(&|_| false, &mut || 0);
        assert_eq!(a.state, 4);
        assert_eq!(a.timer, INACTIVE);
    }
}
