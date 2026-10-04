//! The title screen: the logo movie (`movie_ui/Title_Alpha.usm`, played by
//! `0x009B6670`), "PRESS ANY KEY" + copyright (`cTitleStart`, loader
//! `0x009A71B0` → `title0000.uid`) and the main menu (`cTitleMenu`,
//! `0x009A6420` → `title0001.uid`).
//!
//! title0000 states: 0 idle (t = 1/60, looped), 1 key pressed (the text's
//! letter spacing opens from -8 to 800 px while the group fades, 0.5 s).
//! title0001: nine item slots (locator ids 10, 20, .. 90 from the bottom at
//! y = 629 up to y = 413, each with a text node id + 1 and its glitch
//! overlay id + 2). The entries fill the lowest slots. `cTitleMenu`'s update
//! (`0x009B50A0`) puts the cursor on the top entry, and plays states on the
//! text + overlay nodes (`0x00CE4CE0`). On a cursor move it plays 2 (focus
//! out: alpha 1 → 0.7, overlay off) on the old entry and 1 (focus in:
//! overlay on) on the new one, with `core_se_sys_cursor`. Deciding plays 3
//! on the entry and 4 on the other slots' locators. States 0 / 5 are the
//! idle / disabled (dark) poses.
//!
//! DEVIATION: the item list (built from the save and DLC by `0x009A6590`)
//! and when "PRESS ANY KEY" appears (after the logo animation, 0.3 s fade)
//! are our assumptions.

use crate::layout::{LayoutInstance, MessageSource};
use crate::movie::AlphaMovie;
use crate::package::UiLibrary;
use anyhow::Result;
use glam::Vec3;
use mgrr_render::ui::{UiBlend, UiDrawList, UiTexMode, UiTexture, UI_HEIGHT, UI_WIDTH};

pub const PACKAGES: [&str; 1] = ["title"];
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
/// messtitle sequence number of the EXIT entry.
pub const MENU_EXIT: u32 = 28;
/// Title BGM: phase `pf09` (`phf/pf09.dat` → `BGM_pf09.bnk`).
pub const BGM_EVENT: &str = "bgm_pstart_pf09";

/// messtitle.mcd sequence numbers of the menu entries, top to bottom.
pub const MENU: [u32; 8] = [6, 5, 7, 10, 12, 9, 8, 28];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlePhase {
    /// Logo animation playing.
    Logo,
    /// "PRESS ANY KEY".
    Start,
    /// Key pressed: the start text spreads out and fades.
    Pressed,
    Menu,
    /// An entry was confirmed (its decide animation plays).
    Decided,
}

pub struct TitleScreen {
    pub start: LayoutInstance,
    pub menu: LayoutInstance,
    pub logo: Option<(AlphaMovie, UiTexture)>,
    pub time: f32,
    pub phase: TitlePhase,
    phase_time: f32,
    /// Cursor (index into `MENU`).
    pub selected: usize,
    /// The entry whose nodes play the focus-in state.
    focus: Option<usize>,
}

impl TitleScreen {
    /// Needs `PACKAGES` loaded; `logo` from `AlphaMovie::decode` + its
    /// uploaded texture (or `None` to skip the movie).
    pub fn new(lib: &UiLibrary, logo: Option<(AlphaMovie, UiTexture)>) -> Result<TitleScreen> {
        let mut start = LayoutInstance::new(lib, "title", 0x0)?;
        start.play_state(lib, 0);
        let mut menu = LayoutInstance::new(lib, "title", 0x1)?;
        menu.play_state(lib, 0);
        // Fill the slots bottom-up so the list ends at the lowest slot.
        for k in 0..9u32 {
            let base = 10 * (k + 1);
            let item = (0..MENU.len()).find(|&i| Self::slot_base(i) == base).map(|i| &MENU[i]);
            for id in [base, base + 1, base + 2] {
                if let Some(o) = menu.override_mut(lib, id) {
                    match item {
                        Some(&seq) if id != base => o.message = Some(MessageSource::Seq { package: "title".into(), seq }),
                        Some(_) => {}
                        None => o.visible = Some(false),
                    }
                }
            }
        }
        // The version / save string block in the corner stays empty.
        let phase = if logo.is_some() { TitlePhase::Logo } else { TitlePhase::Start };
        start.tint[3] = if logo.is_some() { 0.0 } else { 1.0 };
        // The cursor starts on the top entry.
        Ok(TitleScreen { start, menu, logo, time: 0.0, phase, phase_time: 0.0, selected: 0, focus: None })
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

    pub fn update(&mut self, lib: &UiLibrary, dt: f32) {
        self.time += dt;
        self.phase_time += dt;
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
                    self.select(lib, self.selected);
                }
            }
            TitlePhase::Menu | TitlePhase::Decided => {}
        }
        self.start.update(dt);
        self.menu.update(dt);
    }

    /// Menu slot ids (locator id 10 * (k + 1), k = 0 at the bottom) of
    /// entry `index` of `MENU`.
    fn slot_base(index: usize) -> u32 {
        let first_slot = 9 - MENU.len();
        let slot_from_top = first_slot + index;
        10 * (9 - slot_from_top as u32)
    }

    /// Moves the cursor to entry `index`: state 2 (focus out) on the old
    /// entry's text + overlay nodes, state 1 (focus in) on the new one's.
    pub fn select(&mut self, lib: &UiLibrary, index: usize) {
        let index = index.min(MENU.len() - 1);
        let entry_nodes = |base: u32| move |id: u32| id == base + 1 || id == base + 2;
        if let Some(old) = self.focus.filter(|&o| o != index) {
            self.menu.play_state_where(lib, 2, &entry_nodes(Self::slot_base(old)));
        }
        if self.focus != Some(index) {
            self.menu.play_state_where(lib, 1, &entry_nodes(Self::slot_base(index)));
        }
        self.selected = index;
        self.focus = Some(index);
    }

    /// Confirms the entry under the cursor (`cTitleMenu`): state 3 (the
    /// text spreads out and fades) on its text + overlay nodes, state 4 on
    /// the other slots' locators. Returns the entry's messtitle sequence
    /// number (`MENU`), or `None` when the menu is not showing. The caller
    /// posts `DECIDE_SOUND`.
    pub fn decide(&mut self, lib: &UiLibrary) -> Option<u32> {
        if self.phase != TitlePhase::Menu {
            return None;
        }
        let base = Self::slot_base(self.selected);
        self.menu.play_state_where(lib, 3, &|id: u32| id == base + 1 || id == base + 2);
        self.menu.play_state_where(lib, 4, &|id: u32| id.is_multiple_of(10) && (10..=90).contains(&id) && id != base);
        self.phase = TitlePhase::Decided;
        Some(MENU[self.selected])
    }

    /// Cursor up / down with wrap-around (`cTitleMenu`); returns whether
    /// the menu is showing (the caller posts `CURSOR_SOUND`).
    pub fn move_cursor(&mut self, lib: &UiLibrary, down: bool) -> bool {
        if self.phase != TitlePhase::Menu {
            return false;
        }
        let n = MENU.len();
        let i = if down { (self.selected + 1) % n } else { (self.selected + n - 1) % n };
        self.select(lib, i);
        true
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
            misses += crate::draw::draw_layout(lib, &self.menu, list);
        }
        misses
    }
}
