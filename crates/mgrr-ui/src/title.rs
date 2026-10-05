//! The title screen: the logo movie (`movie_ui/Title_Alpha.usm`, played by
//! `0x009B6670`), "PRESS ANY KEY" + copyright (`cTitleStart`, loader
//! `0x009A71B0` → `title0000.uid`) and the main menu (`cTitleMenu`,
//! `0x009A6420` → `title0001.uid`).
//!
//! title0000 states: 0 idle (t = 1/60, looped), 1 key pressed (the text's
//! letter spacing opens from -8 to 800 px while the group fades, 0.5 s).
//!
//! `cTitleMenu` (init `0x009B4B30`, update `0x009B50A0`, re-implemented in
//! [`TitleMenu`]): nine slots in `title0001` (slot 0 at the top, y = 413:
//! locator 90, text 91, overlay 92 … slot 8 at the bottom, y = 629: 10, 11,
//! 12; table `0x016555F4`). A menu level fills the lowest slots
//! (`0x009A6590` level 0, `0x009A6BA0` level 1 = STORY, `0x009A6EE0` level 2
//! = the difficulties), the cursor starts on the top entry, up / down wrap
//! (state 2 on the old entry's text + overlay, state 1 on the new one's,
//! `core_se_sys_cursor`); deciding plays state 3 on the entry and 4 on the
//! other slots' locators; cancel plays 4 on every locator. When state 4 has
//! played the next level is built (the nodes put at state 2's end pose).
//! Questions go through the system message window (`messwin.rs`).

use crate::layout::{LayoutInstance, MessageSource};
use crate::messwin::{self, MessInput, MessKind, MessWindow};
use crate::movie::AlphaMovie;
use crate::package::UiLibrary;
use anyhow::Result;
use glam::Vec3;
use mgrr_formats::mcd::label_hash;
use mgrr_render::ui::{UiBlend, UiDrawList, UiTexMode, UiTexture, UI_HEIGHT, UI_WIDTH};

pub const PACKAGES: [&str; 2] = ["title", "core"];
pub const LOGO_MOVIE: &str = "movie_ui/Title_Alpha.usm";
/// Sound posted when the logo appears (`core.bnk`, posted by the title phase).
pub const LOGO_SOUND: &str = "se_pf09_title_logo_thunder";
/// Sound of the key press (`cTitleStart`, `0x009A7220`).
pub const START_SOUND: &str = "core_se_sys_title_start";
/// Sound of a menu cursor move (`cTitleMenu`, `0x009B50A0`).
pub const CURSOR_SOUND: &str = "core_se_sys_cursor";
/// Sound of confirming a menu entry (`cTitleMenu`: `_l` for entries that
/// leave the title, `_s` otherwise).
pub const DECIDE_SOUND: &str = "core_se_sys_decide_l";
pub const DECIDE_SMALL_SOUND: &str = "core_se_sys_decide_s";
pub const CANCEL_SOUND: &str = "core_se_sys_cancel";
/// Title BGM: phase `pf09` (`phf/pf09.dat` → `BGM_pf09.bnk`).
pub const BGM_EVENT: &str = "bgm_pstart_pf09";

/// A menu entry's type (`cTitleMenu +0xA0` per slot; 0x13 = empty).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Story = 0,
    Continue = 1,
    VrMissions = 2,
    Collection = 3,
    Options = 4,
    Chapter = 5,
    NewGame = 6,
    Customize = 7,
    NewGameJetstream = 8,
    NewGameBladeWolf = 9,
    Easy = 10,
    Normal = 11,
    Hard = 12,
    VeryHard = 13,
    Revengeance = 14,
    Cutscenes = 15,
    Codecs = 16,
    Credits = 17,
    Exit = 18,
}

impl Entry {
    /// The messtitle label of the entry (`TITEL_SEL_xx`, hashed to the MCD
    /// event).
    pub fn label(self) -> &'static str {
        match self {
            Entry::Story => "TITEL_SEL_08",
            Entry::Continue => "TITEL_SEL_03",
            Entry::VrMissions => "TITEL_SEL_07",
            Entry::Collection => "TITEL_SEL_06",
            Entry::Options => "TITEL_SEL_05",
            Entry::Chapter => "TITEL_SEL_04",
            Entry::NewGame => "TITEL_SEL_02",
            Entry::Customize => "TITEL_SEL_09",
            Entry::NewGameJetstream => "TITEL_SEL_11",
            Entry::NewGameBladeWolf => "TITEL_SEL_12",
            Entry::Easy => "TITEL_SEL_13",
            Entry::Normal => "TITEL_SEL_14",
            Entry::Hard => "TITEL_SEL_15",
            Entry::VeryHard => "TITEL_SEL_16",
            Entry::Revengeance => "TITEL_SEL_17",
            Entry::Cutscenes => "TITEL_SEL_22",
            Entry::Codecs => "TITEL_SEL_23",
            Entry::Credits => "TITEL_SEL_24",
            Entry::Exit => "TITEL_SEL_25",
        }
    }

    /// Difficulty index of a difficulty entry.
    pub fn difficulty(self) -> Option<u32> {
        (Entry::Easy as u32..=Entry::Revengeance as u32).contains(&(self as u32)).then(|| self as u32 - Entry::Easy as u32)
    }
}

/// What the save says the menus may show (the checks of `0x009A6590`,
/// `0x009A6BA0`, `0x009A6EE0`; filled from the port's save data).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TitleUnlocks {
    /// CONTINUE: a checkpoint to resume (`0x009C45B0`).
    pub continue_game: bool,
    /// VR MISSIONS (VR results, or any checkpoint: `0x009C45B0`).
    pub vr_missions: bool,
    /// COLLECTION (collected items).
    pub collection: bool,
    /// CUTSCENES: the story and both DLC stories cleared (`0x009C51B0(7..9)`).
    pub cutscenes: bool,
    /// CODECS: the story cleared on some difficulty (`0x009C51B0(7, −1)`).
    pub codecs: bool,
    /// CHAPTER (`0x009C4FC0`).
    pub chapter: bool,
    /// CUSTOMIZE (`0x009C5010`).
    pub customize: bool,
    /// The DLC stories (`0x009C6280(6 / 7)`).
    pub jetstream: bool,
    pub blade_wolf: bool,
    /// VERY HARD / REVENGEANCE (`0x009C7D30` / `0x009C7DA0`).
    pub very_hard: bool,
    pub revengeance: bool,
    /// Any story progress: NEW GAME warns first (`0x009C7000`).
    pub story_progress: bool,
}

/// What the menu asks the game to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleAction {
    /// Start a story (`0x009C8990` + the phase jump of `0x009B50A0` case 11):
    /// `story` 0 Raiden / 1 Jetstream / 2 Blade Wolf, `assist` Easy Assist,
    /// `tutorial` the VR tutorial first (`PEF3_START`).
    NewGame { difficulty: u32, assist: bool, tutorial: bool, story: u32 },
    /// Resume the last checkpoint (`0x00A4D650`).
    Continue,
    /// A screen of its own (OPTIONS, CHAPTER, VR MISSIONS, ...).
    Open(Entry),
    /// EXIT confirmed.
    Exit,
    /// Cancelled out of the top level: back to PRESS ANY KEY.
    Back,
}

/// Menu inputs of one frame (`0x00CAC7E0` masks 8 / 0x40000 up, 4 / 0x80000
/// down; `0x00CE12F0` decide; `0x00CE1360` cancel; left / right for the
/// message window).
#[derive(Debug, Clone, Copy, Default)]
pub struct MenuInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub decide: bool,
    pub cancel: bool,
}

impl MenuInput {
    pub fn window(&self) -> MessInput {
        MessInput { left: self.left, right: self.right, decide: self.decide, cancel: self.cancel }
    }
}

/// Which question the message window asks (`cTitleMenu +0xC8` states
/// 0x28 / 0x32 / 0x33 / 0x3C).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Exit,
    NewGameReset,
    EasyAssist,
    Tutorial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    /// `+0xC8` 1: reading input.
    Input,
    /// 2: state 4 playing, then the level `level` is built.
    ChangeLevel,
    /// 3: state 4 playing, then back to PRESS ANY KEY.
    ToStart,
    /// 10 / 0x14 / 0x1E: state 4 playing, then the action.
    Leave(TitleAction),
    /// A message window is open.
    Asking(Ask),
    /// The action was handed out.
    Gone,
}

/// `cTitleMenu`.
pub struct TitleMenu {
    pub layout: LayoutInstance,
    pub unlocks: TitleUnlocks,
    /// `+0xC9`: 0 top, 1 STORY, 2 difficulty.
    pub level: u8,
    /// `+0xA0`: the entry of each slot (0 = top).
    pub entries: [Option<Entry>; 9],
    /// `+0xF8`: the slot under the cursor.
    pub cursor: usize,
    /// `+0xF9`: the slot decided last (the cursor after a cancel).
    decided: Option<usize>,
    /// `+0xFC`: came back with cancel.
    back: bool,
    /// `+0xF0`: the story of the NEW GAME entry (0 / 1 / 2).
    story: u32,
    /// `+0x106` Easy Assist, `+0x105` the tutorial.
    assist: bool,
    tutorial: bool,
    difficulty: u32,
    flow: Flow,
    pub window: Option<MessWindow>,
    sounds: Vec<&'static str>,
}

/// Slot `s`'s locator, text and overlay node ids (slot 0 = 90 / 91 / 92).
fn slot_ids(s: usize) -> (u32, u32, u32) {
    let base = 10 * (9 - s as u32);
    (base, base + 1, base + 2)
}

fn is_locator(id: u32) -> bool {
    id.is_multiple_of(10) && (10..=90).contains(&id)
}

impl TitleMenu {
    pub fn new(lib: &UiLibrary, unlocks: TitleUnlocks) -> Result<TitleMenu> {
        let mut layout = LayoutInstance::new(lib, "title", 0x1)?;
        layout.play_state(lib, 0);
        // The version string (97 / 98, "VER.1") is hidden (`0x009B4B30`).
        for id in [97, 98] {
            if let Some(o) = layout.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        let mut m = TitleMenu {
            layout,
            unlocks,
            level: 0,
            entries: [None; 9],
            cursor: 0,
            decided: None,
            back: false,
            story: 0,
            assist: false,
            tutorial: false,
            difficulty: 1,
            flow: Flow::Input,
            window: None,
            sounds: Vec::new(),
        };
        m.build(lib);
        m.cursor = m.top();
        m.focus(lib, m.cursor);
        Ok(m)
    }

    /// The top slot of the current list.
    fn top(&self) -> usize {
        self.entries.iter().position(Option::is_some).unwrap_or(8)
    }

    /// The level's list (`0x009A6590` / `0x009A6BA0` / `0x009A6EE0`).
    pub fn list(level: u8, u: &TitleUnlocks) -> Vec<Entry> {
        let mut v = Vec::new();
        match level {
            0 => {
                if u.continue_game {
                    v.push(Entry::Continue);
                }
                v.push(Entry::Story);
                if u.vr_missions {
                    v.push(Entry::VrMissions);
                }
                if u.collection {
                    v.push(Entry::Collection);
                }
                v.push(Entry::Options);
                if u.cutscenes {
                    v.push(Entry::Cutscenes);
                }
                if u.codecs || u.cutscenes {
                    v.push(Entry::Codecs);
                }
                v.push(Entry::Exit);
            }
            1 => {
                if u.chapter {
                    v.push(Entry::Chapter);
                }
                v.push(Entry::NewGame);
                if u.jetstream {
                    v.push(Entry::NewGameJetstream);
                }
                if u.blade_wolf {
                    v.push(Entry::NewGameBladeWolf);
                }
                if u.customize {
                    v.push(Entry::Customize);
                }
            }
            _ => {
                v.extend([Entry::Easy, Entry::Normal, Entry::Hard]);
                if u.very_hard {
                    v.push(Entry::VeryHard);
                }
                if u.revengeance {
                    v.push(Entry::Revengeance);
                }
            }
        }
        v
    }

    /// Fills the lowest slots with the level's entries; the others hide.
    fn build(&mut self, lib: &UiLibrary) {
        let list = Self::list(self.level, &self.unlocks);
        let first = 9 - list.len().min(9);
        for s in 0..9usize {
            let entry = s.checked_sub(first).and_then(|k| list.get(k).copied());
            self.entries[s] = entry;
            let (_, text, overlay) = slot_ids(s);
            for id in [text, overlay] {
                if let Some(o) = self.layout.override_mut(lib, id) {
                    o.visible = Some(entry.is_some());
                    if let Some(e) = entry {
                        o.message = Some(MessageSource::Event { package: "title".into(), event: label_hash(e.label()) });
                    }
                }
            }
        }
    }

    fn slot_of(&self, e: Entry) -> Option<usize> {
        self.entries.iter().position(|x| *x == Some(e))
    }

    fn focus(&mut self, lib: &UiLibrary, s: usize) {
        let (_, t, o) = slot_ids(s);
        self.layout.play_state_on(lib, t, 1);
        self.layout.play_state_on(lib, o, 1);
    }

    fn unfocus(&mut self, lib: &UiLibrary, s: usize) {
        let (_, t, o) = slot_ids(s);
        self.layout.play_state_on(lib, t, 2);
        self.layout.play_state_on(lib, o, 2);
    }

    /// State 3 on the decided entry, 4 on the other slots' locators.
    fn play_decide(&mut self, lib: &UiLibrary) {
        let c = self.cursor;
        let (loc, t, o) = slot_ids(c);
        self.layout.play_state_on(lib, t, 3);
        self.layout.play_state_on(lib, o, 3);
        self.layout.play_state_where(lib, 4, &|id| is_locator(id) && id != loc);
        self.decided = Some(c);
        self.back = false;
    }

    fn ask(&mut self, lib: &UiLibrary, ask: Ask, message: u32) {
        match MessWindow::open(lib, message, MessKind::YesNo) {
            Ok(w) => {
                self.window = Some(w);
                self.flow = Flow::Asking(ask);
            }
            Err(e) => log::warn!("message window: {e:#}"),
        }
    }

    /// One 60 Hz frame. Returns the action once it is due (after the
    /// entries' fade-out).
    pub fn update(&mut self, lib: &UiLibrary, input: MenuInput) -> Option<TitleAction> {
        let mut out = None;
        match self.flow {
            Flow::Input => self.input(lib, input),
            Flow::Asking(ask) => {
                let result = self.window.as_mut().and_then(|w| w.update(lib, input.window()));
                if let Some(w) = self.window.as_mut() {
                    self.sounds.extend(w.take_sounds());
                }
                if let Some(r) = result {
                    self.window = None;
                    self.answered(lib, ask, r);
                }
            }
            Flow::ChangeLevel | Flow::ToStart | Flow::Leave(_) => {
                if self.layout.state_done(lib, 4) {
                    match self.flow {
                        Flow::ChangeLevel => self.enter_level(lib),
                        Flow::ToStart => {
                            out = Some(TitleAction::Back);
                            self.flow = Flow::Gone;
                        }
                        Flow::Leave(a) => {
                            out = Some(a);
                            self.flow = Flow::Gone;
                        }
                        _ => {}
                    }
                }
            }
            Flow::Gone => {}
        }
        self.layout.update(1.0 / 60.0);
        out
    }

    /// `+0xC8` case 1.
    fn input(&mut self, lib: &UiLibrary, input: MenuInput) {
        if input.cancel {
            self.layout.play_state_where(lib, 4, &is_locator);
            self.sounds.push(CANCEL_SOUND);
            if self.level > 0 {
                self.level -= 1;
                self.back = true;
                self.flow = Flow::ChangeLevel;
            } else {
                self.flow = Flow::ToStart;
            }
            return;
        }
        if input.down || input.up {
            let old = self.cursor;
            let top = self.top();
            self.cursor = if input.down {
                if old >= 8 {
                    top
                } else {
                    old + 1
                }
            } else if old <= top {
                8
            } else {
                old - 1
            };
            self.unfocus(lib, old);
            self.focus(lib, self.cursor);
            self.sounds.push(CURSOR_SOUND);
            return;
        }
        if input.decide {
            if let Some(e) = self.entries[self.cursor] {
                self.decide(lib, e);
            }
        }
    }

    /// `+0xC8` case 1, the decide switch.
    fn decide(&mut self, lib: &UiLibrary, e: Entry) {
        match e {
            Entry::Story => {
                self.sounds.push(DECIDE_SOUND);
                self.level += 1;
                self.play_decide(lib);
                self.flow = Flow::ChangeLevel;
            }
            Entry::Continue => {
                self.sounds.push(DECIDE_SOUND);
                self.play_decide(lib);
                self.flow = Flow::Leave(TitleAction::Continue);
            }
            Entry::VrMissions => {
                self.sounds.push(DECIDE_SMALL_SOUND);
                self.play_decide(lib);
                self.flow = Flow::Leave(TitleAction::Open(e));
            }
            Entry::Collection | Entry::Customize | Entry::Cutscenes | Entry::Codecs | Entry::Credits | Entry::Options | Entry::Chapter => {
                self.sounds.push(DECIDE_SOUND);
                self.play_decide(lib);
                self.flow = Flow::Leave(TitleAction::Open(e));
            }
            Entry::NewGame | Entry::NewGameJetstream | Entry::NewGameBladeWolf => {
                self.story = match e {
                    Entry::NewGameJetstream => 1,
                    Entry::NewGameBladeWolf => 2,
                    _ => 0,
                };
                if self.unlocks.story_progress {
                    // `0x3C`: "Starting a New Game will reset ..." first.
                    self.sounds.push(DECIDE_SMALL_SOUND);
                    self.ask(lib, Ask::NewGameReset, messwin::msg::NEW_GAME_RESET);
                } else {
                    self.sounds.push(DECIDE_SOUND);
                    self.level += 1;
                    self.play_decide(lib);
                    self.flow = Flow::ChangeLevel;
                }
            }
            Entry::Easy | Entry::Normal | Entry::Hard | Entry::VeryHard | Entry::Revengeance => {
                self.difficulty = e.difficulty().unwrap_or(1);
                self.sounds.push(DECIDE_SMALL_SOUND);
                if e == Entry::Easy {
                    self.ask(lib, Ask::EasyAssist, messwin::msg::EASY_ASSIST);
                } else {
                    self.assist = false;
                    self.after_assist(lib);
                }
            }
            Entry::Exit => {
                self.sounds.push(DECIDE_SOUND);
                self.ask(lib, Ask::Exit, messwin::msg::EXIT_GAME);
            }
        }
    }

    /// `+0xC8` 0x32 after the assist question: Blade Wolf starts at once,
    /// the others ask "Play Tutorial?" (state 0x64 → 0x33).
    fn after_assist(&mut self, lib: &UiLibrary) {
        if self.story == 2 {
            self.tutorial = false;
            self.start(lib);
        } else {
            self.ask(lib, Ask::Tutorial, messwin::msg::PLAY_TUTORIAL);
        }
    }

    fn start(&mut self, lib: &UiLibrary) {
        self.play_decide(lib);
        self.flow = Flow::Leave(TitleAction::NewGame { difficulty: self.difficulty, assist: self.assist && self.difficulty == 0, tutorial: self.tutorial, story: self.story });
    }

    fn answered(&mut self, lib: &UiLibrary, ask: Ask, r: i32) {
        self.flow = Flow::Input;
        match (ask, r) {
            (Ask::Exit, 2) => self.flow = Flow::Leave(TitleAction::Exit),
            (Ask::NewGameReset, 2) => {
                self.level += 1;
                self.play_decide(lib);
                self.flow = Flow::ChangeLevel;
            }
            (Ask::EasyAssist, -1) if self.story == 2 => {}
            (Ask::EasyAssist, r) => {
                self.assist = r == 2;
                self.after_assist(lib);
            }
            (Ask::Tutorial, 2 | 1) => {
                self.tutorial = r == 2;
                self.start(lib);
            }
            _ => {}
        }
    }

    /// `+0xC8` case 2 after state 4: the new level's list, every node at
    /// state 2's end pose, the cursor on the entry the exe picks.
    fn enter_level(&mut self, lib: &UiLibrary) {
        self.layout.set_state_end_where(lib, 2, &|_| true);
        self.build(lib);
        let remembered = self.decided.filter(|&s| self.back && self.entries[s].is_some());
        self.cursor = match self.level {
            0 => remembered.or_else(|| self.slot_of(Entry::Story)),
            1 => remembered.or_else(|| self.slot_of(Entry::Chapter)).or_else(|| self.slot_of(Entry::NewGame)),
            _ => self.slot_of(Entry::Normal),
        }
        .unwrap_or_else(|| self.top());
        self.back = false;
        self.focus(lib, self.cursor);
        self.flow = Flow::Input;
    }

    /// Back on the menu after a screen of its own (`+0xCC` 9 / −1): level 0
    /// rebuilt, the cursor on `entry` (or the top).
    pub fn reenter(&mut self, lib: &UiLibrary, entry: Option<Entry>) {
        self.level = 0;
        self.layout.set_state_end_where(lib, 2, &|_| true);
        self.build(lib);
        self.cursor = entry.and_then(|e| self.slot_of(e)).unwrap_or_else(|| self.top());
        self.focus(lib, self.cursor);
        self.flow = Flow::Input;
        self.window = None;
    }

    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.sounds)
    }

    /// The entry under the cursor.
    pub fn selected(&self) -> Option<Entry> {
        self.entries[self.cursor]
    }

    /// Whether the menu is waiting for input (no fade, no window).
    pub fn idle(&self) -> bool {
        self.flow == Flow::Input
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        let mut n = crate::draw::draw_layout(lib, &self.layout, list);
        if let Some(w) = &self.window {
            n += w.draw(lib, list);
        }
        n
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlePhase {
    /// Logo animation playing.
    Logo,
    /// "PRESS ANY KEY".
    Start,
    /// Key pressed: the start text spreads out and fades.
    Pressed,
    Menu,
    /// The menu handed out an action (its fade has played).
    Decided,
}

pub struct TitleScreen {
    pub start: LayoutInstance,
    pub menu: TitleMenu,
    pub logo: Option<(AlphaMovie, UiTexture)>,
    pub time: f32,
    pub phase: TitlePhase,
    phase_time: f32,
}

impl TitleScreen {
    /// Needs `PACKAGES` loaded; `logo` from `AlphaMovie::decode` + its
    /// uploaded texture (or `None` to skip the movie). A fresh save's menu.
    pub fn new(lib: &UiLibrary, logo: Option<(AlphaMovie, UiTexture)>) -> Result<TitleScreen> {
        Self::with_unlocks(lib, logo, TitleUnlocks::default())
    }

    pub fn with_unlocks(lib: &UiLibrary, logo: Option<(AlphaMovie, UiTexture)>, unlocks: TitleUnlocks) -> Result<TitleScreen> {
        let mut start = LayoutInstance::new(lib, "title", 0x0)?;
        start.play_state(lib, 0);
        let menu = TitleMenu::new(lib, unlocks)?;
        let phase = if logo.is_some() { TitlePhase::Logo } else { TitlePhase::Start };
        start.tint[3] = if logo.is_some() { 0.0 } else { 1.0 };
        Ok(TitleScreen { start, menu, logo, time: 0.0, phase, phase_time: 0.0 })
    }

    pub fn logo_duration(&self) -> f32 {
        self.logo.as_ref().map_or(0.0, |(m, _)| m.duration() as f32)
    }

    /// The key press: plays title0000's state 1.
    pub fn press(&mut self, lib: &UiLibrary) {
        if matches!(self.phase, TitlePhase::Logo | TitlePhase::Start) {
            self.start.tint[3] = 1.0;
            self.start.play_state(lib, 1);
            self.phase = TitlePhase::Pressed;
            self.phase_time = 0.0;
        }
    }

    /// Advances the screen by `dt`; menu input goes to the menu (one call
    /// per 60 Hz frame). Returns the menu's action when it is due.
    pub fn update_with(&mut self, lib: &UiLibrary, dt: f32, input: MenuInput) -> Option<TitleAction> {
        self.time += dt;
        self.phase_time += dt;
        let mut out = None;
        match self.phase {
            TitlePhase::Logo => {
                if self.time >= self.logo_duration() {
                    self.phase = TitlePhase::Start;
                    self.phase_time = 0.0;
                }
            }
            TitlePhase::Start => self.start.tint[3] = (self.phase_time / 0.3).min(1.0),
            TitlePhase::Pressed => {
                if self.phase_time > 0.6 {
                    self.phase = TitlePhase::Menu;
                    self.phase_time = 0.0;
                    self.menu.reenter(lib, None);
                }
            }
            TitlePhase::Menu => {
                out = self.menu.update(lib, input);
                match out {
                    Some(TitleAction::Back) => {
                        // Back to PRESS ANY KEY.
                        self.start.play_state(lib, 0);
                        self.start.tint[3] = 0.0;
                        self.phase = TitlePhase::Start;
                        self.phase_time = 0.0;
                    }
                    Some(_) => self.phase = TitlePhase::Decided,
                    None => {}
                }
            }
            TitlePhase::Decided => {
                self.menu.update(lib, MenuInput::default());
            }
        }
        self.start.update(dt);
        out
    }

    pub fn update(&mut self, lib: &UiLibrary, dt: f32) {
        self.update_with(lib, dt, MenuInput::default());
    }

    /// Back on the menu after a screen of its own.
    pub fn back_to_menu(&mut self, lib: &UiLibrary, entry: Option<Entry>) {
        self.phase = TitlePhase::Menu;
        self.start.tint[3] = 0.0;
        self.menu.reenter(lib, entry);
    }

    /// Cursor up / down (viewer); returns whether the menu is showing.
    pub fn move_cursor(&mut self, lib: &UiLibrary, down: bool) -> bool {
        if self.phase != TitlePhase::Menu {
            return false;
        }
        self.menu.update(lib, MenuInput { up: !down, down, ..Default::default() });
        true
    }

    /// Plays the decide animation of the entry under the cursor (captures:
    /// the confirm leads to the stage whatever the entry).
    pub fn decide_now(&mut self, lib: &UiLibrary) -> Option<Entry> {
        if self.phase != TitlePhase::Menu {
            return None;
        }
        let e = self.menu.selected();
        self.menu.play_decide(lib);
        self.menu.flow = Flow::Gone;
        self.phase = TitlePhase::Decided;
        e
    }

    pub fn take_sounds(&mut self) -> Vec<&'static str> {
        self.menu.take_sounds()
    }

    /// Uploads the logo frame for the current time (call before `draw`).
    pub fn upload_logo(&self, r: &mgrr_render::Renderer, pass: &mgrr_render::ui::UiPass) {
        if let Some((tex, frame)) = self.logo_frame() {
            pass.update_rgba(r, tex, frame);
        }
    }

    /// The logo texture and the RGBA pixels it should show now (for
    /// renderers other than `mgrr-render`).
    pub fn logo_frame(&self) -> Option<(UiTexture, &[u8])> {
        self.logo.as_ref().map(|(m, tex)| (*tex, m.frames[m.frame_index(self.time as f64)].as_slice()))
    }

    /// Index of the logo movie frame shown now.
    pub fn logo_frame_index(&self) -> Option<usize> {
        self.logo.as_ref().map(|(m, _)| m.frame_index(self.time as f64))
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if let Some((m, tex)) = &self.logo {
            // The movie is authored for the full 1280x720 screen.
            let [fw, fh] = m.frame_size;
            let (sx, sy) = (UI_WIDTH / fw as f32, UI_HEIGHT / fh as f32);
            let [x, y, w, h] = m.crop;
            let p = Vec3::new(x as f32 * sx, y as f32 * sy, 0.0);
            list.rect(*tex, UiBlend::Alpha, UiTexMode::Rgba, [p.x, p.y, w as f32 * sx, h as f32 * sy], [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        }
        // title0000 stays: its text group has faded out by the menu, the
        // copyright line remains.
        let mut misses = crate::draw::draw_layout(lib, &self.start, list);
        if matches!(self.phase, TitlePhase::Menu | TitlePhase::Decided) {
            misses += self.menu.draw(lib, list);
        }
        misses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_save_lists() {
        let u = TitleUnlocks::default();
        assert_eq!(TitleMenu::list(0, &u), vec![Entry::Story, Entry::Options, Entry::Exit]);
        assert_eq!(TitleMenu::list(1, &u), vec![Entry::NewGame]);
        assert_eq!(TitleMenu::list(2, &u), vec![Entry::Easy, Entry::Normal, Entry::Hard]);
        let u = TitleUnlocks { continue_game: true, vr_missions: true, very_hard: true, ..u };
        assert_eq!(TitleMenu::list(0, &u)[..3], [Entry::Continue, Entry::Story, Entry::VrMissions]);
        assert_eq!(TitleMenu::list(2, &u).len(), 4);
        assert_eq!(Entry::Hard.difficulty(), Some(2));
        assert_eq!(slot_ids(8), (10, 11, 12));
    }
}
