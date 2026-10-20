//! The render cut's set-up steps and bookkeeping (exe, traced 2026-10-19):
//! the checks and decisions the exe makes around the mesh cut proper
//! ([`crate::slice`]), as pure functions over the cut data's values.
//!
//! * `0x00A1B2B0` starts a render cut: it folds every cut box's state into
//!   its cut group (`0x00971FC0`, [`fold_box_state`]), abandons the cut when
//!   no group is in state 2, sets up each cap mesh (`0x00981360`) and each
//!   cluster (`0x00980A70`), then signals the owner ([`STARTED_SIGNALS`]).
//! * `0x00A1B1F0` runs the cap groups (`0x009814C0`, per cap mesh).
//! * `0x009740F0` / `0x00980A70` check every index against its vertex run
//!   ([`indices_in_range`]).
//! * `0x0097E810` / `0x0097CDD0` add a builder's clusters / caps to the
//!   piece mesh's counts and bounds ([`PieceTotals`]).
//! * `0x00976320` reads a cut group's link to its parent ([`group_link`]).
//! * `0x00973F30` fits the new pieces' boxes (`0x00A0E000`, [`fit_box`]).
//! * `0x00A1BAF0` decides which piece objects a cut spawns ([`spawn_plan`]).

use glam::Vec3;

/// Fold one cut box's state into its cut group's state: a box with a state
/// (not −1) sets an unset group (−1) to it, and makes a group with another
/// state 2 (cut). The box first takes the state its result word holds
/// (box `+0x3C`, when set).
///
/// Original: 0x00971FC0
pub fn fold_box_state(group: &mut i32, box_state: i32) {
    if box_state == -1 {
        return;
    }
    if *group == -1 {
        *group = box_state;
    } else if *group != box_state {
        *group = 2;
    }
}

/// Every index, less the run's first vertex (`u16` arithmetic as in the
/// exe, then signed), lies in `0..vertex_count`. A failure logs and fails
/// the part / cluster set-up.
///
/// Original: 0x009740F0 (cut part), 0x00980A70 (cluster)
pub fn indices_in_range(indices: &[u16], vertex_start: u16, vertex_count: i32) -> bool {
    indices.iter().all(|&i| {
        let d = i as i32 - vertex_start as i32;
        d >= 0 && d < vertex_count
    })
}

/// Set up a cut part's runtime record: its state is its cut box's; the
/// indices must lie in its vertex run; a part in state 2 (cut) then needs
/// its cut work buffers (`0x009712C0` with its vertex and index counts;
/// `alloc_ok`). `false`: the record is reset (`0x00973FF0`) and the set-up
/// fails.
///
/// Original: 0x009740F0
pub fn part_setup(box_state: i32, indices: &[u16], vertex_start: u16, vertex_count: i32, alloc_ok: impl FnOnce() -> bool) -> bool {
    if !indices_in_range(indices, vertex_start, vertex_count) {
        return false;
    }
    box_state != 2 || alloc_ok()
}

/// What `0x00980A70` does with one cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterSetup {
    /// Its cap mesh's render cut is not in state 2: the record keeps the
    /// state and gets no cut work (success).
    Whole,
    /// In state 2 with every index in range: cut work allocated (vertex
    /// count × 0x10 positions, vertex count bytes of sides, index count × 8
    /// twice, a 0x80-byte header).
    Cut,
    /// An index outside the vertex run (or an allocation failed): logged,
    /// the render cut fails.
    Failed,
}

/// The bone palette a cluster's cut work uses: bone set 0xFFFF the model's
/// own (one entry), else the model's bone set table (model `+0x58`, 8-byte
/// pointer / count records).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterPalette {
    Own,
    Set(u16),
}

impl ClusterPalette {
    /// Original: 0x00980A70 (bone set word `+0x28`)
    pub fn of(bone_set: u16) -> ClusterPalette {
        if bone_set == 0xFFFF {
            ClusterPalette::Own
        } else {
            ClusterPalette::Set(bone_set)
        }
    }
}

/// Set up one cluster for a render cut. `cap_state`: its cap mesh's render
/// cut state (`ModelCutCtrl +0x28`, 0x1C-byte records, word 0).
///
/// Original: 0x00980A70
pub fn cluster_setup(cap_state: i32, indices: &[u16], vertex_start: u16, vertex_count: i32) -> ClusterSetup {
    if cap_state != 2 {
        ClusterSetup::Whole
    } else if indices_in_range(indices, vertex_start, vertex_count) {
        ClusterSetup::Cut
    } else {
        ClusterSetup::Failed
    }
}

/// The cap work records of one cap mesh's render cut: none (success) when
/// its cut group is not in state 2, else one 0xB0-byte record per view
/// set of the cut data (`+0x0C` / `+0x10`), each starting with id −1.
///
/// Original: 0x00981360
pub fn cap_records(group_state: i32, view_sets: usize) -> Option<usize> {
    (group_state == 2).then_some(view_sets)
}

/// The outcome of starting a render cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderCutStart {
    /// No cut group in state 2: cleanup (`0x00A1A050`) and the owner's
    /// vfunc `+0x1C8`; returns 0. The object stays whole.
    Abandoned,
    /// A cap mesh or cluster set-up failed: logged, cleanup, the owner's
    /// `+0x1C8` (with [`failure_notifies_cutter`]); returns 0.
    Failed,
    /// Every set-up succeeded: the signals of [`STARTED_SIGNALS`] go out;
    /// returns 1.
    Started,
}

/// What `0x00A1B2B0` sends once a render cut started: entity signal 0xE
/// with value 0 (a `HoldEntitySignalContext`), the object's vfunc `+0x2C`,
/// signal 0x11 with 1/12, `0x00E5CA80(object, 9.0)` and `0x009F8C10(0)`
/// (the last two *not traced*).
pub const STARTED_SIGNALS: [(u32, f32); 2] = [(0xE, 0.0), (0x11, 0.083333336)];

/// The argument of `0x00E5CA80` after a started render cut.
pub const STARTED_E5CA80: f32 = 9.0;

/// Start a render cut. `group_states`: the cut groups' states after the
/// boxes were folded in ([`fold_box_state`]); `cap_mesh_ok(i)` /
/// `cluster_ok(i)` the set-ups `0x00981360` / `0x00980A70`, run in order
/// and stopping at the first failure.
///
/// Original: 0x00A1B2B0
pub fn render_cut_start(group_states: &[i32], cap_meshes: usize, mut cap_mesh_ok: impl FnMut(usize) -> bool, clusters: usize, mut cluster_ok: impl FnMut(usize) -> bool) -> RenderCutStart {
    if !group_states.contains(&2) {
        return RenderCutStart::Abandoned;
    }
    if !(0..cap_meshes).all(&mut cap_mesh_ok) || !(0..clusters).all(&mut cluster_ok) {
        return RenderCutStart::Failed;
    }
    RenderCutStart::Started
}

/// Run the cap groups: every cap mesh's cap work (`0x009814C0`); the first
/// failure cleans up (`0x00A1A050`) and fails.
///
/// Original: 0x00A1B1F0
pub fn run_cap_groups(cap_meshes: usize, cap_ok: impl FnMut(usize) -> bool) -> bool {
    (0..cap_meshes).all(cap_ok)
}

/// On a failed render cut (`0x00A1B2B0`, `0x00A1B1F0`), the cutter is told
/// too (`0x00C1B9A0()` vfunc `+0x34` with the request's `+0xE0`) when the
/// request's `+0xE4` is set and the object's class (`+0x4B4`) is a
/// `0x2xxxx` one other than 0x20180.
pub fn failure_notifies_cutter(request_e4: bool, class_4b4: u32) -> bool {
    request_e4 && class_4b4 & 0xF0000 == 0x20000 && class_4b4 != 0x20180
}

/// A piece mesh's totals as the builders add to them: bounds (max at
/// `+0x00`, min at `+0x10`), vertex / index counts (`+0x64` / `+0x68`),
/// its materials (`0x00A19D10` adds one) and the build's record count
/// (`+0x0C`, `+0x14`).
#[derive(Debug, Clone, PartialEq)]
pub struct PieceTotals {
    pub max: Vec3,
    pub min: Vec3,
    pub vertices: i32,
    pub indices: i32,
    pub materials: Vec<u16>,
    pub records: i32,
    pub caps: i32,
}

impl Default for PieceTotals {
    fn default() -> Self {
        PieceTotals { max: Vec3::splat(f32::MIN), min: Vec3::splat(f32::MAX), vertices: 0, indices: 0, materials: Vec::new(), records: 0, caps: 0 }
    }
}

/// One cut cluster record of a builder (0xB0 bytes): bounds, counts and
/// its `u32` array (`+0x58` / `+0x5C`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuiltCluster {
    pub max: Vec3,
    pub min: Vec3,
    pub vertices: i32,
    pub indices: i32,
    pub array: Vec<i32>,
}

impl PieceTotals {
    fn add_material(&mut self, m: u16) {
        // 0x00A19D10: the piece mesh's material list (*inferred* a set: its
        // body is not traced here).
        if !self.materials.contains(&m) {
            self.materials.push(m);
        }
    }

    /// Add a cut builder's clusters: their counts and bounds; every array
    /// entry > 0 marks its index in `flags` (the joint flags `0x00975200`
    /// reads); then the builder's material once and its cluster count to
    /// the records.
    ///
    /// Original: 0x0097E810
    pub fn add_cut_clusters(&mut self, clusters: &[BuiltCluster], material: u16, flags: &mut [bool]) {
        for c in clusters {
            for (i, &v) in c.array.iter().enumerate() {
                if v > 0 {
                    if let Some(f) = flags.get_mut(i) {
                        *f = true;
                    }
                }
            }
            self.vertices += c.vertices;
            self.indices += c.indices;
            self.min = self.min.min(c.min);
            self.max = self.max.max(c.max);
        }
        self.add_material(material);
        self.records += clusters.len() as i32;
    }

    /// Add a builder's caps: each cap record (0x110 bytes) with a view
    /// (`+0x8C` ≠ −1) adds its view's material (view `+0x3C`), its vertex
    /// / index counts (`+0x78` / `+0x80`) and one to both record counts.
    /// `false` (nothing added) when the builder has no cap records.
    ///
    /// Original: 0x0097CDD0
    pub fn add_caps(&mut self, caps: Option<&[(Option<u16>, i32, i32)]>) -> bool {
        let Some(caps) = caps else { return false };
        for &(view_material, v, i) in caps {
            if let Some(m) = view_material {
                self.add_material(m);
                self.vertices += v;
                self.indices += i;
                self.records += 1;
                self.caps += 1;
            }
        }
        true
    }
}

/// A cut group's link to its parent's pieces (the 10-word record
/// `0x00976320` fills).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupLink {
    /// Word 0: the group or its parent is disabled (its link word 0 is 0).
    pub disabled: bool,
    /// Words 1 / 2: the group's / the parent's slot pair is "0 then 1"
    /// (the two 0x18-byte slots' first words; meaning *not traced*).
    pub own_single: bool,
    pub parent_single: bool,
    /// Words 3 / 4: the parent's two slot indices (parent × 2, + 1).
    pub parent_slots: [u32; 2],
    /// Word 7: the joint (−1 = none); words 8 / 9: the group's and the
    /// parent's piece holding that joint's flag (`0x00975200`, −1 without a
    /// joint).
    pub joint: i32,
    pub joint_pieces: [i32; 2],
}

/// Read group `g`'s link. `links`: per group (enabled word, parent `i16`,
/// joint `i16`) of the 12-byte records; `slots`: per group the first words
/// of its two slots; `joint_piece(group, joint)` is `0x00975200`. `None`
/// (returns 0) when the group has no parent.
///
/// Original: 0x00976320
pub fn group_link(links: &[(u32, i16, i16)], slots: &[[u32; 2]], g: usize, mut joint_piece: impl FnMut(usize, i32) -> i32) -> Option<GroupLink> {
    let (enabled, parent, joint) = links[g];
    if parent == -1 {
        return None;
    }
    let p = parent as usize;
    let single = |s: [u32; 2]| s[0] == 0 && s[1] == 1;
    let joint = joint as i32;
    let joint_pieces = if joint != -1 { [joint_piece(g, joint), joint_piece(p, joint)] } else { [-1, -1] };
    Some(GroupLink {
        disabled: enabled == 0 || links[p].0 == 0,
        own_single: single(slots[g]),
        parent_single: single(slots[p]),
        parent_slots: [p as u32 * 2, p as u32 * 2 + 1],
        joint,
        joint_pieces,
    })
}

/// A fitted box: centre, three unit axes, half extents (the 15 floats
/// `0x00973F30` writes per new piece: centre, axes, half).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FitBox {
    pub centre: Vec3,
    pub axes: [Vec3; 3],
    pub half: Vec3,
}

/// Fit a box on `points` along `axes` (the columns `0x00A055D0` gives from
/// the points' matrix `0x00A05210`; both *not traced*, so the axes are an
/// input here): each axis is normalised (a zero one logs and becomes
/// (0, 1, 0)), the points are projected on it (extremes from ∓`f32::MAX`),
/// the half extent is half the spread and the centre the sum of each axis
/// × (its half + its minimum). With no points the extremes stay at their
/// start values, as in the exe.
///
/// Original: 0x00A0E000 (via 0x00973F30, job kind 4)
pub fn fit_box(axes: [Vec3; 3], points: &[Vec3]) -> FitBox {
    let axes = axes.map(|a| if a.length_squared() > 0.0 { a.normalize() } else { Vec3::Y });
    let mut hi = [f32::MIN; 3];
    let mut lo = [f32::MAX; 3];
    for p in points {
        for k in 0..3 {
            let d = axes[k].dot(*p);
            if hi[k] <= d {
                hi[k] = d;
            }
            if d < lo[k] {
                lo[k] = d;
            }
        }
    }
    let mut centre = Vec3::ZERO;
    let mut half = [0.0; 3];
    for k in 0..3 {
        half[k] = (hi[k] - lo[k]) * 0.5;
        centre += axes[k] * (half[k] + lo[k]);
    }
    FitBox { centre, axes, half: Vec3::from(half) }
}

/// The piece object ids of a cut (`CutModel` / `CutParts`) and the request
/// word that blocks the parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnIds {
    pub model: i32,
    pub parts: i32,
    pub parts_blocked: bool,
}

/// What `0x00A1BAF0` creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnPlan {
    /// `CutParts` with this id, owned by the object's owner (`+0x360`, or
    /// the object itself), taking the request's word 3.
    pub parts: Option<i32>,
    /// `CutModel` with this id, owned by the object; `true`: it takes the
    /// request's word 3 (the id is the object's own class, `+0x4B0`), else 0.
    pub model: Option<(i32, bool)>,
}

/// Which piece objects a cut spawns. Neither id, parts blocked, or parts
/// without a model: logged, nothing created, success. Parts are created
/// before the model; each created object takes the request's word 0 at
/// `+0x48C`; a failed creation fails the call.
///
/// Original: 0x00A1BAF0
pub fn spawn_plan(ids: SpawnIds, own_class: i32) -> SpawnPlan {
    let none = SpawnPlan { parts: None, model: None };
    if ids.model == -1 && ids.parts == -1 {
        return none;
    }
    if ids.parts != -1 && (ids.parts_blocked || ids.model == -1) {
        return none;
    }
    SpawnPlan {
        parts: (ids.parts != -1).then_some(ids.parts),
        model: (ids.model != -1).then_some((ids.model, ids.model == own_class)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_states_fold() {
        let mut g = -1;
        fold_box_state(&mut g, -1);
        assert_eq!(g, -1);
        fold_box_state(&mut g, 3);
        assert_eq!(g, 3);
        fold_box_state(&mut g, 3);
        assert_eq!(g, 3);
        fold_box_state(&mut g, 0);
        assert_eq!(g, 2);
    }

    #[test]
    fn index_ranges() {
        assert!(indices_in_range(&[10, 11, 12], 10, 3));
        assert!(!indices_in_range(&[9], 10, 3));
        assert!(!indices_in_range(&[13], 10, 3));
        assert!(part_setup(3, &[0, 1], 0, 2, || false));
        assert!(!part_setup(2, &[0, 1], 0, 2, || false));
        assert_eq!(cluster_setup(3, &[99], 0, 1), ClusterSetup::Whole);
        assert_eq!(cluster_setup(2, &[0], 0, 1), ClusterSetup::Cut);
        assert_eq!(cluster_setup(2, &[1], 0, 1), ClusterSetup::Failed);
        assert_eq!(ClusterPalette::of(0xFFFF), ClusterPalette::Own);
        assert_eq!(cap_records(3, 4), None);
        assert_eq!(cap_records(2, 4), Some(4));
    }

    #[test]
    fn render_cut_outcomes() {
        assert_eq!(render_cut_start(&[3, -1], 1, |_| true, 1, |_| true), RenderCutStart::Abandoned);
        assert_eq!(render_cut_start(&[3, 2], 2, |i| i == 0, 1, |_| true), RenderCutStart::Failed);
        let mut seen = 0;
        assert_eq!(render_cut_start(&[2], 1, |_| true, 3, |_| { seen += 1; true }), RenderCutStart::Started);
        assert_eq!(seen, 3);
        assert!(!run_cap_groups(2, |i| i == 0));
        assert!(failure_notifies_cutter(true, 0x20010));
        assert!(!failure_notifies_cutter(true, 0x20180));
        assert!(!failure_notifies_cutter(true, 0x10010));
        assert!(!failure_notifies_cutter(false, 0x20010));
    }

    #[test]
    fn piece_totals() {
        let mut t = PieceTotals::default();
        let mut flags = [false; 3];
        let c = |lo: f32, hi: f32, a: Vec<i32>| BuiltCluster { max: Vec3::splat(hi), min: Vec3::splat(lo), vertices: 4, indices: 6, array: a };
        t.add_cut_clusters(&[c(0.0, 1.0, vec![0, 2]), c(-1.0, 0.5, vec![0, 0, 1])], 7, &mut flags);
        assert_eq!((t.min, t.max, t.vertices, t.indices, t.records), (Vec3::splat(-1.0), Vec3::ONE, 8, 12, 2));
        assert_eq!(flags, [false, true, true]);
        assert!(!t.add_caps(None));
        assert!(t.add_caps(Some(&[(Some(9), 3, 3), (None, 5, 5)])));
        assert_eq!((t.vertices, t.records, t.caps, t.materials.clone()), (11, 3, 1, vec![7, 9]));
    }

    #[test]
    fn group_links() {
        let links = [(1, -1, -1), (1, 0, 4), (0, 0, -1)];
        let slots = [[0, 1], [1, 0], [0, 0]];
        assert!(group_link(&links, &slots, 0, |_, _| 0).is_none());
        let l = group_link(&links, &slots, 1, |g, j| (g as i32) * 10 + j).unwrap();
        assert_eq!((l.disabled, l.own_single, l.parent_single, l.parent_slots, l.joint_pieces), (false, false, true, [0, 1], [14, 4]));
        let l = group_link(&links, &slots, 2, |_, _| 0).unwrap();
        assert!(l.disabled);
        assert_eq!(l.joint_pieces, [-1, -1]);
    }

    #[test]
    fn box_fit() {
        let pts = [Vec3::new(1.0, 2.0, 3.0), Vec3::new(3.0, -2.0, 5.0)];
        let b = fit_box([Vec3::X * 2.0, Vec3::Y, Vec3::ZERO], &pts);
        assert_eq!(b.axes[2], Vec3::Y);
        assert_eq!(b.half, Vec3::new(1.0, 2.0, 2.0));
        // X: 1..3 → 2; Y twice (axis 2 fell back): −2..2 → 0.
        assert_eq!(b.centre, Vec3::new(2.0, 0.0, 0.0));
    }

    #[test]
    fn spawn_plans() {
        let ids = |model, parts, blocked| SpawnIds { model, parts, parts_blocked: blocked };
        assert_eq!(spawn_plan(ids(-1, -1, false), 5), SpawnPlan { parts: None, model: None });
        assert_eq!(spawn_plan(ids(5, 6, true), 5), SpawnPlan { parts: None, model: None });
        assert_eq!(spawn_plan(ids(-1, 6, false), 5), SpawnPlan { parts: None, model: None });
        assert_eq!(spawn_plan(ids(5, 6, false), 5), SpawnPlan { parts: Some(6), model: Some((5, true)) });
        assert_eq!(spawn_plan(ids(7, -1, false), 5), SpawnPlan { parts: None, model: Some((7, false)) });
    }
}
