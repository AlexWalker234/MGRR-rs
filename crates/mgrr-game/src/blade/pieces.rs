//! Cut pieces: Bevy meshes from `mgrr_cut::CutMesh`es, drawn with the
//! object's own materials (and its `css` cut-surface material on the cut
//! faces), moved by their rigid bodies.

use super::objects::{cap_style, world_bounds, CutModel};
use super::physics::PiecePhysics;
use crate::game::AppState;
use crate::render::material::d3d_attr;
use crate::stage::StageEntity;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use mgrr_cut::{slice, CapStyle, CutMesh, FrontFace, Plane, SliceOptions};
use rapier3d::prelude::RigidBodyHandle;
use std::sync::Arc;

/// Most pieces alive at once: the debris handle list's capacity
/// (`lib::StaticArray<DebrisHandleList::_DebrisHandleNode,400>`). The exe
/// also refuses a debris body when its heap has less than 0x100000 bytes
/// (`0x005D9950`) or 786432 (`0x00923FF0`), not modelled.
pub const MAX_PIECES: usize = 400;
/// Pieces whose radius is under this are not cut again (`0x009FD240`, cut
/// depth ≥ 1; see `mgrr_cut::wmb::MIN_CUT_RADIUS`). The radius here is the
/// largest half extent of the piece's bounds (*inferred*: where the exe
/// takes a piece's radius from was not traced).
pub const MIN_PIECE_RADIUS: f32 = mgrr_cut::wmb::MIN_CUT_RADIUS;
/// Speed the two halves of a cut are pushed apart along the plane normal
/// (m/s, inferred; enemies' cut pieces, `crate::combat`).
pub const SEPARATION_SPEED: f32 = 0.9;
/// Speed added along the blade's swing (m/s, inferred).
pub const SWING_SPEED: f32 = 0.6;

/// The debris's push when it becomes a free body (`0x005E1870`): an impulse
/// of −mass × (n.x, 0.2 n.y, n.z), `n` = the mean of its cut faces' normals
/// (`0x005D95E0`, outward from the piece; (0, 1, 0) without faces) — the
/// piece moves 1 m/s away from the cut sideways, 0.2 m/s along y. Skipped
/// for objects `0x20141` and while its placement phantom touches the stage
/// (`gate_push`).
pub const CUT_PUSH_Y: f32 = 0.2;

/// Seconds a debris lives (`0x005D9DB0`: 10, 15 or 30 by `DAT_01B6EFD4`;
/// 3 for `0xD0428` / `0xD5035` / `0xD0438` or in phase `0x170`). *Inferred*:
/// the setting at 0 (10 s), its writer was not traced.
pub const DEBRIS_LIFE: f32 = 10.0;
/// Its last seconds fade it out (`0x005DDA00`: alpha 1 − (age − (life − 2)) ×
/// 0.5, drawn through [`PREFOG_ENHANCE`]), its collisions off once the
/// alpha is at most 0.8 (*inferred*: flags 1 / 2 of `0x0091ADF0`), removed
/// at the end of its life.
pub const DEBRIS_FADE: f32 = 2.0;
pub const DEBRIS_SOLID_ALPHA: f32 = 0.8;

/// Seconds a piece cut from object `name` lives.
/// Original: 0x005DDA00 (life choice): weapons (`0x3xxxx`) 3 s; enemies 180 s
/// for `0x20030` / `0x20180` / `0x20190`, 10 s for `0x2022F`, 3 s otherwise;
/// anything else [`DEBRIS_LIFE`] (`0x005D9DB0`, 3 s for `0xD0428` / `0xD5035` /
/// `0xD0438`). Not ported: the 6 s of a piece with `+0x920` set and the
/// `+0x924` override (their writers were not traced).
pub fn debris_life(name: &str) -> f32 {
    let Some(id) = mgrr_formats::evn::object_id(name) else { return DEBRIS_LIFE };
    match id & 0xF0000 {
        0x30000 => 3.0,
        0x20000 => match id {
            0x20030 | 0x20180 | 0x20190 => 180.0,
            0x2022F => 10.0,
            _ => 3.0,
        },
        _ => match id {
            0xD0428 | 0xD5035 | 0xD0438 => 3.0,
            _ => DEBRIS_LIFE,
        },
    }
}

/// A piece of a cut object.
#[derive(Component)]
pub struct Piece {
    pub body: RigidBodyHandle,
    /// Mesh in body space (the object's space with its scale baked in).
    pub mesh: Arc<CutMesh>,
    pub model: Arc<CutModel>,
    pub cap: CapStyle,
    /// Local bounds of `mesh`.
    pub bounds: (Vec3, Vec3),
    /// How many cuts made it.
    pub generation: u32,
    pub fixed: bool,
    /// Seconds of world time since it became a body (`+0x884`).
    pub age: f32,
    /// Its collisions are off (fading).
    pub ghost: bool,
    /// Its life in seconds (`+0x924`: [`DEBRIS_LIFE`], or the debris
    /// manager's 5 s, `0x005D84F0`).
    pub life: f32,
    /// Its life was set (`+0x89C`, `0x005D84F0`).
    pub life_set: bool,
    /// Its own copies of the materials while it fades (alpha in
    /// `prefogcolor_enhance.w`, [`PREFOG_ENHANCE`]).
    pub fading: crate::render::fade::MeshFade,
}

impl Piece {
    /// The debris's alpha (`0x005DDA00`).
    pub fn alpha(&self) -> f32 {
        if self.fixed {
            return 1.0;
        }
        (1.0 - (self.age - (self.life - DEBRIS_FADE)) * 0.5).clamp(0.0, 1.0)
    }

    /// `0x005D84F0`: a new life, its clock restarted.
    pub fn set_life(&mut self, life: f32) {
        self.life = life;
        self.life_set = true;
        self.age = 0.0;
    }
}

/// The pixel-shader register of `prefogcolor_enhance` in the model shaders
/// (c77, `docs/re/shaders.md`): `0x00FB0190` writes the mesh colour × its
/// multiplier there, alpha in w, and the shaders output `oC0.w = c77.w`
/// (`siv*`, `css*`); a mesh with alpha below 1 draws blended. The debris's
/// fade (`0x005DDA00`) lowers that alpha.
pub const PREFOG_ENHANCE: usize = crate::render::fade::PREFOG_ENHANCE;

/// Bevy mesh of one surface of a cut mesh (WMB clockwise winding rewound
/// counter-clockwise as `render::model::batch_mesh`; the attributes of the
/// game's vertex declarations for the translated shaders, unskinned).
pub fn surface_mesh(mesh: &CutMesh, surface: usize) -> Option<Mesh> {
    let s = mesh.surfaces.get(surface)?;
    if s.indices.is_empty() {
        return None;
    }
    let mut remap = vec![u32::MAX; mesh.vertices.len()];
    let mut verts = Vec::new();
    let mut idx: Vec<u32> = Vec::with_capacity(s.indices.len());
    for &i in &s.indices {
        let r = &mut remap[i as usize];
        if *r == u32::MAX {
            *r = verts.len() as u32;
            verts.push(mesh.vertices[i as usize]);
        }
        idx.push(*r);
    }
    let (tris, _) = idx.as_chunks_mut::<3>();
    for t in tris {
        t.swap(1, 2);
    }
    let n = verts.len();
    let pos: Vec<[f32; 3]> = verts.iter().map(|v| v.position.to_array()).collect();
    let nrm: Vec<[f32; 3]> = verts.iter().map(|v| v.normal.to_array()).collect();
    let tan: Vec<[f32; 4]> = verts.iter().map(|v| v.tangent.to_array()).collect();
    let uv0: Vec<[f32; 2]> = verts.iter().map(|v| v.uv0.to_array()).collect();
    let uv1: Vec<[f32; 2]> = verts.iter().map(|v| v.uv1.to_array()).collect();
    let col: Vec<[f32; 4]> = verts.iter().map(|v| v.color.to_array()).collect();
    let unorm = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let tan_raw: Vec<[u8; 4]> = verts.iter().map(|v| v.tangent.to_array().map(|t| (t * 127.0 + 127.0).round().clamp(0.0, 255.0) as u8)).collect();
    let col_raw: Vec<[u8; 4]> = verts.iter().map(|v| v.color.to_array().map(unorm)).collect();
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tan)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col);
    m.insert_attribute(d3d_attr::TANGENT, VertexAttributeValues::Unorm8x4(tan_raw));
    m.insert_attribute(d3d_attr::COLOR, VertexAttributeValues::Unorm8x4(col_raw));
    m.insert_attribute(d3d_attr::BLEND_INDICES, VertexAttributeValues::Uint16x4(vec![[0u16; 4]; n]));
    m.insert_attribute(d3d_attr::BLEND_WEIGHT, vec![[1.0f32, 0.0, 0.0, 0.0]; n]);
    m.insert_indices(Indices::U32(idx));
    Some(m)
}

/// Spawns a piece entity (+ one draw per surface) and its rigid body.
#[allow(clippy::too_many_arguments)]
pub fn spawn_piece(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    physics: &mut PiecePhysics,
    model: &Arc<CutModel>,
    mesh: CutMesh,
    cap: CapStyle,
    pose: (Vec3, Quat),
    vel: (Vec3, Vec3),
    fixed: bool,
    generation: u32,
) -> Option<Entity> {
    let bounds = mesh.bounds()?;
    let points = mesh.used_positions();
    let body = physics.add_piece(&points, pose, vel.0, vel.1, fixed);
    let e = commands
        .spawn((
            Transform::from_translation(pose.0).with_rotation(pose.1),
            Visibility::Visible,
            StageEntity,
            DespawnOnExit(AppState::InGame),
            Name::new(format!("{} piece", model.id)),
        ))
        .id();
    for (si, s) in mesh.surfaces.iter().enumerate() {
        let Some(material) = model.materials.get(s.material as usize) else { continue };
        let Some(m) = surface_mesh(&mesh, si) else { continue };
        commands.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(material.clone()), Transform::IDENTITY, Visibility::Inherited, ChildOf(e)));
    }
    commands.entity(e).insert(Piece { body, mesh: Arc::new(mesh), model: model.clone(), cap, bounds, generation, fixed, age: 0.0, ghost: false, life: debris_life(&model.id), life_set: false, fading: Default::default() });
    Some(e)
}

/// One cut through the world: the blade's plane, where it was swung from,
/// how far it reaches and the swing direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutCommand {
    pub plane: Plane,
    /// Point the reach is measured from (Raiden's chest / the blade).
    pub origin: Vec3,
    pub reach: f32,
    /// Unit direction of the swing (in the plane).
    pub swing: Vec3,
    /// Only objects in front of the origin along this direction (horizontal).
    pub forward: Vec3,
}

impl CutCommand {
    /// The bounds `b` straddle the plane within the reach (and are not
    /// behind the swing).
    pub fn reaches(&self, b: (Vec3, Vec3)) -> bool {
        let (lo, hi) = b;
        let c = (lo + hi) * 0.5;
        let e = (hi - lo) * 0.5;
        let n = self.plane.normal;
        let r = e.x * n.x.abs() + e.y * n.y.abs() + e.z * n.z.abs();
        if self.plane.distance(c).abs() > r {
            return false;
        }
        let closest = self.origin.clamp(lo, hi);
        if closest.distance(self.origin) > self.reach {
            return false;
        }
        let to = (c - self.origin) * Vec3::new(1.0, 0.0, 1.0);
        to.length() < 0.5 || to.dot(self.forward) > -0.5
    }
}

/// Slices `mesh` (body space, pose `pose`) by a world plane; the halves
/// with their poses.
pub fn cut_mesh(mesh: &CutMesh, cap: &CapStyle, pose: (Vec3, Quat), plane: &Plane) -> Option<(CutMesh, CutMesh)> {
    cut_mesh_faces(mesh, cap, pose, plane, None).map(|(a, b, _)| (a, b))
}

/// [`cut_mesh`] with the cut faces in the world (`mgrr_cut::CutFace`).
/// `frame`: the cutter's frame in the world ([`CutCommand::frame`]).
pub fn cut_mesh_faces(mesh: &CutMesh, cap: &CapStyle, pose: (Vec3, Quat), plane: &Plane, frame: Option<&mgrr_cut::cap::Frame>) -> Option<(CutMesh, CutMesh, Vec<mgrr_cut::CutFace>)> {
    let m = Mat4::from_rotation_translation(pose.1, pose.0);
    let local = plane.to_local(m);
    let opts = SliceOptions { front: FrontFace::Cw, cap: Some(cap.clone()), frame: frame.map(|f| f.to_local(m)) };
    let r = slice(mesh, &local, &opts);
    if !r.is_cut() {
        return None;
    }
    let faces = r.faces.iter().map(|f| mgrr_cut::CutFace { point: m.transform_point3(f.point), area: f.area }).collect();
    let (mut a, mut b) = (r.above?, r.below?);
    // DEVIATION: the exe makes the uncut clusters (cut group in state 3)
    // their own piece model (`mgrr_cut::wmb::CapGroups::uncut_models`);
    // the port spawns two pieces, so they ride on the above one. No R-00
    // cut model has more than one cut group, so none has uncut clusters.
    for w in &r.whole {
        a.append(w);
    }
    a.compact();
    b.compact();
    Some((a, b, faces))
}

/// The two halves of a cut flying apart: velocities of the above / below
/// half from the parent's velocity.
pub fn separation(cmd: &CutCommand, parent: (Vec3, Vec3)) -> [(Vec3, Vec3); 2] {
    let n = cmd.plane.normal;
    let push = n * SEPARATION_SPEED;
    let swing = cmd.swing * SWING_SPEED;
    // A little spin about the cut line so the halves tip apart (inferred).
    let axis = n.cross(cmd.swing).normalize_or_zero() * 0.8;
    [(parent.0 + push + swing, parent.1 + axis), (parent.0 - push + swing * 0.5, parent.1 - axis * 0.5)]
}

/// `0x005E1870`'s contact gate: a piece whose hull at `pose` already
/// touches the fixed stage gets no push (the exe's contact branch nudges
/// only listed ids, `0x009F9460` / `0x009F94A0` / `0x009F9480`, none of
/// them cut here).
pub fn gate_push(physics: &PiecePhysics, mesh: &CutMesh, pose: (Vec3, Quat), push: Vec3) -> Vec3 {
    if push != Vec3::ZERO && physics.hull_touches_world(&mesh.used_positions(), pose) {
        Vec3::ZERO
    } else {
        push
    }
}

/// `0x005E1870`'s push for the two halves (above / below `cmd.plane`) as
/// velocity changes: the above half's cut face looks along −normal, so it
/// moves along +normal (y scaled by 0.2), the below half the other way.
pub fn cut_push(cmd: &CutCommand) -> [Vec3; 2] {
    let n = cmd.plane.normal;
    let v = Vec3::new(n.x, CUT_PUSH_Y * n.y, n.z);
    [v, -v]
}

/// The cutter `Pl001c` (`pl/pl001c.dat`; vtable `0x0166713C`): placed at the
/// cut's plane matrix (`0x00BB9F50` → `0x00B93000` → `0x005EE330`), its
/// `AttackTrack` sweep sends a cut request to what it touches
/// (`0x005EFBF0`: the plane matrix, the reach `+0x980`, 30°, the mode, the
/// force word 1). Whether the request cuts is the request's own reach,
/// tested per cut box (`mgrr_cut::cutter`, `0x00973B50`): the plane must
/// cross the box, the sphere of the reach around the cutter's origin
/// must touch it and one of its faces must be within the reach. The reach
/// is the command's [`CutCommand::reach`]: 3 m from Blade Mode's Zangeki
/// enter (`0x00BF1210`, `DAT_0164544C`), 5 m in the states that set it
/// (`0x00BF90C0`, `0x00BF9C40`, `0x00BFDF60`, `0x00BFE2D0`, `0x00BFDBD0`;
/// `player::blade` sets it). DEVIATION: in the exe the request rides on
/// Raiden's attack collisions (shape-3 volumes of `0x005EFBF0`, built by
/// `0x00A9F960` into the `+0x7A4` list), and which bodies get it is the
/// collision world's overlap test (`0x00D7xxxx`, not ported); here every
/// box in reach gets the request.
pub const CUTTER_REACH: f32 = 3.0;
/// The reach of the states that set 5.0 (`0x005EDC60` callers above).
pub const CUTTER_REACH_WIDE: f32 = 5.0;

impl CutCommand {
    /// The command's cutter (`0x00D8B880`): origin = the plane matrix's
    /// translation, normal its Y row, radius the reach.
    pub fn cutter(&self) -> mgrr_cut::cutter::Cutter {
        mgrr_cut::cutter::Cutter::new(self.origin, self.plane.normal, self.reach)
    }

    /// The cutter's frame (`0x00D8B880` keeps its matrix; `0x0097DF20` brings
    /// the split points into it): origin, X and Z rows. The command's plane
    /// uses the line angle + π (`player::blade::cutter_frame`), which turns X
    /// and the normal around, so the exe's X is −`swing` and its Z is
    /// `swing` × normal. Exact for Blade Mode's cuts; for the sword swing's
    /// command (`blade::sword_cuts`, not the exe's frame) *inferred*.
    pub fn frame(&self) -> mgrr_cut::cap::Frame {
        let n = self.plane.normal;
        let x = (self.swing - n * self.swing.dot(n)).normalize_or_zero();
        mgrr_cut::cap::Frame { origin: self.origin, x: -x, z: x.cross(n) }
    }

    /// The cutter cuts one of `boxes` (`0x00A1C430`: any box in state 2).
    pub fn in_cutter_boxes(&self, boxes: &[mgrr_cut::cutter::Obb]) -> bool {
        self.cutter().cuts_any(boxes)
    }

    /// The cutter cuts the axis-aligned box `b` (taken as one cut box: an
    /// enemy's capsule bounds, `crate::combat`).
    pub fn in_cutter(&self, b: (Vec3, Vec3)) -> bool {
        self.in_cutter_boxes(&[mgrr_cut::cutter::Obb::from_aabb(b, Mat4::IDENTITY)])
    }
}

/// Whether the half `mesh` (world transform `m`) keeps the object's base:
/// tall objects (poles, trees) stay standing on their stump (inferred).
pub fn anchors(mesh: &CutMesh, m: Mat4, base: Vec3, tall: bool) -> bool {
    if !tall {
        return false;
    }
    let Some(b) = mesh.bounds() else { return false };
    let (lo, hi) = world_bounds(b, m);
    let inside = base.x >= lo.x - 0.05 && base.x <= hi.x + 0.05 && base.z >= lo.z - 0.05 && base.z <= hi.z + 0.05;
    inside && lo.y <= base.y + 0.05
}

/// The cap style of a model's pieces in the baked (scaled) space.
pub fn piece_cap(model: &CutModel, baked: &CutMesh) -> CapStyle {
    cap_style(model, baked.bounds().unwrap_or((Vec3::ZERO, Vec3::ONE)))
}

/// The cut faces a Blade Mode piece carries, as planes in its mesh's local
/// frame with the outward (away from the piece) normal.
#[derive(Component, Clone, Default)]
pub struct CutFaces(pub Vec<Plane>);

/// How far (m) a vertex may lie off an old cut plane and still count as
/// part of that face after a re-cut (*inferred*: the exe keeps its cut-face
/// list per mesh part, the port finds the faces from the vertices).
const FACE_EPS: f32 = 1e-3;

impl CutFaces {
    /// The faces of one half of a re-cut: the parent's faces the half still
    /// has (three or more vertices on the plane) plus the new face, whose
    /// outward normal is `outward` (the local cut plane, negated for the
    /// above half).
    pub fn for_half(&self, half: &CutMesh, new_face: Plane) -> CutFaces {
        let pts = half.used_positions();
        let mut faces: Vec<Plane> = self.0.iter().filter(|f| pts.iter().filter(|p| f.distance(**p).abs() < FACE_EPS).count() >= 3).copied().collect();
        faces.push(new_face);
        CutFaces(faces)
    }

    /// The above / below faces of a fresh cut by `local` (the cut plane in
    /// the mesh's frame).
    pub fn fresh(local: &Plane) -> [Plane; 2] {
        [Plane { normal: -local.normal, d: -local.d }, *local]
    }
}

/// Original: 0x005D95E0 (cut-face normal of a piece): the normalised mean of
/// the piece's non-zero cut-face normals, (0, 1, 0) when it has none;
/// `0x005E1870` pushes the piece the other way (y scaled by `CUT_PUSH_Y`).
/// `rot` turns the local normals into world space.
pub fn face_push(faces: &CutFaces, rot: Quat) -> Vec3 {
    let sum: Vec3 = faces.0.iter().map(|f| rot * f.normal).filter(|n| *n != Vec3::ZERO).sum();
    let n = sum.try_normalize().unwrap_or(Vec3::Y);
    Vec3::new(-n.x, -CUT_PUSH_Y * n.y, -n.z)
}

#[cfg(test)]
mod face_tests {
    use super::*;

    #[test]
    fn debris_lives() {
        assert_eq!(debris_life("em0030"), 180.0);
        assert_eq!(debris_life("em022f"), 10.0);
        assert_eq!(debris_life("em0100"), 3.0);
        assert_eq!(debris_life("wp0010"), 3.0);
        assert_eq!(debris_life("bm0010"), 10.0);
        assert_eq!(debris_life("st0010"), 10.0);
    }

    #[test]
    fn one_face_matches_the_plane_push() {
        let local = Plane { normal: Vec3::new(0.6, 0.8, 0.0), d: 0.5 };
        let [above, below] = CutFaces::fresh(&local);
        let up = face_push(&CutFaces(vec![above]), Quat::IDENTITY);
        let down = face_push(&CutFaces(vec![below]), Quat::IDENTITY);
        assert!((up - Vec3::new(0.6, CUT_PUSH_Y * 0.8, 0.0)).length() < 1e-5);
        assert!((up + down).length() < 1e-5);
    }

    #[test]
    fn no_faces_pushes_down() {
        assert_eq!(face_push(&CutFaces::default(), Quat::IDENTITY), Vec3::new(0.0, -CUT_PUSH_Y, 0.0));
    }

    #[test]
    fn two_faces_average() {
        let faces = CutFaces(vec![Plane { normal: Vec3::X, d: 0.0 }, Plane { normal: Vec3::Z, d: 0.0 }]);
        let v = face_push(&faces, Quat::IDENTITY);
        let h = std::f32::consts::FRAC_1_SQRT_2;
        assert!((v - Vec3::new(-h, 0.0, -h)).length() < 1e-5);
    }
}
