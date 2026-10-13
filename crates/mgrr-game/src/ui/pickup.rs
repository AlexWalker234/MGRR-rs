//! The pick-up marker over items lying on the ground (`hud0002`): the
//! exe's `cItemTargetCursor` (`0x00CB3880` family, vtable `0x016B75FC`).
//!
//! Original: 0x00D30ED0 (slot pass), 0x00CBB410 (register), 0x00D01450 (part update),
//! 0x00D30E40 (part), 0x00D25090 (layout).
//!
//! From the exe:
//!
//! * Every frame the item manager's update (`0x009508B0`) asks each item that
//!   can still be picked up (`+0x28`): the viscera (`0x0094D560`) registers
//!   itself (`0x00CBB410`: the item's object, count -1, the message of the
//!   item's hash `0x0094AA20`, flags `0xF00`) unless it was already touched
//!   (`0x005E9460`). 20 slots (`0x14`); an item keeps its slot while it keeps
//!   registering, a new one takes the first free slot.
//! * The slot pass (`0x00D30ED0`, once a frame after the registrations):
//!   for each registered slot within 20 m of the camera (`DAT_01BEA380`,
//!   *inferred* as the camera position) a `cItemTargetCursorParts`
//!   (`0x00D30E40`, factory 0x27) is created and fed the position, the
//!   distance, the count (-1) and the message. The counter `+0x2C` rises by
//!   one a frame up to 3 while the item's object is drawn (`+0x470` = 0 and
//!   `+0x488` ≠ 0, *inferred* as "on screen"), else it is 0. Slots left
//!   unregistered stop feeding their part.
//! * The part's update (`0x00D01450`) with the layout `hud0002` (package
//!   `hud`, VR/prologue `hud_white` 3, `0x00D25090`): target scale
//!   `1.2 − min(distance × 0.05, 1) × 0.3`; state 0 → fed: layout state 0
//!   (appears), state 1; state 1 → no longer fed: layout state 1 (goes), state
//!   2; state 2 → when layout state 1 has played out the part is released.
//!   Once up, its scale moves 0.1 a frame toward the target and the layout
//!   root is that scale at the item's projected point; the layout is drawn
//!   only while the counter is 3 and the point projects. The count node (id
//!   2) is hidden for count -1; the name node (id 1, `HUD_ITEM_NAME_n`) is
//!   shown only with `DAT_01BEA090` bit 6, whose setter was not found (clear
//!   in R-00's play), so it stays hidden: the marker is the ring and the two
//!   brackets.
//!
//! DEVIATIONS: the camera position and the "drawn" test are inferred as
//! above; the exe positions the marker at the object's position (the item's
//! root), as here.

use bevy::prelude::*;
use mgrr_render::ui::UiDrawList;
use mgrr_ui::{LayoutInstance, UiLibrary};

/// `hud0002` of the package `hud`.
pub const LAYOUT: u32 = 0x0002;
/// `cItemTargetCursor`'s slots (`0x14`).
pub const MAX_SLOTS: usize = 20;
/// Registered items farther than this from the camera feed nothing (`0x00D30ED0`).
pub const RANGE: f32 = 20.0;
/// Scale step a frame (`0x00D01450`).
const SCALE_STEP: f32 = 0.1;

/// One item registered this tick (`0x00CBB410`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// The item's identity (the exe: its object).
    pub key: u64,
    pub world: Vec3,
}

/// The items registered this tick (filled by `enemy::item::viscera_tick`).
#[derive(Resource, Debug, Default, Clone)]
pub struct PickupMarks(pub Vec<Mark>);

/// `cItemTargetCursorParts`' target scale for a camera distance.
pub fn target_scale(dist: f32) -> f32 {
    1.2 - (dist * 0.05).min(1.0) * 0.3
}

struct Part {
    layout: LayoutInstance,
    /// `+0x24`: 0 idle, 1 shown, 2 leaving.
    state: u8,
    /// `+0x28`: fed this tick.
    active: bool,
    /// `+0x2C`.
    counter: u8,
    world: Vec3,
    dist: f32,
    /// `+0x44`.
    scale: f32,
    /// The part's draw enable (`+4` of its work): counter 3 and projected.
    enabled: bool,
    nodes_set: bool,
}

pub struct PickupHud {
    /// The slot's item (`DAT_01DBFBE0`).
    keys: [Option<u64>; MAX_SLOTS],
    /// Drawn on screen last frame (the item object's `+0x488`, inferred).
    seen: [bool; MAX_SLOTS],
    parts: [Option<Part>; MAX_SLOTS],
}

impl PickupHud {
    pub fn new(lib: &UiLibrary) -> anyhow::Result<PickupHud> {
        // Fails early when the layout is missing.
        LayoutInstance::new(lib, "hud", LAYOUT)?;
        Ok(PickupHud { keys: [None; MAX_SLOTS], seen: [false; MAX_SLOTS], parts: std::array::from_fn(|_| None) })
    }

    /// Markers drawn this frame.
    pub fn count(&self) -> usize {
        self.parts.iter().flatten().filter(|p| p.state != 0 && p.enabled).count()
    }

    /// One fixed step: the registrations into slots (`0x00CBB410`), then the
    /// slot pass (`0x00D30ED0`) and the parts' updates (`0x00D01450`).
    pub fn update(&mut self, lib: &UiLibrary, dt: f32, marks: &[Mark], eye: Vec3) {
        let mut regs: [Option<(Vec3, f32)>; MAX_SLOTS] = [None; MAX_SLOTS];
        let mut keys: [Option<u64>; MAX_SLOTS] = [None; MAX_SLOTS];
        for m in marks {
            let slot = match self.keys.iter().position(|k| *k == Some(m.key)) {
                Some(i) => i,
                // The first free slot (not taken this tick either).
                None => match (0..MAX_SLOTS).find(|&i| self.keys[i].is_none() && keys[i].is_none()) {
                    Some(i) => i,
                    None => continue,
                },
            };
            keys[slot] = Some(m.key);
            regs[slot] = Some((m.world, (m.world - eye).length()));
        }
        // Slots not registered this tick are freed.
        self.keys = keys;
        for i in 0..MAX_SLOTS {
            let mut fed = false;
            if let Some((world, dist)) = regs[i] {
                if dist <= RANGE {
                    if self.parts[i].is_none() {
                        if let Ok(layout) = LayoutInstance::new(lib, "hud", LAYOUT) {
                            self.parts[i] = Some(Part {
                                layout,
                                state: 0,
                                active: false,
                                counter: 0,
                                world,
                                dist,
                                scale: 1.0,
                                enabled: false,
                                nodes_set: false,
                            });
                        }
                    }
                    if let Some(p) = self.parts[i].as_mut() {
                        p.active = true;
                        p.world = world;
                        p.dist = dist;
                        p.counter = if self.seen[i] { (p.counter + 1).min(3) } else { 0 };
                        fed = true;
                    }
                }
            }
            if let Some(p) = self.parts[i].as_mut() {
                p.update(lib, dt);
                if p.state == 0 {
                    self.parts[i] = None;
                }
            }
            if !fed {
                self.seen[i] = false;
            }
        }
    }

    /// Places the parts: `project(world)` → the point in the 1280×720 layout
    /// space, `None` behind the camera. Also records which items are drawn.
    pub fn place(&mut self, project: impl Fn(Vec3) -> Option<Vec2>) {
        for i in 0..MAX_SLOTS {
            let Some(p) = self.parts[i].as_mut() else { continue };
            let at = project(p.world);
            let on_screen = at.is_some_and(|v| (0.0..=1280.0).contains(&v.x) && (0.0..=720.0).contains(&v.y));
            self.seen[i] = on_screen;
            if p.state == 0 {
                continue;
            }
            match at {
                Some(a) => {
                    p.layout.transform = Mat4::from_translation(Vec3::new(a.x, a.y, 0.0)) * Mat4::from_scale(Vec3::new(p.scale, p.scale, 1.0));
                    p.enabled = p.counter == 3;
                }
                None => p.enabled = false,
            }
        }
    }

    pub fn draw(&self, lib: &UiLibrary, list: &mut UiDrawList) -> usize {
        self.parts.iter().flatten().filter(|p| p.state != 0 && p.enabled).map(|p| mgrr_ui::draw::draw_layout(lib, &p.layout, list)).sum()
    }
}

impl Part {
    /// `0x00D01450` without the projection (see [`PickupHud::place`]).
    fn update(&mut self, lib: &UiLibrary, dt: f32) {
        let target = target_scale(self.dist);
        match self.state {
            0 => {
                if self.active {
                    self.scale = target;
                    self.layout.play_state(lib, 0);
                    self.state = 1;
                }
            }
            1 => {}
            _ => {
                // State 2: released once layout state 1 has played out.
                if self.layout.state_done(lib, 1) {
                    self.enabled = false;
                    self.state = 0;
                }
                self.active = false;
                self.layout.update(dt);
                return;
            }
        }
        if self.state == 1 && !self.active {
            self.layout.play_state(lib, 1);
            self.state = 2;
        }
        if self.state != 0 {
            if self.scale > target {
                self.scale = (self.scale - SCALE_STEP).max(target);
            } else if self.scale < target {
                self.scale = (self.scale + SCALE_STEP).min(target);
            }
            if !self.nodes_set {
                // Count -1 hides node 2; the name node 1 stays hidden (bit 6).
                for id in [1, 2] {
                    if let Some(o) = self.layout.override_mut(lib, id) {
                        o.visible = Some(false);
                    }
                }
                self.nodes_set = true;
            }
        }
        self.active = false;
        self.layout.update(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_by_distance() {
        assert!((target_scale(0.0) - 1.2).abs() < 1e-6);
        assert!((target_scale(10.0) - 1.05).abs() < 1e-6);
        assert!((target_scale(20.0) - 0.9).abs() < 1e-6);
        assert!((target_scale(40.0) - 0.9).abs() < 1e-6);
    }
}
