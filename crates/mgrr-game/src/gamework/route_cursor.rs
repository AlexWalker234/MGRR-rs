//! A cursor walking a set route (`0x00C9DA40`..`0x00CA3140`): the point
//! lists set pieces and enemies patrol along.
//!
//! The route record: `+8` point count, `+0xC` the points (16 bytes each:
//! xyz, `u16` flags at `+0xC`, `u16` flags2 at `+0xE`), `+0x10` / `+0x14` /
//! `+0x18` the entity the route is attached to (resolved by the caller into
//! [`Route::attach`]).
//!
//! The cursor (seven words): `[0]` route, `[1]` current index, `[2]`
//! reverse, `[3..5]` a target point between two route points, `[6]` the
//! target is set.

use bevy::math::{Mat4, Vec3};
use std::sync::Arc;

/// One route point (16 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RoutePoint {
    pub pos: Vec3,
    /// `+0xC`: bit 2 (0x4) keeps the point in world space when the route is attached.
    pub flags: u16,
    /// `+0xE`: per-leg flags, read by [`RouteCursor::leg_flag`].
    pub flags2: u16,
}

/// A route's points and the transform of the entity it is attached to.
#[derive(Clone, Debug, Default)]
pub struct Route {
    pub points: Vec<RoutePoint>,
    /// The attached entity's matrix (`+0x10` rotation rows, `+0x40`
    /// translation), when the entity at `+0x10` / `+0x14` / `+0x18`
    /// resolves. The entity lookup (`0x00A81330` / `0x00A18D70` /
    /// `0x00A12210`) is the caller's.
    pub attach: Option<Mat4>,
}

impl Route {
    fn count(&self) -> u32 {
        self.points.len() as u32
    }

    /// A point in world space: moved by the attached entity's matrix unless
    /// its flags bit 2 is set.
    ///
    /// Original: 0x00CA01F0 (the entity lookup is the caller's: see [`Route::attach`])
    pub fn world_point(&self, idx: u32) -> Vec3 {
        let p = self.points[idx as usize];
        match self.attach {
            Some(m) if p.flags & 0x4 == 0 => m.transform_point3(p.pos),
            _ => p.pos,
        }
    }

    /// The index of the point nearest `pos` (squared distance; the first of
    /// equal points wins), `u32::MAX` when the route has no points.
    ///
    /// Original: 0x00CA02E0
    pub fn nearest(&self, pos: Vec3) -> u32 {
        let mut best_d = -1.0f32;
        let mut best = u32::MAX;
        for i in 0..self.count() {
            let d = self.world_point(i).distance_squared(pos);
            if !(best_d <= d && best_d >= 0.0) {
                best = i;
                best_d = d;
            }
        }
        best
    }
}

/// The closest point to `p` on the segment `a`..`b` (parameter clamped to
/// 0..1). Mirrors the shared helper `0x00D909F0` the exe calls here.
fn segment_closest(p: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= 0.0 {
        return a;
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    a + ab * t
}

/// The cursor (seven words).
#[derive(Clone, Debug, Default)]
pub struct RouteCursor {
    pub route: Option<Arc<Route>>,
    pub idx: u32,
    pub reverse: bool,
    pub target: Vec3,
    pub has_target: bool,
}

impl RouteCursor {
    /// Starts on `route` at point 0, forward, with no target.
    ///
    /// Original: 0x00C9DA40
    pub fn new(route: Option<Arc<Route>>) -> Self {
        Self { route, idx: 0, reverse: false, target: Vec3::ZERO, has_target: false }
    }

    fn count(&self) -> u32 {
        // DEVIATION: the exe reads the count through the route pointer
        // without a null check (a crash); the port reads 0.
        self.route.as_ref().map_or(0, |r| r.count())
    }

    /// Steps to the next point (wrapping at either end) and drops the target.
    ///
    /// Original: 0x00C9DA70
    pub fn advance(&mut self) {
        if self.reverse {
            if self.idx == 0 {
                self.idx = self.count();
            }
            self.idx = self.idx.wrapping_sub(1);
        } else {
            self.idx = self.idx.wrapping_add(1);
            if self.idx >= self.count() {
                self.idx = 0;
            }
        }
        self.has_target = false;
    }

    /// Bit `bit` of the current point's `+0xC` flags (false with no route;
    /// logs `0x016B1B50` when the index is past the end).
    ///
    /// Original: 0x00C9DB20
    pub fn point_flag(&self, bit: u8) -> bool {
        let Some(r) = &self.route else { return false };
        match r.points.get(self.idx as usize) {
            Some(p) => (1u32 << (bit & 31)) & p.flags as u32 != 0,
            None => {
                bevy::log::debug!("route cursor: index {} past the end", self.idx);
                false
            }
        }
    }

    /// Bit `bit` of the `+0xE` flags of the leg being walked: the current
    /// point going forward, the one before it (wrapping) in reverse.
    ///
    /// Original: 0x00C9DB60
    pub fn leg_flag(&self, bit: u8) -> bool {
        // DEVIATION: in reverse the exe reads the count through the route
        // pointer without a null check; the port returns false.
        let Some(r) = &self.route else { return false };
        let count = r.count();
        if self.idx >= count {
            bevy::log::debug!("route cursor: index {} past the end", self.idx);
            if !self.reverse {
                return false;
            }
        }
        let p = if self.reverse {
            let j = if self.idx == 0 { count } else { self.idx }.wrapping_sub(1);
            if j >= count {
                bevy::log::debug!("route cursor: index {} past the end", j);
                return false;
            }
            r.points[j as usize]
        } else {
            r.points[self.idx as usize]
        };
        (1u32 << (bit & 31)) & p.flags2 as u32 != 0
    }

    /// The current point in world space (zero, after a log, when the index
    /// is past the end).
    ///
    /// Original: 0x00CA03B0
    pub fn current_point(&self) -> Vec3 {
        match &self.route {
            Some(r) if self.idx < r.count() => r.world_point(self.idx),
            _ => {
                bevy::log::debug!("route cursor: index {} past the end", self.idx);
                Vec3::ZERO
            }
        }
    }

    /// Puts the cursor on the route near `pos`: the nearest point, or the
    /// closest spot on the leg to its nearer neighbour (set as the target,
    /// with the index on the leg's start in the walking direction).
    ///
    /// Original: 0x00CA3140
    pub fn snap_to(&mut self, pos: Vec3, looped: bool) {
        // DEVIATION: the exe indexes the route without checking it has
        // points (or a route at all); the port returns early.
        let Some(r) = self.route.clone() else { return };
        let count = r.count();
        if count == 0 {
            return;
        }
        let nearest = r.nearest(pos);
        let p0 = r.world_point(nearest);
        if count == 1 {
            self.idx = nearest;
            return;
        }
        let mut next = nearest + 1;
        if next >= count && looped {
            next = 0;
        }
        let dn = if next < count { r.world_point(next).distance_squared(pos) } else { -1.0 };
        let prev = if nearest == 0 && looped { count } else { nearest }.wrapping_sub(1);
        let mut other = next;
        if prev < count {
            let dp = r.world_point(prev).distance_squared(pos);
            if !(dn <= dp && dn >= 0.0) {
                other = prev;
            }
        }
        if other >= count {
            self.idx = nearest;
            return;
        }
        let q = segment_closest(pos, r.world_point(other), p0);
        if q.distance_squared(p0) < 0.010000001 {
            self.idx = nearest;
            return;
        }
        self.target = q;
        self.has_target = true;
        let last = count - 1;
        if (other == last && nearest == 0) || (nearest == last && other == 0) {
            self.idx = if self.reverse { 0 } else { last };
        } else if self.reverse {
            self.idx = nearest.max(other);
        } else {
            self.idx = nearest.min(other);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(n: usize) -> Arc<Route> {
        Arc::new(Route {
            points: (0..n)
                .map(|i| RoutePoint {
                    pos: Vec3::new(i as f32 * 10.0, 0.0, 0.0),
                    flags: 1 << i,
                    flags2: 1 << (i + 4),
                })
                .collect(),
            attach: None,
        })
    }

    #[test]
    fn advance_wraps_both_ways() {
        let mut c = RouteCursor::new(Some(line(3)));
        c.advance();
        c.advance();
        assert_eq!(c.idx, 2);
        c.advance();
        assert_eq!(c.idx, 0);
        c.reverse = true;
        c.advance();
        assert_eq!(c.idx, 2);
    }

    #[test]
    fn flags_follow_direction() {
        let mut c = RouteCursor::new(Some(line(3)));
        c.idx = 1;
        assert!(c.point_flag(1));
        assert!(c.leg_flag(5));
        c.reverse = true;
        assert!(c.leg_flag(4));
        c.idx = 0;
        assert!(c.leg_flag(6));
        c.idx = 9;
        assert!(!c.point_flag(0));
    }

    #[test]
    fn nearest_and_attach() {
        let mut r = (*line(3)).clone();
        assert_eq!(r.nearest(Vec3::new(14.0, 0.0, 0.0)), 1);
        r.attach = Some(Mat4::from_translation(Vec3::Y));
        assert_eq!(r.world_point(0), Vec3::Y);
        r.points[0].flags |= 4;
        assert_eq!(r.world_point(0), Vec3::ZERO);
        assert_eq!(Route::default().nearest(Vec3::ZERO), u32::MAX);
    }

    #[test]
    fn snap_targets_the_leg() {
        let mut c = RouteCursor::new(Some(line(3)));
        c.snap_to(Vec3::new(14.0, 1.0, 0.0), false);
        assert!(c.has_target);
        assert_eq!(c.idx, 1);
        assert!((c.target - Vec3::new(14.0, 0.0, 0.0)).length() < 1e-4);
        c.reverse = true;
        c.snap_to(Vec3::new(6.0, 0.0, 0.0), false);
        assert_eq!(c.idx, 1);
        let mut c = RouteCursor::new(Some(line(3)));
        c.snap_to(Vec3::new(20.0, 0.0, 0.0), true);
        assert!(!c.has_target);
        assert_eq!(c.idx, 2);
    }
}
