//! The low-life "redout" screen (`cDamageDisp`, `hud0018`, loaded by
//! `0x00D226C0`; the prologue's `cDamageDispPrologue`, `hud0005`, by
//! `0x00D228B0`): red-tinted screen edges (subtracted cyan gradients and the
//! additive `damage_01` streaks), flickering red glitch blocks (channel
//! noise) and a pulse (state 4, looped), with `core_se_btl_redout_in` /
//! `_out` and the BGM states `bgm_Redout_Enter` / `_Exit`.
//!
//! Two flags drive it (`0x00BC2BD0` from the player, read by the gauges):
//! **low** = life below 30 % of the maximum (`0x00B7CC20`, `0.3`) and
//! **critical** = below 10 % (`0x00B7CB80`, `0.1`). The update
//! (`0x00CEB800` prologue / `0x00CEB5D0`) runs this machine:
//!
//! | Phase | Does |
//! |---|---|
//! | 0 | idle; low or critical → state 0 (in), redout in |
//! | 1 | state 0 ended → 2 |
//! | 2 | critical → state 2 (deeper) → 3; neither flag → state 1 (out), redout out → 6 |
//! | 3 | state 2 ended → 4 |
//! | 4 | not critical → state 3 (back) → 5 |
//! | 5 | state 1 ended → 2 (*the exe waits on state 1 here*) |
//! | 6 | state 3 ended → hidden, 0 |

use crate::layout::LayoutInstance;
use crate::package::UiLibrary;
use anyhow::Result;
use mgrr_render::ui::UiDrawList;

/// `hud` (layouts) and `core` (atlases it borrows).
pub const PACKAGES: [&str; 2] = ["hud", "core"];
/// The prologue's layout and the later chapters'.
pub const LAYOUT_PROLOGUE: u32 = 0x05;
pub const LAYOUT: u32 = 0x18;

/// Life ratios of the two flags.
pub const LOW: f32 = 0.3;
pub const CRITICAL: f32 = 0.1;

/// Locator ids: 10 (the pulsing edges), 90 (the glitch blocks), 15 (more
/// blocks, shown only in a special mode: `0x01DC0874`).
const EDGES: u32 = 10;
const BLOCKS: u32 = 90;
const EXTRA_BLOCKS: u32 = 15;

pub struct DamageDisp {
    pub layout: LayoutInstance,
    phase: u32,
    /// The redout sound / BGM state is on (`+0x0C`).
    on: bool,
    /// Shown at all (`+0x04` of the layout object).
    visible: bool,
    /// Events to post: sound effects and BGM events (`take_events`).
    events: Vec<&'static str>,
    pending: f32,
}

impl DamageDisp {
    pub fn new(lib: &UiLibrary, prologue: bool) -> Result<DamageDisp> {
        let mut layout = LayoutInstance::new(lib, "hud", if prologue { LAYOUT_PROLOGUE } else { LAYOUT })?;
        // Load: state 5 (everything at rest), the pulse loops (state 4,
        // `FUN_00cdf240(4, paused)` every frame).
        layout.play_state(lib, 5);
        layout.play_state(lib, 4);
        for (id, v) in [(EDGES, true), (BLOCKS, true), (EXTRA_BLOCKS, false)] {
            if let Some(o) = layout.override_mut(lib, id) {
                o.visible = Some(v);
            }
        }
        Ok(DamageDisp { layout, phase: 0, on: false, visible: false, events: Vec::new(), pending: 0.0 })
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    /// Sound effects (`core_se_*`) and BGM events (`bgm_*`, posted on
    /// object 0) started since the last call.
    pub fn take_events(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.events)
    }

    fn ended(&self, lib: &UiLibrary) -> bool {
        // A state "ended" when the edges' clocks reached its end
        // (`FUN_00cdf400`): the states all list node 11.
        !self.layout.node(lib, 11).is_some_and(|i| matches!(self.layout.clocks[i].window, Some((_, end, false)) if self.layout.clocks[i].time < end))
    }

    /// Advances by `dt` seconds with the player's life ratio.
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, life: f32) {
        let low = life < LOW;
        let critical = life < CRITICAL;
        self.pending += dt * 60.0;
        while self.pending >= 1.0 - 1e-4 {
            self.pending -= 1.0;
            self.step(lib, low, critical);
        }
        self.layout.update(dt);
    }

    fn redout(&mut self, on: bool) {
        if on {
            self.events.push("bgm_Redout_Enter");
            self.events.push("core_se_btl_redout_in");
        } else {
            self.events.push("bgm_Redout_Exit");
            self.events.push("core_se_btl_redout_out");
        }
        self.on = on;
    }

    fn play(&mut self, lib: &UiLibrary, state: u32) {
        // The four transitions animate the edges and the blocks (states
        // 0–3 list nodes 11–14 and 90).
        self.layout.play_state_where(lib, state, &|id| id != EDGES);
    }

    fn step(&mut self, lib: &UiLibrary, low: bool, critical: bool) {
        match self.phase {
            0 => {
                if low || critical {
                    self.redout(true);
                    self.visible = true;
                    self.play(lib, 0);
                    self.phase = 1;
                }
            }
            1 | 5 => {
                if self.ended(lib) {
                    self.phase = 2;
                }
            }
            2 => {
                if critical {
                    self.play(lib, 2);
                    self.phase = 3;
                } else if !low {
                    self.redout(false);
                    self.play(lib, 1);
                    self.phase = 6;
                }
            }
            3 => {
                if self.ended(lib) {
                    self.phase = 4;
                }
            }
            4 => {
                if !critical {
                    self.play(lib, 3);
                    self.phase = 5;
                }
            }
            6 => {
                if self.ended(lib) {
                    self.visible = false;
                    self.phase = 0;
                }
            }
            _ => self.phase = 0,
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        if !self.visible {
            return 0;
        }
        crate::draw::draw_layout(lib, &self.layout, list)
    }
}
