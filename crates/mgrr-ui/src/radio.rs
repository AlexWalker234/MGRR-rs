//! The real-time radio window (`cCodecRealTimeDispParts`, update
//! `0x00D2B2D0`; layout `hud0016` loaded by `0x00D212D0`): the speaker's 3D
//! face in a 160x160 box at (163, 414), the name plate ("BORIS") under it.
//! It opens when a radio sequence's window step asks for it (`rad`
//! command 0) and closes at the sequence end (`docs/radio.md`).
//!
//! The exe's state machine (`+0xA4`), at 60 Hz:
//!
//! | State | Does |
//! |---|---|
//! | 0 | idle; a requested character (`+0xAC`) sets the name (`HUD_CHARA_NAME_S_00xx` of `messcore`) |
//! | 1 → 3 | the face part blinks in: 12 frames, shown while `(frame & 3) < 2` |
//! | 4 | the other two parts blink 12 frames; then layout state 0 (the box opens), `core_se_sys_radio_face_on` |
//! | 6 / 7 | when state 0 ended the name shows; 30 frames |
//! | 8 | all parts blink 12 frames (shown while `(frame & 3) > 2`) |
//! | 2 → 9 → 10 | layout state 2 (held); steady while the sequence talks |
//! | 0xC | close asked: `core_se_sys_radio_face_off`, layout state 1 (the box closes) |
//! | 0xD / 0xE | when it ended: hidden, back to 0 |
//!
//! The face model itself (`ui0201` for Boris, a `CodecModelObj` with its
//! talk / idle motions) is drawn by the game into a texture that the `ext
//! 500` node shows (`set_face`).

use crate::layout::{LayoutInstance, MessageSource};
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_formats::mcd::label_hash;
use mgrr_render::ui::{UiDrawList, UiTexture};

/// `hud` (`hud0016`) and `core` (`messcore`: the names).
pub const PACKAGES: [&str; 2] = ["hud", "core"];
pub const LAYOUT: u32 = 0x16;
/// Node ids: the name (message), the face (`ext 500`); the box locator
/// (id 11) is animated by the layout's states 0 / 1.
const NAME_NODE: u32 = 1;
const FACE_NODE: u32 = 10;

/// `HUD_CHARA_NAME_S_00xx` label of each radio character index (the table
/// on `0x00D2B2D0`'s stack): Raiden, Boris, Kevin, Courtney, Doktor, Wolf,
/// George, Khamsin, Mistral, Monsoon, Sundowner, Dolzaev, Sunny, Sam, …
const NAMES: [&str; 20] = [
    "0028", "0029", "0030", "0031", "0032", "0033", "0035", "0037", "0019", "0021", "0023", "0027", "0034", "0025", "0000", "0000", "0021", "0038", "0037", "0019",
];

/// Display name of a radio character index (`docs/radio.md`).
pub fn character_label(character: u32) -> Option<String> {
    NAMES.get(character as usize).map(|n| format!("HUD_CHARA_NAME_S_{n}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Idle,
    BlinkFace,
    BlinkParts,
    Opening,
    Hold,
    BlinkAll,
    Steady,
    Closing,
}

/// A sound the window asks for (`FUN_00E5E050`, 2D).
pub type Sound = &'static str;

pub struct RadioWindow {
    pub layout: LayoutInstance,
    pub state: WindowState,
    counter: u32,
    pub character: Option<u32>,
    requested: Option<u32>,
    close: bool,
    face: Option<UiTexture>,
    /// The face part is drawn this frame (blink).
    face_on: bool,
}

impl RadioWindow {
    /// Needs `PACKAGES` loaded.
    pub fn new(lib: &UiLibrary) -> Result<RadioWindow> {
        let layout = LayoutInstance::new(lib, "hud", LAYOUT)?;
        let mut w = RadioWindow { layout, state: WindowState::Idle, counter: 0, character: None, requested: None, close: false, face: None, face_on: false };
        w.apply(lib, false, false);
        Ok(w)
    }

    /// Open the window for `character` (the window step of a sequence).
    pub fn open(&mut self, character: u32) {
        self.requested = Some(character);
        self.close = false;
    }

    /// Close at the end of the sequence (`+0xC0`).
    pub fn close(&mut self) {
        self.close = true;
        self.requested = None;
    }

    pub fn is_open(&self) -> bool {
        self.state != WindowState::Idle
    }

    /// The texture the face model is rendered into.
    pub fn set_face(&mut self, tex: Option<UiTexture>) {
        self.face = tex;
    }

    /// The face is visible this frame (the game renders the model only then).
    pub fn face_visible(&self) -> bool {
        self.face_on && self.state != WindowState::Idle
    }

    fn apply(&mut self, lib: &UiLibrary, face: bool, name: bool) {
        self.face_on = face;
        let visible = self.state != WindowState::Idle;
        let tex = self.face;
        if let Some(o) = self.layout.override_mut(lib, FACE_NODE) {
            o.visible = Some(face && visible);
            o.texture = tex;
        }
        if let Some(o) = self.layout.override_mut(lib, NAME_NODE) {
            o.visible = Some(name && visible);
        }
    }

    fn state_done(&self) -> bool {
        !self.layout.is_animating()
    }

    /// One 60 Hz frame; returns the sound to post, if any.
    pub fn update(&mut self, lib: &UiLibrary) -> Option<Sound> {
        let mut sound = None;
        let blink = |c: u32| (c & 3) < 2;
        match self.state {
            WindowState::Idle => {
                if let Some(c) = self.requested.take() {
                    self.character = Some(c);
                    if let (Some(label), Some(o)) = (character_label(c), self.layout.override_mut(lib, NAME_NODE)) {
                        o.message = Some(MessageSource::Event { package: "core".into(), event: label_hash(&label) });
                    }
                    self.counter = 0;
                    self.state = WindowState::BlinkFace;
                }
                self.apply(lib, false, false);
            }
            WindowState::BlinkFace => {
                self.apply(lib, blink(self.counter), false);
                self.counter += 1;
                if self.counter >= 12 {
                    self.counter = 0;
                    self.state = WindowState::BlinkParts;
                }
            }
            WindowState::BlinkParts => {
                self.apply(lib, blink(self.counter), false);
                self.counter += 1;
                if self.counter >= 12 {
                    self.counter = 0;
                    self.layout.play_state(lib, 0);
                    sound = Some("core_se_sys_radio_face_on");
                    self.state = WindowState::Opening;
                }
            }
            WindowState::Opening => {
                self.apply(lib, true, false);
                if self.state_done() {
                    self.state = WindowState::Hold;
                }
            }
            WindowState::Hold => {
                self.apply(lib, true, true);
                self.counter += 1;
                if self.counter > 30 {
                    self.counter = 0;
                    self.state = WindowState::BlinkAll;
                }
            }
            WindowState::BlinkAll => {
                self.apply(lib, (self.counter & 3) <= 2, true);
                self.counter += 1;
                if self.counter >= 12 {
                    self.counter = 0;
                    self.layout.play_state(lib, 2);
                    self.state = WindowState::Steady;
                }
            }
            WindowState::Steady => {
                self.apply(lib, true, true);
                if self.close || self.requested.is_some() {
                    sound = Some("core_se_sys_radio_face_off");
                    self.layout.play_state(lib, 1);
                    self.state = WindowState::Closing;
                }
            }
            WindowState::Closing => {
                self.apply(lib, true, true);
                if self.state_done() {
                    self.close = false;
                    self.character = None;
                    self.state = WindowState::Idle;
                    self.apply(lib, false, false);
                }
            }
        }
        // Closing before it finished opening: go straight to the close.
        if self.close && matches!(self.state, WindowState::BlinkFace | WindowState::BlinkParts | WindowState::Hold | WindowState::BlinkAll) {
            self.state = WindowState::Steady;
        }
        self.layout.update(1.0 / 60.0);
        sound
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if self.state == WindowState::Idle {
            return 0;
        }
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
