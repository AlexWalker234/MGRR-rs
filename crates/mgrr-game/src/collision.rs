//! The stage's static collision: the rooms' `<room>_<n>_col.hkx` and the
//! placed objects' `<obj>_col.hkx` (`mgrr_formats::hkx`), turned into one
//! triangle soup with a bounding-volume hierarchy, and the queries the
//! player needs: ray casts, swept spheres (the character capsule is three
//! spheres on its axis) and sphere overlaps (depenetration).
//!
//! DEVIATION: the game queries Havok (`hkpWorld` with MOPP trees over convex
//! hulls and compressed meshes, an `hkpCharacterProxy` for the player). We
//! keep the same geometry (hulls triangulated from their planes, meshes as
//! decoded) but our own BVH and casts; MOPP code is not interpreted (it is
//! only an acceleration structure). Collision layers come from the body
//! names (`<room>_ATARI_COL.M<material>F<flags>_<kind>`); the filter values
//! in the files are all 0. See `docs/formats/hkx.md` and `docs/player.md`.

use crate::game::GameVfs;
use anyhow::Result;
use bevy::prelude::*;
use mgrr_formats::dat::Dat;
use mgrr_formats::hkx::physics::{convex_triangles, PhysicsScene, Shape};

/// One triangle with its (unit) normal and owning body.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tri {
    pub a: Vec3,
    pub b: Vec3,
    pub c: Vec3,
    pub n: Vec3,
    pub body: u32,
    /// From a convex shape (hull, box, capsule, sphere): `n` points out of
    /// it. Havok's convex ray casts only enter such a shape (a ray starting
    /// inside it reports nothing); mesh triangles are hit from both sides.
    pub solid: bool,
}

/// A rigid body the triangles came from.
#[derive(Debug, Clone)]
pub struct BodyInfo {
    pub name: String,
    /// `M###` of the name (surface material), when present.
    pub material: Option<u16>,
    /// `F###` of the name, when present.
    pub flags: Option<u16>,
    /// The scene node's `hkAttr` group (`0x008F92A0`): `MainAttrValue`
    /// (the surface attribute) and `FlagValue` (the bits the parkour probes
    /// test: `0x800` avoid, `0x20000` sliding, `0x40000` dive roll,
    /// `0x800000` long cliff, `0x2000000` wall avoid). 0 without one.
    pub main_attr: u32,
    pub attr_flags: u32,
    pub source: String,
    /// Placed object the body belongs to (index into `StageInfo::objects`);
    /// `None` for room collision.
    pub instance: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
struct Node {
    min: Vec3,
    max: Vec3,
    /// Leaf: first triangle index; inner: right child (left = this + 1).
    index: u32,
    /// Triangle count (0 = inner node).
    count: u32,
}

/// A hit of a cast.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Fraction of the cast (0..1) or distance for rays.
    pub t: f32,
    pub point: Vec3,
    /// Surface normal facing the caster.
    pub normal: Vec3,
    pub tri: u32,
}

/// Triangles of keyframed bodies in their rest pose (`CollisionWorld::movable`).
#[derive(Debug, Clone, Default)]
pub struct Movable {
    tris: Vec<(u32, Tri)>,
}

/// The stage's collision geometry.
#[derive(Resource, Default)]
pub struct CollisionWorld {
    pub tris: Vec<Tri>,
    pub bodies: Vec<BodyInfo>,
    nodes: Vec<Node>,
    /// Bodies switched off (objects cut to pieces); their triangles are
    /// skipped by every query.
    disabled: Vec<bool>,
    /// Bodies of rooms the running sub-phase does not show
    /// (`set_shown_rooms`); skipped like `disabled`.
    room_hidden: Vec<bool>,
    /// Bodies the player proxy passes through: their `FlagValue` puts them on
    /// a layer the group filter keeps apart from layer 6
    /// (`collision_layers::blocks_player`); filled by `build`.
    player_pass: Vec<bool>,
}

const LEAF: usize = 4;

/// Parses `M003F000` out of a body name.
/// The `hkAttr` attribute groups of an `.hkx`'s scene nodes by node name
/// (the rigid body of the same name): (`MainAttrValue`, `FlagValue`).
fn hk_attrs(bytes: &[u8]) -> std::collections::HashMap<String, (u32, u32)> {
    let mut out = std::collections::HashMap::new();
    let Ok(f) = mgrr_formats::hkx::HkxFile::parse(bytes) else { return out };
    let int = |o: Option<usize>| o.and_then(|i| f.object(i)).and_then(|v| v.array("ints").first().and_then(|x| x.as_int())).unwrap_or(0) as u32;
    for (_, n) in f.of_class("hkxNode") {
        let Some(name) = n.str("name") else { continue };
        for g in n.array("attributeGroups").iter().filter_map(|g| g.as_object().and_then(|i| f.object(i))) {
            if g.str("name") != Some("hkAttr") {
                continue;
            }
            let (mut main, mut flags) = (0, 0);
            for a in g.array("attributes").iter().filter_map(|a| a.as_struct()) {
                match a.str("name") {
                    Some("MainAttrValue") => main = int(a.object("value")),
                    Some("FlagValue") => flags = int(a.object("value")),
                    _ => {}
                }
            }
            out.insert(name.to_string(), (main, flags));
        }
    }
    out
}

fn name_codes(name: &str) -> (Option<u16>, Option<u16>) {
    let code = |key: char| -> Option<u16> {
        let after = name.split('.').nth(1).unwrap_or(name);
        let i = after.find(key)?;
        let digits: String = after[i + 1..].chars().take_while(|c| c.is_ascii_digit()).collect();
        (digits.len() == 3).then(|| digits.parse().ok()).flatten()
    };
    (code('M'), code('F'))
}

impl CollisionWorld {
    /// Adds every rigid body of an `.hkx` placed by `transform`. Bodies whose
    /// name marks a non-solid volume (the kill floor `DEADFLOOR`) and the
    /// destroyed variants of breakables (`*_dam*`) are skipped.
    pub fn add_hkx(&mut self, bytes: &[u8], transform: Mat4, source: &str, instance: Option<u32>) -> Result<usize> {
        let scene = PhysicsScene::parse(bytes)?;
        let attrs = hk_attrs(bytes);
        let mut added = 0;
        for b in &scene.bodies {
            let lower = b.name.to_ascii_lowercase();
            if lower.contains("deadfloor") || lower.contains("_dam") {
                continue;
            }
            // DEVIATION: owner report "also there is another invisible wall when the
            // chase sequence starts". ra1a's `_hvk_conmesh_off` blocks the pa15 chase
            // street at x≈149; the exe has no "conmesh" string, so how retail disables
            // it was not found. Skipped until that is decompiled.
            if lower.ends_with("conmesh_off") {
                continue;
            }
            let body = self.bodies.len() as u32;
            let (material, flags) = name_codes(&b.name);
            let (main_attr, attr_flags) = attrs.get(&b.name).copied().unwrap_or((0, 0));
            self.bodies.push(BodyInfo { name: b.name.clone(), material, flags, main_attr, attr_flags, source: source.to_string(), instance });
            self.disabled.push(false);
            let base = transform * Mat4::from_cols_array(&b.transform);
            let mut push = |t: [[f32; 3]; 3], m: &Mat4, centre: Option<Vec3>| {
                let [a, bb, c] = t.map(|p| m.transform_point3(Vec3::from(p)));
                let mut n = (bb - a).cross(c - a);
                if n.length_squared() > 1e-12 {
                    // A convex leaf's faces point away from its centre.
                    if let Some(o) = centre {
                        if n.dot((a + bb + c) / 3.0 - m.transform_point3(o)) < 0.0 {
                            n = -n;
                        }
                    }
                    self.tris.push(Tri { a, b: bb, c, n: n.normalize(), body, solid: centre.is_some() });
                    added += 1;
                }
            };
            let mean = |v: &[[f32; 3]]| v.iter().fold(Vec3::ZERO, |s, p| s + Vec3::from(*p)) / v.len().max(1) as f32;
            b.shape.visit_leaves(mgrr_formats::hkx::physics::IDENTITY, &mut |s, m| {
                let m = base * Mat4::from_cols_array(&m);
                match s {
                    Shape::ConvexVertices { vertices, planes, .. } => {
                        let o = mean(vertices);
                        for t in convex_triangles(vertices, planes) {
                            push(t, &m, Some(o));
                        }
                    }
                    Shape::Mesh { triangles } => {
                        for t in triangles {
                            push(*t, &m, None);
                        }
                    }
                    Shape::Box { half_extents: h, .. } => {
                        let v: Vec<[f32; 3]> = (0..8).map(|i| [if i & 1 != 0 { h[0] } else { -h[0] }, if i & 2 != 0 { h[1] } else { -h[1] }, if i & 4 != 0 { h[2] } else { -h[2] }]).collect();
                        let planes = [[1.0, 0.0, 0.0, -h[0]], [-1.0, 0.0, 0.0, -h[0]], [0.0, 1.0, 0.0, -h[1]], [0.0, -1.0, 0.0, -h[1]], [0.0, 0.0, 1.0, -h[2]], [0.0, 0.0, -1.0, -h[2]]];
                        for t in convex_triangles(&v, &planes) {
                            push(t, &m, Some(Vec3::ZERO));
                        }
                    }
                    Shape::Capsule { a, b, radius } | Shape::Cylinder { a, b, radius } => {
                        let o = (Vec3::from(*a) + Vec3::from(*b)) * 0.5;
                        for t in tube(Vec3::from(*a), Vec3::from(*b), *radius) {
                            push(t, &m, Some(o));
                        }
                    }
                    Shape::Sphere { radius } => {
                        for t in tube(Vec3::ZERO, Vec3::ZERO, *radius) {
                            push(t, &m, Some(Vec3::ZERO));
                        }
                    }
                    _ => {}
                }
            });
        }
        Ok(added)
    }

    /// Builds the hierarchy (call after adding everything).
    pub fn build(&mut self) {
        self.nodes.clear();
        self.player_pass = self.bodies.iter().map(|b| !crate::collision_layers::blocks_player(&b.name, b.attr_flags)).collect();
        if self.tris.is_empty() {
            return;
        }
        // Debug aid: `MGRR_COL_LIST=musen` lists the bodies whose name holds
        // it, with their bounds.
        if let Ok(sub) = std::env::var("MGRR_COL_LIST") {
            for (i, b) in self.bodies.iter().enumerate().filter(|(_, b)| b.name.contains(sub.as_str())) {
                let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for t in self.tris.iter().filter(|t| t.body as usize == i) {
                    lo = lo.min(t.a).min(t.b).min(t.c);
                    hi = hi.max(t.a).max(t.b).max(t.c);
                }
                info!("collision body {} ({}): {lo:.1?} .. {hi:.1?}", b.name, b.source);
            }
        }
        let mut order: Vec<u32> = (0..self.tris.len() as u32).collect();
        let centroids: Vec<Vec3> = self.tris.iter().map(|t| (t.a + t.b + t.c) / 3.0).collect();
        self.nodes.reserve(self.tris.len() / LEAF * 2 + 1);
        self.build_node(&mut order, 0, &centroids);
        // Reorder the triangles so leaves index contiguous ranges.
        let tris: Vec<Tri> = order.iter().map(|&i| self.tris[i as usize]).collect();
        self.tris = tris;
    }

    fn build_node(&mut self, order: &mut [u32], first: usize, centroids: &[Vec3]) -> usize {
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let (mut cmin, mut cmax) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for &i in order.iter() {
            let t = &self.tris[i as usize];
            min = min.min(t.a).min(t.b).min(t.c);
            max = max.max(t.a).max(t.b).max(t.c);
            cmin = cmin.min(centroids[i as usize]);
            cmax = cmax.max(centroids[i as usize]);
        }
        let me = self.nodes.len();
        self.nodes.push(Node { min, max, index: first as u32, count: order.len() as u32 });
        if order.len() <= LEAF {
            return me;
        }
        let ext = cmax - cmin;
        let axis = if ext.x >= ext.y && ext.x >= ext.z { 0 } else if ext.y >= ext.z { 1 } else { 2 };
        let mid = order.len() / 2;
        order.select_nth_unstable_by(mid, |&a, &b| centroids[a as usize][axis].total_cmp(&centroids[b as usize][axis]));
        let (l, r) = order.split_at_mut(mid);
        self.build_node(l, first, centroids);
        let right = self.build_node(r, first + mid, centroids);
        self.nodes[me].count = 0;
        self.nodes[me].index = right as u32;
        me
    }

    /// Calls `f` for every triangle whose leaf box overlaps `[lo, hi]`.
    fn query(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(u32, &Tri)) {
        if self.nodes.is_empty() {
            return;
        }
        let mut stack = vec![0usize];
        while let Some(n) = stack.pop() {
            let node = self.nodes[n];
            if node.max.x < lo.x || node.min.x > hi.x || node.max.y < lo.y || node.min.y > hi.y || node.max.z < lo.z || node.min.z > hi.z {
                continue;
            }
            if node.count > 0 {
                for i in node.index..node.index + node.count {
                    let t = &self.tris[i as usize];
                    if !self.body_disabled(t.body) {
                        f(i, t);
                    }
                }
            } else {
                stack.push(n + 1);
                stack.push(node.index as usize);
            }
        }
    }

    /// Nearest hit of a ray (two-sided), `t` = distance along `dir` (unit).
    pub fn raycast(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<Hit> {
        let end = origin + dir * max;
        let mut best: Option<Hit> = None;
        self.query(origin.min(end), origin.max(end), |i, t| {
            if let Some(d) = ray_triangle(origin, dir, t) {
                if d <= max && best.is_none_or(|b| d < b.t) {
                    let n = if t.n.dot(dir) > 0.0 { -t.n } else { t.n };
                    best = Some(Hit { t: d, point: origin + dir * d, normal: n, tri: i });
                }
            }
        });
        best
    }

    /// A room's invisible wall (`ra04_musen_10.musen_10`): bounds for the
    /// player only (*inferred* from the names: the boss's beams and RAY's
    /// leaps cross them).
    pub fn invisible_wall(b: &BodyInfo) -> bool {
        b.name.contains("musen")
    }

    /// `raycast` past the triangles whose body `skip` accepts (e.g. the
    /// rooms' invisible walls `<room>_musen_*`, which only hold the player).
    pub fn raycast_except(&self, origin: Vec3, dir: Vec3, max: f32, skip: impl Fn(&BodyInfo) -> bool) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let end = origin + dir * max;
        self.query(origin.min(end), origin.max(end), |i, t| {
            if self.bodies.get(t.body as usize).is_some_and(&skip) {
                return;
            }
            if let Some(d) = ray_triangle(origin, dir, t) {
                if d <= max && best.is_none_or(|b| d < b.t) {
                    let n = if t.n.dot(dir) > 0.0 { -t.n } else { t.n };
                    best = Some(Hit { t: d, point: origin + dir * d, normal: n, tri: i });
                }
            }
        });
        best
    }

    /// The engine's ray cast (`BehaviorUtility::checkRay` `0x00A86290` →
    /// `RayCastSingleHitWork` / `RayCastMultiHitWork` → `hkpWorld::castRay`
    /// `0x01193350` / `0x01193290` with Havok's closest / all-hits
    /// collectors `0x0114F770` / `0x0112C0B0`, which take every hit; the
    /// works drop only disabled bodies `0x0090A5D0`): mesh triangles from
    /// both sides, convex shapes only where the ray enters them. All hits
    /// within `max`, nearest first.
    pub fn raycast_havok_all(&self, origin: Vec3, dir: Vec3, max: f32) -> Vec<Hit> {
        let end = origin + dir * max;
        let mut out = Vec::new();
        self.query(origin.min(end), origin.max(end), |i, t| {
            if t.solid && t.n.dot(dir) >= 0.0 {
                return;
            }
            if let Some(d) = ray_triangle(origin, dir, t) {
                if d <= max {
                    let n = if t.n.dot(dir) > 0.0 { -t.n } else { t.n };
                    out.push(Hit { t: d, point: origin + dir * d, normal: n, tri: i });
                }
            }
        });
        out.sort_by(|a, b| a.t.total_cmp(&b.t));
        out
    }

    /// `raycast_havok_all`'s nearest hit.
    pub fn raycast_havok(&self, origin: Vec3, dir: Vec3, max: f32) -> Option<Hit> {
        let end = origin + dir * max;
        let mut best: Option<Hit> = None;
        self.query(origin.min(end), origin.max(end), |i, t| {
            if t.solid && t.n.dot(dir) >= 0.0 {
                return;
            }
            if let Some(d) = ray_triangle(origin, dir, t) {
                if d <= max && best.is_none_or(|b| d < b.t) {
                    let n = if t.n.dot(dir) > 0.0 { -t.n } else { t.n };
                    best = Some(Hit { t: d, point: origin + dir * d, normal: n, tri: i });
                }
            }
        });
        best
    }

    /// Sweeps a sphere from `center` by `delta`; `t` is the fraction of
    /// `delta` travelled at first contact. Triangles the sphere already
    /// intersects at the start are ignored when it moves away from them.
    pub fn sweep_sphere(&self, center: Vec3, radius: f32, delta: Vec3) -> Option<Hit> {
        let end = center + delta;
        let r = Vec3::splat(radius);
        let mut best: Option<Hit> = None;
        self.query(center.min(end) - r, center.max(end) + r, |i, t| {
            if self.player_passes(t.body) {
                return;
            }
            if let Some((frac, point, normal)) = sphere_triangle_toi(center, radius, delta, t) {
                if best.is_none_or(|b| frac < b.t) {
                    best = Some(Hit { t: frac, point, normal, tri: i });
                }
            }
        });
        best
    }

    /// `sweep_sphere` past the triangles whose body `skip` accepts (the
    /// camera's casts ignore the player-only invisible walls).
    pub fn sweep_sphere_except(&self, center: Vec3, radius: f32, delta: Vec3, skip: impl Fn(&BodyInfo) -> bool) -> Option<Hit> {
        let end = center + delta;
        let r = Vec3::splat(radius);
        let mut best: Option<Hit> = None;
        self.query(center.min(end) - r, center.max(end) + r, |i, t| {
            if self.bodies.get(t.body as usize).is_some_and(&skip) {
                return;
            }
            if let Some((frac, point, normal)) = sphere_triangle_toi(center, radius, delta, t) {
                if best.is_none_or(|b| frac < b.t) {
                    best = Some(Hit { t: frac, point, normal, tri: i });
                }
            }
        });
        best
    }

    /// Penetrations of a sphere: (push-out direction, depth) per triangle.
    /// `sweep_sphere` and this are the player proxy's queries (layer 6), so
    /// both skip `player_passes` bodies.
    pub fn sphere_contacts(&self, center: Vec3, radius: f32, out: &mut Vec<(Vec3, f32, u32)>) {
        out.clear();
        let r = Vec3::splat(radius);
        self.query(center - r, center + r, |i, t| {
            if self.player_passes(t.body) {
                return;
            }
            let p = closest_point_triangle(center, t.a, t.b, t.c);
            let d = center - p;
            let dist2 = d.length_squared();
            if dist2 < radius * radius {
                let dist = dist2.sqrt();
                let n = if dist > 1e-6 {
                    d / dist
                } else if t.n.dot(center - t.a) >= 0.0 {
                    t.n
                } else {
                    -t.n
                };
                out.push((n, radius - dist, i));
            }
        });
    }

    /// Whether the player proxy's sweeps and contacts skip `body`.
    pub fn player_passes(&self, body: u32) -> bool {
        self.player_pass.get(body as usize).copied().unwrap_or(false)
    }

    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    pub fn body_of(&self, tri: u32) -> Option<&BodyInfo> {
        self.tris.get(tri as usize).and_then(|t| self.bodies.get(t.body as usize))
    }

    /// Switches off the collision of placed object `instance` (it was cut to
    /// pieces; the pieces collide in the piece physics instead).
    pub fn disable_instance(&mut self, instance: u32) -> usize {
        let mut n = 0;
        if self.disabled.len() < self.bodies.len() {
            self.disabled.resize(self.bodies.len(), false);
        }
        for (b, d) in self.bodies.iter().zip(self.disabled.iter_mut()) {
            if b.instance == Some(instance) && !*d {
                *d = true;
                n += 1;
            }
        }
        n
    }

    /// The electromagnetic barrier bodies of battle area `area`: their
    /// names hold `_BA%03d` or `_ba%03d` (`BattleRegionManagerImplement`
    /// `0x00401DE0` / `0x00401980` → the room bodies by name `0x009357C0`),
    /// e.g. `ra03_bar_ATARI_COL._BA001`.
    pub fn battle_area(b: &BodyInfo, area: u32) -> bool {
        b.name.contains(&format!("_BA{area:03}")) || b.name.contains(&format!("_ba{area:03}"))
    }

    /// Any battle area's barrier body (`_BA` / `_ba` and three digits).
    pub fn barrier(b: &BodyInfo) -> bool {
        let n = b.name.as_bytes();
        n.windows(6).any(|w| (w[..3] == *b"_BA" || w[..3] == *b"_ba") && w[3..].iter().all(u8::is_ascii_digit))
    }

    /// Switches the bodies `pick` accepts on or off; how many changed.
    pub fn set_bodies(&mut self, pick: impl Fn(&BodyInfo) -> bool, enabled: bool) -> usize {
        if self.disabled.len() < self.bodies.len() {
            self.disabled.resize(self.bodies.len(), false);
        }
        let mut n = 0;
        for (b, d) in self.bodies.iter().zip(self.disabled.iter_mut()) {
            if pick(b) && *d == enabled {
                *d = !enabled;
                n += 1;
            }
        }
        n
    }

    /// The triangles of the bodies `pick` accepts, as they stand now (their
    /// rest pose), for [`CollisionWorld::move_bodies`]. Call after `build`.
    pub fn movable(&self, pick: impl Fn(&BodyInfo) -> bool) -> Movable {
        let tris = (0..self.tris.len()).filter(|&i| self.bodies.get(self.tris[i].body as usize).is_some_and(&pick)).map(|i| (i as u32, self.tris[i])).collect();
        Movable { tris }
    }

    /// Poses movable bodies: each one's rest triangles by its matrix (a
    /// keyframed body following its bone), then the hierarchy's boxes are
    /// refitted. The triangle order and the tree stay as built.
    pub fn move_bodies(&mut self, moves: &[(&Movable, Mat4)]) {
        for (m, xf) in moves {
            for (i, rest) in &m.tris {
                let t = &mut self.tris[*i as usize];
                t.a = xf.transform_point3(rest.a);
                t.b = xf.transform_point3(rest.b);
                t.c = xf.transform_point3(rest.c);
                t.n = xf.transform_vector3(rest.n).normalize_or_zero();
            }
        }
        // Children have higher indices than their parent (left = n + 1, right = `index`).
        for n in (0..self.nodes.len()).rev() {
            let node = self.nodes[n];
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            if node.count > 0 {
                for t in &self.tris[node.index as usize..(node.index + node.count) as usize] {
                    lo = lo.min(t.a).min(t.b).min(t.c);
                    hi = hi.max(t.a).max(t.b).max(t.c);
                }
            } else {
                for c in [n + 1, node.index as usize] {
                    lo = lo.min(self.nodes[c].min);
                    hi = hi.max(self.nodes[c].max);
                }
            }
            self.nodes[n].min = lo;
            self.nodes[n].max = hi;
        }
    }

    /// The load-time switches of one room collision file (its bodies from
    /// `first` on): the first body whose name holds `bar_` and every body
    /// holding `_BA` / `_ba` followed by a digit go to filter layer 31 (no
    /// collision; `0x00916370`). The battle-area barriers come back with a
    /// trigger's `BattleAreaOn` (0x92) through the script call `0x009357C0`.
    /// Returns how many were switched off.
    ///
    /// Original: 0x00935480
    pub fn room_col_toggles(&mut self, first: usize) -> usize {
        self.disabled.resize(self.bodies.len(), false);
        let mut n = self.toggle_by_name(first, false, "bar_", true, false);
        n += self.toggle_by_name(first, false, "_BA", false, true);
        n += self.toggle_by_name(first, false, "_ba", false, true);
        n
    }

    /// Switches the bodies from `first` on whose name holds `pattern` (with a
    /// digit right after it when `digit`) on or off, in body order, stopping
    /// after the first match when `first_only`; how many matched.
    ///
    /// Original: 0x008ED540 (matchers `0x00916410` strstr, `0x00912B70`
    /// strstr + following digit; off `0x00916370`, on `0x0091A8B0`)
    pub fn toggle_by_name(&mut self, first: usize, enable: bool, pattern: &str, first_only: bool, digit: bool) -> usize {
        let mut n = 0;
        for i in first..self.bodies.len() {
            let name = self.bodies[i].name.as_str();
            // 0x00912B70 checks the character after strstr's first hit only.
            let hit = match name.find(pattern) {
                Some(at) => !digit || name.as_bytes().get(at + pattern.len()).is_some_and(u8::is_ascii_digit),
                None => false,
            };
            if hit {
                self.disabled[i] = !enable;
                n += 1;
                if first_only {
                    break;
                }
            }
        }
        n
    }

    /// Whether body `body` is switched off.
    pub fn body_disabled(&self, body: u32) -> bool {
        self.disabled.get(body as usize).copied().unwrap_or(false) || self.room_hidden.get(body as usize).copied().unwrap_or(false)
    }

    /// The room a body belongs to: the `<room>.dat` of a room body's source,
    /// or `object_rooms[instance]` for a placed object.
    fn body_room<'a>(b: &'a BodyInfo, object_rooms: &'a [String]) -> Option<&'a str> {
        match b.instance {
            Some(i) => object_rooms.get(i as usize).map(String::as_str),
            None => b.source.split('/').nth(1).and_then(|r| r.strip_suffix(".dat")),
        }
    }

    /// Hides the collision of every room `shown` rejects (bodies whose room
    /// is unknown stay). Kept apart from `disabled` so showing a room again
    /// leaves cut objects and switched-off barriers off.
    pub fn set_shown_rooms(&mut self, object_rooms: &[String], shown: impl Fn(&str) -> bool) {
        self.room_hidden = self.bodies.iter().map(|b| Self::body_room(b, object_rooms).is_some_and(|r| !shown(r))).collect();
    }
}

/// A coarse tube / sphere (capsules, cylinders and spheres are rare in stage
/// collision: weapons, some poles): 12 sides, capped by fans.
fn tube(a: Vec3, b: Vec3, r: f32) -> Vec<[[f32; 3]; 3]> {
    let axis = b - a;
    let dir = if axis.length_squared() > 1e-8 { axis.normalize() } else { Vec3::Y };
    let u = dir.any_orthonormal_vector();
    let v = dir.cross(u);
    let (a, b) = if axis.length_squared() > 1e-8 { (a, b) } else { (a - dir * r, a + dir * r) };
    let ring = |c: Vec3, k: usize| {
        let ang = k as f32 / 12.0 * std::f32::consts::TAU;
        (c + (u * ang.cos() + v * ang.sin()) * r).to_array()
    };
    let mut out = Vec::new();
    for k in 0..12 {
        let (p0, p1, q0, q1) = (ring(a, k), ring(a, k + 1), ring(b, k), ring(b, k + 1));
        out.push([p0, q0, q1]);
        out.push([p0, q1, p1]);
        out.push([a.to_array(), p1, p0]);
        out.push([b.to_array(), q0, q1]);
    }
    out
}

/// Möller–Trumbore, two-sided; distance along `dir`.
fn ray_triangle(o: Vec3, dir: Vec3, t: &Tri) -> Option<f32> {
    let e1 = t.b - t.a;
    let e2 = t.c - t.a;
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - t.a;
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = dir.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let d = e2.dot(q) * inv;
    (d >= 0.0).then_some(d)
}

/// Closest point on triangle `abc` to `p` (Ericson, RTCD 5.1.5).
pub fn closest_point_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denom = 1.0 / (va + vb + vc);
    a + ab * (vb * denom) + ac * (vc * denom)
}

/// Smallest `s ≥ 0` with `|o + s·d − c| = r` (ray vs sphere), `d` unnormalised.
fn ray_sphere(o: Vec3, d: Vec3, c: Vec3, r: f32) -> Option<f32> {
    let m = o - c;
    let a = d.dot(d);
    if a < 1e-14 {
        return None;
    }
    let b = m.dot(d);
    let cc = m.dot(m) - r * r;
    if cc > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - a * cc;
    if disc < 0.0 {
        return None;
    }
    Some(((-b - disc.sqrt()) / a).max(0.0))
}

/// Ray vs infinite cylinder around segment `p q` clipped to the segment.
fn ray_capsule_side(o: Vec3, d: Vec3, p: Vec3, q: Vec3, r: f32) -> Option<f32> {
    let axis = q - p;
    let len2 = axis.length_squared();
    if len2 < 1e-12 {
        return None;
    }
    let m = o - p;
    let md = m.dot(axis);
    let nd = d.dot(axis);
    let a = len2 * d.dot(d) - nd * nd;
    let k = m.dot(m) - r * r;
    let c = len2 * k - md * md;
    if a.abs() < 1e-12 {
        return None;
    }
    let b = len2 * m.dot(d) - nd * md;
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let s = (-b - disc.sqrt()) / a;
    if s < 0.0 {
        return None;
    }
    let along = md + s * nd;
    (0.0..=len2).contains(&along).then_some(s)
}

/// Time of impact of a sphere moving by `delta` against triangle `t`:
/// (fraction, contact point, normal facing the sphere).
fn sphere_triangle_toi(c: Vec3, r: f32, delta: Vec3, t: &Tri) -> Option<(f32, Vec3, Vec3)> {
    // Side of the plane the sphere starts on.
    let side = t.n.dot(c - t.a);
    let n = if side >= 0.0 { t.n } else { -t.n };
    let dist = side.abs();
    let approach = -n.dot(delta);
    // Motion within ~0.006° of a surface counts as parallel to it (the
    // triangulated hulls' normals carry float noise; a capsule touching a
    // wall must still slide down / along it).
    let eps = 1e-4 * delta.length();
    // Already touching: block only motion into the triangle.
    if dist < r {
        let p = closest_point_triangle(c, t.a, t.b, t.c);
        let to = c - p;
        if to.length_squared() < r * r - 1e-6 {
            let push = to.normalize_or(n);
            return (push.dot(delta) < -eps).then_some((0.0, p, push));
        }
    }
    let mut best: Option<(f32, Vec3, Vec3)> = None;
    // Face.
    if approach > eps.max(1e-9) {
        let s = (dist - r) / approach;
        if (0.0..=1.0).contains(&s) {
            let center = c + delta * s;
            let p = center - n * r;
            let q = closest_point_triangle(p, t.a, t.b, t.c);
            if (q - p).length_squared() < 1e-8 {
                best = Some((s, p, n));
            }
        }
    }
    // Edges and vertices.
    for (p, q) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
        if let Some(s) = ray_capsule_side(c, delta, p, q, r) {
            if s <= 1.0 && best.is_none_or(|b| s < b.0) {
                let center = c + delta * s;
                let axis = q - p;
                let k = ((center - p).dot(axis) / axis.length_squared()).clamp(0.0, 1.0);
                let hit = p + axis * k;
                best = Some((s, hit, (center - hit).normalize_or(n)));
            }
        }
    }
    for v in [t.a, t.b, t.c] {
        if let Some(s) = ray_sphere(c, delta, v, r) {
            if s <= 1.0 && best.is_none_or(|b| s < b.0) {
                let center = c + delta * s;
                best = Some((s, v, (center - v).normalize_or(n)));
            }
        }
    }
    best.filter(|b| b.2.dot(delta) < -eps)
}

/// The collision files a room loads (`ScrRoomWork` `0x00935B70`, from the
/// room load `0x00C149A0` → `0x00936100`): the first member whose name holds
/// `_colLink.bxm` (`0x00DE4550`); for each of its root's first 16 children
/// (`<Group>`), the first child's value (`<Unique>`, `0x00E06930` →
/// `atoi`) is n, and the room loads the n-th member whose name holds
/// `_col.hkx` (`0x00DE4130`). Files no group names are never loaded (R-00:
/// `ra1a_2_col.hkx`, a 42 m block filling the way into the city after
/// RAY's first half, and `ra1b_2_col.hkx`); a room without the link file
/// loads none.
///
/// Original: 0x00935B70
pub fn linked_collision<'d>(dat: &'d Dat) -> Vec<&'d mgrr_formats::dat::DatEntry> {
    let Some(link) = dat.entries.iter().find(|e| e.name.contains("_colLink.bxm")).and_then(|e| dat.bytes(e)) else { return Vec::new() };
    let Ok(bxm) = mgrr_formats::bxm::Bxm::parse(link) else { return Vec::new() };
    let cols: Vec<&mgrr_formats::dat::DatEntry> = dat.entries.iter().filter(|e| e.name.contains("_col.hkx")).collect();
    let mut out: Vec<&mgrr_formats::dat::DatEntry> = Vec::new();
    for group in bxm.root.children.iter().take(16) {
        let Some(u) = group.children.first() else { continue };
        if let Some(e) = usize::try_from(atoi(u.text())).ok().and_then(|n| cols.get(n)) {
            out.push(e);
        }
    }
    out
}

/// C `atoi`: leading blanks, a sign, then digits (0 without digits).
fn atoi(s: &str) -> i64 {
    let t = s.trim_start();
    let (neg, rest) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let v: i64 = digits.parse().unwrap_or(0);
    if neg {
        -v
    } else {
        v
    }
}

/// Loads the collision of the stage's rooms and placed objects.
pub fn load_stage_collision(vfs: &GameVfs, desc: &mgrr_stage::StageDesc, objects: &[(String, Mat4)]) -> CollisionWorld {
    let mut world = CollisionWorld::default();
    let t0 = std::time::Instant::now();
    for room in desc.common_room.iter().chain(&desc.rooms) {
        let path = format!("{}/{room}.dat", desc.stage_dir);
        let Ok(bytes) = vfs.read(&path) else { continue };
        let Ok(dat) = Dat::parse(&bytes) else { continue };
        for e in linked_collision(&dat) {
            let first = world.bodies.len();
            match world.add_hkx(dat.bytes(e).unwrap_or(&[]), Mat4::IDENTITY, &format!("{path}/{}", e.name), None) {
                Ok(n) => debug!("collision {path}/{}: {n} triangles", e.name),
                Err(err) => warn!("collision {path}/{}: {err:#}", e.name),
            }
            let off = world.room_col_toggles(first);
            if off > 0 {
                let names: Vec<&str> = (first..world.bodies.len()).filter(|&i| world.disabled[i]).map(|i| world.bodies[i].name.as_str()).collect();
                info!("collision {path}/{}: {off} bodies switched off at load: {names:?}", e.name);
            }
        }
    }
    let mut cache: std::collections::HashMap<String, Option<Vec<u8>>> = std::collections::HashMap::new();
    let mut placed = 0;
    for (instance, (id, m)) in objects.iter().enumerate() {
        let hkx = cache
            .entry(id.clone())
            .or_insert_with(|| {
                let prefix = &id[..2.min(id.len())];
                let bytes = vfs.read(&format!("{prefix}/{id}.dat")).ok()?;
                let dat = Dat::parse(&bytes).ok()?;
                dat.get(&format!("{id}_col.hkx")).map(|b| b.to_vec())
            })
            .clone();
        if let Some(h) = hkx {
            if world.add_hkx(&h, *m, id, Some(instance as u32)).is_ok() {
                placed += 1;
            }
        }
    }
    world.build();
    info!(
        "collision: {} triangles from {} bodies ({} placed objects) in {:.2} s",
        world.tris.len(),
        world.bodies.len(),
        placed,
        t0.elapsed().as_secs_f32()
    );
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor_and_wall() -> CollisionWorld {
        let mut w = CollisionWorld::default();
        let mut add = |a: Vec3, b: Vec3, c: Vec3| {
            let n = (b - a).cross(c - a).normalize();
            w.tris.push(Tri { a, b, c, n, body: 0, solid: false });
        };
        // Floor y = 0 over [-10, 10]².
        add(Vec3::new(-10.0, 0.0, -10.0), Vec3::new(-10.0, 0.0, 10.0), Vec3::new(10.0, 0.0, 10.0));
        add(Vec3::new(-10.0, 0.0, -10.0), Vec3::new(10.0, 0.0, 10.0), Vec3::new(10.0, 0.0, -10.0));
        // Wall x = 3, y 0..5.
        add(Vec3::new(3.0, 0.0, -10.0), Vec3::new(3.0, 5.0, -10.0), Vec3::new(3.0, 5.0, 10.0));
        add(Vec3::new(3.0, 0.0, -10.0), Vec3::new(3.0, 5.0, 10.0), Vec3::new(3.0, 0.0, 10.0));
        w.bodies.push(BodyInfo { name: "test".into(), material: None, flags: None, main_attr: 0, attr_flags: 0, source: String::new(), instance: Some(3) });
        w.build();
        w
    }

    #[test]
    fn ray_hits_floor() {
        let w = floor_and_wall();
        let h = w.raycast(Vec3::new(1.0, 2.0, 1.0), Vec3::NEG_Y, 10.0).unwrap();
        assert!((h.t - 2.0).abs() < 1e-5);
        assert!((h.normal - Vec3::Y).length() < 1e-5);
        assert!(w.raycast(Vec3::new(1.0, 2.0, 1.0), Vec3::Y, 10.0).is_none());
    }

    #[test]
    fn player_passes_probe_layer_bodies() {
        // A `FlagValue` 0x2000000 body sits on layer 0x1B, which the group
        // filter keeps apart from the player proxy: sweeps and contacts pass
        // through it while rays (parkour probes) still see it.
        let mut w = floor_and_wall();
        w.bodies[0].attr_flags = 0x200_0000;
        w.build();
        assert!(w.sweep_sphere(Vec3::new(0.0, 1.0, 0.0), 0.5, Vec3::new(5.0, 0.0, 0.0)).is_none());
        let mut out = Vec::new();
        w.sphere_contacts(Vec3::new(0.0, 0.2, 0.0), 0.5, &mut out);
        assert!(out.is_empty());
        assert!(w.raycast(Vec3::new(1.0, 2.0, 1.0), Vec3::NEG_Y, 10.0).is_some());
    }

    #[test]
    fn sphere_sweeps_stop_at_wall_and_floor() {
        let w = floor_and_wall();
        let h = w.sweep_sphere(Vec3::new(0.0, 1.0, 0.0), 0.5, Vec3::new(5.0, 0.0, 0.0)).unwrap();
        // Contact when the centre is at x = 2.5.
        assert!((h.t * 5.0 - 2.5).abs() < 1e-4, "{h:?}");
        assert!((h.normal - Vec3::NEG_X).length() < 1e-4);
        let h = w.sweep_sphere(Vec3::new(0.0, 2.0, 0.0), 0.5, Vec3::new(0.0, -4.0, 0.0)).unwrap();
        assert!((h.t * 4.0 - 1.5).abs() < 1e-4, "{h:?}");
        // Moving away from a touched surface is free.
        assert!(w.sweep_sphere(Vec3::new(0.0, 0.5, 0.0), 0.5, Vec3::new(0.0, 1.0, 0.0)).is_none());
    }

    #[test]
    fn edge_contact() {
        // A thin box edge: sphere moving down onto the top edge of a step.
        let mut w = CollisionWorld::default();
        let a = Vec3::new(0.0, 0.5, -5.0);
        let b = Vec3::new(0.0, 0.5, 5.0);
        let c = Vec3::new(5.0, 0.5, 5.0);
        w.tris.push(Tri { a, b, c, n: (b - a).cross(c - a).normalize(), body: 0, solid: false });
        w.build();
        let h = w.sweep_sphere(Vec3::new(-0.3, 2.0, 0.0), 0.5, Vec3::new(0.0, -3.0, 0.0)).unwrap();
        // Touches the edge x = 0: centre height 0.5 + sqrt(0.25 - 0.09) = 0.9.
        assert!(((2.0 - h.t * 3.0) - 0.9).abs() < 1e-3, "{h:?}");
    }

    #[test]
    fn disabled_objects_are_skipped() {
        let mut w = floor_and_wall();
        assert!(w.raycast(Vec3::new(1.0, 2.0, 1.0), Vec3::NEG_Y, 10.0).is_some());
        assert_eq!(w.disable_instance(3), 1);
        assert!(w.raycast(Vec3::new(1.0, 2.0, 1.0), Vec3::NEG_Y, 10.0).is_none());
    }

    #[test]
    fn contacts_report_depth() {
        let w = floor_and_wall();
        let mut out = Vec::new();
        w.sphere_contacts(Vec3::new(0.0, 0.3, 0.0), 0.5, &mut out);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|c| (c.0 - Vec3::Y).length() < 1e-4 && (c.1 - 0.2).abs() < 1e-4));
    }

    #[test]
    fn names() {
        assert_eq!(name_codes("ra01_ATARI_COL.M003F000_convex_VF"), (Some(3), Some(0)));
        assert_eq!(name_codes("bm0061_COL._hvk"), (None, None));
    }
}
