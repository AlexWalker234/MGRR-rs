//! The attribute requests around the call lookup `0x009E5FD0`: a hit's
//! (`0x009EC4B0`) and a cut face's (`0x009F26B0`). Both fill the request's
//! defaults, apply the attribute override, look the entry up, then decide:
//!
//! * no entry: nothing (0);
//! * the entry is "no effect" (kind 2) or its `Radius` (`+0x14`) is above
//!   the request's value (`+0x40`): nothing, but the request counts as
//!   handled (1);
//! * `0x009EC4B0`: a request of call `DAT_0188F5E0` (1) while the latch
//!   `DAT_01B78850` is on is dropped (0);
//! * `0x009F26B0`: a request of call 0 for an object already requested this
//!   frame (list `0x01B7A974`) is dropped (0); otherwise the object joins the
//!   list and the latch turns on for `DAT_0188F5DC` (10) frames, before the
//!   kind / radius test.
//!
//! The stage remap of the call id (table `0x01B7A938` by stage
//! `DAT_01B78858`, and `DAT_0188F5E4` as the latch call) sits behind
//! `0x00A4A2D0`, a 3-byte stub that returns 0 on PC ([`stage_remap_on`]), so
//! it never runs. Not modelled: the queue limit of `0x009EC4B0`
//! (`DAT_01B7A890 < DAT_01B7A88C`), the critical section.

/// `DAT_0188F5DC`: frames the latch stays on.
pub const LATCH_FRAMES: i32 = 10;
/// `DAT_0188F5E0`: the call `0x009EC4B0` drops while the latch is on.
pub const LATCH_CALL: u32 = 1;
/// The attribute a request of a non-player, non-enemy object gets while
/// [`G060_ATTR_OVERRIDE`] is set.
pub const ATTR_OVERRIDE: u32 = 0x13;
/// `DAT_01BEA060` bit of the attribute override.
pub const G060_ATTR_OVERRIDE: u32 = 0x40;

/// The id lookup that would turn on the stage remap of the call ids: a
/// 3-byte stub (`XOR EAX,EAX; RET`), always 0 on PC, so the remap table
/// `0x01B7A938` is never read.
///
/// Original: 0x00A4A2D0
pub const fn stage_remap_on() -> bool {
    false
}

/// The requests' shared state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttrLatch {
    /// `DAT_01B78850 == 1`.
    pub on: bool,
    /// `DAT_01B78854`: frames left.
    pub countdown: i32,
    /// `0x01B7A974`: the objects (`+0x44`) of this frame's call-0 requests.
    pub seen: Vec<i32>,
}

impl AttrLatch {
    /// The system init's part (`0x009E6150`): latch off, countdown 0.
    ///
    /// Original: 0x009E6150 (latch reset)
    pub fn reset(&mut self) {
        self.on = false;
        self.countdown = 0;
    }

    /// The per-frame part of `0x009F2540`: the latch counts down and turns
    /// off at 0; the frame's object list empties.
    ///
    /// Original: 0x009F2540 (latch and list)
    pub fn tick(&mut self) {
        if self.on {
            self.countdown -= 1;
            if self.countdown == 0 {
                self.on = false;
            }
        }
        self.seen.clear();
    }
}

/// The request's target `+0x44` when it has an owner (`+0x20`) and is −1:
/// the player's `+0x4BC` (`0x00A7C800`), if there is a player.
pub fn default_target(target: i32, has_owner: bool, player_4bc: Option<i32>) -> i32 {
    match (target, has_owner, player_4bc) {
        (-1, true, Some(p)) => p,
        _ => target,
    }
}

/// The request's bone matrix `+0x3C` when it has an owner (`+0x20`) and none is
/// set: with a player (`0x00A7C800`), the matrix of bone `+0x24` (16 bits,
/// `0x00A12210`, *inferred*: called on the player) plus 0x10, when it has that
/// bone; otherwise unchanged. Same in `0x009EC4B0` and `0x009F26B0`.
pub fn default_bone<M>(cur: Option<M>, has_owner: bool, has_player: bool, player_bone: impl FnOnce() -> Option<M>) -> Option<M> {
    if cur.is_some() || !has_owner || !has_player {
        return cur;
    }
    player_bone()
}

/// `+0x28` becomes [`ATTR_OVERRIDE`] while `DAT_01BEA060` has bit 0x40 and
/// the target is neither a player (`0x009F9350`) nor an enemy
/// (`0x009F93B0`).
pub fn override_attr(attr: u32, target: i32, g060: u32) -> u32 {
    let class = target as u32 & 0xF_0000;
    if class != 0x1_0000 && class != 0x2_0000 && g060 & G060_ATTR_OVERRIDE != 0 {
        ATTR_OVERRIDE
    } else {
        attr
    }
}

/// What the lookup found (entry `+0xC` kind, `+0x14` radius).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    pub kind: u32,
    pub radius: f32,
}

/// The outcome of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Returns 0: no entry, or dropped by the latch / the frame's list.
    Dropped,
    /// Returns 1 without an effect: kind 2 or below the radius.
    Handled,
    /// The effect starts (`0x009E5D90` sets the request up).
    Spawn,
}

/// `value` None: the caller's `+0x40` is not traced; the radius test is
/// skipped.
fn below_radius(f: Found, value: Option<f32>) -> bool {
    value.is_some_and(|v| f.radius != 0.0 && v < f.radius)
}

/// The decision of `0x009EC4B0` after the lookup.
///
/// Original: 0x009EC4B0
pub fn hit_request(latch: &AttrLatch, call: u32, found: Option<Found>, value: Option<f32>) -> Outcome {
    let Some(f) = found else { return Outcome::Dropped };
    if f.kind == 2 || below_radius(f, value) {
        return Outcome::Handled;
    }
    // `stage_remap_on()` is false: the latch call stays `DAT_0188F5E0`.
    if call == LATCH_CALL && latch.on {
        return Outcome::Dropped;
    }
    Outcome::Spawn
}

/// The decision of `0x009F26B0` after the lookup.
///
/// Original: 0x009F26B0
pub fn cut_face_request(latch: &mut AttrLatch, call: u32, target: i32, found: Option<Found>, value: Option<f32>) -> Outcome {
    let Some(f) = found else { return Outcome::Dropped };
    if call == 0 {
        if latch.seen.contains(&target) {
            return Outcome::Dropped;
        }
        latch.seen.push(target);
        latch.countdown = LATCH_FRAMES;
        latch.on = true;
    }
    if f.kind == 2 || below_radius(f, value) {
        return Outcome::Handled;
    }
    Outcome::Spawn
}

#[cfg(test)]
mod tests {
    use super::*;

    const FX: Option<Found> = Some(Found { kind: 0, radius: 0.0 });

    #[test]
    fn defaults_and_override() {
        assert!(!stage_remap_on());
        assert_eq!(default_target(-1, true, Some(0x10010)), 0x10010);
        assert_eq!(default_target(-1, false, Some(0x10010)), -1);
        assert_eq!(default_target(0x20142, true, Some(0x10010)), 0x20142);
        assert_eq!(default_bone(None, true, true, || Some(3)), Some(3));
        assert_eq!(default_bone(Some(1), true, true, || Some(3)), Some(1));
        assert_eq!(default_bone::<i32>(None, false, true, || Some(3)), None);
        assert_eq!(default_bone::<i32>(None, true, false, || Some(3)), None);
        assert_eq!(override_attr(5, 0xF0001, 0x40), ATTR_OVERRIDE);
        assert_eq!(override_attr(5, 0x20142, 0x40), 5);
        assert_eq!(override_attr(5, 0xF0001, 0), 5);
    }

    #[test]
    fn latch_drops_call_1_for_ten_frames() {
        let mut l = AttrLatch::default();
        assert_eq!(cut_face_request(&mut l, 0, 0x20142, FX, None), Outcome::Spawn);
        // The same object again this frame: dropped.
        assert_eq!(cut_face_request(&mut l, 0, 0x20142, FX, None), Outcome::Dropped);
        assert_eq!(hit_request(&l, LATCH_CALL, FX, None), Outcome::Dropped);
        assert_eq!(hit_request(&l, 2, FX, None), Outcome::Spawn);
        for _ in 0..9 {
            l.tick();
            assert!(l.on);
        }
        assert!(l.seen.is_empty());
        l.tick();
        assert!(!l.on);
        assert_eq!(hit_request(&l, LATCH_CALL, FX, None), Outcome::Spawn);
    }

    #[test]
    fn kind_and_radius() {
        let mut l = AttrLatch::default();
        assert_eq!(hit_request(&l, 3, None, None), Outcome::Dropped);
        assert_eq!(hit_request(&l, 3, Some(Found { kind: 2, radius: 0.0 }), None), Outcome::Handled);
        let r = Some(Found { kind: 0, radius: 2.0 });
        assert_eq!(hit_request(&l, 3, r, Some(1.0)), Outcome::Handled);
        assert_eq!(hit_request(&l, 3, r, Some(2.0)), Outcome::Spawn);
        // Call 0x100 (cut faces) has no list; kind 2 still counts as handled.
        assert_eq!(cut_face_request(&mut l, 0x100, 7, Some(Found { kind: 2, radius: 0.0 }), None), Outcome::Handled);
        assert!(!l.on);
    }
}
