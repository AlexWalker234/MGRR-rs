//! The free-run analyzer (`FreeRunActivity`): the casts the free-run mode
//! makes every frame to see what is ahead of Raiden, and the parkour kind
//! the states ask for.
//!
//! From the exe: `Pl0000` +0x54 (`0x00BBDEC0`) calls `0x00B95B30` every
//! frame; while the action is free-run (`0x47`) it fills the analyzer's query
//! (the activity is `Pl0000 +0x4250`: position `+0x40`, Raiden's axes, the
//! proxy's radius `+0xFC` 0.35 and keep distance 0.02, half the radius) and
//! runs `0x00D89720`. That clears the 30 records (`0x00D83610`, 0x70 bytes
//! each at `+0x18` → `Pl0000 +0x4268`) and runs the analyses in order:
//! the wall ahead (`0x00D85250`, record 12), the ledge edge (`0x00D87F90`,
//! `+0x0` / `+0x4`), the drop past it (`0x00D87200`), the cliffs
//! (`0x00D883A0`), the obstacles (`0x00D89130` with `0x00D87330`: records
//! 5, 6, 8, 9, 10), sliding (`0x00D85E10`), the dive roll (`0x00D85B80`),
//! the high obstacles (`0x00D85790` / `0x00D859E0`). The constants are
//! `pl0010_constant.bxm`'s `<freerun>` (`0x00D83770`).
//!
//! `0x00B8B610` turns the records into a parkour kind (with the stick past
//! `kLowerLimitOfWalk` and the ninja-run button) and `0x00BB8AE0` requests
//! its state.
//!
//! Ported: the wall ahead, the obstacles and the kind's priority. Heights
//! are rounded to centimetres like the exe (`0x00DDB510(x, −2)`).
//!
//! The casts are the engine's (`0x00A86290` → `RayCastSingleHitWork` /
//! `RayCastMultiHitWork` → `hkpWorld::castRay` with Havok's stock closest /
//! all-hits collectors, no normal test): `CollisionWorld::raycast_havok`
//! (mesh triangles both sides, convex shapes only entered).
//!
//! Ported: the wall ahead, the ledge edge, the drop past it, the cliffs (gap
//! jumps, uneven / high ledges, cat leaps), the obstacles, sliding and the
//! dive roll (surfaces with the `hkAttr` `FlagValue` bits `0x20000` /
//! `0x40000`; in R-00 only pa15's `ra1b` hull and `bh0016`) and the
//! high-obstacle avoid analyses (`0x00D85790` / `0x00D859E0`: bodies with
//! `0x800` ahead, `0x2000000` underfoot). DEVIATION: the record's `+0x28` (a collidable flag 0x40) and the `+0xE10`
//! distance limit (`Pl0000 +0x26C0`, not traced) are not read.

use crate::collision::{CollisionWorld, Hit};
use bevy::prelude::*;

use super::motion::Constants;

/// The character proxy's radius (`+0xFC`, `0x00C02B20`) and keep distance
/// (`hkpCharacterProxyCinfo::m_keepDistance` 0.02, `0x008E8420`).
pub const RADIUS: f32 = 0.35;
pub const KEEP_DISTANCE: f32 = 0.02;
/// `0x008E0E30`: the radius × 0.5.
pub const HALF_RADIUS: f32 = RADIUS * 0.5;

/// An obstacle record (`0x00D87330`'s output).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Obstacle {
    /// `+0x4`.
    pub valid: bool,
    /// `+0x8`: horizontal distance to the foot of its face.
    pub dist: f32,
    /// `+0xC` / `+0x10`: its height above that foot.
    pub height: f32,
    /// `+0x14`: its thickness along the run (0 when not measured).
    pub thickness: f32,
    /// `+0x18` / `+0x1C`: the ground a hop past its face is still within
    /// the record's height range.
    pub far_high: bool,
    pub far_height: f32,
    /// `+0x20`: an avoid surface is ahead (any distance).
    pub later: bool,
    /// `+0x2C`: set by the underfoot avoid probe (`0x00D859E0`).
    pub avoid: bool,
}

/// The wall-ahead record 12 (`0x00D85250`, `+0x540`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WallAhead {
    /// `+0x544`.
    pub valid: bool,
    /// `+0x548`: horizontal distance.
    pub dist: f32,
    /// `+0x54C` / `+0x550`: its top above the feet (`kUpMxLength` when it
    /// goes on above that).
    pub height: f32,
    pub height_signed: f32,
    /// `+0x558` / `+0x554`: its top was found and it is at least
    /// `kThicknessOfWallHop` thick.
    pub thick: bool,
    pub thickness: f32,
}

/// A gap-jump / ledge record (`0x00D883A0`): records 0 (long cliff),
/// 1 (short cliff), 2 (the short cliff's second hop), 4 (uneven), 13 (cat
/// leap).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cliff {
    /// `+0x4`.
    pub valid: bool,
    /// `+0x8`: the landing's horizontal distance (+ the half thickness).
    pub dist: f32,
    /// `+0xC` / `+0x10`: the landing's height difference (negative below).
    pub height: f32,
    pub signed: f32,
    /// `+0x14`: the far side's thickness.
    pub thickness: f32,
    /// `+0x18` / `+0x1C` (record 4): the ground a hop on is still high.
    pub far_high: bool,
    pub far_height: f32,
    /// `+0x20`: found but the edge is too far.
    pub later: bool,
    /// `+0x24`: the short-cliff range.
    pub in_range: bool,
}

/// A surface-attribute record: sliding (record 14, `+0x620`) and the dive
/// roll (record 15, `+0x690`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SurfaceProbe {
    /// `+0x4`: within reach.
    pub valid: bool,
    /// `+0x8`: horizontal distance to the hit.
    pub dist: f32,
    /// `+0x20`: such a surface is ahead with nothing between (any distance).
    pub seen: bool,
}

/// `FlagValue` bits the probes test.
pub mod attr {
    pub const SLIDING: u32 = 0x20000;
    pub const DIVE_ROLL: u32 = 0x40000;
    /// `0x00D85790`: a high obstacle to run over.
    pub const AVOID: u32 = 0x800;
    /// `0x00D859E0`: the surface underfoot asks for the avoid move.
    pub const WALL_AVOID: u32 = 0x2000000;
    /// `0x00D87970`: a body that forces the long cliff jump.
    pub const LONG_CLIFF: u32 = 0x800000;
}

/// One frame's analysis.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Analysis {
    /// `+0x0` / `+0x4` (`0x00D87F90`): the signed horizontal distance to the
    /// ledge edge ahead.
    pub edge: Option<f32>,
    /// `+0x8` / `+0xC` (`0x00D87200`): the drop below the ground past it.
    pub drop: Option<f32>,
    pub long_cliff: Cliff,
    pub short_cliff: Cliff,
    pub second_cliff: Cliff,
    pub uneven: Cliff,
    pub cat_leap: Cliff,
    pub wall: WallAhead,
    /// Records 5, 6, 8, 9: low, middle, middle cat leap, high obstacle.
    pub low: Obstacle,
    pub middle: Obstacle,
    pub middle_cat: Obstacle,
    pub high: Obstacle,
    /// Record 10 (`+0x464` / `+0x46C`): the anyway-high jump's height.
    pub anyway_high: Option<f32>,
    /// Records 14 / 15 (`0x00D85E10` / `0x00D85B80`).
    pub sliding: SurfaceProbe,
    pub dive_roll: SurfaceProbe,
    /// The activity's `+0x10` (`0x00D85E10`): nothing at half the radius up
    /// within radius + 1 m + keep ahead and behind (nor on the diagonals
    /// down to the keep distance at the feet). The Sliding state plays its
    /// end on it.
    pub slide_room: bool,
}

/// `0x00B8B610`'s kinds (the values `0x00BB8AE0` maps to states).
pub mod kind {
    pub const NONE: u32 = 0;
    /// LowOverJump (state `0x15`).
    pub const LOW_OVER_JUMP: u32 = 1;
    /// MiddleOverJump (`0x17`).
    pub const MIDDLE_OVER_JUMP: u32 = 2;
    /// MiddleWallPop (`0x18`).
    pub const MIDDLE_WALL_POP: u32 = 3;
    /// MiddleCatLeap (`0x16`).
    pub const MIDDLE_CAT_LEAP: u32 = 4;
    /// HighOverJump (`0x10`).
    pub const HIGH_OVER_JUMP: u32 = 5;
    /// AnywayHighJump (`4`).
    pub const ANYWAY_HIGH_JUMP: u32 = 6;
    /// Sliding (`0x26`).
    pub const SLIDING: u32 = 0x10;
    /// DiveRoll (`0xC`).
    pub const DIVE_ROLL: u32 = 0x11;
    /// LongCliffOverJump (`0x14`).
    pub const LONG_CLIFF: u32 = 8;
    /// ShortCliffOverJump (`0x25`).
    pub const SHORT_CLIFF: u32 = 9;
    /// UnevenCliffOverJump (`0x2B`).
    pub const UNEVEN_CLIFF: u32 = 0xB;
    /// CatLeap (`9`).
    pub const CAT_LEAP: u32 = 0xD;
}

/// `0x00D82FF0`'s default of the constant `+0x18` (no `<freerun>` key): the
/// edge's reach for a long cliff.
pub const LONG_CLIFF_EDGE: f32 = 1.0;

/// `0x00DDB510(x, −2)`: `((int)(x · 1000) + 5) / 10 · 0.01`.
pub fn round_cm(x: f32) -> f32 {
    let i = (x * 1000.0) as i32;
    ((i + 5) / 10) as f32 * 0.01
}

/// The query: Raiden's feet and facing.
pub struct Query<'a> {
    pub world: &'a CollisionWorld,
    pub k: &'a Constants,
    pub pos: Vec3,
    pub fwd: Vec3,
}

impl Query<'_> {
    fn c(&self, key: &str, default: f32) -> f32 {
        self.k.freerun(key, default)
    }

    fn ray(&self, from: Vec3, to: Vec3) -> Option<Hit> {
        let d = to - from;
        let len = d.length();
        if len < 1e-6 {
            return None;
        }
        self.world.raycast_havok(from, d / len, len)
    }

    fn ray_all(&self, from: Vec3, dir: Vec3, len: f32) -> Vec<Hit> {
        self.world.raycast_havok_all(from, dir, len)
    }

    fn body(&self, h: &Hit) -> Option<u32> {
        self.world.tris.get(h.tri as usize).map(|t| t.body)
    }

    /// `0x00A8A0A0`: the thickness of `body` along `fwd` from its face's
    /// hit `w`: a ray from just inside out to the next surface (at most
    /// `len` on), then back toward `w` until it meets `body` again — the
    /// distance from `w` to that point; other surfaces met on the way back
    /// are stepped over (8 at most).
    fn thickness(&self, w: Vec3, body: u32, len: f32) -> Option<f32> {
        let dir = self.fwd;
        let mut s = w + dir * 0.01;
        let mut e = s + dir * len;
        let mut rest = len;
        for _ in 0..8 {
            let mut found = None;
            let mut back_from = e;
            if let Some(h1) = self.ray(s, e) {
                back_from = h1.point - dir * 0.01;
                found = Some(h1.point);
                rest -= horizontal(h1.point, w);
                if rest <= 0.0 {
                    return None;
                }
            }
            let mut from = back_from;
            let mut to = w;
            for _ in 0..8 {
                let Some(h2) = self.ray(from, to) else { break };
                if self.body(&h2) == Some(body) {
                    return Some(horizontal(w, h2.point));
                }
                from = h2.point - dir * 0.01;
                to = from - dir * len;
                if (from - w).dot(dir) <= 0.0 {
                    break;
                }
            }
            let p = found?;
            s = p;
            e = p + dir * rest;
        }
        None
    }

    /// `0x00D85250`: a ray at half the radius plus the keep distance up,
    /// forward `kFrontMaxLenght`; on a hit, `kThicknessOfWall` forward at
    /// `kUpMxLength` up (a hit: taller than that), else down from there for
    /// its top, and its thickness.
    pub fn wall_ahead(&self) -> WallAhead {
        let k0 = self.c("kThresholdBase", 0.01);
        let front = self.c("kFrontMaxLenght", 10.0);
        let up_len = self.c("kUpMxLength", 10.0);
        let wall_t = self.c("kThicknessOfWall", 0.1);
        let from = self.pos + Vec3::Y * (HALF_RADIUS + KEEP_DISTANCE);
        let Some(w) = self.ray(from, from + self.fwd * front) else { return WallAhead::default() };
        let dist = horizontal(self.pos, w.point);
        let mut out = WallAhead { valid: true, dist, ..Default::default() };
        let top_from = w.point - self.fwd * k0 + Vec3::Y * up_len;
        let top_to = top_from + self.fwd * wall_t;
        let mut h = up_len;
        if self.ray(top_from, top_to).is_none() {
            let Some(top) = self.ray(top_to, top_to - Vec3::Y * up_len) else { return WallAhead::default() };
            h = top.point.y - self.pos.y;
            if let Some(body) = self.body(&w) {
                let t = self.thickness(w.point, body, front).unwrap_or(0.0);
                if t > 0.0 && self.c("kThicknessOfWallHop", 0.5) <= t {
                    out.thick = true;
                    out.thickness = t;
                }
            }
        }
        out.height = h.abs();
        out.height_signed = h;
        out
    }

    /// `0x00D87330`: one obstacle record against the face hit `w` and the
    /// ground at its foot `g`. Returns the record and the exe's code
    /// (0 found, 1 too near, 2 too far, 3 too low, 4 too high, 5 blocked
    /// above).
    pub fn obstacle(&self, g: Vec3, w: &Hit, max_dist: f32, min_dist: f32, min_h: f32, max_h: f32, hop: f32) -> (Obstacle, u32) {
        let mut rec = Obstacle::default();
        let k0 = self.c("kThresholdBase", 0.01);
        let up_len = self.c("kUpMxLength", 10.0);
        let wall_t = self.c("kThicknessOfWall", 0.1);
        let dist = horizontal(self.pos, g);
        if max_dist < dist {
            return (rec, 2);
        }
        if dist < min_dist {
            return (rec, 1);
        }
        rec.dist = dist;
        // Above the tallest height of the range: a wall there blocks it.
        let from = g + Vec3::Y * (max_h + KEEP_DISTANCE + RADIUS) - self.fwd * k0;
        let over = from + self.fwd * wall_t;
        if self.ray(from, over).is_some() {
            return (rec, 5);
        }
        // Its top, just past the face.
        let mut h = max_h;
        let mut body = None;
        if let Some(top) = self.ray(over, over - Vec3::Y * up_len) {
            h = round_cm(top.point.y - g.y);
            if h < min_h {
                return (rec, 3);
            }
            if max_h < h {
                return (rec, 4);
            }
            body = self.body(&top);
        }
        rec.height = h.abs();
        if let Some(b) = body {
            rec.thickness = self.thickness(w.point, b, self.c("kFrontMaxLenght", 10.0)).unwrap_or(0.0);
        }
        // The ground a hop on.
        let past = over + self.fwd * hop;
        if let Some(far) = self.ray(past, past - Vec3::Y * up_len) {
            let f = (g.y - far.point.y).abs();
            if min_h <= f && f <= max_h {
                rec.far_height = f;
                rec.far_high = true;
            }
        }
        rec.valid = true;
        (rec, 0)
    }

    /// `0x00D89130`: a ray at `kMinHeightOfLowObstacle` forward; the ground
    /// at the foot of what it hits; the low (unless debug flag 0x400000),
    /// middle, middle cat-leap and high records. A high record too high or
    /// blocked makes the wall ahead's rounded height the high record's (up
    /// to `kMaxHeightOfMostHighOBstacle`, clamped to
    /// `kMaxHeightOfHighObstacle`) and, up to 6 m, the anyway-high jump's.
    pub fn obstacles(&self, a: &mut Analysis) {
        let k0 = self.c("kThresholdBase", 0.01);
        let up_len = self.c("kUpMxLength", 10.0);
        let from = self.pos + Vec3::Y * self.c("kMinHeightOfLowObstacle", 0.15);
        let Some(w) = self.ray(from, from + self.fwd * self.c("kFrontMaxLenght", 10.0)) else { return };
        // Only with no ledge edge, or the wall before it.
        if let Some(edge) = a.edge {
            if horizontal(self.pos, w.point) > RADIUS + RADIUS + edge {
                return;
            }
        }
        let foot_from = w.point - self.fwd * k0;
        let Some(g) = self.ray(foot_from, foot_from - Vec3::Y * up_len) else { return };
        let g = g.point;
        let half = 0.5;
        let (low_d, low_h0, low_h1) = (self.c("kMaxDistanceOfLowObstacle", 1.0), self.c("kMinHeightOfLowObstacle", 0.15), self.c("kMaxHeightOfLowObstacle", 0.99));
        a.low = self.obstacle(g, &w, low_d, 0.0, low_h0, low_h1, 1.0).0;
        let (mid_d0, mid_d1) = (self.c("kMinDistanceOfMiddleObstacle", 1.5), self.c("kMaxDistanceOfMiddleObstacle", 2.0));
        let (mid_h0, mid_h1) = (self.c("kMinHeightOfMiddleObstacle", 1.0), self.c("kMaxHeightOfMiddleObstacle", 2.0));
        a.middle = self.obstacle(g, &w, mid_d1 + half, mid_d0 + half, mid_h0, mid_h1, self.c("kHopThicknessOfMiddleObstacle", 2.5)).0;
        a.middle_cat = self.obstacle(g, &w, mid_d0, 0.0, mid_h0, mid_h1, 1.0).0;
        let (high, code) = self.obstacle(
            g,
            &w,
            self.c("kMaxDistanceOfHighObstacle", 3.0),
            self.c("kMinDistanceOfHighObstacle", 0.0),
            self.c("kMinHeightOfHighObstacle", 2.01),
            self.c("kMaxHeightOfHighObstacle", 3.5),
            1.0,
        );
        // A failing record keeps what the cliffs wrote (its distance is
        // stored once past the range test).
        a.high = if code == 0 { high } else { Obstacle { dist: if code >= 3 { high.dist } else { a.high.dist }, ..a.high } };
        if code == 4 || code == 5 {
            let h = round_cm(a.wall.height);
            if h < self.c("kMaxHeightOfMostHighOBstacle", 4.0) {
                a.high.height = self.c("kMaxHeightOfHighObstacle", 3.5);
                a.high.valid = true;
            }
            if h <= 6.0 {
                a.anyway_high = Some(h);
            }
        }
    }

    /// `0x00D87BA0(o, dir, len)`: every hit along the line, nearest first;
    /// the first whose surface has something between it (pushed `k0` off
    /// it) and the origin (`k0` behind) is the far side of a gap: its point
    /// and normal. None: the line's end.
    fn gap_far_side(&self, o: Vec3, dir: Vec3, len: f32) -> Option<(Vec3, Vec3)> {
        let k0 = self.c("kThresholdBase", 0.01);
        for h in self.ray_all(o, dir, len) {
            if self.ray(h.point + h.normal * k0, o - dir * k0).is_some() {
                return Some((h.point, h.normal));
            }
        }
        None
    }

    /// `0x00D87F90` ("cliffAhead"): from `kThicknessOfGround` below the feet
    /// and the radius + keep distance ahead, the far side of a gap (or the
    /// line's end) `kFrontMaxLenght` on; from just in front of it a ray back
    /// finds the edge. Its signed horizontal distance (negative behind),
    /// kept when ahead or within radius + keep behind; none when the back
    /// ray meets the far side itself.
    pub fn ledge_edge(&self) -> Option<f32> {
        let k0 = self.c("kThresholdBase", 0.01);
        let front = self.c("kFrontMaxLenght", 10.0);
        let rk = RADIUS + KEEP_DISTANCE;
        let o = self.pos - Vec3::Y * self.c("kThicknessOfGround", 0.098) + self.fwd * rk;
        let found = self.gap_far_side(o, self.fwd, front);
        let (p, n) = found.unwrap_or((o + self.fwd * front, -self.fwd));
        let start = p + n * k0;
        let back = -(KEEP_DISTANCE * 2.0 + front + RADIUS * 2.0);
        let h = self.ray(start, start + self.fwd * back)?;
        if found.is_some() && horizontal(p, h.point) <= k0 {
            return None;
        }
        let mut d = horizontal(self.pos, h.point);
        let to = h.point - self.pos;
        if Vec2::new(to.x, to.z).dot(Vec2::new(self.fwd.x, self.fwd.z)) <= 0.0 {
            d = -d;
        }
        (d > 0.0 || -rk <= d).then_some(d)
    }

    /// `0x00D87200` ("cliffAheadToGround"): the drop to the ground past the
    /// edge (a ray 1000 m down from radius + edge + keep ahead).
    pub fn drop_past(&self, edge: f32) -> Option<f32> {
        let p = self.pos + self.fwd * (RADIUS + edge + KEEP_DISTANCE);
        let h = self.ray(p, p - Vec3::Y * 1000.0)?;
        Some((self.pos.y - h.point.y).abs())
    }

    /// `0x00D883A0` (with a ledge edge): the gap jumps. Nothing within the
    /// radius + 2 keep at 0.5 m up; four rays from 2 / 1.5 / 1 / 0.5 m below
    /// the feet find the nearest far side of a gap (`gap_far_side`), at
    /// least `kThreasholdDistanceOfCliff` away; its top just past the face
    /// (a ray down from `kMaxHeightOfCliff` + keep + radius up) gives the
    /// landing's height difference (floored to 5 cm for the uneven test).
    /// See the records for the ranges.
    pub fn cliffs(&self, a: &mut Analysis) {
        let Some(edge) = a.edge else { return };
        let k0 = self.c("kThresholdBase", 0.01);
        let front = self.c("kFrontMaxLenght", 10.0);
        let up_len = self.c("kUpMxLength", 10.0);
        // "shortCliff": blocked right ahead.
        let s = self.pos + Vec3::Y * 0.5;
        if self.ray(s, s + self.fwd * (KEEP_DISTANCE * 2.0 + RADIUS)).is_some() {
            return;
        }
        let mut best: Option<(f32, Vec3, u32)> = None;
        for off in [-2.0f32, -1.5, -1.0, -0.5] {
            let o = self.pos + Vec3::Y * off;
            let Some(h) = self.ray(o, o + self.fwd * front) else { continue };
            let Some((p, _)) = self.gap_far_side(o, self.fwd, front) else { continue };
            let d = horizontal(p, self.pos);
            if best.is_none_or(|b| d <= b.0) {
                best = Some((d, p, self.body(&h).unwrap_or(u32::MAX)));
            }
        }
        let Some((d, p, body)) = best else { return };
        if d < self.c("kThreasholdDistanceOfCliff", 0.49) {
            return;
        }
        // The landing.
        let top = Vec3::new(p.x, self.pos.y + self.c("kMaxHeightOfCliff", 3.0) + KEEP_DISTANCE + RADIUS, p.z) - self.fwd * k0;
        let b = top + self.fwd * (self.c("kThicknessOfWall", 0.1) + k0);
        let Some(land) = self.ray(b, b - Vec3::Y * up_len) else { return };
        let h = (self.pos.y - land.point.y).abs();
        let below = land.point.y < self.pos.y;
        let hh = (h * 20.0).floor() * 0.05;
        let ahead = |d: f32| if edge > 0.0 { d - edge } else { d };
        if !below {
            let (u0, u1) = (self.c("kMinHeightOfUnevenCliff", 0.5), self.c("kMaxHeightOfUnevenCliff", 2.0));
            if u0 <= hh && hh <= u1 {
                let (d0, d1) = (self.c("kMinDistanceOfUnevenCliff", 1.0), self.c("kMaxDistanceOfUnevenCliff", 4.0));
                if d < d0 || d > d1 {
                    let f = ahead(d);
                    if d0 <= f && f <= d1 {
                        a.uneven.later = true;
                    }
                } else {
                    a.uneven.valid = true;
                    a.uneven.dist = d;
                    a.uneven.height = h;
                    a.uneven.signed = h;
                    let hop = b + self.fwd * (self.c("kHopThicknessOfUnevenCliff", 2.5) - RADIUS);
                    if self.ray(top, hop).is_none() {
                        if let Some(f) = self.ray(hop, hop - Vec3::Y * up_len) {
                            let h2 = (self.pos.y - f.point.y).abs();
                            if u0 <= h2 && h2 <= u1 {
                                a.uneven.far_high = true;
                                a.uneven.far_height = h2;
                            }
                        }
                    }
                }
            }
            if self.c("kMinHeightOfCatLeap", 0.5) < h {
                let reach = self.c("kMaxDistanceOfCatLeap", 6.0);
                if reach < d {
                    if ahead(d) <= reach {
                        a.cat_leap.later = true;
                    }
                } else {
                    if edge <= 1.0 {
                        if h > self.c("kMaxHeightOfHighObstacle", 3.5) || d > self.c("kMaxDistanceOfHighObstacle", 3.0) {
                            a.cat_leap.valid = true;
                        } else {
                            a.high.valid = true;
                            a.high.height = h;
                            a.high.dist = d * 0.5;
                        }
                    } else {
                        a.cat_leap.later = true;
                    }
                    a.cat_leap.dist = d;
                    a.cat_leap.height = u1;
                    a.cat_leap.signed = h;
                }
            }
        }
        if d < self.c("kMinDistanceOfCliff", 0.2) || self.c("kMaxDistanceOfCliff", 6.0) < d {
            return;
        }
        // The far side's thickness: half of it (at most the radius) added
        // to the distance, none past `kThresholdAtCenterOfThickness`.
        let thick = self.thickness(p, body, front);
        let half = match thick {
            Some(t) if t <= self.c("kThresholdAtCenterOfThickness", 2.0) => {
                let x = t * 0.5;
                if RADIUS + RADIUS <= x {
                    RADIUS
                } else {
                    x
                }
            }
            _ => 0.0,
        };
        let t = thick.unwrap_or(0.0);
        let short_max = self.c("kMaxDistanceOfShortCliff", 6.0);
        if d - edge > short_max {
            a.long_cliff.in_range = true;
        } else {
            a.short_cliff.in_range = true;
            a.second_cliff.in_range = true;
        }
        let signed = if below { -h } else { h };
        let mut skip_long = false;
        if d <= short_max {
            if !below && self.c("kMaxHeightOfShortCliff", 1.0) < h {
                return;
            }
            a.short_cliff.thickness = t;
            a.second_cliff.thickness = t;
            if edge <= self.c("kMaxDistanceCliffAheadShortCliff", 1.5) {
                if t <= 0.0 {
                    skip_long = t != 0.0;
                } else if t <= self.c("kMaxThicknessOfShortCliff", 1.5) {
                    a.short_cliff = Cliff { valid: true, dist: half + d, height: h, signed, ..a.short_cliff };
                }
                if !skip_long {
                    a.second_cliff = Cliff { valid: true, dist: half + d, height: h, signed, ..a.second_cliff };
                }
            } else {
                a.short_cliff.later = true;
                a.second_cliff.later = true;
            }
        }
        if !skip_long {
            if below && HALF_RADIUS <= h {
                return;
            }
            if h < self.c("kMinHeightOfUnevenCliff", 0.5) {
                a.long_cliff.thickness = t;
                if edge <= LONG_CLIFF_EDGE {
                    a.long_cliff = Cliff { valid: true, dist: half + d, height: h, signed, ..a.long_cliff };
                } else {
                    a.long_cliff.later = true;
                }
            }
        }
    }

    /// A surface-attribute probe (`0x00D85E10` / `0x00D85B80`'s last part):
    /// a ray from `from` `kFrontMaxLenght` forward; a hit on a body with
    /// `bit` and nothing between (`kThresholdBase` short of it) is seen;
    /// within `reach` (horizontal) it is valid.
    fn surface_probe(&self, from: Vec3, bit: u32, reach: f32) -> SurfaceProbe {
        let mut out = SurfaceProbe::default();
        let k0 = self.c("kThresholdBase", 0.01);
        let Some(h) = self.ray(from, from + self.fwd * self.c("kFrontMaxLenght", 10.0)) else { return out };
        let flags = self.world.body_of(h.tri).map_or(0, |b| b.attr_flags);
        if flags & bit == 0 || self.ray(from, h.point - self.fwd * k0).is_some() {
            return out;
        }
        out.seen = true;
        let d = horizontal(self.pos, h.point);
        if d <= reach {
            out.valid = true;
            out.dist = d;
        }
        out
    }

    /// `0x00D85E10`: the room test (`Analysis::slide_room`) and record 14
    /// (a sliding surface ahead at half the radius up within
    /// `kDistanceOfSliding`).
    pub fn sliding(&self, a: &mut Analysis) {
        let up = Vec3::Y;
        let l = RADIUS + 1.0 + KEEP_DISTANCE;
        let start = self.pos + up * HALF_RADIUS;
        let low = self.pos + up * KEEP_DISTANCE;
        let far = start + self.fwd * l;
        let (ahead, base) = if self.ray(start, far).is_some() { (true, start) } else { (self.ray(far, low).is_some(), far) };
        let back = base - self.fwd * l;
        let behind = self.ray(base, back).is_some() || self.ray(back, low).is_some();
        a.slide_room = !ahead && !behind;
        a.sliding = self.surface_probe(start, attr::SLIDING, self.c("kDistanceOfSliding", 5.0));
    }

    /// `0x00D85B80`: record 15 (a dive-roll surface ahead at half the
    /// radius + 1 m up within `kDistanceOfDiveRoll`).
    pub fn dive_roll(&self, a: &mut Analysis) {
        let from = self.pos + Vec3::Y * (HALF_RADIUS + 1.0);
        a.dive_roll = self.surface_probe(from, attr::DIVE_ROLL, self.c("kDistanceOfDiveRoll", 2.0));
    }

    /// Original: 0x00D85790. Record 9 from an avoid-flagged body ahead:
    /// a ray `kFrontMaxLenght` forward from half the radius + 1 m up; a hit
    /// on a `0x800` body with nothing between is noted (`later`), and within
    /// `kMaxDistanceOfHighObstacle` (horizontal) it is a 3 m high obstacle.
    pub fn avoid_high(&self, a: &mut Analysis) {
        let from = self.pos + Vec3::Y * (HALF_RADIUS + 1.0);
        let k0 = self.c("kThresholdBase", 0.01);
        let Some(h) = self.ray(from, from + self.fwd * self.c("kFrontMaxLenght", 10.0)) else { return };
        let flags = self.world.body_of(h.tri).map_or(0, |b| b.attr_flags);
        if flags & attr::AVOID == 0 || self.ray(from, h.point - self.fwd * k0).is_some() {
            return;
        }
        a.high.later = true;
        let d = horizontal(self.pos, h.point);
        if d > self.c("kMaxDistanceOfHighObstacle", 3.0) {
            return;
        }
        a.high.valid = true;
        a.high.dist = d;
        a.high.height = 3.0;
    }

    /// Original: 0x00D859E0. Record 9 from the surface underfoot: a ray 1 m
    /// down from 0.2 m up; a `0x2000000` body there sets a 3 m high
    /// obstacle at 3 m with the avoid flag.
    pub fn wall_avoid(&self, a: &mut Analysis) {
        let from = self.pos + Vec3::Y * 0.2;
        let Some(h) = self.ray(from, from - Vec3::Y) else { return };
        if self.world.body_of(h.tri).map_or(0, |b| b.attr_flags) & attr::WALL_AVOID == 0 {
            return;
        }
        a.high.later = true;
        a.high.valid = true;
        a.high.dist = 3.0;
        a.high.height = 3.0;
        a.high.avoid = true;
    }

    /// Original: 0x00D87970 (`forceLongCliff`). The long-cliff record from a
    /// `0x800000` body ahead: the same forward ray as [`Self::avoid_high`];
    /// unobstructed and within 1 m (horizontal) it requests the long cliff
    /// jump with distance 6 m and height 2 m.
    pub fn force_long_cliff(&self, a: &mut Analysis) {
        let from = self.pos + Vec3::Y * (HALF_RADIUS + 1.0);
        let k0 = self.c("kThresholdBase", 0.01);
        let Some(h) = self.ray(from, from + self.fwd * self.c("kFrontMaxLenght", 10.0)) else { return };
        let flags = self.world.body_of(h.tri).map_or(0, |b| b.attr_flags);
        if flags & attr::LONG_CLIFF == 0 || self.ray(from, h.point - self.fwd * k0).is_some() {
            return;
        }
        if horizontal(self.pos, h.point) > 1.0 {
            return;
        }
        a.long_cliff.later = true;
        a.long_cliff.valid = true;
        a.long_cliff.dist = 6.0;
        a.long_cliff.height = 2.0;
    }

    /// `0x00D89720` (the ported analyses, in its order).
    pub fn analyze(&self) -> Analysis {
        let mut a = Analysis { wall: self.wall_ahead(), ..Default::default() };
        a.edge = self.ledge_edge();
        a.drop = a.edge.and_then(|e| self.drop_past(e));
        self.cliffs(&mut a);
        self.obstacles(&mut a);
        self.sliding(&mut a);
        self.dive_roll(&mut a);
        self.avoid_high(&mut a);
        self.wall_avoid(&mut a);
        self.force_long_cliff(&mut a);
        a
    }
}

impl Analysis {
    /// `0x00B8B610` for the ported records (the caller checks the stick and
    /// the button). The records it reads first (sliding, dive roll, the
    /// cliffs, the two-stage jump...) are clear.
    pub fn kind(&self) -> u32 {
        if self.dive_roll.valid {
            return kind::DIVE_ROLL;
        }
        if self.sliding.valid {
            return kind::SLIDING;
        }
        // (Records 16, 17 and 25..28 — the avoid moves, wall moves — are
        // not analysed: clear. Records 3, 7 and 11 are never filled by the
        // exe's analyzer either: `0x00D863E0`, record 3's writer, is dead
        // code.)
        if !(self.uneven.valid || !self.uneven.later) {
            return kind::NONE;
        }
        // Record 9's avoid flag with a wall ahead skips to the high jump.
        if !(self.high.valid && self.high.avoid && self.wall.valid) {
            if self.short_cliff.valid && (!self.wall.valid || self.wall.dist > 1.5) {
                return kind::SHORT_CLIFF;
            }
            if self.long_cliff.valid {
                return kind::LONG_CLIFF;
            }
            if self.uneven.valid && !self.short_cliff.later {
                return kind::UNEVEN_CLIFF;
            }
            if self.cat_leap.valid && !self.short_cliff.later && !self.long_cliff.later && !self.dive_roll.seen && !self.sliding.seen {
                return kind::CAT_LEAP;
            }
            // (Record 3, the downward cliff, kind 0xC: not analysed.)
            // A dive-roll / sliding surface ahead but out of reach holds
            // the rest back.
            if !self.dive_roll.valid && self.dive_roll.seen {
                return kind::NONE;
            }
            if !self.sliding.valid && self.sliding.seen {
                return kind::NONE;
            }
            if self.anyway_high.is_some() {
                return kind::ANYWAY_HIGH_JUMP;
            }
            if !self.high.valid {
                if self.middle.valid {
                    return kind::MIDDLE_OVER_JUMP;
                }
                if self.middle_cat.valid {
                    return kind::MIDDLE_CAT_LEAP;
                }
                return if self.low.valid { kind::LOW_OVER_JUMP } else { kind::NONE };
            }
        }
        kind::HIGH_OVER_JUMP
    }
}

fn horizontal(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::Tri;

    fn boxed(w: &mut CollisionWorld, lo: Vec3, hi: Vec3, body: u32) {
        let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
        let v = [c(lo.x, lo.y, lo.z), c(hi.x, lo.y, lo.z), c(hi.x, hi.y, lo.z), c(lo.x, hi.y, lo.z), c(lo.x, lo.y, hi.z), c(hi.x, lo.y, hi.z), c(hi.x, hi.y, hi.z), c(lo.x, hi.y, hi.z)];
        let faces = [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [3, 2, 6, 7], [0, 3, 7, 4], [1, 2, 6, 5]];
        for f in faces {
            for (a, b, cc) in [(f[0], f[1], f[2]), (f[0], f[2], f[3])] {
                let mut n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                if n.dot((v[a] + v[b] + v[cc]) / 3.0 - (lo + hi) * 0.5) < 0.0 {
                    n = -n;
                }
                w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body, solid: true });
            }
        }
    }

    fn world(h: f32, z0: f32, depth: f32) -> CollisionWorld {
        let mut w = CollisionWorld::default();
        boxed(&mut w, Vec3::new(-20.0, -1.0, -20.0), Vec3::new(20.0, 0.0, 40.0), 0);
        boxed(&mut w, Vec3::new(-2.0, 0.0, z0), Vec3::new(2.0, h, z0 + depth), 1);
        w.build();
        w
    }

    #[test]
    fn rounds_to_centimetres() {
        assert_eq!(round_cm(0.504), 0.5);
        assert!((round_cm(0.505) - 0.51).abs() < 1e-6);
        assert!((round_cm(1.0) - 1.0).abs() < 1e-6);
    }

    /// A 0.5 m crate 0.8 m ahead is a low over jump; at 2.2 m a 1.5 m wall
    /// is a middle over jump; a 5 m wall is the anyway-high jump.
    #[test]
    fn obstacle_kinds() {
        let k = Constants::default();
        let run = |w: &CollisionWorld| Query { world: w, k: &k, pos: Vec3::ZERO, fwd: Vec3::Z }.analyze();
        let a = run(&world(0.5, 0.8, 0.5));
        assert!(a.low.valid, "{a:?}");
        assert!((a.low.height - 0.5).abs() < 0.011);
        assert!((a.low.thickness - 0.5).abs() < 0.02, "{a:?}");
        assert_eq!(a.kind(), kind::LOW_OVER_JUMP);
        let a = run(&world(1.5, 2.2, 0.5));
        assert_eq!(a.kind(), kind::MIDDLE_OVER_JUMP, "{a:?}");
        let a = run(&world(5.0, 1.0, 0.5));
        assert_eq!(a.kind(), kind::ANYWAY_HIGH_JUMP, "{a:?}");
        assert!(a.wall.valid && (a.wall.height - 5.0).abs() < 0.02);
        let a = run(&world(0.5, 4.0, 0.5));
        assert_eq!(a.kind(), kind::NONE, "{a:?}");
    }

    /// A wall flagged for the dive roll 1.5 m ahead (its bottom 1 m up)
    /// asks for the dive roll; 3 m ahead it is seen but out of reach and
    /// holds the other kinds back. A flagged sliding wall at 4 m asks for
    /// the slide.
    #[test]
    fn surface_probes() {
        let k = Constants::default();
        let flagged = |z0: f32, y0: f32, bit: u32| {
            let mut w = CollisionWorld::default();
            boxed(&mut w, Vec3::new(-20.0, -1.0, -20.0), Vec3::new(20.0, 0.0, 40.0), 0);
            boxed(&mut w, Vec3::new(-2.0, y0, z0), Vec3::new(2.0, y0 + 2.0, z0 + 0.5), 1);
            for b in 0..2 {
                w.bodies.push(crate::collision::BodyInfo { name: format!("b{b}"), material: None, flags: None, main_attr: 0, attr_flags: if b == 1 { bit } else { 0 }, source: String::new(), instance: None });
            }
            w.build();
            w
        };
        let run = |w: &CollisionWorld| Query { world: w, k: &k, pos: Vec3::ZERO, fwd: Vec3::Z }.analyze();
        let a = run(&flagged(1.5, 1.0, attr::DIVE_ROLL));
        assert!(a.dive_roll.valid && (a.dive_roll.dist - 1.5).abs() < 0.01, "{a:?}");
        assert_eq!(a.kind(), kind::DIVE_ROLL);
        let a = run(&flagged(3.0, 1.0, attr::DIVE_ROLL));
        assert!(!a.dive_roll.valid && a.dive_roll.seen, "{a:?}");
        assert_eq!(a.kind(), kind::NONE);
        let a = run(&flagged(4.0, 0.1, attr::SLIDING));
        assert!(a.sliding.valid, "{a:?}");
        assert_eq!(a.kind(), kind::SLIDING);
        // Unflagged, the same wall is no surface probe; nothing near: room.
        let a = run(&flagged(1.5, 1.0, 0));
        assert!(!a.dive_roll.seen && !a.sliding.seen);
        assert!(a.slide_room);
    }

    /// An avoid-flagged (`0x800`) wall 2 m ahead is a 3 m high obstacle;
    /// 5 m ahead it is only noted. A `0x2000000` floor with a wall ahead
    /// goes straight to the high jump.
    #[test]
    fn avoid_probes() {
        let k = Constants::default();
        let world = |floor: u32, z0: f32, wall: u32| {
            let mut w = CollisionWorld::default();
            boxed(&mut w, Vec3::new(-20.0, -1.0, -20.0), Vec3::new(20.0, 0.0, 40.0), 0);
            boxed(&mut w, Vec3::new(-2.0, 0.0, z0), Vec3::new(2.0, 4.0, z0 + 0.5), 1);
            for (b, f) in [floor, wall].into_iter().enumerate() {
                w.bodies.push(crate::collision::BodyInfo { name: format!("b{b}"), material: None, flags: None, main_attr: 0, attr_flags: f, source: String::new(), instance: None });
            }
            w.build();
            w
        };
        let run = |w: &CollisionWorld| Query { world: w, k: &k, pos: Vec3::ZERO, fwd: Vec3::Z }.analyze();
        let a = run(&world(0, 2.0, attr::AVOID));
        assert!(a.high.valid && a.high.later && (a.high.dist - 2.0).abs() < 0.05 && a.high.height == 3.0, "{a:?}");
        let a = run(&world(0, 5.0, attr::AVOID));
        assert!(a.high.later, "{a:?}");
        let a = run(&world(attr::WALL_AVOID, 2.0, 0));
        assert!(a.high.valid && a.high.avoid && a.high.dist == 3.0 && a.wall.valid, "{a:?}");
        assert_eq!(a.kind(), kind::HIGH_OVER_JUMP);
        let a = run(&world(0, 0.8, attr::LONG_CLIFF));
        assert!(a.long_cliff.valid && a.long_cliff.later && a.long_cliff.dist == 6.0 && a.long_cliff.height == 2.0, "{a:?}");
        let a = run(&world(0, 2.0, attr::LONG_CLIFF));
        assert!(!(a.long_cliff.valid && a.long_cliff.dist == 6.0), "{a:?}");
    }

    /// A 2 m gap 1 m ahead with the far side level: the ledge edge and a
    /// short cliff (gap jump).
    #[test]
    fn gap_is_a_cliff() {
        let k = Constants::default();
        let mut w = CollisionWorld::default();
        boxed(&mut w, Vec3::new(-5.0, -3.0, -10.0), Vec3::new(5.0, 0.0, 1.0), 0);
        boxed(&mut w, Vec3::new(-5.0, -3.0, 3.0), Vec3::new(5.0, 0.0, 20.0), 1);
        w.build();
        let a = Query { world: &w, k: &k, pos: Vec3::ZERO, fwd: Vec3::Z }.analyze();
        assert!(a.edge.is_some_and(|e| (e - 1.0).abs() < 0.05), "{a:?}");
        assert!(a.short_cliff.valid || a.long_cliff.valid, "{a:?}");
        assert!(matches!(a.kind(), kind::SHORT_CLIFF | kind::LONG_CLIFF), "{a:?}");
    }
}
