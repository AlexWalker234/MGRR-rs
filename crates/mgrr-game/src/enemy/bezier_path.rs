//! The engine's Bezier path (`0x00A5xxxx`): a chain of cubic segments
//! built from a point list, followed by arc length. Sam's leaps
//! (`0x00422440` builds the points) and other jumpers use it.
//!
//! All from the exe (`docs/re/r00_level.md`, engine helpers):
//! the segment count is `(points − 1) / 3`; each segment's length is
//! Simpson's rule over its derivative (`0x00A57720` with step 0.1); a
//! point "a distance past `t`" walks the polyline of 0.1-steps
//! (`0x00A57A00`) and on into the next segments by their stored lengths
//! (`0x00A581B0`).

use bevy::prelude::*;

/// `0x00A56C00`: the cubic Bezier point at `u`.
/// Original: 0x00A56C00
pub fn cubic(c: &[Vec3; 4], u: f32) -> Vec3 {
    let v = 1.0 - u;
    c[3] * (u * u * u) + c[2] * (3.0 * u * u * v) + c[0] * (v * v * v) + c[1] * (3.0 * u * v * v)
}

/// `0x00A572F0`: the derivative at `u`.
/// Original: 0x00A572F0
pub fn cubic_deriv(c: &[Vec3; 4], u: f32) -> Vec3 {
    let a = (1.0 - 2.0 * u) + u * u;
    let b = (1.0 - 4.0 * u) + 3.0 * u * u;
    let d = 2.0 * u - 3.0 * u * u;
    (c[3] * (u * u) + c[2] * d + c[1] * b - c[0] * a) * 3.0
}

/// The exe's step count for a span (`_ftol2` truncation of
/// `|span / tol| + 1`, then one more: the parity test after it compares
/// a remainder of −1 / 0 / 1 with 7, so it always adds).
fn steps(span: f32, tol: f32) -> i32 {
    ((span / tol).abs() + 1.0) as i32 + 1
}

/// `0x00A57720`: the segment's length from `a` to `b` by Simpson's rule
/// over `|derivative|` (end weights 1, odd 4, even 2, × step / 3). The
/// samples are taken at `i × step` (not `a + i × step`); every caller
/// passes `a` = 0.
/// Original: 0x00A57720
pub fn seg_length(c: &[Vec3; 4], a: f32, b: f32, tol: f32) -> f32 {
    let n = steps(b - a, tol);
    let h = (b - a) / (n - 1) as f32;
    let mut sum = 0.0;
    for i in 0..n {
        let mut d = cubic_deriv(c, i as f32 * h).length();
        if i != n - 1 && i != 0 {
            d = if i & 1 != 0 { d * 4.0 } else { d + d };
        }
        sum += d;
    }
    h * (1.0 / 3.0) * sum
}

/// `0x00A57A00`: from `u0`, the parameter `dist` metres further along the
/// segment, walking chords of `(1 − u0) / (n − 1)` and interpolating in
/// the chord that reaches it. Returns `(u, walked)`: `u` = −1 when the
/// segment ends first (`walked` is then its remaining length).
/// Original: 0x00A57A00
pub fn param_at_length(c: &[Vec3; 4], u0: f32, dist: f32, tol: f32) -> (f32, f32) {
    let n = steps(1.0 - u0, tol);
    let h = (1.0 - u0) / (n - 1) as f32;
    let mut prev = cubic(c, u0);
    let mut prev_u = u0;
    let mut u = u0;
    let mut acc = 0.0;
    for i in 0..n {
        u += h;
        if i == n - 1 {
            u = 1.0;
        }
        let p = cubic(c, u);
        let d = p.distance(prev);
        if dist <= acc + d && d > 0.0 {
            return ((dist - acc) / d * (u - prev_u) + prev_u, dist);
        }
        acc += d;
        prev_u = u;
        prev = p;
    }
    (-1.0, acc)
}

/// A path copied from a point list (`0x00A5E090`).
#[derive(Debug, Clone, Default)]
pub struct BezierPath {
    pub points: Vec<Vec3>,
    /// Each segment's length (`+0x1C` of its 0x20-byte record).
    pub lengths: Vec<f32>,
}

impl BezierPath {
    /// `0x00A5E090`: segments of every three points; each one's length
    /// `0x00A57720(0, 1, 0.1)` (its bounding box, also kept by the exe, is
    /// not used here).
    /// Original: 0x00A5E090
    pub fn new(points: &[Vec3]) -> BezierPath {
        let n = points.len().saturating_sub(1) / 3;
        let mut p = BezierPath { points: points.to_vec(), lengths: Vec::with_capacity(n) };
        for i in 0..n {
            let c = p.seg(i);
            p.lengths.push(seg_length(&c, 0.0, 1.0, 0.1));
        }
        p
    }

    pub fn segments(&self) -> usize {
        self.lengths.len()
    }

    fn seg(&self, i: usize) -> [Vec3; 4] {
        let k = i * 3;
        [self.points[k], self.points[k + 1], self.points[k + 2], self.points[k + 3]]
    }

    fn last(&self) -> Vec3 {
        let n = self.segments();
        if n == 0 {
            return self.points.first().copied().unwrap_or(Vec3::ZERO);
        }
        self.points[(n - 1) * 3 + 3]
    }

    /// `0x00A581B0`: the point `dist` metres past parameter `t` (segment
    /// `trunc(t)`, local `t − trunc(t)`), and the new parameter. Past the
    /// end: the last point and the segment count as the parameter (the
    /// exe loads the count it computed, `FILD [ESP+0x18]`); no points: 0
    /// (the point is left unwritten there; the last point here). The exe
    /// then moves the point by the path's parent bone (`+0x34`); the paths
    /// here have none.
    /// Original: 0x00A581B0
    pub fn point_at(&self, dist: f32, t: f32) -> (Vec3, f32) {
        let n = self.segments() as i32;
        if self.points.is_empty() {
            return (self.last(), 0.0);
        }
        let end = (self.last(), n as f32);
        let mut i = t as i32;
        if i >= n || i < 0 {
            return end;
        }
        let c = self.seg(i as usize);
        let (u, walked) = param_at_length(&c, t - i as f32, dist, 0.1);
        if u >= 0.0 {
            return (cubic(&c, u), i as f32 + u);
        }
        i += 1;
        if i >= n {
            return end;
        }
        let mut rest = dist - walked;
        if rest <= 0.0 {
            return (cubic(&self.seg(i as usize), 0.0), i as f32);
        }
        while i < n {
            let len = self.lengths[i as usize];
            if rest <= len {
                let c = self.seg(i as usize);
                let (u, _) = param_at_length(&c, 0.0, rest, 0.1);
                if u < 0.0 {
                    return (cubic(&c, 1.0), i as f32 + 1.0);
                }
                return (cubic(&c, u), i as f32 + u);
            }
            rest -= len;
            i += 1;
        }
        end
    }
}

/// `0x00422440`: Sam's arc from `a` to `b` — seven points (two cubic
/// segments). The top: the middle raised `k` = clamp(distance / 3, `min`,
/// `max`) above the start (when the end is not higher) or above the end;
/// the exe halves `k` when the end is more than 5 m below the start, but
/// tests it only on the branch where the end is higher, so it never
/// applies. The points either side of the top a sixth of the span away;
/// the second and sixth points a sixth of the distance from the ends
/// toward their neighbours ((0, 1, 0) when the direction is zero; the
/// second fallback's y is *inferred* to be 1 as the first).
/// Original: 0x00422440
pub fn sam_arc(a: Vec3, b: Vec3, max: f32, min: f32) -> [Vec3; 7] {
    let len = a.distance(b);
    let mut k = len * (1.0 / 3.0);
    if max <= k {
        k = max;
    }
    if k <= min {
        k = min;
    }
    let sixth = len * (1.0 / 6.0);
    let mid = (a + b) * 0.5;
    let top_y = if a.y >= b.y {
        a.y + k
    } else if b.y + 5.0 < a.y {
        b.y + k * 0.5
    } else {
        b.y + k
    };
    let top = Vec3::new(mid.x, top_y, mid.z);
    let d6 = (b - a) * (1.0 / 6.0);
    let p2 = top - d6;
    let p4 = top + d6;
    let dir = |v: Vec3| if v.length_squared() > 0.0 { v.normalize() } else { Vec3::Y };
    let p1 = a + dir(p2 - a) * sixth;
    let p5 = b - dir(b - p4) * sixth;
    [a, p1, p2, top, p4, p5, b]
}

/// A segment record of a loaded path (0x20 bytes): its first point index,
/// bounding box over its four points and its length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSegment {
    pub first: u16,
    pub min: Vec3,
    pub max: Vec3,
    pub length: f32,
}

/// The `PARENTINFO` node of a path file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PathParentInfo {
    pub parent_id: Option<u32>,
    pub parts_no: Option<i32>,
    pub hash_no: Option<u32>,
}

/// A path loaded from its XML (`cXmlBinary` at `+8`): the point count
/// (`+0`), the points (`+0x3C`, capacity `+0x40`, count `+0x44`), the
/// segments (`+0x50`), the parent parts number (`+0x34`, -1 default) and
/// the parent object's handle.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PathFile {
    pub count: i16,
    pub capacity: i32,
    pub stored_count: i32,
    pub points: Vec<Vec3>,
    pub segments: Vec<PathSegment>,
    pub parts_no: i32,
    pub parent: Option<u32>,
    pub loaded: bool,
    pub log: Vec<String>,
}

impl PathFile {
    /// Original: 0x00A603A0 (constructor: empty arrays, parts number -1).
    pub fn new(capacity: i32) -> Self {
        PathFile { capacity, parts_no: -1, ..Default::default() }
    }

    /// Original: 0x00A5DCC0 (load the path from its XML): the point list
    /// (count kept even when over capacity, with a warning), one segment per
    /// three points with its bounding box and length `0x00A57720(0, 1,
    /// 0.1)`, then `PARENTINFO`: `PartsNo`, and with a `ParentId` and a
    /// `HashNo` the object `0x00A18D70(hash, parent)` becomes the parent
    /// (`find`). The XML parsing itself is the reader's (`cXml` vfuncs).
    pub fn load(&mut self, points: &[Vec3], parent: PathParentInfo, find: impl FnOnce(u32, u32) -> Option<u32>) {
        self.loaded = true;
        let n = points.len() as i32;
        self.count = n as i16;
        if self.capacity < n {
            self.log.push("path points over capacity".into());
        } else if n != self.stored_count {
            self.stored_count = n;
        }
        self.points = points.to_vec();
        let segs = (n - 1).max(0) / 3;
        self.segments.clear();
        for s in 0..segs as usize {
            let c = [points[s * 3], points[s * 3 + 1], points[s * 3 + 2], points[s * 3 + 3]];
            let (mut min, mut max) = (c[0], c[0]);
            for p in &c[1..] {
                min = min.min(*p);
                max = max.max(*p);
            }
            self.segments.push(PathSegment { first: (s * 3) as u16, min, max, length: seg_length(&c, 0.0, 1.0, 0.1) });
        }
        self.parts_no = parent.parts_no.unwrap_or(-1);
        if let (Some(pid), Some(hash)) = (parent.parent_id, parent.hash_no) {
            if pid != u32::MAX && hash != 0 {
                self.parent = find(hash, pid);
            }
        }
    }

    /// Original: 0x00A5DC60 (free both arrays when loaded; loaded = 0).
    pub fn clear(&mut self) {
        if self.loaded {
            self.points.clear();
            self.segments.clear();
        }
        self.loaded = false;
    }

    /// Original: 0x00A60400 (destructor: the arrays freed, then the XML).
    pub fn destroy(&mut self) {
        self.clear();
        self.points = Vec::new();
        self.segments = Vec::new();
    }

    /// Original: 0x00A54A60 (the path is done: no points (count 0 or
    /// negative), or the segment part of `t` (truncated) at or past the
    /// last segment).
    pub fn at_end(&self, t: f32) -> bool {
        (self.count as i32) <= 0 || (self.count as i32 - 1) / 3 <= t as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_segment_length_and_walk() {
        let c = [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 0.0, 0.0)];
        let l = seg_length(&c, 0.0, 1.0, 0.1);
        // 12 samples over 11 steps: the exe's weights give 32 / 33 of the length.
        assert!((l - 3.0 * 32.0 / 33.0).abs() < 1e-4, "{l}");
        let (u, _) = param_at_length(&c, 0.0, 1.5, 0.1);
        assert!((u - 0.5).abs() < 1e-4, "{u}");
        let (_, walked) = param_at_length(&c, 0.0, 10.0, 0.1);
        assert!((walked - 3.0).abs() < 1e-4);
    }

    #[test]
    fn path_walks_into_next_segment() {
        let pts: Vec<Vec3> = (0..7).map(|i| Vec3::new(i as f32, 0.0, 0.0)).collect();
        let p = BezierPath::new(&pts);
        assert_eq!(p.segments(), 2);
        let (q, t) = p.point_at(4.0, 0.0);
        assert!((q.x - 4.0).abs() < 0.2 && t > 1.0 && t < 2.0, "{q} {t}");
        let (q, t) = p.point_at(100.0, 0.0);
        assert_eq!(q, Vec3::new(6.0, 0.0, 0.0));
        // Past the end the exe returns the segment count.
        assert_eq!(t, 2.0);
        assert_eq!(p.point_at(0.3, 5.0).1, 2.0);
    }

    #[test]
    fn path_file_segments() {
        let pts: Vec<Vec3> = (0..7).map(|i| Vec3::new(i as f32, (i % 2) as f32, 0.0)).collect();
        let mut f = PathFile::new(16);
        f.load(&pts, PathParentInfo { parent_id: Some(3), parts_no: Some(2), hash_no: Some(9) }, |h, p| Some(h + p));
        assert_eq!(f.segments.len(), 2);
        assert_eq!(f.segments[1].first, 3);
        assert_eq!(f.segments[0].max, Vec3::new(3.0, 1.0, 0.0));
        assert_eq!(f.parent, Some(12));
        assert_eq!(f.parts_no, 2);
        assert!(!f.at_end(1.5));
        assert!(f.at_end(2.0));
        f.clear();
        assert!(f.points.is_empty());
    }

    #[test]
    fn arc_rises_above_start() {
        let a = Vec3::new(0.0, 0.0, -20.0);
        let b = Vec3::new(0.0, 7.0, -38.6);
        let pts = sam_arc(a, b, 3.0, 0.5);
        assert_eq!(pts[0], a);
        assert_eq!(pts[6], b);
        assert!((pts[3].y - 10.0).abs() < 1e-5, "{}", pts[3].y);
    }
}
