//! The pause menu (`cPauseMenu`, `pause0002.uid`; init `0x009A5060`,
//! update `0x009B4730`, input `0x009A5400`) and the game-over menu
//! (`cGameOverNormalMenu`, `gameover0000.uid`; init `0x00990D40`, update
//! `0x009A2600`).
//!
//! **Pause** entries (types; locator / highlight / normal node ids):
//! 0 RESUME (10 / 11 / 12), 1 HELP (20), 2 OPTIONS (30), 3 TITLE (40),
//! 4 RESTART = checkpoint (70, moved 33 px below TITLE), 5 CHAPTER (50),
//! 6 VR MISSIONS (60). Story mode lists 0, 1, 2, 3, 4 and hides 50 / 60
//! (`0x009A5060`). The cursor's entry plays state 0 on its highlight and
//! normal nodes, the others state 1 (`0x009940C0`); the description line
//! (node 1, `PAUSE_MSG_xx` by type, `0x00994150`) replays state 5; state 4
//! is the glow loop. The layout fades in / out by 0.066 a frame
//! (`0x00CACF20`). Up / down wrap with `core_se_sys_cursor`; decide on
//! RESUME, the pause key or cancel on RESUME close (`bgm_Paused_Exit`,
//! `core_se_sys_pause_out`); cancel elsewhere jumps to RESUME; TITLE asks
//! message 0x25, RESTART 0x26 (YES → the action; NO → state 4 and back).
//!
//! **Game over**: RETRY (11 / 12 / 13, "Restart from last checkpoint") and
//! TITLE (21 / 22 / 23); the focused entry's nodes play state 0, the other
//! state 1 (`0x00990EC0`), the first frame state 2 on entry 0;
//! `bgm_Mission_Failed_Enter2`; fade in by 0.066 a frame; up / down move
//! (no wrap), decide: RETRY at once, TITLE asks message 0x35.

use crate::layout::{LayoutInstance, MessageSource};
use crate::messwin::{msg, MessKind, MessWindow};
use crate::package::UiLibrary;
use crate::title::MenuInput;
use anyhow::Result;
use mgrr_formats::mcd::label_hash;
use mgrr_render::ui::UiDrawList;

pub const PACKAGES: [&str; 3] = ["pause", "gameover", "core"];

/// `0x00CACF20`: the menus' fade step per frame.
pub const FADE_STEP: f32 = 0.066;

/// Pause entry types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseEntry {
    Resume = 0,
    Help = 1,
    Options = 2,
    Title = 3,
    Restart = 4,
    Chapter = 5,
    VrMissions = 6,
}

impl PauseEntry {
    /// Highlight and normal node ids (`0x009A5060`).
    fn nodes(self) -> (u32, u32) {
        match self {
            PauseEntry::Resume => (11, 12),
            PauseEntry::Help => (21, 22),
            PauseEntry::Options => (31, 32),
            PauseEntry::Title => (41, 42),
            PauseEntry::Restart => (71, 72),
            PauseEntry::Chapter => (51, 52),
            PauseEntry::VrMissions => (61, 62),
        }
    }

    /// The description line (`0x00994150`, story mode).
    fn description(self) -> &'static str {
        match self {
            PauseEntry::Resume => "PAUSE_MSG_01",
            PauseEntry::Help => "PAUSE_MSG_04",
            PauseEntry::Options => "PAUSE_MSG_05",
            PauseEntry::Title => "PAUSE_MSG_07",
            PauseEntry::Restart => "PAUSE_MSG_02",
            PauseEntry::Chapter => "PAUSE_MSG_06",
            PauseEntry::VrMissions => "PAUSE_MSG_12",
        }
    }
}

/// What the pause menu asks for (`+0xB4`: 2 close, 3 title, 4 restart,
/// 5 options, 6 help).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    Resume,
    Title,
    Restart,
    Options,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Title,
    Restart,
}

pub struct PauseMenu {
    pub layout: LayoutInstance,
    pub entries: Vec<PauseEntry>,
    pub cursor: usize,
    alpha: f32,
    /// Fading out after an action.
    closing: Option<PauseAction>,
    asking: Option<Ask>,
    pub window: Option<MessWindow>,
    sounds: Vec<&'static str>,
}

impl PauseMenu {
    /// `0x009A5060` (story mode); posts `bgm_Paused_Enter` and
    /// `core_se_sys_pause_in` (`0x00C42059`).
    pub fn open(lib: &UiLibrary) -> Result<PauseMenu> {
        let mut layout = LayoutInstance::new(lib, "pause", 0x2)?;
        for (id, v) in [(50, false), (60, false), (70, true)] {
            if let Some(o) = layout.override_mut(lib, id) {
                o.visible = Some(v);
            }
        }
        // RESTART one row below TITLE.
        if let Some(i) = layout.node(lib, 70) {
            let p = layout.uid(lib).nodes[i].position;
            layout.overrides[i].position[1] = Some(p[1] + 33.0);
        }
        // The chapter name block (90) only shows with a chapter title.
        if let Some(o) = layout.override_mut(lib, 90) {
            o.visible = Some(false);
        }
        let entries = vec![PauseEntry::Resume, PauseEntry::Help, PauseEntry::Options, PauseEntry::Title, PauseEntry::Restart];
        let mut m = PauseMenu { layout, entries, cursor: 0, alpha: 0.0, closing: None, asking: None, window: None, sounds: vec!["bgm_Paused_Enter", "core_se_sys_pause_in"] };
        m.show_cursor(lib, true);
        m.layout.play_state(lib, 4);
        m.layout.tint[3] = 0.0;
        Ok(m)
    }

    /// `0x009940C0` + `0x00994150`.
    fn show_cursor(&mut self, lib: &UiLibrary, at_once: bool) {
        for (i, e) in self.entries.clone().into_iter().enumerate() {
            let s = u32::from(i != self.cursor);
            let (a, b) = e.nodes();
            for id in [a, b] {
                if at_once {
                    self.layout.set_state_end_where(lib, s, &|n| n == id);
                } else {
                    self.layout.play_state_on(lib, id, s);
                }
            }
        }
        let event = label_hash(self.entries[self.cursor].description());
        if let Some(o) = self.layout.override_mut(lib, 1) {
            o.message = Some(MessageSource::Event { package: "pause".into(), event });
        }
        self.layout.play_state(lib, 5);
    }

    fn close(&mut self, a: PauseAction) {
        self.closing = Some(a);
        if a == PauseAction::Resume {
            self.sounds.push("bgm_Paused_Exit");
            self.sounds.push("core_se_sys_pause_out");
        }
    }

    /// One 60 Hz frame; `pause` = the pause key. Returns the action once
    /// the menu has faded out.
    pub fn update(&mut self, lib: &UiLibrary, input: MenuInput, pause: bool) -> Option<PauseAction> {
        let mut out = None;
        if let Some(a) = self.closing {
            self.alpha -= FADE_STEP;
            if self.alpha <= 0.0 {
                self.alpha = 0.0;
                out = Some(a);
            }
        } else {
            if self.alpha < 1.0 {
                self.alpha = (self.alpha + FADE_STEP).min(1.0);
            }
            if let Some(ask) = self.asking {
                let r = self.window.as_mut().and_then(|w| w.update(lib, input.window()));
                if let Some(w) = self.window.as_mut() {
                    self.sounds.extend(w.take_sounds());
                }
                match r {
                    Some(2) => {
                        self.window = None;
                        self.asking = None;
                        self.close(if ask == Ask::Title { PauseAction::Title } else { PauseAction::Restart });
                    }
                    Some(_) => {
                        self.window = None;
                        self.asking = None;
                        self.layout.play_state(lib, 4);
                    }
                    None => {}
                }
            } else {
                self.input(lib, input, pause);
            }
        }
        self.layout.tint[3] = self.alpha;
        self.layout.update(1.0 / 60.0);
        out
    }

    /// `0x009A5400`.
    fn input(&mut self, lib: &UiLibrary, input: MenuInput, pause: bool) {
        let n = self.entries.len();
        if input.up || input.down {
            self.cursor = if input.down { (self.cursor + 1) % n } else { (self.cursor + n - 1) % n };
            self.show_cursor(lib, false);
            self.sounds.push("core_se_sys_cursor");
            return;
        }
        let e = self.entries[self.cursor];
        if input.decide {
            match e {
                PauseEntry::Resume => self.close(PauseAction::Resume),
                PauseEntry::Help => {
                    self.sounds.push("core_se_sys_decide_l");
                    self.close(PauseAction::Help);
                }
                PauseEntry::Options => {
                    self.sounds.push("core_se_sys_decide_l");
                    self.close(PauseAction::Options);
                }
                PauseEntry::Title => self.ask(lib, Ask::Title, msg::PAUSE_TITLE),
                PauseEntry::Restart => self.ask(lib, Ask::Restart, msg::PAUSE_CHECKPOINT),
                PauseEntry::Chapter | PauseEntry::VrMissions => {}
            }
            return;
        }
        if input.cancel {
            if self.cursor != 0 {
                self.cursor = 0;
                self.show_cursor(lib, false);
                self.sounds.push("core_se_sys_cancel");
            } else {
                self.close(PauseAction::Resume);
            }
            return;
        }
        if pause {
            self.close(PauseAction::Resume);
        }
    }

    fn ask(&mut self, lib: &UiLibrary, ask: Ask, message: u32) {
        // `0x00CE4D80(4)`: the glow stops while the window is up.
        self.layout.set_state_end_where(lib, 4, &|_| true);
        self.sounds.push(if ask == Ask::Title { "core_se_sys_decide_s" } else { "core_se_sys_decide_l" });
        match MessWindow::open(lib, message, MessKind::YesNo) {
            Ok(w) => {
                self.window = Some(w);
                self.asking = Some(ask);
            }
            Err(e) => log::warn!("message window: {e:#}"),
        }
    }

    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sounds)
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut n = crate::draw::draw_layout(lib, &self.layout, list);
        if let Some(w) = &self.window {
            n += w.draw(lib, list);
        }
        n
    }
}

/// Game-over choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameOverAction {
    /// Restart from the last checkpoint.
    Retry,
    Title,
}

/// `cGameOverNormalMenu`.
pub struct GameOverMenu {
    pub layout: LayoutInstance,
    /// `+0x34`: 0 RETRY, 1 TITLE.
    pub cursor: usize,
    alpha: f32,
    /// `+0x3C`: 0 fade in, 1 input, 2 asking, 3 done.
    step: u8,
    pub window: Option<MessWindow>,
    sounds: Vec<&'static str>,
}

const GAMEOVER_NODES: [[u32; 3]; 2] = [[11, 12, 13], [21, 22, 23]];

impl GameOverMenu {
    /// `0x00990D40`.
    pub fn open(lib: &UiLibrary) -> Result<GameOverMenu> {
        let mut layout = LayoutInstance::new(lib, "gameover", 0x0)?;
        for id in GAMEOVER_NODES[0] {
            layout.play_state_on(lib, id, 2);
        }
        for id in GAMEOVER_NODES[1] {
            layout.play_state_on(lib, id, 1);
        }
        layout.play_state(lib, 4);
        layout.tint[3] = 0.0;
        Ok(GameOverMenu { layout, cursor: 0, alpha: 0.0, step: 0, window: None, sounds: vec!["bgm_Mission_Failed_Enter2"] })
    }

    /// `0x00990EC0`.
    fn set(&mut self, lib: &UiLibrary, entry: usize, state: u32) {
        for id in GAMEOVER_NODES[entry] {
            self.layout.play_state_on(lib, id, state);
        }
        self.layout.play_state(lib, 4);
    }

    /// One 60 Hz frame (`0x009A2600`).
    pub fn update(&mut self, lib: &UiLibrary, input: MenuInput) -> Option<GameOverAction> {
        let mut out = None;
        match self.step {
            0 => {
                self.alpha += FADE_STEP;
                if self.alpha > 1.0 {
                    self.alpha = 1.0;
                    self.step = 1;
                }
            }
            1 => {
                if (input.up && self.cursor > 0) || (input.down && self.cursor < 1) {
                    self.sounds.push("core_se_sys_cursor");
                    self.set(lib, self.cursor, 1);
                    self.cursor = if input.up { 0 } else { 1 };
                    self.set(lib, self.cursor, 0);
                } else if input.decide {
                    self.sounds.push("core_se_sys_decide_s");
                    if self.cursor == 1 {
                        match MessWindow::open(lib, msg::RETURN_TO_TITLE, MessKind::YesNo) {
                            Ok(w) => {
                                self.window = Some(w);
                                self.step = 2;
                            }
                            Err(e) => log::warn!("message window: {e:#}"),
                        }
                    } else {
                        self.step = 3;
                        out = Some(GameOverAction::Retry);
                    }
                }
            }
            2 => {
                let r = self.window.as_mut().and_then(|w| w.update(lib, input.window()));
                if let Some(w) = self.window.as_mut() {
                    self.sounds.extend(w.take_sounds());
                }
                match r {
                    Some(2) => {
                        self.window = None;
                        self.step = 3;
                        out = Some(GameOverAction::Title);
                    }
                    Some(_) => {
                        self.window = None;
                        self.step = 1;
                    }
                    None => {}
                }
            }
            _ => {}
        }
        self.layout.tint[3] = self.alpha;
        self.layout.update(1.0 / 60.0);
        out
    }

    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sounds)
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut n = crate::draw::draw_layout(lib, &self.layout, list);
        if let Some(w) = &self.window {
            n += w.draw(lib, list);
        }
        n
    }
}
