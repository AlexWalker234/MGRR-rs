//! The boss gauge. Two classes draw it; the boss's pre-update picks one by
//! the prologue flag (`0x01BEA090` bit 31; RAY: `Em0200_preUpdate`
//! `0x00AEB0F1`, the generic `0x0054A0A0`):
//!
//! * **`cEnemyEnergyGaugePrologue`** (R-00): `hud_white0023` (UI DAT 4,
//!   `0x00D23740`), fed by `0x00D2E1B0` from `DAT_01DC08F0` (hit points),
//!   `08F4` (maximum), `08F8` (shown) and `DAT_018B5618` (the name). The
//!   white gauge's panel at the bottom right (root 1095, 667): the name
//!   (node 1, the boss's `messcore` name, "MG RAY <MOD.>"), the percentage
//!   (nodes 4 / 5) and the cream bar (node 14 stretched by hit points /
//!   maximum, the lost part node 13 held 60 frames). Parts update
//!   `0x00D2E0D0`: the panel (node 97) blinks on even frames for 5 frames,
//!   then state 5; values by `0x00D237C0` (`mgrr_ui::hud::PlayerHud::boss_prologue`).
//! * **`cEnemyEnergyGauge`** (later chapters): `hud0022` (`0x00D236C0`, values
//!   by `0x00D2DFE0` from `DAT_01DC08E4` hit points, `08E8` maximum, `08EC`
//!   shown, `DAT_018B4414` the name):
//!
//! | Node | Is |
//! |---|---|
//! | 99 | root (1021, 640) |
//! | 97 | panel; state 1 fades in (0.017–0.183 s), 2 out |
//! | 31 | the life bar locator (322, 54), right-aligned 322×18 bars: stretched by the ratio |
//! | 32 / 33 / 34 | lost-life segments (states 5 / 6) |
//! | 35 | a second bar (armour, *inferred*: hidden) |
//! | 41 / 42 | the name (message, set by code: messcore "MG RAY <MOD.>") |
//! | 51 / 52 | the percentage's integer (right-aligned at 268) |
//! | 71 / 72 | its decimal `.d%` (right-aligned at 326) |
//!
//! DEVIATION / inferred (`hud0022`): the lost-life segments are not drawn;
//! the bar slides like the player's (`max(|Δ|·0.2, 0.5)` units of 1000 a frame).

use crate::boss::BossGauge;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::hud::PlayerHud;
use mgrr_ui::layout::MessageSource;
use mgrr_ui::{LayoutInstance, UiLibrary};

pub const LAYOUT: u32 = 0x0022;

mod node {
    pub const BAR: u32 = 31;
    pub const LOST: [u32; 3] = [32, 33, 34];
    pub const SECOND: u32 = 35;
    pub const NAME: [u32; 2] = [41, 42];
    pub const INTEGER: [u32; 2] = [51, 52];
    pub const DECIMAL: [u32; 2] = [71, 72];
    pub const ICON: u32 = 98;
    /// `hud_white0023`'s name.
    pub const WHITE_NAME: u32 = 1;
}

pub struct BossHud {
    layout: LayoutInstance,
    /// The prologue's white gauge (created when the boss shows it, dropped
    /// when it goes: `0x00D2E1B0`).
    prologue: Option<PlayerHud>,
    /// R-00: the prologue class draws the gauge.
    is_prologue: bool,
    shown: bool,
    /// Seconds since it started hiding.
    hiding: Option<f32>,
    /// Ratio shown (slides toward the value).
    ratio: f32,
    pending: f32,
    /// The blink-in's state played (1, then 2).
    blink: u8,
}

impl BossHud {
    /// `prologue`: the player category is the prologue's (R-00).
    pub fn new(lib: &UiLibrary, prologue: bool) -> anyhow::Result<BossHud> {
        let layout = LayoutInstance::new(lib, "hud", LAYOUT)?;
        Ok(BossHud { layout, prologue: None, is_prologue: prologue, shown: false, hiding: None, ratio: 1.0, pending: 0.0, blink: 0 })
    }

    pub fn visible(&self) -> bool {
        if self.is_prologue {
            return self.prologue.is_some();
        }
        self.shown || self.hiding.is_some()
    }

    pub fn update(&mut self, lib: &UiLibrary, dt: f32, g: &BossGauge) {
        if self.is_prologue {
            self.update_prologue(lib, dt, g);
            return;
        }
        // The panel blinks in: state 1 (0.017–0.183 s) then 2 (to 0.35 s,
        // ending lit; *inferred* order: alone, state 1 ends dark).
        if g.visible && !self.shown {
            self.shown = true;
            self.hiding = None;
            self.ratio = g.ratio;
            self.blink = 1;
            self.layout.play_state(lib, 1);
            bevy::log::info!("boss gauge shown ({:.1} %)", g.ratio * 100.0);
        } else if !g.visible && self.shown {
            self.shown = false;
            self.hiding = Some(0.0);
            self.layout.play_state(lib, 1);
        }
        if self.blink == 1 && self.shown && !self.layout.is_animating() {
            self.blink = 2;
            self.layout.play_state(lib, 2);
        }
        if let Some(t) = &mut self.hiding {
            *t += dt;
            if *t > 0.2 {
                self.hiding = None;
            }
        }
        self.pending += dt * 60.0;
        while self.pending >= 1.0 - 1e-4 {
            self.pending -= 1.0;
            let d = g.ratio - self.ratio;
            let step = (d.abs() * 0.2).max(0.0005);
            self.ratio = if d.abs() <= step { g.ratio } else { self.ratio + step * d.signum() };
        }
        self.layout.update(dt);
        let ratio = self.ratio.clamp(0.0, 1.0);
        let l = &mut self.layout;
        if let Some(o) = l.override_mut(lib, node::BAR) {
            o.scale[0] = Some(ratio);
        }
        for id in node::LOST.into_iter().chain([node::SECOND, node::ICON]) {
            if let Some(o) = l.override_mut(lib, id) {
                o.visible = Some(false);
            }
        }
        for id in node::NAME {
            if let Some(o) = l.override_mut(lib, id) {
                o.message = Some(MessageSource::Event { package: "core".into(), event: g.name_event });
            }
        }
        let (int, dec) = mgrr_ui::hud::percent(ratio);
        for id in node::INTEGER {
            if let Some(o) = l.override_mut(lib, id) {
                o.text = Some(int.to_string());
            }
        }
        for id in node::DECIMAL {
            if let Some(o) = l.override_mut(lib, id) {
                o.text = Some(format!(".{dec}%"));
            }
        }
    }

    /// `0x00D2E1B0`: the parts exist while the boss feeds the gauge.
    fn update_prologue(&mut self, lib: &UiLibrary, dt: f32, g: &BossGauge) {
        if !g.visible {
            if self.prologue.take().is_some() {
                bevy::log::info!("boss gauge (prologue) hidden");
            }
            return;
        }
        if self.prologue.is_none() {
            match PlayerHud::boss_prologue(lib, g.max_hp) {
                Ok(mut h) => {
                    h.life = g.ratio;
                    bevy::log::info!("boss gauge (prologue, hud_white0023) shown ({:.1} %)", g.ratio * 100.0);
                    self.prologue = Some(h);
                }
                Err(e) => {
                    bevy::log::warn!("boss gauge (prologue): {e:#}");
                    return;
                }
            }
        }
        let Some(h) = self.prologue.as_mut() else { return };
        h.units = g.max_hp.max(1.0);
        h.life = g.ratio;
        if let Some(o) = h.layout.override_mut(lib, node::WHITE_NAME) {
            o.message = Some(MessageSource::Event { package: "core".into(), event: g.name_event });
        }
        h.update(lib, dt);
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if self.is_prologue {
            return self.prologue.as_ref().map_or(0, |h| h.draw(lib, list));
        }
        if !self.visible() {
            return 0;
        }
        mgrr_ui::draw::draw_layout(lib, &self.layout, list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoTextures;
    impl mgrr_ui::UiTextureSink for NoTextures {
        fn add_dds(&mut self, _: &mgrr_formats::dds::Dds) -> Option<mgrr_render::ui::UiTexture> {
            Some(mgrr_render::ui::UiTexture(0))
        }
    }

    fn library() -> UiLibrary {
        let vfs = mgrr_vfs::Vfs::open_default().expect("MGR:R install not found (set MGRR_GAME_DIR)");
        let mut lib = UiLibrary::with_sink(&vfs, &mut NoTextures).unwrap();
        for p in ["hud", "hud_white", "core"] {
            lib.load_package_with(&vfs, &mut NoTextures, p).unwrap();
        }
        lib
    }

    /// The gauge shows its panel and bar after the fade-in, the bar at the
    /// ratio's width.
    #[test]
    #[ignore]
    fn boss_gauge_layout() {
        let lib = library();
        let mut hud = BossHud::new(&lib, false).unwrap();
        let g = BossGauge { visible: true, ratio: 0.5, max_hp: 1000.0, name_event: crate::boss::NAME_EVENT };
        for _ in 0..30 {
            hud.update(&lib, 1.0 / 60.0, &g);
        }
        let ev = hud.layout.evaluate(&lib);
        let uid = hud.layout.uid(&lib);
        let mut visible = Vec::new();
        for (i, n) in uid.nodes.iter().enumerate() {
            if ev[i].visible && ev[i].color[3] > 0.01 {
                visible.push(n.id);
            }
        }
        let bar = hud.layout.node(&lib, node::BAR).unwrap();
        assert!(visible.contains(&node::BAR) && visible.contains(&97), "visible ids {visible:?}");
        let x = ev[bar].world.x_axis.length();
        assert!((x - 0.5).abs() < 0.05, "bar scale {x}");
        let mut list = UiDrawList::default();
        hud.draw(&lib, &mut list);
        assert!(!list.vertices.is_empty());
    }

    /// R-00: the white gauge `hud_white0023` at the bottom right with the
    /// boss's name and the bar at its hit points (no Raiden bar offset).
    #[test]
    #[ignore]
    fn prologue_boss_gauge() {
        let lib = library();
        let mut hud = BossHud::new(&lib, true).unwrap();
        let g = BossGauge { visible: true, ratio: 0.597, max_hp: 20000.0, name_event: crate::boss::NAME_EVENT };
        for _ in 0..90 {
            hud.update(&lib, 1.0 / 60.0, &g);
        }
        let h = hud.prologue.as_ref().expect("prologue gauge");
        assert!(h.booted());
        let ev = h.layout.evaluate(&lib);
        let bar = h.layout.node(&lib, 14).unwrap();
        let x = ev[bar].world.x_axis.length();
        assert!((x - 0.597).abs() < 0.01, "bar scale {x}");
        let root = h.layout.node(&lib, 99).unwrap();
        let p = ev[root].world.w_axis;
        assert!(p.x > 1000.0 && p.y > 600.0, "bottom right: {p}");
        let mut list = UiDrawList::default();
        assert_eq!(hud.draw(&lib, &mut list), 0, "no missing atlas entries");
        assert!(!list.vertices.is_empty());
        hud.update(&lib, 1.0 / 60.0, &BossGauge { visible: false, ..g });
        assert!(!hud.visible());
    }
}
