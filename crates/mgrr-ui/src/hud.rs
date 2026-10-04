//! Raiden's gauge: life bar, energy (Blade Mode fuel) bar and fuel cells.
//!
//! The game's `cDryCellGauge2` builds it from `hud_black0022.uid` (its
//! loader `0x00D22B70` asks for UI DAT 3 = `hud_black`, layout 0x22), whose
//! five locator nodes instance `hud_black0021.uid` (one fuel cell each); it
//! borrows `hud_parts_*` from `ui_hud`'s atlas. In the prologue (R-00) the
//! game shows `cEnergyGaugeWhiteRaiden` (`hud_white0022.uid`) instead; the
//! boss gauge is `cEnemyEnergyGauge` (`hud0022.uid`, bottom right).
//!
//! Node ids used (the id table of hud_black0022):
//! `0x01` "RAIDEN" label, `0x0b` life bar locator (x scale 8.77 = full)
//! with its layers `0x0c..0x0f` (glow layers; the crisp one only flashes),
//! `0x15..0x17` energy bar layers (x scale ≈ 3.4 = full), `0x46..0x4b` the
//! fuel cells (`hud_black0021.uid` via locators), `0x1e` the "FC" row
//! (`0x20` "FC", `0x22`/`0x23` "FULL"), `0x28` the battle-point row,
//! `0x04`/`0x05` numeric strings. States: 29 normal / 30 assist layout
//! (`0x3c` "ASSIST"), 7 idle, 0/1/2 energy colour (normal / charged /
//! ripper), 16 damage shake.
//!
//! DEVIATION: the values are driven by the caller (no player state yet). The
//! numeric strings (`0x06..0x09`, `0x21`, `0x2b`..) sit on top of their
//! labels in the layout; how the game offsets them is not traced, so they
//! stay hidden, as does the BP row.

use crate::layout::LayoutInstance;
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_render::ui::UiDrawList;

pub const PACKAGES: [&str; 3] = ["hud", "hud_black", "core"];

const LIFE_BAR: u32 = 0x0b;
const LIFE_FULL_SCALE: f32 = 8.77;
const ENERGY_BARS: [(u32, f32); 3] = [(0x15, 3.38), (0x16, 3.39), (0x17, 3.46)];
/// Locators of the numeric strings, the BP row, the item-pickup popup
/// (`0x32`) and the marker group `0x62` (hidden in the enemy gauge too).
const HIDDEN: [u32; 5] = [0x04, 0x05, 0x28, 0x32, 0x62];
const FC_COUNT: u32 = 0x21;
const FC_LABEL: u32 = 0x20;
const FULL_LABELS: [u32; 2] = [0x22, 0x23];
/// Locators of the five fuel cells (each a `hud_black0021.uid`).
const CELLS: [u32; 5] = [0x47, 0x48, 0x49, 0x4a, 0x4b];

/// The player gauge with its displayed values.
pub struct PlayerHud {
    pub layout: LayoutInstance,
    /// 0..1
    pub life: f32,
    /// 0..1
    pub energy: f32,
    pub cells: u32,
    pub battle_points: u32,
    /// Bar lengths shown (they slide towards the values).
    shown_life: f32,
    shown_energy: f32,
}

impl PlayerHud {
    /// Needs `PACKAGES` loaded in `lib`.
    pub fn new(lib: &UiLibrary) -> Result<PlayerHud> {
        let mut layout = LayoutInstance::new(lib, "hud_black", 0x22)?;
        for s in [29, 7, 0, 28] {
            layout.play_state(lib, s);
        }
        let mut hud = PlayerHud { layout, life: 1.0, energy: 1.0, cells: 0, battle_points: 0, shown_life: 1.0, shown_energy: 1.0 };
        hud.apply(lib);
        Ok(hud)
    }

    /// Advances animations and slides the bars towards the values
    /// (`rate` of the full bar per second).
    pub fn update(&mut self, lib: &UiLibrary, dt: f32) {
        let slide = |shown: &mut f32, target: f32, rate: f32| {
            let d = target - *shown;
            *shown += d.clamp(-rate * dt, rate * dt);
        };
        slide(&mut self.shown_life, self.life.clamp(0.0, 1.0), 0.8);
        slide(&mut self.shown_energy, self.energy.clamp(0.0, 1.0), 0.6);
        self.layout.update(dt);
        self.apply(lib);
    }

    /// Plays one of the layout's states (e.g. 16: damage shake).
    pub fn play(&mut self, lib: &UiLibrary, state: u32) {
        self.layout.play_state(lib, state);
    }

    fn apply(&mut self, lib: &UiLibrary) {
        let life = self.shown_life;
        if let Some(o) = self.layout.override_mut(lib, LIFE_BAR) {
            o.scale[0] = Some(LIFE_FULL_SCALE * life.max(0.0));
        }
        for (id, full) in ENERGY_BARS {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.scale[0] = Some(full * self.shown_energy.max(0.0));
            }
        }
        for id in HIDDEN.into_iter().chain([FC_COUNT]) {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        for (k, id) in CELLS.into_iter().enumerate() {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.visible = Some((k as u32) < self.cells);
            }
        }
        // "FC" normally, "FULL" once the gauge and every cell are full.
        let full = self.shown_energy >= 0.999 && self.cells >= 5;
        if let Some(o) = self.layout.override_mut(lib, FC_LABEL) {
            o.visible = Some(!full);
        }
        for id in FULL_LABELS {
            if let Some(o) = self.layout.override_mut(lib, id) {
                o.visible = Some(full);
            }
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
