//! Cut faces as the exe's mesh cutter makes them (`MeshCut`, the render
//! path of `ModelCutCtrl`'s job, docs/blademode.md "The cut faces"):
//!
//! 1. the cut segments (one per split triangle) shorter than 1e-5 m are
//!    dropped and each segment end is linked to the nearest free end of a
//!    later segment (`0x0097EAA0` / `0x0097E930`, no distance limit);
//! 2. the links are walked into loops (`0x0097EC70`): at most 16 per cap
//!    group (more drop every cap of the group), loops of fewer than three
//!    points dropped;
//! 3. per loop its bounds, orientation and half size in the plane's frame
//!    (`0x0097C180`); a loop lying inside a larger one becomes its hole
//!    (one hole per loop, `0x0097C4A0` / `0x0097C2F0`);
//! 4. each outer loop is one cap: its ring (the hole bridged in at the
//!    closest pair of points, `0x0097EDC0`) is ear-clipped in the plane
//!    (`0x0097F600`).
//!
//! The rings are in the cutter's frame ([`Frame`]: the split points are
//! brought into it by the inverse of the cutter's matrix, `0x0097DF20`
//! with the cutter's `+0x40` = the inverse of its plane matrix, kept by
//! `0x00D8B880`): `x` = the matrix's X row, `z` its Z row, the plane is
//! `y = 0`. Without a cutter matrix ([`Frame::of_plane`]) the axes are the
//! plane's [`Plane::basis`] (*inferred*); only the start points depend on
//! them.
//!
//! [`box_cap`] is the per-box path of the cut job (`0x00A1AA20`): the
//! collision parts' caps, one loop per box and no holes.

use crate::Plane;
use glam::{Vec2, Vec3};

/// `DAT_01651BE8`: squared length under which two cut points are one.
pub const POINT_EPS2: f32 = 1e-10;
/// `DAT_01646D90`: area under which an ear is degenerate.
pub const AREA_EPS: f32 = 1e-5;
/// `0x0097EC70`: loops per cut (a 17th drops every cap of the cut).
pub const MAX_LOOPS: usize = 16;

/// One cap: triangles of split vertex ids (any winding: the caller orients
/// them), its ring's bounds in the plane frame.
#[derive(Debug, Clone, Default)]
pub struct Cap {
    pub triangles: Vec<[u32; 3]>,
    /// Bounds of the outer loop in the plane frame (x, z).
    pub min: Vec2,
    pub max: Vec2,
    /// A hole was bridged in.
    pub hole: bool,
}

/// The caps of one cut.
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub caps: Vec<Cap>,
    /// Loops kept (outer loops and holes).
    pub loops: usize,
    /// Why the exe would drop every cap of this cut, if it does.
    pub dropped: Option<&'static str>,
}

impl Caps {
    pub fn triangle_count(&self) -> usize {
        self.caps.iter().map(|c| c.triangles.len()).sum()
    }
}

/// The cut frame of `0x0097DF20`: the cutter matrix's origin and its X / Z
/// rows (in the mesh's space). A point's frame coordinates are
/// ((p − origin) · x, (p − origin) · z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub z: Vec3,
}

impl Frame {
    /// The frame of a cutter matrix `m` (rows X, Y = the plane normal, Z,
    /// origin `w`) as `0x00D8B880` keeps it.
    pub fn from_matrix(m: glam::Mat4) -> Frame {
        Frame { origin: m.w_axis.truncate(), x: m.x_axis.truncate().normalize_or_zero(), z: m.z_axis.truncate().normalize_or_zero() }
    }

    /// The same frame in the space `m` maps *from* (`m` = mesh → world).
    pub fn to_local(&self, m: glam::Mat4) -> Frame {
        let inv = m.inverse();
        Frame { origin: inv.transform_point3(self.origin), x: inv.transform_vector3(self.x).normalize_or_zero(), z: inv.transform_vector3(self.z).normalize_or_zero() }
    }

    /// No cutter matrix: origin 0, x = the plane's basis `u`, z = x ×
    /// normal (*inferred*).
    pub fn of_plane(plane: &Plane) -> Frame {
        let (u, _) = plane.basis();
        Frame { origin: Vec3::ZERO, x: u, z: u.cross(plane.normal) }
    }

    pub fn to_frame(&self, p: Vec3) -> Vec2 {
        let q = p - self.origin;
        Vec2::new(q.dot(self.x), q.dot(self.z))
    }

    /// The point of frame coordinates `m`, put on `plane`.
    pub fn point(&self, m: Vec2, plane: &Plane) -> Vec3 {
        let p = self.origin + self.x * m.x + self.z * m.y;
        p - plane.normal * plane.distance(p)
    }
}

struct Loop {
    /// Split vertex ids in walk order.
    ids: Vec<u32>,
    min: Vec2,
    max: Vec2,
    /// `+0x30`: Σ (p.z · prev.x − prev.z · p.x) > 0.
    flag: bool,
    /// `+0x28`: the larger half extent.
    half: f32,
    partner: Option<usize>,
    /// `+0x31`: a hole (or already capped).
    hole: bool,
}

/// Builds the caps of a cut: `positions` of the split vertices, `segments`
/// = the cut edge of every split triangle. `max_loops`: the exe's limit of
/// [`MAX_LOOPS`] per cap group (`None` when the segments are not one group).
pub fn build(positions: &[Vec3], segments: &[(u32, u32)], fr: &Frame, max_loops: Option<usize>) -> Caps {
    let mut caps = Caps::default();
    let p2 = |i: u32| fr.to_frame(positions[i as usize]);
    let p3 = |i: u32| positions[i as usize];

    let (segs, link) = match link_segments(positions, segments) {
        Ok(Some(l)) => l,
        Ok(None) => return caps,
        Err(why) => {
            caps.dropped = Some(why);
            return caps;
        }
    };
    let n = segs.len();

    // 0x0097EC70: walk the links into loops.
    let mut visited = vec![false; n];
    let mut left = n;
    let mut loops: Vec<Loop> = Vec::new();
    while left > 0 {
        let Some(start) = visited.iter().position(|v| !v) else { break };
        if max_loops.is_some_and(|m| loops.len() >= m) {
            return Caps { dropped: Some("more than 16 loops"), ..Caps::default() };
        }
        let ids = walk_loop(&segs, &link, &mut visited, &mut left, start, &p3);
        if ids.len() > 2 {
            // 0x0097C180: bounds, orientation, half size.
            let pts: Vec<Vec2> = ids.iter().map(|&i| p2(i)).collect();
            let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let mut sum = 0.0;
            let mut prev = *pts.last().unwrap();
            for &p in &pts {
                sum += p.y * prev.x - prev.y * p.x;
                min = min.min(p);
                max = max.max(p);
                prev = p;
            }
            let h = (max - min) * 0.5;
            loops.push(Loop { ids, min, max, flag: sum > 0.0, half: if h.x <= h.y { h.y } else { h.x }, partner: None, hole: false });
        }
    }
    caps.loops = loops.len();

    // 0x0097C4A0: holes.
    for i in 0..loops.len().saturating_sub(1) {
        if loops[i].partner.is_none() {
            for j in i + 1..loops.len() {
                if pair(&mut loops, i, j, &p2) {
                    break;
                }
            }
        }
    }

    // 0x009805D0 / 0x00980800: one cap per outer loop.
    for i in 0..loops.len() {
        if loops[i].hole {
            continue;
        }
        let o = &loops[i];
        let mut ring: Vec<u32>;
        match o.partner {
            None => ring = walk(&o.ids, 0, o.flag),
            Some(h) => {
                let hl = &loops[h];
                // 0x0097EDC0: the closest (outer, hole) pair; ties: the later.
                let (mut bi, mut bj, mut bd) = (0, 0, f32::MAX);
                for (a, &ia) in o.ids.iter().enumerate() {
                    for (b, &ib) in hl.ids.iter().enumerate() {
                        let d = p3(ia).distance_squared(p3(ib));
                        if d <= bd {
                            (bi, bj, bd) = (a, b, d);
                        }
                    }
                }
                ring = walk(&o.ids, bi, o.flag);
                ring.push(ring[0]);
                let inner = walk(&hl.ids, bj, !hl.flag);
                ring.push(inner[0]);
                ring.splice(o.ids.len() + 1..o.ids.len() + 1, inner);
            }
        }
        let triangles = ear_clip(&ring, (o.max * 2.0, &p2, &p3));
        caps.caps.push(Cap { triangles, min: o.min, max: o.max, hole: o.partner.is_some() });
        loops[i].hole = true;
    }
    caps
}

/// Segments (split vertex id pairs) and their end links.
type Links = (Vec<[u32; 2]>, Vec<[Option<(usize, usize)>; 2]>);

/// `0x0097EAA0` / `0x0097E930` (render) and `0x009722C0` / `0x00972150`
/// (per box): the segments longer than the point epsilon (length² >
/// 1e-10), each end of segment i linked to the nearest free end of a later
/// segment not already linked to i (ties: the later end, no distance
/// limit). `Ok(None)`: no segment; `Err`: an end found nothing to link to
/// (the exe then makes no loop at all).
fn link_segments(positions: &[Vec3], segments: &[(u32, u32)]) -> Result<Option<Links>, &'static str> {
    let p3 = |i: u32| positions[i as usize];
    let segs: Vec<[u32; 2]> = segments.iter().filter(|&&(a, b)| p3(a).distance_squared(p3(b)) > POINT_EPS2).map(|&(a, b)| [a, b]).collect();
    let n = segs.len();
    if n == 0 {
        return Ok(None);
    }
    let mut link = vec![[None::<(usize, usize)>; 2]; n];
    for i in 0..n - 1 {
        for k in 0..2 {
            if link[i][k].is_some() {
                continue;
            }
            let p = p3(segs[i][k]);
            let mut best: Option<(usize, usize)> = None;
            let mut best_d = f32::MAX;
            for (j, lj) in link.iter().enumerate().skip(i + 1) {
                if lj.iter().any(|l| l.is_some_and(|l| l.0 == i)) {
                    continue;
                }
                for (e, l) in lj.iter().enumerate() {
                    let d = p.distance_squared(p3(segs[j][e]));
                    if l.is_none() && d <= best_d {
                        best = Some((j, e));
                        best_d = d;
                    }
                }
            }
            let Some((j, e)) = best else { return Err("a segment end has no free end to link to") };
            link[i][k] = Some((j, e));
            link[j][e] = Some((i, k));
        }
    }
    Ok(Some((segs, link)))
}

/// `0x0097EC70` / `0x009723C0`: one loop from segment `start` (entering at
/// end 0, leaving through the other end), a point equal to the previous
/// one skipped; ends when every segment is used or the next one is.
fn walk_loop(segs: &[[u32; 2]], link: &[[Option<(usize, usize)>; 2]], visited: &mut [bool], left: &mut usize, start: usize, p3: &dyn Fn(u32) -> Vec3) -> Vec<u32> {
    let mut ids: Vec<u32> = Vec::new();
    let (mut s, mut e) = (start, 0usize);
    loop {
        let id = segs[s][e];
        if ids.last().is_none_or(|&l| p3(l).distance_squared(p3(id)) > 0.0) {
            ids.push(id);
        }
        *left -= 1;
        visited[s] = true;
        if *left == 0 {
            break;
        }
        match link[s][1 - e] {
            Some((ns, ne)) if !visited[ns] => (s, e) = (ns, ne),
            _ => break,
        }
    }
    ids
}

/// The cap of one cut box's collision part (the per-box job `0x00A1AA20`,
/// job kind 2 of `0x00A1AB40`; the render caps are [`build`]):
///
/// * stage 0 links the part's segments (`0x00974790` → `0x009722C0` /
///   `0x00972150`: the render path's rules);
/// * stage 1 walks one loop, from the first segment (`0x009732F0` →
///   `0x009723C0`); the other loops are not capped;
/// * stage 2 takes its bounds and winding (`0x00970C80`: Σ prev.x · p.z −
///   prev.z · p.x in the cut frame, > 0 sets the flag);
/// * stage 3 needs three points (`0x00973370`) and ear-clips the loop
///   (`0x009734F0` → `0x00972BF0`: copied backwards when the flag is set,
///   `0x0096F6F0` ring, `0x00972A10` clipping);
/// * stage 4 sums |det(a, b, c)| / 6 over the triangles (`0x00970E30` /
///   `0x00A05D20`) with their bounds;
/// * stage 5 (`0x00971BB0` → `0x00971120`) adds the triangles to the two
///   pieces' collision meshes: (c, b, a) on the first, as clipped on the
///   second.
///
/// Clipping starts from the point farthest from twice the loop's maximum
/// (*inferred* from the render path, whose `0x0097F0B0` caller passes it).
/// `None`: the exe makes no cap.
///
/// Original: 0x00A1AA20 (per-box cap job: 0x009722C0, 0x00972150, 0x009723C0, 0x00970C80, 0x00973370, 0x009734F0, 0x00972BF0)
pub fn box_cap(positions: &[Vec3], segments: &[(u32, u32)], fr: &Frame) -> Option<BoxCap> {
    let p2 = |i: u32| fr.to_frame(positions[i as usize]);
    let p3 = |i: u32| positions[i as usize];
    let (segs, link) = link_segments(positions, segments).ok()??;
    let mut visited = vec![false; segs.len()];
    let mut left = segs.len();
    let ids = walk_loop(&segs, &link, &mut visited, &mut left, 0, &p3);
    if ids.len() < 3 {
        return None;
    }
    let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let mut sum = 0.0;
    let mut prev = p2(*ids.last().unwrap());
    for &i in &ids {
        let p = p2(i);
        sum += prev.x * p.y - prev.y * p.x;
        min = min.min(p);
        max = max.max(p);
        prev = p;
    }
    let ring: Vec<u32> = if sum > 0.0 { ids.iter().rev().copied().collect() } else { ids };
    let triangles = ear_clip(&ring, (max * 2.0, &p2, &p3));
    let volume = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(p3);
            a.dot(b.cross(c)).abs() / 6.0
        })
        .sum();
    Some(BoxCap { triangles, min, max, volume })
}

/// [`box_cap`]'s result.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoxCap {
    /// As clipped (the second piece's winding; the first piece gets each
    /// triangle reversed).
    pub triangles: Vec<[u32; 3]>,
    /// The loop's bounds in the cut frame.
    pub min: Vec2,
    pub max: Vec2,
    /// Σ |det| / 6 of the triangles (`0x00970E30`).
    pub volume: f32,
}

/// `0x00979E80`: the loop from `start`, backwards when `reverse`.
fn walk(ids: &[u32], start: usize, reverse: bool) -> Vec<u32> {
    let n = ids.len();
    (0..n).map(|k| if reverse { ids[(start + n - k) % n] } else { ids[(start + k) % n] }).collect()
}

/// `0x00D8D890`: segment (p1, p2) crosses segment (p3, p4) (x / z).
fn crosses(p1: Vec2, p2: Vec2, p3: Vec2, p4: Vec2) -> bool {
    let f1 = (p2.y - p4.y) * (p1.x - p4.x) - (p1.y - p4.y) * (p2.x - p4.x);
    let f2 = (p1.x - p3.x) * (p2.y - p3.y) - (p1.y - p3.y) * (p2.x - p3.x);
    if f1 == 0.0 || f2 == 0.0 || f2 * f1 >= 0.0 {
        return false;
    }
    let f3 = (p3.x - p1.x) * (p4.y - p1.y) - (p3.y - p1.y) * (p4.x - p1.x);
    let f = f3 + f2 - f1;
    f3 != 0.0 && f != 0.0 && f * f3 < 0.0
}

/// `0x0097C2F0`: loops `a` and `b` (both unpaired) become outer and hole
/// when their bounds overlap and every point of the smaller one (by
/// [`Loop::half`]) is inside the larger one (crossings of the segment to
/// twice the outer loop's maximum).
fn pair(loops: &mut [Loop], a: usize, b: usize, p2: &dyn Fn(u32) -> Vec2) -> bool {
    let (la, lb) = (&loops[a], &loops[b]);
    if la.partner.is_some() || lb.partner.is_some() || la.max.x < lb.min.x || lb.max.x < la.min.x || la.max.y < lb.min.y || lb.max.y < la.min.y {
        return false;
    }
    let (o, h) = if la.half < lb.half { (b, a) } else { (a, b) };
    let far = loops[o].max * 2.0;
    let outer: Vec<Vec2> = loops[o].ids.iter().map(|&i| p2(i)).collect();
    for &id in &loops[h].ids {
        let p = p2(id);
        let mut inside = false;
        let mut prev = *outer.last().unwrap();
        for &q in &outer {
            if crosses(p, far, prev, q) {
                inside = !inside;
            }
            prev = q;
        }
        if !inside {
            return false;
        }
    }
    loops[o].partner = Some(h);
    loops[h].partner = Some(o);
    loops[h].hole = true;
    true
}

/// `0x0097F600`: ear clipping of a ring of split vertex ids (`0x00979EF0`
/// links it). Each round starts at the live point farthest from `far`
/// (`0x0097F0B0`; twice the outer loop's maximum), and walks on until an
/// ear: a convex corner (`0x0097F2A0`: half the x / z cross product < 0)
/// with no other ring point inside (`0x0097F3E0`). Ears with an edge of
/// length² ≤ 1e-10 are removed without a triangle (`0x0097F590`). After a
/// full turn without an ear, corners of area under 1e-5 are dropped too; a
/// third turn ends it.
fn ear_clip(ring: &[u32], (far, p2, p3): (Vec2, &dyn Fn(u32) -> Vec2, &dyn Fn(u32) -> Vec3)) -> Vec<[u32; 3]> {
    let n = ring.len();
    let mut tris = Vec::new();
    if n < 3 {
        return tris;
    }
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let mut dead = vec![false; n];
    let pts: Vec<Vec2> = ring.iter().map(|&i| p2(i)).collect();
    let farthest = |dead: &[bool]| -> Option<usize> {
        let mut best = None;
        let mut bd = f32::MIN;
        for i in 0..n {
            if !dead[i] {
                let d = (far - pts[i]).length_squared();
                if bd <= d {
                    best = Some(i);
                    bd = d;
                }
            }
        }
        best
    };
    let mut left = n;
    let mut degenerate_ok = false;
    let Some(mut cur) = farthest(&dead) else { return tris };
    let mut first = cur;
    let mut turns = 0;
    while left > 0 {
        let (a, b, c) = (prev[cur], cur, next[cur]);
        // 0x00D8D400 × 0.5.
        let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
        let area = ((pa.x - pc.x) * (pb.y - pc.y) - (pb.x - pc.x) * (pa.y - pc.y)) * 0.5;
        let state = if area < 0.0 {
            if contains_none(&pts, &next, &prev, cur, ring, p3) {
                1
            } else {
                0
            }
        } else if area.abs() < AREA_EPS && degenerate_ok {
            2
        } else {
            0
        };
        if state == 0 {
            cur = next[cur];
            if cur == first {
                if turns == 1 {
                    degenerate_ok = true;
                } else if turns == 2 {
                    break;
                }
                turns += 1;
            }
            continue;
        }
        if state == 1 {
            let (qa, qb, qc) = (p3(ring[a]), p3(ring[b]), p3(ring[c]));
            if qa.distance_squared(qb) > POINT_EPS2 && qb.distance_squared(qc) > POINT_EPS2 && qc.distance_squared(qa) > POINT_EPS2 {
                tris.push([ring[a], ring[b], ring[c]]);
            }
        }
        next[a] = c;
        prev[c] = a;
        dead[b] = true;
        left -= 1;
        match farthest(&dead) {
            Some(s) => {
                cur = s;
                first = s;
                turns = 0;
            }
            None => break,
        }
    }
    tris
}

/// `0x0097F3E0`: no ring point from `next(next(cur))` up to `prev(cur)` lies
/// in the corner's triangle (barycentrics with a 1e-5 margin, `0x0097F140`);
/// points of the triangle's own ids or within the point epsilon of a corner
/// are skipped.
fn contains_none(pts: &[Vec2], next: &[usize], prev: &[usize], cur: usize, ring: &[u32], p3: &dyn Fn(u32) -> Vec3) -> bool {
    let (a, b, c) = (prev[cur], cur, next[cur]);
    let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
    let ids = [ring[a], ring[b], ring[c]];
    let corners = ids.map(p3);
    let cross = |o: Vec2, p: Vec2, q: Vec2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    let full = cross(pc, pb, pa);
    let mut k = next[c];
    while k != a {
        let id = ring[k];
        let q = p3(id);
        if !ids.contains(&id) && corners.iter().all(|c| c.distance_squared(q) > POINT_EPS2) {
            let p = pts[k];
            // Weight of a: zero on (c, b), one at a; of b: zero on (a, c).
            let u = cross(pc, pb, p) / full;
            let v = cross(pa, pc, p) / cross(pa, pc, pb);
            if (-1e-5..=1.00001).contains(&u) && v >= -1e-5 && 1.0 - u - v >= -1e-5 {
                return false;
            }
        }
        k = next[k];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(pts: &[Vec3], tris: &[[u32; 3]]) -> f32 {
        tris.iter().map(|t| (pts[t[1] as usize] - pts[t[0] as usize]).cross(pts[t[2] as usize] - pts[t[0] as usize]).length() * 0.5).sum()
    }

    #[test]
    fn square_with_hole() {
        // Outer square 0..4 and inner square 1..3 on the plane y = 0.
        let pts: Vec<Vec3> = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (1.0, 1.0), (1.0, 3.0), (3.0, 3.0), (3.0, 1.0)]
            .iter()
            .map(|&(x, z)| Vec3::new(x, 0.0, z))
            .collect();
        let segs = vec![(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4)];
        let caps = build(&pts, &segs, &Frame::of_plane(&Plane::from_point_normal(Vec3::ZERO, Vec3::Y)), Some(MAX_LOOPS));
        assert_eq!(caps.loops, 2);
        assert_eq!(caps.caps.len(), 1);
        assert!(caps.caps[0].hole);
        // Annulus area 16 - 4 = 12.
        let a = area(&pts, &caps.caps[0].triangles);
        assert!((a - 12.0).abs() < 1e-4, "{a}");
    }

    #[test]
    fn links_nearest_ends_in_any_order() {
        // A concave L shape, segments shuffled and reversed, ends 1e-6 apart.
        let ring = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
        let mut pts = Vec::new();
        let mut segs = Vec::new();
        for k in [3, 0, 5, 1, 4, 2] {
            let (a, b) = (ring[k], ring[(k + 1) % 6]);
            let i = pts.len() as u32;
            pts.push(Vec3::new(a.0 + 1e-6, 0.0, a.1));
            pts.push(Vec3::new(b.0, 0.0, b.1));
            segs.push(if k % 2 == 0 { (i + 1, i) } else { (i, i + 1) });
        }
        let caps = build(&pts, &segs, &Frame::of_plane(&Plane::from_point_normal(Vec3::ZERO, Vec3::Y)), Some(MAX_LOOPS));
        assert_eq!((caps.loops, caps.caps.len()), (1, 1));
        let a = area(&pts, &caps.caps[0].triangles);
        assert!((a - 3.0).abs() < 1e-3, "{a}");
    }

    #[test]
    fn short_segments_make_no_cap() {
        let pts = vec![Vec3::ZERO, Vec3::X * 1e-6];
        let caps = build(&pts, &[(0, 1)], &Frame::of_plane(&Plane::from_point_normal(Vec3::ZERO, Vec3::Y)), Some(MAX_LOOPS));
        assert_eq!((caps.loops, caps.triangle_count()), (0, 0));
    }

    #[test]
    fn seventeen_loops_drop_every_cap() {
        let mut pts = Vec::new();
        let mut segs = Vec::new();
        for l in 0..17 {
            let o = l as f32 * 3.0;
            let i = pts.len() as u32;
            pts.extend([Vec3::new(o, 0.0, 0.0), Vec3::new(o + 1.0, 0.0, 0.0), Vec3::new(o, 0.0, 1.0)]);
            segs.extend([(i, i + 1), (i + 1, i + 2), (i + 2, i)]);
        }
        let plane = Plane::from_point_normal(Vec3::ZERO, Vec3::Y);
        assert_eq!(build(&pts, &segs, &Frame::of_plane(&plane), Some(MAX_LOOPS)).caps.len(), 0);
        assert_eq!(build(&pts, &segs, &Frame::of_plane(&plane), None).caps.len(), 17);
        assert_eq!(build(&pts[..48], &segs[..48], &Frame::of_plane(&plane), Some(MAX_LOOPS)).caps.len(), 16);
    }
}
