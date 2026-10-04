//! Cut faces: the cut edges of a slice chained into closed loops on the
//! plane, nested loops turned into holes, each region triangulated.

use crate::Plane;
use glam::{DVec2, Vec3};
use std::collections::HashMap;

/// Cap triangles (split vertex ids, any winding: the caller orients them).
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub triangles: Vec<[u32; 3]>,
    pub loops: usize,
    pub open_chains: usize,
}

/// Welds points closer than `eps` (spatial hash with neighbour lookup).
struct Welder {
    eps: f32,
    cells: HashMap<(i64, i64, i64), Vec<u32>>,
}

impl Welder {
    fn new(eps: f32) -> Welder {
        Welder { eps: eps.max(1e-7), cells: HashMap::new() }
    }

    fn cell(&self, p: Vec3) -> (i64, i64, i64) {
        let q = p / self.eps;
        (q.x.floor() as i64, q.y.floor() as i64, q.z.floor() as i64)
    }

    /// Canonical id for point `id` at `p` (the first point within `eps`).
    fn weld(&mut self, id: u32, p: Vec3, positions: &[Vec3]) -> u32 {
        let c = self.cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(v) = self.cells.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) {
                        if let Some(&q) = v.iter().find(|&&q| positions[q as usize].distance_squared(p) <= self.eps * self.eps) {
                            return q;
                        }
                    }
                }
            }
        }
        self.cells.entry(c).or_default().push(id);
        id
    }
}

/// Builds the cap of a slice: `positions` of the split vertices, `segments`
/// = cut edges in the above piece's boundary direction.
pub fn build(positions: &[Vec3], segments: &[(u32, u32)], plane: &Plane, weld: f32, close_gap: f32) -> Caps {
    let mut caps = Caps::default();
    if segments.is_empty() {
        return caps;
    }
    // Weld the end points.
    let mut welder = Welder::new(weld);
    let mut canon: HashMap<u32, u32> = HashMap::new();
    let mut c = |i: u32| -> u32 { *canon.entry(i).or_insert_with(|| welder.weld(i, positions[i as usize], positions)) };
    let mut segs: Vec<(u32, u32)> = segments.iter().map(|&(a, b)| (c(a), c(b))).filter(|(a, b)| a != b).collect();
    // Back-to-back faces (double-sided sheets) cut into opposite segment
    // pairs: they enclose nothing.
    {
        let mut count: HashMap<(u32, u32), i32> = HashMap::new();
        for &(a, b) in &segs {
            *count.entry((a, b)).or_default() += 1;
        }
        let mut keep = Vec::with_capacity(segs.len());
        for &(a, b) in &segs {
            let fwd = count.get(&(a, b)).copied().unwrap_or(0);
            let back = count.get(&(b, a)).copied().unwrap_or(0);
            if fwd > 0 && back > 0 {
                // Cancel one of each.
                *count.get_mut(&(a, b)).unwrap() -= 1;
                *count.get_mut(&(b, a)).unwrap() -= 1;
                continue;
            }
            if fwd > 0 {
                *count.get_mut(&(a, b)).unwrap() -= 1;
                keep.push((a, b));
            }
        }
        segs = keep;
    }
    if segs.is_empty() {
        return caps;
    }

    // Chain into loops.
    let mut out: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, &(a, _)) in segs.iter().enumerate() {
        out.entry(a).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut loops: Vec<Vec<u32>> = Vec::new();
    let mut chains: Vec<Vec<u32>> = Vec::new();
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (first, mut cur) = segs[start];
        let mut path = vec![first];
        let mut closed = false;
        for _ in 0..segs.len() {
            if cur == first {
                closed = true;
                break;
            }
            path.push(cur);
            let next = out.get(&cur).and_then(|v| v.iter().copied().find(|&s| !used[s]));
            match next {
                Some(s) => {
                    used[s] = true;
                    cur = segs[s].1;
                }
                None => break,
            }
        }
        if closed {
            loops.push(path);
        } else {
            chains.push(path);
        }
    }
    // Open chains: join chains end to start while the gap is small, then
    // close what is nearly closed (meshes that are not watertight).
    let gap = |a: u32, b: u32| positions[a as usize].distance(positions[b as usize]);
    let extent = |p: &[u32]| {
        let (lo, hi) = p.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), &i| (lo.min(positions[i as usize]), hi.max(positions[i as usize])));
        (hi - lo).length()
    };
    let mut merged = true;
    while merged && chains.len() > 1 {
        merged = false;
        'outer: for i in 0..chains.len() {
            let end = *chains[i].last().unwrap();
            let tol = (extent(&chains[i]) * close_gap).max(weld * 4.0);
            let mut best: Option<(usize, f32)> = None;
            for (j, ch) in chains.iter().enumerate() {
                if i == j {
                    continue;
                }
                let g = gap(end, ch[0]);
                if g <= tol && best.is_none_or(|b| g < b.1) {
                    best = Some((j, g));
                }
            }
            if let Some((j, _)) = best {
                let tail = chains.remove(j);
                let i = if j < i { i - 1 } else { i };
                chains[i].extend(tail);
                merged = true;
                break 'outer;
            }
        }
    }
    for ch in chains {
        let tol = (extent(&ch) * close_gap).max(weld * 4.0);
        if ch.len() >= 3 && gap(*ch.last().unwrap(), ch[0]) <= tol {
            loops.push(ch);
        } else {
            caps.open_chains += 1;
        }
    }

    // Project onto the plane.
    let (u, v) = plane.basis();
    let to2 = |i: u32| {
        let p = positions[i as usize];
        DVec2::new(p.dot(u) as f64, p.dot(v) as f64)
    };
    struct Ring {
        ids: Vec<u32>,
        pts: Vec<DVec2>,
        area: f64,
    }
    let mut rings: Vec<Ring> = loops
        .into_iter()
        .filter(|l| l.len() >= 3)
        .map(|ids| {
            let pts: Vec<DVec2> = ids.iter().map(|&i| to2(i)).collect();
            let area = signed_area(&pts);
            Ring { ids, pts, area }
        })
        .filter(|r| r.area.abs() > 1e-10)
        .collect();
    caps.loops = rings.len();
    rings.sort_by(|a, b| b.area.abs().total_cmp(&a.area.abs()));
    // Nesting depth: rings containing this one (larger ones come first).
    let n = rings.len();
    let mut parent = vec![usize::MAX; n];
    let mut depth = vec![0usize; n];
    for i in 0..n {
        let probe = interior_probe(&rings[i].pts);
        for j in (0..i).rev() {
            if point_in_polygon(probe, &rings[j].pts) {
                depth[i] = depth[j] + 1;
                parent[i] = j;
                break;
            }
        }
    }
    let mut ec = earcut::Earcut::<f64>::new();
    let mut out_idx: Vec<u32> = Vec::new();
    for i in 0..n {
        if depth[i] % 2 == 1 {
            continue;
        }
        let holes: Vec<usize> = (0..n).filter(|&h| parent[h] == i && depth[h] % 2 == 1).collect();
        let mut data: Vec<[f64; 2]> = rings[i].pts.iter().map(|p| [p.x, p.y]).collect();
        let mut ids: Vec<u32> = rings[i].ids.clone();
        let mut hole_starts: Vec<u32> = Vec::new();
        for &h in &holes {
            hole_starts.push(data.len() as u32);
            data.extend(rings[h].pts.iter().map(|p| [p.x, p.y]));
            ids.extend_from_slice(&rings[h].ids);
        }
        ec.earcut(data.iter().copied(), &hole_starts, &mut out_idx);
        let first = caps.triangles.len();
        let (tris, _) = out_idx.as_chunks::<3>();
        for t in tris {
            let tri = [ids[t[0] as usize], ids[t[1] as usize], ids[t[2] as usize]];
            if tri[0] != tri[1] && tri[1] != tri[2] && tri[0] != tri[2] {
                caps.triangles.push(tri);
            }
        }
        // Earcut drops collinear ring points; put them back on the edges
        // they sit on so the cap shares every edge with the piece's sides
        // (no T-junctions: no cracks, and later cuts chain cleanly).
        let used: std::collections::HashSet<u32> = caps.triangles[first..].iter().flatten().copied().collect();
        let dropped: Vec<u32> = ids.iter().copied().filter(|i| !used.contains(i)).collect();
        for p in dropped {
            reinsert(&mut caps.triangles, first, p, positions);
        }
    }
    caps
}

/// Splits the cap triangle (from index `first`) whose edge passes through
/// point `p` into two at `p`.
fn reinsert(tris: &mut Vec<[u32; 3]>, first: usize, p: u32, positions: &[Vec3]) {
    let pp = positions[p as usize];
    for ti in first..tris.len() {
        let t = tris[ti];
        for k in 0..3 {
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let (pa, pb) = (positions[a as usize], positions[b as usize]);
            let ab = pb - pa;
            let len2 = ab.length_squared();
            if len2 < 1e-14 {
                continue;
            }
            let s = (pp - pa).dot(ab) / len2;
            if s <= 1e-4 || s >= 1.0 - 1e-4 {
                continue;
            }
            let off = (pp - (pa + ab * s)).length_squared();
            if off > len2 * 1e-8 {
                continue;
            }
            // (a, b, c) → (a, p, c) + (p, b, c): same winding.
            tris[ti] = [a, p, c];
            tris.push([p, b, c]);
            return;
        }
    }
}

fn signed_area(p: &[DVec2]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (q, r) = (p[i], p[(i + 1) % p.len()]);
        a += q.x * r.y - r.x * q.y;
    }
    a * 0.5
}

/// A point just inside the ring near its first vertex (vertices of nested
/// rings may touch the outer ring; the probe avoids sitting on it).
fn interior_probe(p: &[DVec2]) -> DVec2 {
    // Centroid of the first ear-ish triangle, nudged towards the ring centre.
    let c = p.iter().fold(DVec2::ZERO, |a, &q| a + q) / p.len() as f64;
    let a = p[0];
    let b = p[1 % p.len()];
    let m = (a + b) * 0.5;
    let probe = m + (c - m) * 1e-3;
    if point_in_polygon(probe, p) {
        probe
    } else {
        m - (c - m) * 1e-3
    }
}

/// Even-odd point in polygon.
fn point_in_polygon(pt: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > pt.y) != (b.y > pt.y) && pt.x < (b.x - a.x) * (pt.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_with_hole() {
        // Outer square 0..4 and inner square 1..3 on the plane y = 0.
        let pts: Vec<Vec3> = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0), (1.0, 1.0), (1.0, 3.0), (3.0, 3.0), (3.0, 1.0)]
            .iter()
            .map(|&(x, z)| Vec3::new(x, 0.0, z))
            .collect();
        let segs = vec![(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4)];
        let plane = Plane::from_point_normal(Vec3::ZERO, Vec3::Y);
        let caps = build(&pts, &segs, &plane, 1e-4, 0.05);
        assert_eq!(caps.loops, 2);
        // Annulus area 16 - 4 = 12.
        let area: f32 = caps.triangles.iter().map(|t| (pts[t[1] as usize] - pts[t[0] as usize]).cross(pts[t[2] as usize] - pts[t[0] as usize]).length() * 0.5).sum();
        assert!((area - 12.0).abs() < 1e-4, "{area}");
    }

    #[test]
    fn welds_and_closes_nearly_closed_chains() {
        // A square whose last edge stops 1 mm short of the start, with
        // duplicated end points 1e-6 apart.
        let pts = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0 + 1e-6, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 0.001),
        ];
        let segs = vec![(0, 1), (2, 3), (3, 4), (4, 5)];
        let caps = build(&pts, &segs, &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), 1e-4, 0.05);
        assert_eq!((caps.loops, caps.open_chains), (1, 0));
        assert!(!caps.triangles.is_empty());
    }

    #[test]
    fn opposite_segments_cancel() {
        let pts = vec![Vec3::ZERO, Vec3::X];
        let caps = build(&pts, &[(0, 1), (1, 0)], &Plane::from_point_normal(Vec3::ZERO, Vec3::Y), 1e-4, 0.05);
        assert_eq!((caps.loops, caps.open_chains, caps.triangles.len()), (0, 0, 0));
    }
}
