//! Rigid bodies and collision shapes from a decoded `.hkx` (`hkpPhysicsData`).
//!
//! Shapes used by the install's collision files (tagfiles and packfiles):
//! `hkpConvexVerticesShape` (the bulk: 28,965 in tagfiles), `hkpListShape`,
//! `hkpMoppBvTreeShape` (+ `hkpMoppCode`), `hkpCompressedMeshShape`,
//! `hkpBoxShape`, `hkpCapsuleShape`, `hkpCylinderShape`, `hkpSphereShape`,
//! `hkpConvexTranslateShape`, `hkpConvexTransformShape` and two
//! `hkpStorageExtendedMeshShape`s. MOPP trees are only an acceleration
//! structure over their child, which is returned instead; compressed meshes
//! are decoded to triangles.

use super::{HkxFile, Struct, Value};
use crate::error::{Error, Result};

pub type Vec3 = [f32; 3];

/// A collision shape in its body's local space.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// Convex hull: vertices and outward planes (`n·p + d = 0`, `[nx, ny, nz, d]`).
    ConvexVertices { vertices: Vec<Vec3>, planes: Vec<[f32; 4]>, radius: f32 },
    Box { half_extents: Vec3, radius: f32 },
    Sphere { radius: f32 },
    Capsule { a: Vec3, b: Vec3, radius: f32 },
    Cylinder { a: Vec3, b: Vec3, radius: f32 },
    /// Child moved by `translation`.
    Translate { translation: Vec3, child: Box<Shape> },
    /// Child placed by a column-major 4x4 matrix (`hkTransform`).
    Transform { matrix: [f32; 16], child: Box<Shape> },
    List(Vec<Shape>),
    /// Triangles decoded from a compressed / extended mesh.
    Mesh { triangles: Vec<[Vec3; 3]> },
    /// A shape class this reader does not decode (name kept for stats).
    Unsupported(String),
}

impl Shape {
    /// Calls `f` for every leaf shape with its accumulated transform
    /// (column-major 4x4).
    pub fn visit_leaves(&self, m: [f32; 16], f: &mut impl FnMut(&Shape, [f32; 16])) {
        match self {
            Shape::Translate { translation, child } => {
                let mut t = m;
                let p = transform_point(&m, *translation);
                t[12] = p[0];
                t[13] = p[1];
                t[14] = p[2];
                child.visit_leaves(t, f)
            }
            Shape::Transform { matrix, child } => child.visit_leaves(mul(&m, matrix), f),
            Shape::List(c) => c.iter().for_each(|s| s.visit_leaves(m, f)),
            leaf => f(leaf, m),
        }
    }

    /// Short class-like name (stats, logs).
    pub fn kind(&self) -> &str {
        match self {
            Shape::ConvexVertices { .. } => "convex",
            Shape::Box { .. } => "box",
            Shape::Sphere { .. } => "sphere",
            Shape::Capsule { .. } => "capsule",
            Shape::Cylinder { .. } => "cylinder",
            Shape::Translate { .. } => "translate",
            Shape::Transform { .. } => "transform",
            Shape::List(_) => "list",
            Shape::Mesh { .. } => "mesh",
            Shape::Unsupported(n) => n,
        }
    }
}

/// One rigid body: name (`<obj>_ATARI_COL.M000F001_convex`, ...), world
/// transform and shape.
#[derive(Debug, Clone, PartialEq)]
pub struct RigidBody {
    pub name: String,
    /// `hkMotionState::m_transform` (column-major 4x4; identity for the
    /// stage files, whose shapes are already in world/object space).
    pub transform: [f32; 16],
    pub shape: Shape,
    pub friction: f32,
    /// `hkpCollidable` broad-phase quality type (1 fixed, 4 keyframed...).
    pub quality: i64,
    pub collision_filter: i64,
}

/// The rigid bodies of a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhysicsScene {
    pub bodies: Vec<RigidBody>,
}

pub const IDENTITY: [f32; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// Column-major 4x4 product `a · b`.
pub fn mul(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for row in 0..4 {
            r[c * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[c * 4 + k]).sum();
        }
    }
    r
}

pub fn transform_point(m: &[f32; 16], p: Vec3) -> Vec3 {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
    ]
}

fn vec3(v: Option<&Value>) -> Vec3 {
    v.and_then(Value::as_vec3).unwrap_or([0.0; 3])
}

fn as_transform(v: Option<&Value>) -> [f32; 16] {
    match v.and_then(Value::as_vec) {
        Some(m) if m.len() == 16 => {
            let mut t: [f32; 16] = m.try_into().unwrap_or(IDENTITY);
            // hkTransform's w lanes are unused (0 or 1): force an affine matrix.
            t[3] = 0.0;
            t[7] = 0.0;
            t[11] = 0.0;
            t[15] = 1.0;
            t
        }
        _ => IDENTITY,
    }
}

/// Rotates `v` by quaternion `q` (x, y, z, w).
fn rotate(q: [f32; 4], v: Vec3) -> Vec3 {
    let [x, y, z, w] = q;
    let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
    [
        v[0] + w * t[0] + (y * t[2] - z * t[1]),
        v[1] + w * t[1] + (z * t[0] - x * t[2]),
        v[2] + w * t[2] + (x * t[1] - y * t[0]),
    ]
}

/// `hkQsTransform` (translation, rotation, scale) applied to a point.
fn qs_apply(t: Option<&[f32]>, p: Vec3) -> Vec3 {
    let Some(t) = t.filter(|t| t.len() >= 12) else { return p };
    let s = [t[8], t[9], t[10]];
    let scaled = [p[0] * s[0], p[1] * s[1], p[2] * s[2]];
    let r = rotate([t[4], t[5], t[6], t[7]], scaled);
    [r[0] + t[0], r[1] + t[1], r[2] + t[2]]
}

/// Decodes the triangles of an `hkpCompressedMeshShape` (2010.2): chunks of
/// u16-quantised vertices (`offset + q · error`) with triangle strips then a
/// triangle list, optionally instancing another chunk (`reference`) and
/// placed by `transforms[transformIndex]`; plus full-precision big
/// triangles.
fn compressed_mesh(file: &HkxFile, s: &Struct) -> Vec<[Vec3; 3]> {
    let error = s.real("error").unwrap_or(0.001);
    let transforms: Vec<&[f32]> = s.array("transforms").iter().filter_map(Value::as_vec).collect();
    let chunk_of = |v: &Value| -> Option<Struct> {
        match v {
            Value::Struct(c) => Some(c.clone()),
            Value::Object(Some(i)) => file.object(*i).cloned(),
            _ => None,
        }
    };
    let chunks: Vec<Struct> = s.array("chunks").iter().filter_map(chunk_of).collect();
    let mut tris = Vec::new();
    for c in &chunks {
        let reference = c.int("reference").unwrap_or(0xFFFF);
        let geo = if reference != 0xFFFF { chunks.get(reference as usize).unwrap_or(c) } else { c };
        let offset = vec3(geo.get("offset"));
        let q = geo.get("vertices").map(Value::ints).unwrap_or_default();
        let xf = transforms.get(c.int("transformIndex").unwrap_or(0) as usize).copied();
        let verts: Vec<Vec3> = q
            .as_chunks::<3>()
            .0
            .iter()
            .map(|v| qs_apply(xf, [offset[0] + v[0] as f32 * error, offset[1] + v[1] as f32 * error, offset[2] + v[2] as f32 * error]))
            .collect();
        let idx = geo.get("indices").map(Value::ints).unwrap_or_default();
        let strips = geo.get("stripLengths").map(Value::ints).unwrap_or_default();
        let mut push = |a: i64, b: i64, c: i64| {
            if a == b || b == c || a == c {
                return;
            }
            if let (Some(&pa), Some(&pb), Some(&pc)) = (verts.get(a as usize), verts.get(b as usize), verts.get(c as usize)) {
                tris.push([pa, pb, pc]);
            }
        };
        let mut at = 0usize;
        for &len in &strips {
            let len = len.max(0) as usize;
            let strip = idx.get(at..(at + len).min(idx.len())).unwrap_or(&[]);
            for (k, w) in strip.windows(3).enumerate() {
                if k % 2 == 0 {
                    push(w[0], w[1], w[2]);
                } else {
                    push(w[1], w[0], w[2]);
                }
            }
            at += len;
        }
        for t in idx.get(at..).unwrap_or(&[]).as_chunks::<3>().0 {
            push(t[0], t[1], t[2]);
        }
    }
    let big: Vec<Vec3> = s.array("bigVertices").iter().filter_map(Value::as_vec3).collect();
    for t in s.array("bigTriangles").iter().filter_map(Value::as_struct) {
        let xf = transforms.get(t.int("transformIndex").unwrap_or(0) as usize).copied();
        let g = |n: &str| big.get(t.int(n).unwrap_or(-1) as usize).map(|p| qs_apply(xf, *p));
        if let (Some(a), Some(b), Some(c)) = (g("a"), g("b"), g("c")) {
            tris.push([a, b, c]);
        }
    }
    tris
}

/// `hkpStorageExtendedMeshShape`: triangle subparts with their own vertex
/// and index arrays (the two in the install are read as plain triangle lists).
fn extended_mesh(file: &HkxFile, s: &Struct) -> Vec<[Vec3; 3]> {
    let mut tris = Vec::new();
    for sub in s.array("meshstorage").iter().filter_map(|v| v.as_object().and_then(|i| file.object(i))) {
        let verts: Vec<Vec3> = sub.array("vertices").iter().filter_map(Value::as_vec3).collect();
        let idx: Vec<i64> = ["indices32", "indices16", "indices8"].iter().map(|n| sub.get(n).map(Value::ints).unwrap_or_default()).find(|v| !v.is_empty()).unwrap_or_default();
        for t in idx.as_chunks::<3>().0 {
            let g = |i: i64| verts.get(i as usize).copied();
            if let (Some(a), Some(b), Some(c)) = (g(t[0]), g(t[1]), g(t[2])) {
                tris.push([a, b, c]);
            }
        }
    }
    tris
}

fn shape(file: &HkxFile, index: Option<usize>, depth: usize) -> Shape {
    let Some(s) = index.and_then(|i| file.object(i)) else { return Shape::Unsupported("null".into()) };
    if depth > 16 {
        return Shape::Unsupported("too deep".into());
    }
    let radius = s.real("radius").unwrap_or(0.0);
    let child = |name: &str| -> Option<usize> {
        match s.get(name)? {
            Value::Struct(c) => c.object("childShape"),
            v => v.as_object(),
        }
    };
    match s.class.as_str() {
        "hkpConvexVerticesShape" => {
            let n = s.int("numVertices").unwrap_or(0).max(0) as usize;
            let mut vertices = Vec::with_capacity(n);
            for fv in s.array("rotatedVertices").iter().filter_map(Value::as_struct) {
                let (x, y, z) = (fv.get("x").and_then(Value::as_vec), fv.get("y").and_then(Value::as_vec), fv.get("z").and_then(Value::as_vec));
                let (Some(x), Some(y), Some(z)) = (x, y, z) else { continue };
                for k in 0..4.min(x.len()).min(y.len()).min(z.len()) {
                    vertices.push([x[k], y[k], z[k]]);
                }
            }
            vertices.truncate(n);
            let planes = s.array("planeEquations").iter().filter_map(Value::as_vec).filter(|p| p.len() >= 4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
            Shape::ConvexVertices { vertices, planes, radius }
        }
        "hkpBoxShape" => Shape::Box { half_extents: vec3(s.get("halfExtents")), radius },
        "hkpSphereShape" => Shape::Sphere { radius },
        "hkpCapsuleShape" => Shape::Capsule { a: vec3(s.get("vertexA")), b: vec3(s.get("vertexB")), radius },
        "hkpCylinderShape" => Shape::Cylinder { a: vec3(s.get("vertexA")), b: vec3(s.get("vertexB")), radius: s.real("cylRadius").unwrap_or(radius) },
        "hkpConvexTranslateShape" => Shape::Translate { translation: vec3(s.get("translation")), child: Box::new(shape(file, child("childShape"), depth + 1)) },
        "hkpConvexTransformShape" => Shape::Transform { matrix: as_transform(s.get("transform")), child: Box::new(shape(file, child("childShape"), depth + 1)) },
        "hkpMoppBvTreeShape" => shape(file, child("child"), depth + 1),
        "hkpListShape" => Shape::List(
            s.array("childInfo").iter().filter_map(Value::as_struct).map(|ci| shape(file, ci.object("shape"), depth + 1)).collect(),
        ),
        "hkpCompressedMeshShape" => Shape::Mesh { triangles: compressed_mesh(file, s) },
        "hkpStorageExtendedMeshShape" => Shape::Mesh { triangles: extended_mesh(file, s) },
        other => Shape::Unsupported(other.to_string()),
    }
}

impl PhysicsScene {
    /// Every `hkpRigidBody` of the file with its shape tree.
    pub fn from_file(file: &HkxFile) -> Result<PhysicsScene> {
        let mut bodies = Vec::new();
        for (_, b) in file.of_class("hkpRigidBody") {
            let col = b.child("collidable");
            let shape_index = col.and_then(|c| c.object("shape"));
            let bp = col.and_then(|c| c.child("broadPhaseHandle"));
            let transform = as_transform(b.child("motion").and_then(|m| m.child("motionState")).and_then(|m| m.get("transform")));
            bodies.push(RigidBody {
                name: b.str("name").unwrap_or_default().to_string(),
                transform,
                shape: shape(file, shape_index, 0),
                friction: b.child("material").and_then(|m| m.real("friction")).unwrap_or(0.5),
                quality: bp.and_then(|h| h.int("objectQualityType")).unwrap_or(0),
                collision_filter: bp.and_then(|h| h.int("collisionFilterInfo")).unwrap_or(0),
            });
        }
        if bodies.is_empty() && file.of_class("hkpPhysicsData").next().is_none() {
            return Err(Error::Invalid("no hkpPhysicsData in file".into()));
        }
        Ok(PhysicsScene { bodies })
    }

    /// Parses bytes straight to rigid bodies.
    pub fn parse(data: &[u8]) -> Result<PhysicsScene> {
        PhysicsScene::from_file(&HkxFile::parse(data)?)
    }
}

/// Triangulates a convex hull from its vertices and plane equations: each
/// plane's vertices (within `eps`) sorted around their centroid, fanned.
pub fn convex_triangles(vertices: &[Vec3], planes: &[[f32; 4]]) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    // Vertices sit on their planes to float precision of world-space
    // coordinates (rooms reach ±300 m).
    let scale = vertices.iter().flat_map(|v| v.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
    let eps = 4e-3 + 1e-5 * scale;
    for p in planes {
        let n = [p[0], p[1], p[2]];
        let face: Vec<Vec3> = vertices.iter().copied().filter(|v| (n[0] * v[0] + n[1] * v[1] + n[2] * v[2] + p[3]).abs() < eps).collect();
        if face.len() < 3 {
            continue;
        }
        let c = face.iter().fold([0.0f32; 3], |a, v| [a[0] + v[0], a[1] + v[1], a[2] + v[2]]).map(|x| x / face.len() as f32);
        // In-plane basis.
        let u = {
            let a = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            let u = [n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0]];
            let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt().max(1e-12);
            u.map(|x| x / l)
        };
        let w = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
        let mut ring: Vec<(f32, Vec3)> = face
            .iter()
            .map(|v| {
                let d = [v[0] - c[0], v[1] - c[1], v[2] - c[2]];
                ((d[0] * w[0] + d[1] * w[1] + d[2] * w[2]).atan2(d[0] * u[0] + d[1] * u[1] + d[2] * u[2]), *v)
            })
            .collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        ring.dedup_by(|a, b| (a.1[0] - b.1[0]).abs() + (a.1[1] - b.1[1]).abs() + (a.1[2] - b.1[2]).abs() < 1e-5);
        for k in 1..ring.len().saturating_sub(1) {
            // Counter-clockwise seen from outside (along +n).
            out.push([ring[0].1, ring[k].1, ring[k + 1].1]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_cube_triangulates() {
        let mut v = Vec::new();
        for x in [0.0, 2.0] {
            for y in [0.0, 1.0] {
                for z in [0.0, 3.0] {
                    v.push([x, y, z]);
                }
            }
        }
        let planes = [[1.0, 0.0, 0.0, -2.0], [-1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, -1.0], [0.0, -1.0, 0.0, 0.0], [0.0, 0.0, 1.0, -3.0], [0.0, 0.0, -1.0, 0.0]];
        let t = convex_triangles(&v, &planes);
        assert_eq!(t.len(), 12);
        // Total area = 2·(2·1 + 1·3 + 2·3) = 22.
        let area: f32 = t
            .iter()
            .map(|[a, b, c]| {
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let x = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                0.5 * (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt()
            })
            .sum();
        assert!((area - 22.0).abs() < 1e-4, "{area}");
        // Outward winding: the +y face's normal points up.
        let top = t.iter().find(|tri| tri.iter().all(|p| p[1] == 1.0)).unwrap();
        let u = [top[1][0] - top[0][0], top[1][1] - top[0][1], top[1][2] - top[0][2]];
        let w = [top[2][0] - top[0][0], top[2][1] - top[0][1], top[2][2] - top[0][2]];
        assert!(u[2] * w[0] - u[0] * w[2] > 0.0);
    }

    #[test]
    fn quaternion_rotation() {
        let s = std::f32::consts::FRAC_1_SQRT_2;
        // 90° about +Y maps +X to -Z.
        let r = rotate([0.0, s, 0.0, s], [1.0, 0.0, 0.0]);
        assert!((r[0]).abs() < 1e-6 && (r[2] + 1.0).abs() < 1e-6);
    }
}
