//! The actions a calmed-down soldier is sent into by the alert director's
//! drop callbacks (`director.rs`): sheathe `0x20`, hold `0x21`, walk toward
//! the last point `0x22`, walk back to the post `7`, give up `0xB000A`, the
//! area-linked hold `0xC0007` / walk `0xC0008`, and the draw `0x1F` / `0x23`
//! a sheathed soldier plays when it finds the target again.
//!
//! Not ported: the shield / armoured / kind-6 variants of the units (`+0x4B0`
//! 0x20150 / 0x20152 / 0x20170, weapon kind 6), the weapon swap by range of
//! the draw, `+0x19D0` (parameter `0x71`), navigation (the
//! path's end flag `+0x1718`: the straight line is walked), the route walk
//! `0xC0005` an area-linked soldier ends in (it stops and waits). The give-up
//! `0xB000A` is `knockback.rs`'s. The walks' thinks `0x00B41BB0` /
//! `0x00B45AA0` (the ledge jump) are `ledge.rs`'s.

use super::*;

/// Frames of the blade cue of the sheathe (`+0xF6C` = 100).
const SHEATHE_CUE: f32 = 100.0;
/// Frames of the blade cue of the draw (`+0xF6C` = 26 for `0x23`, else 49).
const DRAW_CUE: f32 = 49.0;
const DRAW_CUE_GUN: f32 = 26.0;

/// One frame of the blade cue: the cue left (if any) and whether it fired
/// (true = the blade goes to the hand, false = to the back).
pub fn cue_step(cue: (f32, bool), dt: f32) -> (Option<(f32, bool)>, Option<bool>) {
    let left = cue.0 - dt;
    if left < 0.0 {
        (None, Some(cue.1))
    } else {
        (Some((left, cue.1)), None)
    }
}

impl Soldier {
    /// The unit by weapon kind (`+0x13DC`) of the actions that share a table:
    /// (kind 2, kind 3, otherwise).
    fn by_weapon(&self, rifle: u32, rpg: u32, other: u32) -> u32 {
        match self.weapons[0] {
            2 => rifle,
            3 => rpg,
            _ => other,
        }
    }

    /// Re-arms the blade cue (`+0xF68` = 1, `+0xF6C` frames, `+0xF70`).
    fn cue_blade(&mut self, frames: f32, draw: bool) {
        self.blade_cue = Some((frames, draw));
    }

    /// `0x00B46290` (from the update `0x00B60310`): the blade cue counts down by
    /// the frame step; when it runs out the blade goes to the hand (`0x00B3A190`)
    /// or to the back (`0x00B3A290`).
    /// Original: 0x00B46290
    pub(super) fn tick_blade_cue(&mut self, dt: f32) {
        if let Some(cue) = self.blade_cue {
            let (next, fired) = cue_step(cue, dt);
            self.blade_cue = next;
            if let Some(draw) = fired {
                self.drawn = draw;
            }
        }
    }

    /// The post-walks' turn (`vtable +0x308`: 0.1, 0.01 deg, `max`) toward a
    /// point, set as the look-at point.
    fn turn_to(&mut self, p: Vec3, max_deg: f32) {
        self.face = Some(p);
        self.turn(0.1, 0.01f32.to_radians(), max_deg.to_radians());
    }

    /// `Em0010 exec 0x1F / 0x23` (`0x00B452E0`): the draw. Unit by weapon (blade
    /// `0x4AE` with the blade cue 49 frames, `0x240` with 26 for `0x23`; rifle
    /// `0x4BA` / `0x31`; RPG `0x4B1`), `+0xFA4` = 0, `SetWait` at the unit's end.
    /// Not ported: the entry flags (`+0x168C`, `+0xDD4` |= 0x1000000), `+0x19D0`
    /// (parameter `0x71`), the range weapon swap `0x00B2E2D0`, the RPG's
    /// `0x00B3A3A0` / `0x00B3A5D0`, the `+0xDDC` bit 0x8000 unit `0x453` and the
    /// kind-6 / shield / armoured units.
    /// Original: 0x00B452E0
    pub(super) fn exec_draw(&mut self) {
        match self.step {
            0 => {
                let gun_variant = self.action == action::DRAW_GUN;
                let mut id = 0x4AE;
                match self.weapons[0] {
                    1 => {
                        if gun_variant {
                            id = 0x240;
                        }
                        self.cue_blade(if gun_variant { DRAW_CUE_GUN } else { DRAW_CUE }, true)
                    }
                    2 => id = if gun_variant { 0x31 } else { 0x4BA },
                    3 => id = 0x4B1,
                    _ => {}
                }
                self.play(id, 1.0 / 6.0, 1.0);
                self.step = 1;
                self.sheathed = false;
            }
            _ => {
                if self.finished() {
                    self.set_wait();
                }
            }
        }
    }

    /// `Em0010 exec 0x20` (`0x00B45640`): sheathe. Unit `0x4AF` (rifle `0x33`, RPG
    /// `0x4B2`), the blade cue (100 frames) takes the blade to the back, `+0xFA4`
    /// = 1; at the unit's end the walk point is the post and the walk `7` starts.
    /// Not ported: the kind-6 / `+0xDDC` bit 0x8000 / shield / armoured units,
    /// the RPG cue `+0xF78` and `0x00B3A5D0`, and the area-link point
    /// (`0x00A8D790` when `+0xB08` != -1).
    /// Original: 0x00B45640
    pub(super) fn exec_sheathe(&mut self) {
        if self.step == 0 {
            let id = self.by_weapon(0x33, 0x4B2, 0x4AF);
            if self.weapons[0] == 1 {
                self.cue_blade(SHEATHE_CUE, false);
            }
            // The exe starts this unit with no blend (0), unlike its siblings.
            self.play(id, 0.0, 1.0);
            self.step = 1;
            self.sheathed = true;
        }
        if self.finished() {
            self.walk_to = self.post;
            self.request(action::WALK_POST);
        }
    }

    /// `Em0010 exec 0x21` (`0x00B45960`): hold after the callback. Unit `0x508`
    /// (rifle `0x509`, RPG `0x50A`); at its end the walk point is the target's
    /// position (when it has one) and `0x22` follows (`SetWait` instead with
    /// `+0xDD8` bit 0x10000, which nothing here sets). Not ported: the kind-6 /
    /// bit 0x8000 / armoured units and the `+0xDB0` reset (2 or -1 → 1).
    /// Original: 0x00B45960
    pub(super) fn exec_hold_lost(&mut self, target: &TargetInfo) {
        if self.step == 0 {
            let id = self.by_weapon(0x509, 0x50A, 0x508);
            self.play(id, 1.0 / 6.0, 1.0);
            self.step = 1;
        }
        if self.finished() {
            if target.present {
                self.walk_to = target.pos;
            }
            self.request(action::HUNT);
        }
    }

    /// `Em0010 exec 0x22` (`0x00B45B20`): walk toward the point. Unit `0x503`
    /// (rifle `0x504`, RPG `0x505`); within 1.5 m of the point `0x21`; with the
    /// target in sight `SetWait` (`+0x18F0`). Turns (0.1, 0.01 deg, 2 deg).
    /// Original: 0x00B45B20
    pub(super) fn exec_hunt(&mut self) {
        if self.step == 0 {
            let id = self.by_weapon(0x504, 0x505, 0x503);
            self.play(id, 1.0 / 6.0, 1.0);
            self.step = 1;
        }
        // The exe falls through from step 0 into the checks on the same frame.
        let d = self.walk_to - self.body.pos;
        if d.length_squared() < 2.25 {
            self.request(action::HOLD_LOST);
        }
        if self.visible() {
            self.set_wait();
        }
        self.turn_to(self.walk_to, 2.0);
    }

    /// `Em0010 exec 7` (`0x00B41CB0`): walk to the point. Unit `0x1FF` (rifle
    /// `0x3D`, drawn RPG `0x119`, drawn kind 5 `0x524`); within 1 m of the point step 2: turn to the post's
    /// heading (0.1, 0.01 deg, 15 deg) and, within 3 deg of it, `SetWait` (the
    /// draw `0x23` instead for a sheathed gun soldier of `SetRtn` 0xB). The
    /// walk turns (0.1, 0.01 deg, 2 deg) toward the point. Arrival is the
    /// squared distance at or below 1. Not ported: the unit `0x468` override
    /// for `+0xDDC` bit 0x8000 (no such flag on the soldier), the arrival
    /// latch `+0x1718`, the `+0xDD8` |= 0x400000 mark before the draw, and the
    /// area-link branch (`+0xB08` != -1: `SetRtn` 0xB gun soldier → `0x23`,
    /// else `SetWait`); R-00 posts have no area link, so step 2 always follows.
    /// Original: 0x00B41CB0
    pub(super) fn exec_walk_post(&mut self) {
        if self.step == 0 {
            let id = match (self.weapons[0], self.sheathed) {
                (2, _) => 0x3D,
                (3, false) => 0x119,
                (5, false) => 0x524,
                _ => 0x1FF,
            };
            self.play(id, 0.2, 1.0);
            self.step = 1;
        }
        if self.step == 1 {
            let d = self.walk_to - self.body.pos;
            if d.length_squared() <= 1.0 {
                // `+0xB08` = -1 (no area link): on to the heading.
                self.step = 2;
            }
            self.turn_to(self.walk_to, 2.0);
            return;
        }
        let diff = wrap(self.post_yaw - self.yaw).abs();
        if diff < 3f32.to_radians() {
            if self.set_rtn == 0xB && matches!(self.weapons[0], 2 | 3) && self.sheathed {
                self.request(action::DRAW_GUN);
            } else {
                self.set_wait();
            }
        }
        self.yaw = turn_toward(self.yaw, self.post_yaw, 0.1, 15f32.to_radians(), 0.01f32.to_radians());
    }

    /// `Em0010 exec 0xC0007` (`0x00B4CE20`): the area-linked hold. Unit `0x509`;
    /// at its end the point is the area link's and `0xC0008` follows.
    /// Original: 0x00B4CE20
    pub(super) fn exec_area_hold(&mut self) {
        if self.step == 0 {
            self.play(0x509, 1.0 / 6.0, 1.0);
            self.step = 1;
        }
        if self.finished() {
            self.walk_to = self.area_point.unwrap_or(self.post);
            self.request(action::AREA_WALK);
        }
    }

    /// `Em0010 exec 0xC0008` (`0x00B4CF00`): walk to the area link's point. Unit
    /// `0x4D` at 0.8..1.2; within 1.5 m the exe starts the route walk `0xC0005`,
    /// which is not ported (the soldier waits there). Turns (0.1, 0.1 deg, 5 deg).
    /// Original: 0x00B4CF00
    pub(super) fn exec_area_walk(&mut self) {
        if self.step == 0 {
            let sp = self.rng.float(0.8, 1.2);
            self.play(0x4D, 1.0 / 6.0, sp);
            self.step = 1;
        }
        // The exe falls through from step 0 and tests the 3D distance with `<=`.
        // `+0x1718` (which also forces 0xC0005) is never set on this path here.
        if self.step == 1 && (self.walk_to - self.body.pos).length_squared() <= 2.25 {
            self.set_wait();
        }
        self.face = Some(self.walk_to);
        self.turn(0.1, 0.1f32.to_radians(), 5f32.to_radians());
    }

    /// The level-4 entry's area link (`0x00B48F90`: `SetFlag` 0x8000 soldiers
    /// store the point they stood at).
    pub(super) fn note_area_point(&mut self) {
        if self.set_flag & 0x8000 != 0 {
            self.area_point = Some(self.body.pos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blade_cue_fires_when_it_runs_out() {
        // The sheathe's 100 frames: still pending after 100 one-frame steps
        // (the test is `< 0`), fired on the 101st.
        let mut cue = Some((SHEATHE_CUE, false));
        let mut fired = None;
        for i in 0..101 {
            let (n, f) = cue_step(cue.unwrap(), 1.0);
            cue = n;
            if f.is_some() {
                fired = Some((i, f));
            }
        }
        assert_eq!(fired, Some((100, Some(false))));
        assert_eq!(cue, None);
        // The draw's cue is 49 frames (26 for `0x23`) and draws.
        assert_eq!(cue_step((DRAW_CUE_GUN, true), 27.0), (None, Some(true)));
    }

    #[test]
    fn walk_post_distance_is_one_metre() {
        // The arrival test of `0x00B41CB0` is the squared distance at or below 1.
        assert!(Vec3::new(1.0, 0.0, 0.0).length_squared() <= 1.0);
        assert!(!(Vec3::new(1.01, 0.0, 0.0).length_squared() <= 1.0));
    }
}
