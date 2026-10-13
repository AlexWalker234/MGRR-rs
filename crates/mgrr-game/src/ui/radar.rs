//! The radar (`cRadarMap`, `hud0512`) with the ALERT / CAUTION counter
//! (`hud0544`, hung on node id 80) drawn from the exe's own state machines.
//!
//! Original: 0x00D3E590 (setup), 0x00D43400 (update), 0x00D322E0 (boot),
//! 0x00D3E950 (counter, `ui/alert.rs`), 0x00CBDBD0 (radar on).
//!
//! From the exe:
//!
//! * Setup (`0x00D3E590`, `DAT_01DC2D70` is 0 in play): the map root (id 97)
//!   and the corner piece (id 98) are hidden, id 5 hidden, id 7 shown, state
//!   0 plays; the counter child's id 98 is hidden (`0x00CF0DF0`) and it plays
//!   its state 0.
//! * Boot (`0x00D322E0`, from the manager's update `0x00C46690` once the
//!   gameplay gate `0x00C2EAF0` holds): state 0 to 1 when shown; 1 to 2; 2 waits
//!   13 frames; 3 waits 13 frames; 4 plays "core_se_sys_map_on" and shows id
//!   98; 5 blinks the map root (id 97, `0x00CBDBD0((n & 3) < 2)`) for 9
//!   frames and ends the "booting" flag; 6 waits 31 frames; 7 blinks id 98
//!   (shown when `n & 3 > 2`) for 13 frames, then 8 to 9 idle. Not shown while
//!   booting (states 1..7) puts the radar on at once (state 8).
//! * The counter's locator (id 80) shows while the map is on and not
//!   (boot state < 6 and booting) (`0x00D3E950`); the layouts' states come
//!   from the display machine (`AlertDisplay`).
//!
//! DEVIATION / *inferred*: the gameplay gate is Raiden under control with
//! the HUD up (`0x00C2EAF0` reads many game flags); boot state 1's wait (the
//! camera object's counter above 2) is 3 frames; the boot's effect parts
//! (`0x00D29960` kinds 4 / 5) are not drawn; the label type-on
//! (`0x00CCDF90`) shows at once; the map's own zoom, rotation and render are
//! not ported (`docs/ui.md`).

use super::alert::{Action, AlertDisplay};
use crate::enemy::alert::HudCall;
use mgrr_formats::mcd::label_hash;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::layout::MessageSource;
use mgrr_ui::{LayoutInstance, UiLibrary};

pub const LAYOUT: u32 = 0x512;
const COUNTER_NODE: u32 = 80;

pub struct RadarHud {
    layout: LayoutInstance,
    pub display: AlertDisplay,
    /// `+0x3C`.
    pub boot: u8,
    /// `+0x40`.
    counter: i32,
    /// `+0x48`.
    pub radar_on: bool,
    /// `+0x58`.
    booting: bool,
    /// id 98 shown.
    corner: bool,
    /// Frames since shown (boot state 1's wait, inferred).
    since_shown: i32,
    pub shown: bool,
    rng: u32,
}

impl RadarHud {
    pub fn new(lib: &UiLibrary) -> anyhow::Result<RadarHud> {
        let mut layout = LayoutInstance::new(lib, "hud", LAYOUT)?;
        for id in [5u32, 97, 98] {
            if let Some(o) = layout.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        if let Some(o) = layout.override_mut(lib, 7) {
            o.visible = Some(true);
        }
        layout.play_state(lib, 0);
        if let Some(i) = layout.node(lib, COUNTER_NODE) {
            if let Some(c) = layout.children.get_mut(&i) {
                if let Some(o) = c.override_mut(lib, 98) {
                    o.visible = Some(false);
                }
                c.play_state(lib, 0);
            }
        }
        Ok(RadarHud {
            layout,
            display: AlertDisplay::new(),
            boot: 0,
            counter: 0,
            radar_on: false,
            booting: true,
            corner: false,
            since_shown: 0,
            shown: false,
            rng: 0x2545_F491,
        })
    }

    /// The counter child `hud0544`.
    fn counter_mut(&mut self, lib: &UiLibrary) -> Option<&mut LayoutInstance> {
        let i = self.layout.node(lib, COUNTER_NODE)?;
        self.layout.children.get_mut(&i)
    }

    /// `0x00CDEEC0(n)` on the radar layout only (its child plays its own).
    fn play_radar(&mut self, lib: &UiLibrary, n: u32) {
        let kids = std::mem::take(&mut self.layout.children);
        self.layout.play_state(lib, n);
        self.layout.children = kids;
    }

    /// `0x00CA8620`: counts up; true once above `n` (and restarts).
    fn wait(&mut self, n: i32) -> bool {
        self.counter += 1;
        if n < self.counter {
            self.counter = 0;
            return true;
        }
        false
    }

    /// `0x00D322E0`.
    fn boot_step(&mut self, sounds: &mut Vec<&'static str>) {
        match self.boot {
            0 => {
                if self.shown {
                    self.boot = 1;
                    self.step_one();
                }
            }
            1 => self.step_one(),
            2 => {
                if self.wait(12) {
                    self.boot = 3;
                }
            }
            3 => {
                if self.wait(12) {
                    self.boot = 4;
                }
            }
            4 => {
                sounds.push("core_se_sys_map_on");
                self.corner = true;
                self.boot = 5;
            }
            5 => {
                self.radar_on = (self.counter & 3) < 2;
                if self.wait(8) {
                    self.boot = 6;
                    self.booting = false;
                }
            }
            6 => {
                if self.wait(30) {
                    self.boot = 7;
                }
            }
            7 => {
                self.corner = (self.counter & 3) > 2;
                if self.wait(12) {
                    self.boot = 8;
                }
            }
            8 => self.boot = 9,
            _ => {}
        }
        // Not shown while booting: the radar is on at once.
        if (1..8).contains(&self.boot) && !self.shown {
            self.radar_on = true;
            self.corner = false;
            self.boot = 8;
        }
    }

    fn step_one(&mut self) {
        self.since_shown += 1;
        if self.since_shown > 3 {
            self.boot = 2;
        }
    }

    /// One fixed step: the director's calls, the boot, the counter.
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, shown: bool, calls: &[HudCall], sounds: &mut Vec<&'static str>) {
        self.shown = shown;
        for c in calls {
            match *c {
                HudCall::Alert => self.display.request_alert(),
                HudCall::Caution => self.display.request_caution(),
                HudCall::Countdown => self.display.request_countdown(),
                HudCall::End => self.display.request_end(false),
                HudCall::Rate(r, m) => self.display.set_rate(r, m),
            }
        }
        self.boot_step(sounds);
        let done: [bool; 10] = std::array::from_fn(|n| self.layout.state_done(lib, n as u32));
        let mut rng = self.rng;
        let mut roll = || {
            rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((rng >> 16) % 10) as i32
        };
        let actions = self.display.update(&|n| done.get(n as usize).copied().unwrap_or(true), &mut roll);
        self.rng = rng;
        for a in actions {
            match a {
                Action::Counter(n) => {
                    if let Some(c) = self.counter_mut(lib) {
                        c.play_state(lib, n);
                    }
                }
                Action::CounterEnd(n) => {
                    if let Some(c) = self.counter_mut(lib) {
                        c.set_state_end_where(lib, n, &|_| true);
                    }
                }
                Action::Radar(n) => self.play_radar(lib, n),
                Action::Label(msg) => {
                    let event = label_hash(msg);
                    if let Some(c) = self.counter_mut(lib) {
                        for id in [2u32, 3] {
                            if let Some(o) = c.override_mut(lib, id) {
                                o.message = Some(MessageSource::Event { package: "hud".into(), event });
                            }
                        }
                    }
                }
                Action::Sound(s) => sounds.push(s),
            }
        }
        let (int_text, frac_text) = (self.display.int_text.clone(), self.display.frac_text.clone());
        if let Some(c) = self.counter_mut(lib) {
            for (ids, text) in [([11u32, 12], &int_text), ([13, 14], &frac_text)] {
                if text.is_empty() {
                    continue;
                }
                for id in ids {
                    if let Some(o) = c.override_mut(lib, id) {
                        o.text = Some(text.clone());
                    }
                }
            }
        }
        let counter_on = AlertDisplay::counter_visible(self.radar_on, self.boot as i32, self.booting);
        for (id, on) in [(COUNTER_NODE, counter_on), (97, self.radar_on), (98, self.corner)] {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.visible = Some(on);
            }
        }
        self.layout.update(dt);
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if !self.shown {
            return 0;
        }
        mgrr_ui::draw::draw_layout(lib, &self.layout, list)
    }
}
