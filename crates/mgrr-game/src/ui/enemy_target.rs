//! Raiden's target reticle on the enemies (`cEnemyTarget`, `docs/ui.md`
//! "Enemy target reticle"): the exe's lock-on marker. `hud0523`
//! (`cLockOnMarkerDisp`) is not it -- that one is the "an enemy is locking
//! onto Raiden" warning at Raiden's bone 1, never requested in R-00.
//!
//! Original: 0x00CD3050 (request), 0x00D433E0 / 0x00D3BDB0 (slot pass),
//! 0x00D2E320 (part on demand), 0x00CB7FE0 (point, scale), 0x00CB7F00 (part
//! init), 0x00CFF320 (part update), 0x00D23B30 (layout).
//!
//! From the exe:
//!
//! * Raiden's per-frame upkeep `0x00B85D20` clears the marker flags of every
//!   lock-on part (`0x00C4D2F0`) and sets `+0x50` on the lock target
//!   (`+0x129C`), `+0x54` on the forced target (`+0x12A8`) and `+0x58` on the
//!   attack target (`+0x1290`) -- `targeting::Marks`.
//! * `cGameUIManager`'s update `0x00CF68C0` copies the active parts
//!   (`0x00C4E820`, the enemy manager `0x01BEB908` `+0x3C`) and hands each to
//!   `0x00CD3050`: a part (enabled `+0x34`, its owner alive and shown, kind
//!   `+0x4C` < 2) with one of the flags takes the slot of the same owner and
//!   bone (`+0x04`) or the first free one of 15 (`DAT_01DC03B8`); a lock part
//!   raises `DAT_01DC08FC`, a forced one `DAT_01DC0900`.
//! * The slot pass `0x00D3BDB0`: slots not requested this frame lose their
//!   part (slot 0 keeps it). A requested slot gets a `cEnemyTargetParts`
//!   (`0x00D2E320`, factory 0x16 = `cEnemyTargetBase`, layout loaded by
//!   `0x00D23B30`: `hud0021`, `hud_white0021` in the prologue -- bit 31 of
//!   `DAT_01BEA090`); the frame it is made it is not fed. The part is fed
//!   the part's point (`0x00C15010`) and a reticle state by priority: lock →
//!   2; forced (no lock part this frame) → 3; attack (no lock / forced part)
//!   → 1; `+0x5C` → 0 (not set in R-00); kind 1 → 0. A gauge `+0x44 / +0x48`
//!   goes with it when `+0x48` ≠ 0 (no R-00 writer found: no gauge).
//! * `0x00CB7FE0`: the point projected (`0x00D9FA80`, failing → not shown)
//!   and a scale from Raiden's distance d (the player object's `+0x40`):
//!   `((1 − (clamp(d, 5, 30) − 5) / 25) + 1) / 2` (1 near, 0.5 at 30 m).
//! * The part's update `0x00CFF320`: the layout root is `S(s, s, 1)`, a tilt
//!   about X by `−1.0 × (y − h/2)/(h/2)` and about Y by `1.5 × (x − w/2)/(w/2)`
//!   radians, at the screen point. Nodes by id (`+0x86 + 2·id`, init
//!   `0x00CB7F00`): id 61 (the corner arrows / side brackets) shown only in
//!   state 2, id 71 hidden, id 1 (the gauge ring) only with a gauge, id 2's
//!   arc = fraction × 3π/2 (`0x00CCE3D0`), id 3 the message `HUD_PIECE_10`
//!   in state 2 else `HUD_PIECE_09`. A state change to 1 holds layout state 0
//!   at its start and plays state 1 (the brackets' blink); to 2 (not from 3)
//!   or 3 (not from 2) plays state 0 (appear); to anything else holds state 0
//!   at its start (`0x00CDEEC0(0)` + `0x00CDF240(0, 1)`). Drawn while fed and
//!   projected this frame; a frame unfed resets the state to −1.
//!
//! DEVIATIONS / *inferred*: the request gates `DAT_01BEA094 & 0x20400` and
//! the owner's `+0x4C0` bit 0 are taken clear / set; the pause hide
//! (`DAT_01DC14C8` vtable `+0x32C`, `DAT_01BEA060 & 0x2000000`) is the HUD's
//! own gate; `0x00CDF240(n, 1)` marks the nodes finished (`+0x3ED`, which the
//! clock `0x00CCDAE0` sets at a state's end), taken as "held"; the tilt
//! matrix order is *inferred* and our UI pass is orthographic (the exe's UI
//! projection was not traced), so the tilt shows as a squash; the message
//! type-on reset `0x00CCDF90(id 3, 1, 3)` is not modelled.

use bevy::prelude::*;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::layout::MessageSource;
use mgrr_ui::{LayoutInstance, UiLibrary};

/// `hud0021` / `hud_white0021` (`0x00D23B30`).
pub const LAYOUT: u32 = 0x0021;
/// `DAT_01DC03B8`.
pub const SLOTS: usize = 15;

const ID_GAUGE: u32 = 1;
const ID_MESSAGE: u32 = 3;
const ID_BRACKETS: u32 = 61;
const ID_HIDDEN: u32 = 71;

/// One part with marker flags this frame (`0x00CD3050`'s argument).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub owner: u64,
    pub bone: i16,
    /// The part's point (`0x00C15010`).
    pub world: Vec3,
    /// `+0x50`: the lock target.
    pub lock: bool,
    /// `+0x54`: the forced target.
    pub forced: bool,
    /// `+0x58`: the attack target.
    pub attack: bool,
    /// `+0x44` / `+0x48` (none in R-00).
    pub gauge: Option<(f32, f32)>,
}

/// `0x00CB7FE0`'s scale for Raiden's distance.
pub fn scale_for(dist: f32) -> f32 {
    let d = dist.clamp(5.0, 30.0);
    ((1.0 - (d - 5.0) / 25.0) + 1.0) * 0.5
}

/// The root matrix of `0x00CFF320` in the 1280×720 layout space.
pub fn root_matrix(at: Vec2, scale: f32) -> Mat4 {
    let ay = (at.x - 640.0) / 640.0 * 1.5;
    let ax = (at.y - 360.0) / 360.0 * -1.0;
    Mat4::from_translation(Vec3::new(at.x, at.y, 0.0))
        * Mat4::from_rotation_y(ay)
        * Mat4::from_rotation_x(ax)
        * Mat4::from_scale(Vec3::new(scale, scale, 1.0))
}

struct Part {
    layout: LayoutInstance,
    /// `+0x48` (−1 none).
    state: i32,
    /// `+0x34`.
    prev: i32,
    /// `+0x38`: fed and projected this frame.
    shown: bool,
    /// `+0x40 / +0x44`.
    at: Vec2,
    world: Vec3,
    /// `+0x68`.
    scale: f32,
    gauge: Option<(f32, f32)>,
    /// `+0x58` / `+0x5C`.
    pend_appear: bool,
    pend_blink: bool,
    /// Drawn this frame (`+0x3C`).
    drawn: bool,
}

pub struct EnemyTargetHud {
    package: &'static str,
    slots: [Option<(u64, i16)>; SLOTS],
    parts: [Option<Part>; SLOTS],
}

impl EnemyTargetHud {
    pub fn new(lib: &UiLibrary, prologue: bool) -> anyhow::Result<EnemyTargetHud> {
        let package = if prologue { "hud_white" } else { "hud" };
        LayoutInstance::new(lib, package, LAYOUT)?;
        Ok(EnemyTargetHud { package, slots: [None; SLOTS], parts: std::array::from_fn(|_| None) })
    }

    /// Reticles drawn this frame.
    pub fn count(&self) -> usize {
        self.parts.iter().flatten().filter(|p| p.drawn).count()
    }

    /// One fixed step: the requests (`0x00CD3050`), the slot pass
    /// (`0x00D3BDB0`) and the parts' updates (`0x00CFF320`). `project` maps a
    /// world point to the layout space (`None` behind the camera).
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, reqs: &[Request], player: Vec3, project: &dyn Fn(Vec3) -> Option<Vec2>) {
        // Requests.
        let mut slot_req: [Option<Request>; SLOTS] = [None; SLOTS];
        let (mut any_lock, mut any_forced) = (false, false);
        for r in reqs {
            if !(r.lock || r.forced || r.attack) {
                continue;
            }
            let found = (0..SLOTS).find(|&i| self.slots[i] == Some((r.owner, r.bone)));
            let Some(i) = found.or_else(|| (0..SLOTS).find(|&i| self.slots[i].is_none())) else { continue };
            self.slots[i] = Some((r.owner, r.bone));
            slot_req[i] = Some(*r);
            if r.lock {
                any_lock = true;
            } else if r.forced {
                any_forced = true;
            }
        }
        // Slot pass.
        for i in 0..SLOTS {
            let Some(r) = slot_req[i] else {
                self.slots[i] = None;
                if i != 0 {
                    self.parts[i] = None;
                }
                continue;
            };
            // `0x00D2E320`: made this frame → not fed.
            if self.parts[i].is_none() {
                if let Ok(layout) = LayoutInstance::new(lib, self.package, LAYOUT) {
                    self.parts[i] = Some(Part {
                        layout,
                        state: -1,
                        prev: -1,
                        shown: false,
                        at: Vec2::ZERO,
                        world: r.world,
                        scale: 1.0,
                        gauge: None,
                        pend_appear: false,
                        pend_blink: false,
                        drawn: false,
                    });
                    if let Some(p) = self.parts[i].as_mut() {
                        p.init(lib);
                    }
                }
                continue;
            }
            let state = if r.lock {
                Some(2)
            } else if r.forced && !any_lock {
                Some(3)
            } else if r.attack && !any_lock && !any_forced {
                Some(1)
            } else {
                None
            };
            if let (Some(s), Some(p)) = (state, self.parts[i].as_mut()) {
                p.feed(s, r, player, project);
            }
        }
        for p in self.parts.iter_mut().flatten() {
            p.update(lib, self.package, dt);
        }
    }

    /// Re-places the shown reticles with this frame's camera.
    pub fn place(&mut self, project: impl Fn(Vec3) -> Option<Vec2>) {
        for p in self.parts.iter_mut().flatten().filter(|p| p.drawn) {
            match project(p.world) {
                Some(a) => {
                    p.at = a;
                    p.layout.transform = root_matrix(a, p.scale);
                }
                None => p.drawn = false,
            }
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        self.parts.iter().flatten().filter(|p| p.drawn).map(|p| mgrr_ui::draw::draw_layout(lib, &p.layout, list)).sum()
    }
}

impl Part {
    /// `0x00CB7F00`: the gauge group starts hidden.
    fn init(&mut self, lib: &UiLibrary) {
        if let Some(o) = self.layout.override_mut(lib, ID_GAUGE) {
            o.visible = Some(false);
        }
    }

    /// `0x00CD2FD0` / `0x00CD2ED0`-family: state, shown, gauge and the point.
    fn feed(&mut self, state: i32, r: Request, player: Vec3, project: &dyn Fn(Vec3) -> Option<Vec2>) {
        self.state = state;
        self.shown = true;
        self.gauge = r.gauge.filter(|g| g.1 != 0.0);
        self.world = r.world;
        // `0x00CB7FE0`.
        match project(r.world) {
            Some(a) => self.at = a,
            None => self.shown = false,
        }
        self.scale = scale_for((player - r.world).length());
    }

    /// `0x00CFF320`.
    fn update(&mut self, lib: &UiLibrary, package: &str, dt: f32) {
        self.layout.transform = root_matrix(self.at, self.scale);
        let set_vis = |l: &mut LayoutInstance, id: u32, v: bool| {
            if let Some(o) = l.override_mut(lib, id) {
                o.visible = Some(v);
            }
        };
        set_vis(&mut self.layout, ID_BRACKETS, self.state == 2);
        set_vis(&mut self.layout, ID_HIDDEN, false);
        set_vis(&mut self.layout, ID_GAUGE, self.gauge.is_some());
        if self.state != self.prev {
            let msg = match self.state {
                2 => Some("HUD_PIECE_10"),
                0 | 1 | 3 => Some("HUD_PIECE_09"),
                _ => None,
            };
            if let Some(m) = msg {
                if let Some(o) = self.layout.override_mut(lib, ID_MESSAGE) {
                    o.message = Some(MessageSource::Event { package: package.into(), event: mgrr_formats::mcd::label_hash(m) });
                }
            }
            match self.state {
                1 => self.pend_blink = true,
                2 if self.prev != 3 => self.pend_appear = true,
                3 if self.prev != 2 => self.pend_appear = true,
                2 | 3 => {}
                _ => {
                    self.layout.hold_state_start(lib, 0);
                }
            }
        }
        // `0x00CCE3D0`: id 2's arc = value / max × 3π/2 (ext 502) while a
        // gauge is fed. DEVIATION: the port does not draw ext-502 arcs; no
        // R-00 part has a gauge (writer of `+0x44` / `+0x48` not found).
        if self.pend_appear {
            self.layout.play_state(lib, 0);
            self.pend_appear = false;
        } else if self.pend_blink {
            self.layout.hold_state_start(lib, 0);
            self.layout.play_state(lib, 1);
            self.pend_blink = false;
        }
        self.drawn = self.shown;
        self.prev = self.state;
        if !self.shown {
            self.state = -1;
        }
        self.shown = false;
        self.layout.update(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_by_distance() {
        assert!((scale_for(0.0) - 1.0).abs() < 1e-6);
        assert!((scale_for(17.5) - 0.75).abs() < 1e-6);
        assert!((scale_for(40.0) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn centre_has_no_tilt() {
        let m = root_matrix(Vec2::new(640.0, 360.0), 1.0);
        let p = m.transform_point3(Vec3::new(10.0, 0.0, 0.0));
        assert!((p - Vec3::new(650.0, 360.0, 0.0)).length() < 1e-4);
    }
}
