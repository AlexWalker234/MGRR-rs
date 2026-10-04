//! Blade Mode's weak-point markers: the red open squares (`hud0025`) over
//! the spots a cut should go through (`docs/combat.md` "Weak points").
//!
//! From the exe:
//!
//! * `cWeakPointDisp` (`0x00CC1850`, update `0x00D36380`) keeps up to 30
//!   `cWeakPointDispParts` (`0x00D36300`), one per registered weak point slot.
//!   A slot registers each frame (`0x00CDA6C0`) only while the player is in
//!   Blade Mode (his `+0x4C0` bit 0, *inferred* meaning); a slot left
//!   unregistered loses its part once the part is back in state 0.
//! * The part's layout is `hud0025` (factory id `0x54` → `cWeakPointDispBase`,
//!   `UiLayout_loadUid(2, 0x25)`): a red 9-grid square (`sign_02`, node 55),
//!   four corner brackets (`sign_01`, nodes 51..54) and four arrows (nodes
//!   11..14) that close in on state 2.
//! * Its update (`0x00CF3100`): state 0 → appears (layout state 0) when
//!   requested and the camera is within 10 m (`DAT_0163B618`) or the point is
//!   forced; state 1 → shown: a change of the "lit" flag plays state 2 (the
//!   arrows close, `core_se_btl_zangeki_mark`) or 3; unrequested or 11 m away
//!   (`DAT_01641014`) it goes back to 0 — or, once cut, plays states 1 + 3
//!   (state 2 waits for state 1 to end, state 3 for the request to stop).
//! * Size (`size` = the point's projected size in screen pixels): nodes 1 and
//!   55 scale by `(size + 14) / 34` of the 1280×720 layout, the corners sit at
//!   `±(size − 20) / 2`.
//!
//! What registers (*inferred*: the exe's 0x90-byte "Zan target" entries —
//! `0x00C5ABE0`, from `0x00405140` with a bone, an offset and a size — are
//! registered by object code not traced for these enemies): every
//! Zandatsu-able enemy (`Brain::cut_ready`, the exe's flag) at its chest
//! bone, RAY's body during the free cut (forced). "Lit" = the Blade Mode cut
//! plane runs through the point; "cut" = a cut went through it (the spine).

use bevy::prelude::*;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::{LayoutInstance, UiLibrary};

pub const WEAK_POINT: u32 = 0x0025;
pub const MAX_PARTS: usize = 30;
pub const APPEAR_DISTANCE: f32 = 10.0;
pub const LEAVE_DISTANCE: f32 = 11.0;
/// Length of `hud0025`'s state 1 (0.183..0.35 s).
const STATE1_SECONDS: f32 = 0.167;
/// The marker's lock sound (`0x00CF3100`).
pub const MARK_SOUND: &str = "core_se_btl_zangeki_mark";

/// One weak point registered this tick (`_WeakPointWork`: slot, position,
/// size, cut, lit, forced).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeakPoint {
    /// The slot (stable per enemy).
    pub key: u64,
    pub world: Vec3,
    /// Half the square's size in metres (projected to pixels on screen).
    pub radius: f32,
    pub cut: bool,
    pub lit: bool,
    /// Shown at any camera distance (`+0x64`).
    pub force: bool,
}

/// The weak points registered this tick (filled by `combat::resolve`).
#[derive(Resource, Debug, Default, Clone)]
pub struct WeakPoints(pub Vec<WeakPoint>);

struct Part {
    key: u64,
    layout: LayoutInstance,
    /// `+0x6C`.
    state: u8,
    requested: bool,
    lit: bool,
    lit_shown: bool,
    cut: bool,
    force: bool,
    dist: f32,
    world: Vec3,
    radius: f32,
    timer: f32,
    visible: bool,
    on_screen: bool,
}

pub struct WeakPointHud {
    parts: Vec<Part>,
}

impl WeakPointHud {
    pub fn new(lib: &UiLibrary) -> anyhow::Result<WeakPointHud> {
        // Fails early when the layout is missing.
        LayoutInstance::new(lib, "hud", WEAK_POINT)?;
        Ok(WeakPointHud { parts: Vec::new() })
    }

    pub fn count(&self) -> usize {
        self.parts.iter().filter(|p| p.visible && p.on_screen).count()
    }

    /// One fixed step: this tick's registrations, the parts' state machines.
    /// Returns the sounds to post.
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, points: &[WeakPoint], eye: Vec3) -> Vec<&'static str> {
        let mut sounds = Vec::new();
        for p in &mut self.parts {
            p.requested = false;
        }
        for w in points {
            let i = match self.parts.iter().position(|p| p.key == w.key) {
                Some(i) => i,
                None if self.parts.len() < MAX_PARTS => {
                    let Ok(layout) = LayoutInstance::new(lib, "hud", WEAK_POINT) else { continue };
                    self.parts.push(Part {
                        key: w.key,
                        layout,
                        state: 0,
                        requested: false,
                        lit: false,
                        lit_shown: false,
                        cut: false,
                        force: false,
                        dist: f32::MAX,
                        world: w.world,
                        radius: w.radius,
                        timer: 0.0,
                        visible: false,
                        on_screen: false,
                    });
                    self.parts.len() - 1
                }
                None => continue,
            };
            let p = &mut self.parts[i];
            p.requested = true;
            p.world = w.world;
            p.radius = w.radius;
            p.dist = (w.world - eye).length();
            p.cut |= w.cut;
            p.lit = w.lit;
            p.force = w.force;
        }
        for p in &mut self.parts {
            p.visible = false;
            match p.state {
                0 => {
                    if p.requested && (p.force || p.dist <= APPEAR_DISTANCE) {
                        p.layout.play_state(lib, 0);
                        p.state = 1;
                        p.visible = true;
                        p.lit_shown = false;
                    }
                }
                1 => {
                    let near = p.force || p.dist < LEAVE_DISTANCE;
                    if !p.requested || !near || p.cut {
                        if p.cut {
                            p.layout.play_state(lib, 1);
                            p.layout.play_state(lib, 3);
                            p.state = 2;
                            p.timer = 0.0;
                        } else {
                            p.state = 0;
                        }
                    }
                    p.visible = true;
                }
                2 => {
                    p.timer += dt;
                    if p.timer >= STATE1_SECONDS {
                        p.state = 3;
                    }
                    p.visible = true;
                }
                _ => {
                    if !p.requested || !(p.force || p.dist < LEAVE_DISTANCE) {
                        p.state = 0;
                        p.cut = false;
                    }
                }
            }
            if p.state == 1 && p.lit != p.lit_shown {
                if p.lit {
                    p.layout.play_state(lib, 2);
                    sounds.push(MARK_SOUND);
                } else {
                    p.layout.play_state(lib, 3);
                }
                p.lit_shown = p.lit;
            }
            p.layout.update(dt);
        }
        self.parts.retain(|p| p.requested || p.state != 0);
        sounds
    }

    /// Places the parts on screen: `project(world, radius)` → (point, size)
    /// in the 1280×720 layout space, `None` behind the camera.
    pub fn place(&mut self, lib: &UiLibrary, project: impl Fn(Vec3, f32) -> Option<(Vec2, f32)>) {
        for p in &mut self.parts {
            let Some((at, size)) = project(p.world, p.radius) else {
                p.on_screen = false;
                continue;
            };
            p.on_screen = true;
            p.layout.transform = Mat4::from_translation(Vec3::new(at.x, at.y, 0.0));
            let s = (size + 14.0) / 34.0;
            for id in [1, 55] {
                if let Some(o) = p.layout.override_mut(lib, id) {
                    o.scale = [Some(s), Some(s)];
                }
            }
            let c = ((size - 20.0) * 0.5).max(0.0);
            for (id, x, y) in [(51, -c, -c), (52, c, -c), (53, -c, c), (54, c, c)] {
                if let Some(o) = p.layout.override_mut(lib, id) {
                    o.position = [Some(x), Some(y)];
                }
            }
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        self.parts.iter().filter(|p| p.visible && p.on_screen).map(|p| mgrr_ui::draw::draw_layout(lib, &p.layout, list)).sum()
    }
}
