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
//! DEVIATION: the ledge edge, the cliffs, sliding and the dive roll are not
//! ported (their records stay clear, as when nothing is found); the edge
//! analysis relies on which side of Havok's shapes a ray can hit, which our
//! two-sided triangle soup does not model. The obstacle's thickness
//! (`0x00A8A0A0`, which casts out of the obstacle's convex shape and back)
//! is measured as the distance the forward ray travels to leave the same
//! body (the same for convex shapes). The record's `+0x28` (a collidable
//! flag 0x40) and the `+0xE10` distance limit (`Pl0000 +0x26C0`, not
//! traced) are not read.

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

/// One frame's analysis.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Analysis {
    pub wall: WallAhead,
    /// Records 5, 6, 8, 9: low, middle, middle cat leap, high obstacle.
    pub low: Obstacle,
    pub middle: Obstacle,
    pub middle_cat: Obstacle,
    pub high: Obstacle,
    /// Record 10 (`+0x464` / `+0x46C`): the anyway-high jump's height.
    pub anyway_high: Option<f32>,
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
}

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
        self.world.raycast(from, d / len, len)
    }

    fn body(&self, h: &Hit) -> Option<u32> {
        self.world.tris.get(h.tri as usize).map(|t| t.body)
    }

    /// `0x00A8A0A0` (see the module's DEVIATION): how far the ray from the
    /// face's hit `w` along `fwd` stays in `body`, at most `len`.
    fn thickness(&self, w: Vec3, body: u32, len: f32) -> f32 {
        let mut from = w + self.fwd * 0.01;
        let end = w + self.fwd * len;
        let mut out = 0.0;
        for _ in 0..16 {
            let Some(h) = self.ray(from, end) else { break };
            if self.body(&h) == Some(body) {
                out = horizontal(w, h.point);
            }
            from = h.point + self.fwd * 0.01;
        }
        out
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
                let t = self.thickness(w.point, body, front);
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
            rec.thickness = self.thickness(w.point, b, self.c("kFrontMaxLenght", 10.0));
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
        // (`param_1[1]`, the ledge edge, is never set here: see the module.)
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
        a.high = high;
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

    /// `0x00D89720` (the ported analyses).
    pub fn analyze(&self) -> Analysis {
        let mut a = Analysis { wall: self.wall_ahead(), ..Default::default() };
        self.obstacles(&mut a);
        a
    }
}

impl Analysis {
    /// `0x00B8B610` for the ported records (the caller checks the stick and
    /// the button). The records it reads first (sliding, dive roll, the
    /// cliffs, the two-stage jump...) are clear.
    pub fn kind(&self) -> u32 {
        if self.anyway_high.is_some() {
            return kind::ANYWAY_HIGH_JUMP;
        }
        if self.high.valid {
            return kind::HIGH_OVER_JUMP;
        }
        if self.middle.valid {
            return kind::MIDDLE_OVER_JUMP;
        }
        if self.middle_cat.valid {
            return kind::MIDDLE_CAT_LEAP;
        }
        if self.low.valid {
            return kind::LOW_OVER_JUMP;
        }
        kind::NONE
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
                let n = (v[b] - v[a]).cross(v[cc] - v[a]).normalize();
                w.tris.push(Tri { a: v[a], b: v[b], c: v[cc], n, body });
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
}
