//! The battle HUD (`docs/combat.md`): the layouts the exe's display parts
//! load through `0x00CC9000(2, id)` (`hud%04x.uid`):
//!
//! | layout | class (init) | shown |
//! |---|---|---|
//! | `hud0001` | `cEffectZanDisp` (`0x00D23640`) | 斬 during a chance slow (`Slow::zan_disp`) |
//! | `hud0060` | `cEffectDatsuDisp` (`0x00D23540`) | 奪 during the Zandatsu |
//! | `hud0523` | `cLockOnMarkerDisp` (`0x00D252E0`) | on the locked enemy |
//! | `hud0530` | `cQTEButton` (`0x00D25580`; keyboard `huda530`, `0x00D25600`) | button prompt |
//!
//! The prompt: game code requests a button mask every frame through
//! `0x00CBC8F0`; `cQTEButton` (`0x00D151F0`) plays state 0 (appear), 5
//! (loop) while requested, and 1 (disappear) four frames after the requests
//! stop (2 when the button was pressed). Which nodes show for a mask is
//! `0x00D01B60`: face buttons `0x1` A / `0x2` B / `0x4` X / `0x8` Y (the
//! diamond), `0x400000` LB / `0x800000` LT / `0x1000000` RB / `0x2000000`
//! RT (with their labels, e.g. "LT HOLD": `Pl0000_updateSlow` asks for
//! `0x4000000` → LT while slowing). The Zandatsu prompt is B (mask `0x2`,
//! the hint switch `0x00BC8C50` cases 2 / 6 / 7; *inferred* to be the one
//! shown while a spine is in reach).
//!
//! DEVIATION / inferred: the kanji and marker state sequences (the parts'
//! update functions were not traced: appear, hold, exit on release), the
//! marker's point (60 % up the enemy's capsule) and size (its node 11 at 1x
//! instead of the file's 3x). PC prompts use the original key/mouse atlas
//! and QTE reticle textures with a reconstructed pulse/placement.

use bevy::prelude::*;
use mgrr_render::ui::{UiDrawList, UiBlend, UiTexMode};
use mgrr_ui::{LayoutInstance, UiLibrary};

pub const ZAN: u32 = 0x0001;
pub const DATSU: u32 = 0x0060;
pub const LOCK_MARKER: u32 = 0x0523;
pub const QTE_BUTTON: u32 = 0x0530;

/// The Zandatsu button (B).
pub const ZANDATSU_MASK: u32 = 0x2;

/// The nodes `0x00D01B60` hides first (the parts' id slots `+0x1C..+0x94`).
const QTE_SLOTS: [u32; 31] = [2, 3, 11, 21, 31, 32, 33, 34, 40, 41, 42, 43, 44, 51, 52, 53, 54, 60, 61, 62, 63, 64, 71, 72, 73, 74, 80, 81, 82, 91, 92];

/// The nodes `0x00D01B60` shows for `mask`, and the state the first ring
/// slot (node 11) plays to sit on the requested button.
pub fn qte_nodes(mask: u32) -> (Vec<u32>, Option<u32>) {
    let mut show = Vec::new();
    let mut ring = None;
    let pick = |state: u32, ring: &mut Option<u32>| {
        if ring.is_none() {
            *ring = Some(state);
        }
    };
    // Face buttons (diamond 41..44, lit 51..54).
    for (bits, idle, lit, state) in [(0x401, 43, 53, 0xC), (0x802, 44, 54, 0xB), (0x1004, 42, 52, 0xE), (0x2008, 41, 51, 0xD)] {
        if mask & bits == 0 {
            show.push(idle);
        } else {
            show.push(lit);
            pick(state, &mut ring);
        }
    }
    if mask & 0x3C00 == 0 && mask & 0xF == 0 {
        show.push(3);
    } else {
        show.extend([2, 40]);
    }
    // Shoulder buttons (61..64 idle, 71..74 lit; 81 / 82, 91 / 92).
    for (bits_a, bits_b, idle, lit, state) in [(0x4000, 0x100, 81, 91, 0x13), (0x8000, 0x200, 82, 92, 0x14)] {
        if mask & (bits_a | bits_b) == 0 {
            show.push(idle);
        } else {
            show.push(lit);
            pick(state, &mut ring);
        }
    }
    if mask & 0xC300 != 0 {
        show.push(80);
    }
    for (bit_a, bit_b, idle, label, lit, state) in [(0x10, 0x40_0000, 61, 31, 71, 0x11), (0x20, 0x80_0000, 62, 32, 72, 0x12), (0x40, 0x100_0000, 63, 33, 73, 0xF), (0x80, 0x200_0000, 64, 34, 74, 0x10)] {
        if mask & bit_a != 0 {
            show.push(lit);
            pick(state, &mut ring);
        } else if mask & bit_b != 0 {
            show.extend([label, lit]);
            pick(state, &mut ring);
        } else {
            show.push(idle);
        }
    }
    if mask & 0xF0 != 0 || mask & 0x3C0_0000 != 0 {
        show.push(60);
    }
    if ring.is_some() {
        show.push(11);
    }
    (show, ring)
}

// DEVIATION: the PC QTE prompt (keycaps / mouse glyphs, press / hold / repeat
// wording, pulse) is a project addition kept on the owner's request (2026-10-12),
// not from the exe; the native hud0530 layout is the reference it replaces.
/// Translate the original prompt mask to the same PC bindings that feed the
/// virtual pad. Never display controller letters as keyboard keys.
fn pc_prompt(mask: u32) -> String {
    use crate::input::Key;
    // The dedicated PC execution action (X) is the B + Y chord.
    if mask == 0xA { return format!("PRESS {}", Key::X.name()); }
    // The Gekko's wire tug (`0x00CBC8F0(0x4000)`): the mash counts any press
    // (`0x00B7A7C0`), so the prompt names no single key.
    if mask == 0x4000 { return "REPEATEDLY PRESS ANY BUTTON".into(); }
    let mut labels = Vec::new();
    for (press, mash, hold, key) in [
        (0x1, 0x400, 0, Key::Space),
        (0x2, 0x800, 0, Key::F),
        (0x4, 0x1000, 0, Key::Lmb),
        (0x8, 0x2000, 0, Key::Rmb),
        (0x10, 0, 0x40_0000, Key::C),
        (0x20, 0, 0x80_0000, Key::Shift),
        (0x40, 0, 0x100_0000, Key::E),
        (0x80, 0, 0x200_0000, Key::Ctrl),
        (0x200, 0x8000, 0, Key::Mmb),
    ] {
        if mask & (press | mash | hold) != 0 {
            let verb = if mask & hold != 0 { "HOLD" }
                else if mask & mash != 0 { "REPEATEDLY PRESS" } else { "PRESS" };
            let name = match key {
                Key::Lmb => "LEFT MOUSE",
                Key::Rmb => "RIGHT MOUSE",
                Key::Mmb => "MIDDLE MOUSE",
                _ => key.name(),
            };
            labels.push(format!("{verb} {name}"));
        }
    }
    labels.join(" + ")
}

/// A kanji flash: state 0 resets it, 1 zooms it in (0.167..10 s), 2 sends it
/// off the top left (1.683..1.8 s).
struct Kanji {
    layout: LayoutInstance,
    shown: bool,
    exit: f32,
}

impl Kanji {
    fn set(&mut self, lib: &UiLibrary, on: bool) {
        if on && (!self.shown || self.exit > 0.0) {
            self.layout.play_state(lib, 0);
            self.layout.play_state(lib, 1);
            self.shown = true;
            self.exit = 0.0;
        } else if !on && self.shown && self.exit <= 0.0 {
            self.layout.play_state(lib, 2);
            self.exit = 0.12;
        }
    }

    fn update(&mut self, dt: f32) {
        self.layout.update(dt);
        if self.exit > 0.0 {
            self.exit -= dt;
            if self.exit <= 0.0 {
                self.shown = false;
            }
        }
    }
}

pub struct CombatHud {
    zan: Kanji,
    datsu: Kanji,
    lock: LayoutInstance,
    /// Seconds since the lock (< 0: leaving, hidden at 0).
    lock_t: Option<f32>,
    /// The locked enemy's point (placed on screen by `place_marker`).
    pub lock_world: Option<Vec3>,
    qte: LayoutInstance,
    qte_step: u8,
    qte_timer: f32,
    pulse_time: f32,
    /// The mask the prompt shows.
    qte_mask: u32,
    /// PC by default; actual controller activity selects the pad artwork.
    pub keyboard: bool,
}

impl CombatHud {
    pub fn new(lib: &UiLibrary) -> anyhow::Result<CombatHud> {
        let kanji = |id| -> anyhow::Result<Kanji> { Ok(Kanji { layout: LayoutInstance::new(lib, "hud", id)?, shown: false, exit: 0.0 }) };
        Ok(CombatHud {
            zan: kanji(ZAN)?,
            datsu: kanji(DATSU)?,
            lock: LayoutInstance::new(lib, "hud", LOCK_MARKER)?,
            lock_t: None,
            lock_world: None,
            qte: LayoutInstance::new(lib, "hud", QTE_BUTTON)?,
            qte_step: 0,
            qte_timer: 0.0,
            pulse_time: 0.0,
            qte_mask: 0,
            keyboard: true,
        })
    }

    /// One fixed step: the 斬 display flag, the Zandatsu, the lock and the
    /// prompt request of this tick (`QTEButton_request(mask)`).
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, zan_disp: bool, zandatsu: bool, lock: Option<Vec3>, request: Option<u32>) {
        let prompt = request.is_some();
        self.pulse_time += dt;
        // A different button: the prompt starts over.
        if let Some(m) = request {
            if m != self.qte_mask && self.qte_step != 0 {
                self.qte_step = 0;
            }
        }
        // 斬 while a chance slow shows it (`EffectZanDisp_update` reads
        // `DAT_01DC08D4`; Blade Mode alone never sets it), 奪 for the Zandatsu.
        self.zan.set(lib, zan_disp && !zandatsu);
        self.datsu.set(lib, zandatsu);
        self.zan.update(dt);
        self.datsu.update(dt);

        // Lock-on marker: reset (state 5) and the blink-in with the three
        // closing triangles (2); held; faded out by state 1 on release.
        self.lock_world = lock.or(self.lock_world.filter(|_| self.lock_t.is_some_and(|t| t < 0.0)));
        match (lock.is_some(), self.lock_t) {
            (true, None) | (true, Some(..=0.0)) => {
                self.lock.play_state(lib, 5);
                self.lock.play_state(lib, 2);
                // Node 11 is at 3x in the file (the code sizes it, not
                // traced): drawn at 1x.
                if let Some(o) = self.lock.override_mut(lib, 11) {
                    o.scale = [Some(1.0), Some(1.0)];
                }
                self.lock_t = Some(1e-4);
            }
            (true, Some(t)) => self.lock_t = Some(t + dt),
            (false, Some(t)) if t > 0.0 => {
                self.lock.play_state(lib, 1);
                self.lock_t = Some(-0.17);
            }
            (false, Some(t)) => {
                let n = t + dt;
                self.lock_t = (n < 0.0).then_some(n);
                if self.lock_t.is_none() {
                    self.lock_world = None;
                }
            }
            (false, None) => {}
        }
        self.lock.update(dt);

        // The button prompt (`0x00D151F0`).
        match self.qte_step {
            0 if prompt => {
                self.qte_mask = request.unwrap_or(ZANDATSU_MASK);
                let (show, ring) = qte_nodes(self.qte_mask);
                for id in QTE_SLOTS {
                    if let Some(o) = self.qte.override_mut(lib, id) {
                        o.visible = Some(show.contains(&id));
                    }
                }
                self.qte.play_state(lib, 0);
                if let Some(s) = ring {
                    self.qte.play_state_where(lib, s, &|id| id == 11);
                }
                self.qte_step = 1;
                self.qte_timer = 0.0;
            }
            1 => {
                self.qte_timer += dt;
                if self.qte_timer >= 0.233 {
                    self.qte.play_state(lib, 5);
                    self.qte_step = 2;
                }
            }
            2 if !prompt => {
                self.qte_step = 3;
                self.qte_timer = 0.0;
            }
            3 => {
                self.qte_timer += 1.0;
                if prompt {
                    self.qte_step = 2;
                } else if self.qte_timer > 4.0 {
                    // Pressed (the Zandatsu started) or let go.
                    self.qte.play_state(lib, if zandatsu { 2 } else { 1 });
                    self.qte_step = 4;
                    self.qte_timer = 0.0;
                }
            }
            4 => {
                self.qte_timer += dt;
                if self.qte_timer >= 0.3 {
                    self.qte_step = 0;
                }
            }
            _ => {}
        }
        self.qte.update(dt);
    }

    /// Puts the lock-on marker on the screen point (1280x720 layout space).
    pub fn place_marker(&mut self, at: Option<Vec2>) {
        if let Some(p) = at {
            self.lock.transform = Mat4::from_translation(Vec3::new(p.x, p.y, 0.0));
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList, marker_on_screen: bool) -> usize {
        let mut misses = 0;
        if self.lock_t.is_some() && marker_on_screen {
            misses += mgrr_ui::draw::draw_layout(lib, &self.lock, list);
        }
        if self.zan.shown {
            misses += mgrr_ui::draw::draw_layout(lib, &self.zan.layout, list);
        }
        if self.datsu.shown {
            misses += mgrr_ui::draw::draw_layout(lib, &self.datsu.layout, list);
        }
        if self.qte_step != 0 {
            if self.keyboard && !pc_prompt(self.qte_mask).is_empty() {
                // Original PC atlas keycaps/mouse glyphs and QTE reticle art.
                // Their authored huda531/huda532 layout uses these same layers.
                let name = if self.qte_mask == 0xA { "act_btn_057_pc" }
                    else if self.qte_mask & 0x1004 != 0 { "act_btn_a01_pc" }
                    else if self.qte_mask & 0x2008 != 0 { "act_btn_a02_pc" }
                    else if self.qte_mask & 0x802 != 0 { "act_btn_046_pc" }
                    else if self.qte_mask & 0x80_0020 != 0 { "act_btn_055_pc" }
                    else if self.qte_mask & 0x401 != 0 { "act_btn_069_pc" }
                    else if self.qte_mask & 0x200_0080 != 0 { "act_btn_066_pc" }
                    else if self.qte_mask & 0x40_0010 != 0 { "act_btn_058_pc" }
                    else { "act_btn_031_pc" };
                let alpha = match self.qte_step {
                    1 => (self.qte_timer / 0.15).clamp(0.0, 1.0),
                    4 => (1.0 - self.qte_timer / 0.3).clamp(0.0, 1.0),
                    _ => 1.0,
                };
                let pulse = 1.0 + 0.05 * (self.pulse_time * 10.0).sin();
                let mut atlas = |name: &str, centre: [f32; 2], size: Option<[f32; 2]>, color: [f32; 4], blend| {
                    let id = mgrr_formats::mcd::label_hash(name);
                    if let Some(e) = lib.uv_entry("hud", id) {
                        if let Some(texture) = lib.texture(e.texture) {
                            let [w, h] = size.unwrap_or([e.rect[2] * 1.25, e.rect[3] * 1.25]);
                            list.rect(texture, blend, UiTexMode::Rgba,
                                [centre[0] - w * 0.5, centre[1] - h * 0.5, w, h], e.uv(),
                                [color[0], color[1], color[2], color[3] * alpha]);
                        }
                    }
                };
                atlas("hud_sight_10", [640.0, 468.0], Some([156.0 * pulse, 156.0 * pulse]),
                    [0.58, 0.73, 0.76, 0.7], UiBlend::Additive);
                atlas("lockon_04", [640.0, 468.0], Some([112.0, 112.0]),
                    [0.83, 0.53, 0.22, 0.8], UiBlend::Additive);
                if name.contains("a0") {
                    atlas("core_pad_pc", [640.0, 468.0], None, [0.55, 0.65, 0.7, 0.9], UiBlend::Alpha);
                }
                atlas(name, [640.0, 471.0], None, [0.0, 0.0, 0.0, 1.0], UiBlend::Alpha);
                atlas(name, [640.0, 468.0], None, [1.0, 0.75, 0.38, 1.0], UiBlend::Alpha);
                let label = if self.qte_mask & 0x3C00 != 0 { "REPEATEDLY" }
                    else if self.qte_mask & 0x3C0_0000 != 0 { "HOLD" } else { "PRESS" };
                let block = mgrr_ui::text::layout_string(&lib.common, 8, label,
                    &mgrr_ui::text::TextStyle { spacing: -2.0, align: [1, 1], ..Default::default() });
                for glyph in &block.glyphs {
                    if let Some(texture) = lib.texture(glyph.texture) {
                        let [x, y, w, h] = glyph.rect;
                        list.rect(texture, UiBlend::Alpha, UiTexMode::AlphaOnly,
                            [640.0 + x * 0.55, 570.0 + y * 0.55, w * 0.55, h * 0.55],
                            glyph.uv, [1.0, 0.8, 0.5, alpha]);
                    } else { misses += 1; }
                }
            } else {
                misses += mgrr_ui::draw::draw_layout(lib, &self.qte, list);
            }
        }
        misses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pc_qte_prompts_match_bindings() {
        assert_eq!(pc_prompt(crate::boss::MASH_X), "REPEATEDLY PRESS LEFT MOUSE");
        assert_eq!(pc_prompt(crate::boss::MASH_Y), "REPEATEDLY PRESS RIGHT MOUSE");
        assert_eq!(pc_prompt(crate::boss::HOLD_LT), "HOLD Shift");
        assert_eq!(pc_prompt(ZANDATSU_MASK), "PRESS F");
        assert_eq!(pc_prompt(0xA), "PRESS X");
        assert_eq!(pc_prompt(0), "");
    }

    /// "LT HOLD" (`0x800000`): the four shoulder slots with the second lit
    /// and labelled, the face diamond idle, the ring on state 0x12.
    #[test]
    fn lt_hold_prompt_nodes() {
        let (show, ring) = qte_nodes(0x80_0000);
        for id in [41, 42, 43, 44, 3, 81, 82, 61, 32, 72, 63, 64, 60, 11] {
            assert!(show.contains(&id), "{id} in {show:?}");
        }
        for id in [2, 40, 62, 71, 80] {
            assert!(!show.contains(&id), "{id} in {show:?}");
        }
        assert_eq!(ring, Some(0x12));
    }

    /// The Zandatsu's B: the diamond with B lit, the ring on state 0xB.
    #[test]
    fn zandatsu_prompt_nodes() {
        let (show, ring) = qte_nodes(ZANDATSU_MASK);
        for id in [41, 42, 43, 54, 2, 40, 11] {
            assert!(show.contains(&id), "{id} in {show:?}");
        }
        for id in [44, 3, 60, 72] {
            assert!(!show.contains(&id), "{id} in {show:?}");
        }
        assert_eq!(ring, Some(0xB));
    }
}
