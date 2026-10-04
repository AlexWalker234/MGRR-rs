//! Havok 2010.2 packfile reader (32-bit little-endian layout `04 01 00 01`).
//!
//! ```text
//! 0x00 u32 0x57E0E057, u32 0x10C0C010, i32 user tag, i32 file version (8)
//! 0x10 u8[4] layout (pointer size 4, little endian, reuse padding 0,
//!      empty base class optimisation 1)
//! 0x14 i32 section count (3), i32 contents section, i32 contents offset,
//!      i32 class-name section, i32 class-name offset
//! 0x28 char[16] "hk_2010.2.0-r1", i32 flags, i32 pad
//! 0x40 section headers, 0x30 bytes: char[20] tag (__classnames__,
//!      __types__, __data__), u32 absolute data start, then u32 offsets
//!      (relative to the data start) of local fixups, global fixups,
//!      virtual fixups, exports, imports, end
//! class names: u32 signature, u8 0x09, NUL-terminated name
//! local fixups:   (u32 pointer offset, u32 target offset), same section
//! global fixups:  (u32 pointer offset, u32 section, u32 target offset)
//! virtual fixups: (u32 object offset, u32 section, u32 class-name offset)
//! ```
//! Objects are C++ memory images: the packfiles in the install carry no
//! reflection data (`hkClass` objects), so the members of the classes the
//! game uses are read at their 32-bit offsets (verified on the files; see
//! `docs/formats/hkx.md`) and named like the tagfile members. Other classes
//! (the `hkx*` scene description) are returned without fields.

use super::{Container, HkxFile, Struct, Value};
use crate::error::{Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};
use std::collections::HashMap;

struct Section {
    name: String,
    start: usize,
    offsets: [usize; 7],
}

struct Pack<'a> {
    /// The `__data__` section bytes.
    data: &'a [u8],
    /// Pointer location → target, both offsets in `__data__`.
    ptrs: HashMap<usize, usize>,
    /// Object offset → object index.
    objects: HashMap<usize, usize>,
}

impl Pack<'_> {
    fn u8(&self, o: usize) -> u8 {
        self.data.get(o).copied().unwrap_or(0)
    }
    fn u16(&self, o: usize) -> u16 {
        self.data.get(o..o + 2).map(LE::read_u16).unwrap_or(0)
    }
    fn u32(&self, o: usize) -> u32 {
        self.data.get(o..o + 4).map(LE::read_u32).unwrap_or(0)
    }
    fn f32(&self, o: usize) -> f32 {
        self.data.get(o..o + 4).map(LE::read_f32).unwrap_or(0.0)
    }
    fn vec(&self, o: usize, n: usize) -> Value {
        Value::Vec((0..n).map(|i| self.f32(o + 4 * i)).collect())
    }
    fn ptr(&self, o: usize) -> Option<usize> {
        self.ptrs.get(&o).copied()
    }
    fn object(&self, o: usize) -> Value {
        Value::Object(self.ptr(o).and_then(|t| self.objects.get(&t).copied()))
    }
    fn cstr(&self, o: usize) -> Value {
        Value::Str(self.ptr(o).map(|t| {
            let end = self.data[t..].iter().position(|&b| b == 0).map_or(self.data.len(), |p| t + p);
            String::from_utf8_lossy(&self.data[t..end]).into_owned()
        }))
    }
    /// `hkArray` at `o`: (element data offset, count).
    fn array(&self, o: usize) -> (usize, usize) {
        let n = self.u32(o + 4) as usize;
        (self.ptr(o).unwrap_or(0), if self.ptr(o).is_some() { n.min(self.data.len()) } else { 0 })
    }
    fn array_map(&self, o: usize, stride: usize, f: impl Fn(usize) -> Value) -> Value {
        let (at, n) = self.array(o);
        Value::Array((0..n).map(|i| f(at + i * stride)).collect())
    }
    fn u16_array(&self, o: usize) -> Value {
        self.array_map(o, 2, |a| Value::Int(self.u16(a) as i64))
    }
    fn u32_array(&self, o: usize) -> Value {
        self.array_map(o, 4, |a| Value::Int(self.u32(a) as i64))
    }
    fn u8_array(&self, o: usize) -> Value {
        self.array_map(o, 1, |a| Value::Byte(self.u8(a)))
    }

    fn decode(&self, class: &str, o: usize) -> Struct {
        let mut f: Vec<(String, Value)> = Vec::new();
        let mut put = |n: &str, v: Value| f.push((n.to_string(), v));
        match class {
            "hkRootLevelContainer" => put(
                "namedVariants",
                self.array_map(o, 16, |a| {
                    Value::Struct(Struct {
                        class: "hkRootLevelContainerNamedVariant".into(),
                        fields: vec![("name".into(), self.cstr(a)), ("className".into(), self.cstr(a + 4)), ("variant".into(), self.object(a + 8))],
                    })
                }),
            ),
            "hkpPhysicsData" => {
                put("worldCinfo", self.object(o + 8));
                put("systems", self.array_map(o + 0xC, 4, |a| self.object(a)));
            }
            "hkpPhysicsSystem" => {
                put("rigidBodies", self.array_map(o + 8, 4, |a| self.object(a)));
                put("name", self.cstr(o + 0x38));
            }
            "hkpRigidBody" => {
                put(
                    "collidable",
                    Value::Struct(Struct {
                        class: "hkpLinkedCollidable".into(),
                        fields: vec![
                            ("shape".into(), self.object(o + 0x10)),
                            ("shapeKey".into(), Value::Int(self.u32(o + 0x14) as i32 as i64)),
                            (
                                "broadPhaseHandle".into(),
                                Value::Struct(Struct {
                                    class: "hkpTypedBroadPhaseHandle".into(),
                                    fields: vec![
                                        ("type".into(), Value::Int(self.u8(o + 0x28) as i64)),
                                        ("objectQualityType".into(), Value::Int(self.u8(o + 0x2A) as i64)),
                                        ("collisionFilterInfo".into(), Value::Int(self.u32(o + 0x2C) as i64)),
                                    ],
                                }),
                            ),
                        ],
                    }),
                );
                put("name", self.cstr(o + 0x78));
                put(
                    "material",
                    Value::Struct(Struct {
                        class: "hkpMaterial".into(),
                        fields: vec![("friction".into(), Value::Real(self.f32(o + 0x90))), ("restitution".into(), Value::Real(self.f32(o + 0x94)))],
                    }),
                );
                put(
                    "motion",
                    Value::Struct(Struct {
                        class: "hkpMotion".into(),
                        fields: vec![(
                            "motionState".into(),
                            Value::Struct(Struct { class: "hkMotionState".into(), fields: vec![("transform".into(), self.vec(o + 0xF0, 16))] }),
                        )],
                    }),
                );
            }
            "hkpConvexVerticesShape" => {
                put("radius", Value::Real(self.f32(o + 0x10)));
                put("aabbHalfExtents", self.vec(o + 0x20, 4));
                put("aabbCenter", self.vec(o + 0x30, 4));
                put(
                    "rotatedVertices",
                    self.array_map(o + 0x40, 48, |a| {
                        Value::Struct(Struct {
                            class: "hkpConvexVerticesShapeFourVectors".into(),
                            fields: vec![("x".into(), self.vec(a, 4)), ("y".into(), self.vec(a + 16, 4)), ("z".into(), self.vec(a + 32, 4))],
                        })
                    }),
                );
                put("numVertices", Value::Int(self.u32(o + 0x4C) as i64));
                put("planeEquations", self.array_map(o + 0x58, 16, |a| self.vec(a, 4)));
            }
            "hkpBoxShape" => {
                put("radius", Value::Real(self.f32(o + 0x10)));
                put("halfExtents", self.vec(o + 0x20, 4));
            }
            "hkpSphereShape" => put("radius", Value::Real(self.f32(o + 0x10))),
            "hkpCapsuleShape" => {
                put("radius", Value::Real(self.f32(o + 0x10)));
                put("vertexA", self.vec(o + 0x20, 4));
                put("vertexB", self.vec(o + 0x30, 4));
            }
            "hkpCylinderShape" => {
                put("radius", Value::Real(self.f32(o + 0x10)));
                put("cylRadius", Value::Real(self.f32(o + 0x14)));
                put("vertexA", self.vec(o + 0x20, 4));
                put("vertexB", self.vec(o + 0x30, 4));
            }
            "hkpConvexTranslateShape" | "hkpConvexTransformShape" => {
                put("radius", Value::Real(self.f32(o + 0x10)));
                put(
                    "childShape",
                    Value::Struct(Struct { class: "hkpSingleShapeContainer".into(), fields: vec![("childShape".into(), self.object(o + 0x18))] }),
                );
                if class == "hkpConvexTranslateShape" {
                    put("translation", self.vec(o + 0x20, 4));
                } else {
                    put("transform", self.vec(o + 0x20, 16));
                }
            }
            "hkpMoppBvTreeShape" => {
                put("code", self.object(o + 0x14));
                put(
                    "child",
                    Value::Struct(Struct { class: "hkpSingleShapeContainer".into(), fields: vec![("childShape".into(), self.object(o + 0x34))] }),
                );
            }
            "hkpListShape" => {
                put(
                    "childInfo",
                    self.array_map(o + 0x18, 16, |a| {
                        Value::Struct(Struct {
                            class: "hkpListShapeChildInfo".into(),
                            fields: vec![("shape".into(), self.object(a)), ("collisionFilterInfo".into(), Value::Int(self.u32(a + 4) as i64))],
                        })
                    }),
                );
                put("aabbHalfExtents", self.vec(o + 0x30, 4));
                put("aabbCenter", self.vec(o + 0x40, 4));
            }
            "hkpCompressedMeshShape" => {
                put("bitsPerIndex", Value::Int(self.u32(o + 0x18) as i64));
                put("radius", Value::Real(self.f32(o + 0x28)));
                put("materials8", self.u8_array(o + 0x48));
                put("transforms", self.array_map(o + 0x54, 48, |a| self.vec(a, 12)));
                put("bigVertices", self.array_map(o + 0x60, 16, |a| self.vec(a, 4)));
                put(
                    "bigTriangles",
                    self.array_map(o + 0x6C, 16, |a| {
                        Value::Struct(Struct {
                            class: "hkpCompressedMeshShapeBigTriangle".into(),
                            fields: vec![
                                ("a".into(), Value::Int(self.u16(a) as i64)),
                                ("b".into(), Value::Int(self.u16(a + 2) as i64)),
                                ("c".into(), Value::Int(self.u16(a + 4) as i64)),
                                ("material".into(), Value::Int(self.u32(a + 8) as i64)),
                                ("transformIndex".into(), Value::Int(self.u16(a + 14) as i64)),
                            ],
                        })
                    }),
                );
                // Chunks are inline structs here (objects in tagfiles).
                put(
                    "chunks",
                    self.array_map(o + 0x78, 0x50, |a| {
                        Value::Struct(Struct {
                            class: "hkpCompressedMeshShapeChunk".into(),
                            fields: vec![
                                ("offset".into(), self.vec(a, 4)),
                                ("vertices".into(), self.u16_array(a + 0x10)),
                                ("indices".into(), self.u16_array(a + 0x1C)),
                                ("stripLengths".into(), self.u16_array(a + 0x28)),
                                ("weldingInfo".into(), self.u16_array(a + 0x34)),
                                ("materialInfo".into(), Value::Int(self.u32(a + 0x40) as i64)),
                                ("reference".into(), Value::Int(self.u16(a + 0x44) as i64)),
                                ("transformIndex".into(), Value::Int(self.u16(a + 0x46) as i64)),
                            ],
                        })
                    }),
                );
                put(
                    "convexPieces",
                    self.array_map(o + 0x84, 0x40, |a| {
                        Value::Struct(Struct {
                            class: "hkpCompressedMeshShapeConvexPiece".into(),
                            fields: vec![
                                ("offset".into(), self.vec(a, 4)),
                                ("vertices".into(), self.u16_array(a + 0x10)),
                                ("faceVertices".into(), self.u8_array(a + 0x1C)),
                                ("faceOffsets".into(), self.u16_array(a + 0x28)),
                                ("reference".into(), Value::Int(self.u16(a + 0x34) as i64)),
                                ("transformIndex".into(), Value::Int(self.u16(a + 0x36) as i64)),
                            ],
                        })
                    }),
                );
                put("error", Value::Real(self.f32(o + 0x90)));
                put(
                    "bounds",
                    Value::Struct(Struct { class: "hkAabb".into(), fields: vec![("min".into(), self.vec(o + 0xA0, 4)), ("max".into(), self.vec(o + 0xB0, 4))] }),
                );
                put("materials", self.u32_array(o + 0x30));
            }
            _ => {}
        }
        Struct { class: class.to_string(), fields: f }
    }
}

fn read_fixups(d: &[u8], from: usize, to: usize, stride: usize) -> Vec<[u32; 3]> {
    let mut out = Vec::new();
    let mut o = from;
    while o + stride <= to.min(d.len()) {
        let a = LE::read_u32(&d[o..]);
        if a != 0xFFFF_FFFF {
            let b = LE::read_u32(&d[o + 4..]);
            let c = if stride == 12 { LE::read_u32(&d[o + 8..]) } else { 0 };
            out.push([a, b, c]);
        }
        o += stride;
    }
    out
}

/// Parses a packfile.
pub fn parse(d: &[u8]) -> Result<HkxFile> {
    crate::error::check_magic(d, &super::PACKFILE_MAGIC, "Havok packfile")?;
    let h = crate::error::slice(d, 0, 0x40)?;
    let file_version = LE::read_i32(&h[0xC..]);
    let layout = &h[0x10..0x14];
    if layout != [4, 1, 0, 1] || file_version != 8 {
        return Err(Error::Invalid(format!("unsupported packfile v{file_version} layout {layout:?}")));
    }
    let nsec = LE::read_i32(&h[0x14..]).clamp(0, 16) as usize;
    let version = String::from_utf8_lossy(h[0x28..0x38].split(|&b| b == 0).next().unwrap_or(&[])).into_owned();
    let mut sections = Vec::new();
    for i in 0..nsec {
        let s = crate::error::slice(d, 0x40 + 0x30 * i, 0x30)?;
        let name = String::from_utf8_lossy(s[..20].split(|&b| b == 0).next().unwrap_or(&[])).into_owned();
        let start = LE::read_u32(&s[20..]) as usize;
        let mut offsets = [0usize; 7];
        for (k, v) in offsets.iter_mut().enumerate().skip(1) {
            *v = LE::read_u32(&s[20 + 4 * k..]) as usize;
        }
        sections.push(Section { name, start, offsets });
    }
    let si = |n: &str| sections.iter().position(|s| s.name == n);
    let (Some(names_i), Some(data_i)) = (si("__classnames__"), si("__data__")) else {
        return Err(Error::Invalid("packfile without __classnames__/__data__".into()));
    };
    // Class names keyed by the offset of the name string.
    let cn = &sections[names_i];
    let cn_bytes = crate::error::slice(d, cn.start, cn.offsets[1])?;
    let mut class_names = HashMap::new();
    let mut o = 0;
    while o + 5 < cn_bytes.len() {
        if LE::read_u32(&cn_bytes[o..]) == 0xFFFF_FFFF {
            break;
        }
        let end = cn_bytes[o + 5..].iter().position(|&b| b == 0).map_or(cn_bytes.len(), |p| o + 5 + p);
        class_names.insert(o + 5, String::from_utf8_lossy(&cn_bytes[o + 5..end]).into_owned());
        o = end + 1;
    }
    let ds = &sections[data_i];
    let [_, local, global, virt, exports, _, _] = ds.offsets;
    let data = crate::error::slice(d, ds.start, local)?;
    let mut ptrs = HashMap::new();
    for [s, t, _] in read_fixups(d, ds.start + local, ds.start + global, 8) {
        ptrs.insert(s as usize, t as usize);
    }
    for [s, sec, t] in read_fixups(d, ds.start + global, ds.start + virt, 12) {
        if sec as usize == data_i {
            ptrs.insert(s as usize, t as usize);
        }
    }
    let mut list = Vec::new();
    for [s, sec, t] in read_fixups(d, ds.start + virt, ds.start + exports, 12) {
        if sec as usize == names_i {
            list.push((s as usize, class_names.get(&(t as usize)).cloned().unwrap_or_else(|| format!("?{t:x}"))));
        }
    }
    let objects_at: HashMap<usize, usize> = list.iter().enumerate().map(|(i, (s, _))| (*s, i)).collect();
    let pack = Pack { data, ptrs, objects: objects_at };
    let objects = list.iter().map(|(s, class)| pack.decode(class, *s)).collect();
    Ok(HkxFile { container: Container::Packfile, version, objects })
}
