//! Mouse hit areas of the PC menus (0x009827A0..0x00984A00, "Game system 2").
//!
//! A manager keeps a list of rectangular hit areas, a five-point cursor
//! history and two drag results; each frame (`0x009832C0`) it runs every
//! area's button state machine and reports the ids that are pressed or held.
//! Mouse buttons come from two globals: `DAT_01B7B79C` (pressed this frame)
//! and `DAT_01B7B798` (held), bit 0 left and bit 1 right.
#![allow(dead_code)]

/// Mouse button bits of `DAT_01B7B79C` / `DAT_01B7B798`.
pub const BTN_LEFT: u32 = 1;
pub const BTN_RIGHT: u32 = 2;

/// The button globals for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseButtons {
    pub pressed: u32,
    pub held: u32,
}

/// Button state of a hit area (`+0x10`).
pub const AREA_IDLE: u32 = 0;
pub const AREA_LEFT_PRESS: u32 = 1;
pub const AREA_LEFT_HELD: u32 = 2;
pub const AREA_RIGHT_PRESS: u32 = 3;
pub const AREA_RIGHT_HELD: u32 = 4;

/// Drag directions (`0x00982BF0`): 1 / 2 vertical, 3 / 4 horizontal.
pub const DRAG_NONE: u32 = 0;
pub const DRAG_UP: u32 = 1;
pub const DRAG_DOWN: u32 = 2;
pub const DRAG_LEFT: u32 = 3;
pub const DRAG_RIGHT: u32 = 4;

/// Free drag distance in pixels (`0x009832C0`).
pub const FREE_DRAG_PX: f32 = 50.0;

/// One hit area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HitArea {
    /// `+4` id (-1 = never reported).
    pub id: i32,
    /// `+8` bit 0: the rectangle is tested (else every point hits).
    pub flags: u32,
    /// `+0xC`: stays held once pressed, wherever the cursor goes.
    pub sticky: bool,
    /// `+0x10` button state.
    pub state: u32,
    /// `+0x14` cleared each update.
    pub field_14: u32,
    /// `+0x18..+0x24` left, top, right, bottom.
    pub rect: [f32; 4],
    /// `+0x34` enabled.
    pub enabled: bool,
    /// `+0x38` drag axes: 0 both, 1 horizontal, 2 vertical.
    pub drag_axes: u32,
}

impl HitArea {
    /// Original: 0x009827A0 (hit test; inside is left/top inclusive,
    /// right/bottom exclusive).
    pub fn hit(&self, x: f32, y: f32) -> bool {
        if self.flags & 1 == 0 {
            return true;
        }
        let [l, t, r, b] = self.rect;
        !(x < l || r <= x || y < t || b <= y)
    }

    /// Original: 0x00982AB0 (button state machine: idle → pressed on a
    /// press over the area (left 1, right 3) → held 2 / 4 while the button
    /// stays down over the area (or anywhere when sticky) → idle).
    pub fn update(&mut self, x: f32, y: f32, b: MouseButtons) -> u32 {
        self.field_14 = 0;
        if !self.enabled {
            return 0;
        }
        let (bit, held) = match self.state {
            AREA_IDLE => {
                self.state = if b.pressed & BTN_LEFT != 0 && self.hit(x, y) {
                    AREA_LEFT_PRESS
                } else if b.pressed & BTN_RIGHT != 0 && self.hit(x, y) {
                    AREA_RIGHT_PRESS
                } else {
                    AREA_IDLE
                };
                return self.state;
            }
            AREA_LEFT_PRESS | AREA_LEFT_HELD => (BTN_LEFT, AREA_LEFT_HELD),
            AREA_RIGHT_PRESS | AREA_RIGHT_HELD => (BTN_RIGHT, AREA_RIGHT_HELD),
            _ => return self.state,
        };
        self.state = if b.held & bit == 0 {
            AREA_IDLE
        } else if self.sticky || self.hit(x, y) {
            held
        } else {
            AREA_IDLE
        };
        self.state
    }

    /// The drag thresholds of `0x009832C0`: 5 % of the rectangle's size
    /// (0 without a rectangle), at least 2 px.
    pub fn drag_threshold(&self) -> (f32, f32) {
        let (w, h) = if self.flags & 1 != 0 {
            ((self.rect[2] - self.rect[0]).abs(), (self.rect[3] - self.rect[1]).abs())
        } else {
            (0.0, 0.0)
        };
        ((w * 0.05).max(2.0), (h * 0.05).max(2.0))
    }
}

/// The hit area manager.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseAreas {
    /// `+0x10` (the free drag only runs while it is below 1).
    pub field_10: i32,
    /// `+0x18..+0x1C` the area list.
    pub areas: Vec<HitArea>,
    /// `+0x20 / +0x24` where the last press started.
    pub press_origin: [f32; 2],
    /// `+0x28..+0x4C` cursor history, newest first.
    pub history: [[f32; 2]; 5],
    /// `+0x58` free drag direction.
    pub free_drag: u32,
    /// `+0x5C` area drag direction.
    pub area_drag: u32,
}

impl MouseAreas {
    /// Original: 0x00982BF0 (drag direction from the last cursor move
    /// beyond a threshold; reset on a new left press or without the left
    /// button held; set only once until reset).
    pub fn drag_direction(&self, tx: f32, ty: f32, axes: u32, b: MouseButtons, out: &mut u32) {
        if b.pressed & BTN_LEFT != 0 || b.held & BTN_LEFT == 0 {
            *out = DRAG_NONE;
        }
        let dx = self.history[1][0] - self.history[0][0];
        let dy = self.history[1][1] - self.history[0][1];
        if *out != DRAG_NONE {
            return;
        }
        if axes == 0 || axes == 1 {
            if tx < dx {
                *out = DRAG_LEFT;
                return;
            }
            if dx < -tx {
                *out = DRAG_RIGHT;
                return;
            }
        }
        if axes == 0 || axes == 2 {
            if ty < dy {
                *out = DRAG_UP;
            } else if dy < -ty {
                *out = DRAG_DOWN;
            }
        }
    }

    /// Original: 0x00982F00 (state of the area with `id`, 0 when none).
    pub fn state_of(&self, id: i32) -> u32 {
        self.areas.iter().find(|a| a.id == id).map(|a| a.state).unwrap_or(0)
    }

    /// Original: 0x009832C0 (per frame: push the cursor into the history,
    /// update every area, note the press origin, run the area drag and
    /// collect the ids of pressed / held areas into `out` (up to `cap`);
    /// then, while `+0x10 < 1`, the free drag beyond 50 px).
    pub fn frame(&mut self, cursor: [f32; 2], b: MouseButtons, out: &mut Vec<i32>, cap: usize) {
        for i in (1..5).rev() {
            self.history[i] = self.history[i - 1];
        }
        self.history[0] = cursor;
        for i in 0..self.areas.len() {
            let st = self.areas[i].update(cursor[0], cursor[1], b);
            if st == 0 {
                continue;
            }
            if st == AREA_LEFT_PRESS || st == AREA_RIGHT_PRESS {
                self.press_origin = cursor;
            }
            let a = &self.areas[i];
            if a.id == -1 {
                continue;
            }
            if a.state != AREA_LEFT_PRESS {
                let (tx, ty) = a.drag_threshold();
                let axes = a.drag_axes;
                let mut d = self.area_drag;
                self.drag_direction(tx, ty, axes, b, &mut d);
                self.area_drag = d;
            }
            if out.len() < cap {
                out.push(self.areas[i].id);
            }
        }
        if self.field_10 < 1 {
            if b.pressed & BTN_LEFT == 0 && b.held & BTN_LEFT != 0 {
                let dx = self.history[1][0] - self.history[0][0];
                let dy = self.history[1][1] - self.history[0][1];
                if self.free_drag == DRAG_NONE {
                    self.free_drag = if dx > FREE_DRAG_PX {
                        DRAG_LEFT
                    } else if dx < -FREE_DRAG_PX {
                        DRAG_RIGHT
                    } else if dy > FREE_DRAG_PX {
                        DRAG_UP
                    } else if dy < -FREE_DRAG_PX {
                        DRAG_DOWN
                    } else {
                        DRAG_NONE
                    };
                }
            } else {
                self.free_drag = DRAG_NONE;
            }
            self.area_drag = DRAG_NONE;
            self.press_origin = [0.0; 2];
        }
    }
}

/// The four UI works of the menu root (`+0x1C..+0x28`) and its value slots
/// (`+0x68`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiWorks {
    pub works: [bool; 4],
    pub slots: Vec<u32>,
}

/// Which work update `0x009846C0` / `0x00984A00` runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiWorkUpdate {
    /// `+0x1C`: `0x00CB68B0`.
    Work1C,
    /// `+0x20`: `0x00CB6470`.
    Work20,
    /// `+0x24`: `0x00CB5F10`.
    Work24,
    /// `+0x28`: `0x00CB6D30`.
    Work28,
}

impl UiWorks {
    /// Original: 0x00984620 (any work present).
    pub fn any_active(&self) -> bool {
        self.works.iter().any(|&w| w)
    }

    /// Original: 0x00984650 (slot value).
    pub fn slot(&self, n: u8) -> u32 {
        self.slots.get(n as usize).copied().unwrap_or(0)
    }

    /// Original: 0x00984670 (clear a slot).
    pub fn clear_slot(&mut self, n: u8) {
        if let Some(s) = self.slots.get_mut(n as usize) {
            *s = 0;
        }
    }

    /// Original: 0x009846C0 (update the `+0x1C`, `+0x20` and `+0x28` works,
    /// in that order, when present).
    pub fn updates(&self) -> Vec<UiWorkUpdate> {
        [(0, UiWorkUpdate::Work1C), (1, UiWorkUpdate::Work20), (3, UiWorkUpdate::Work28)]
            .into_iter()
            .filter(|&(i, _)| self.works[i])
            .map(|(_, u)| u)
            .collect()
    }

    /// Original: 0x00984A00 (update the `+0x24` work when present).
    pub fn update_24(&self) -> Option<UiWorkUpdate> {
        self.works[2].then_some(UiWorkUpdate::Work24)
    }
}

/// Original: 0x00989190, 0x009891A0, 0x009891B0 (empty UI frame virtuals
/// +0xC / +0x10 / +0x18), 0x0098E6D0, 0x0098E6E0 (empty menu-parts virtuals
/// +8 / +0x14).
pub fn empty_ui_virtual() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: i32) -> HitArea {
        HitArea { id, flags: 1, rect: [0.0, 0.0, 100.0, 40.0], enabled: true, ..Default::default() }
    }

    #[test]
    fn hit_test_edges() {
        let a = area(1);
        assert!(a.hit(0.0, 0.0));
        assert!(!a.hit(100.0, 10.0));
        assert!(!a.hit(10.0, 40.0));
        assert!(HitArea { flags: 0, ..a }.hit(500.0, 500.0));
    }

    #[test]
    fn press_hold_release() {
        let mut a = area(1);
        let press = MouseButtons { pressed: BTN_LEFT, held: BTN_LEFT };
        let hold = MouseButtons { pressed: 0, held: BTN_LEFT };
        assert_eq!(a.update(5.0, 5.0, press), AREA_LEFT_PRESS);
        assert_eq!(a.update(5.0, 5.0, hold), AREA_LEFT_HELD);
        assert_eq!(a.update(500.0, 5.0, hold), AREA_IDLE);
        assert_eq!(a.update(5.0, 5.0, MouseButtons { pressed: BTN_RIGHT, held: BTN_RIGHT }), AREA_RIGHT_PRESS);
        assert_eq!(a.update(5.0, 5.0, MouseButtons::default()), AREA_IDLE);
    }

    #[test]
    fn frame_reports_ids_and_free_drag() {
        let mut m = MouseAreas { areas: vec![area(7), area(-1)], ..Default::default() };
        let mut out = Vec::new();
        m.frame([10.0, 10.0], MouseButtons { pressed: BTN_LEFT, held: BTN_LEFT }, &mut out, 8);
        assert_eq!(out, vec![7]);
        out.clear();
        m.frame([-60.0, 10.0], MouseButtons { pressed: 0, held: BTN_LEFT }, &mut out, 8);
        assert_eq!(m.free_drag, DRAG_LEFT);
        assert_eq!(m.state_of(7), AREA_IDLE);
    }

    #[test]
    fn works_order() {
        let w = UiWorks { works: [true, false, true, true], slots: vec![3, 4] };
        assert!(w.any_active());
        assert_eq!(w.updates(), vec![UiWorkUpdate::Work1C, UiWorkUpdate::Work28]);
        assert_eq!(w.update_24(), Some(UiWorkUpdate::Work24));
        assert_eq!(w.slot(1), 4);
    }
}
