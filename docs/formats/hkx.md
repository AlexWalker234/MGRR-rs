# HKX — Havok 2010.2 collision (`*_col.hkx`)

Parser: `crates/mgrr-formats/src/hkx/` (`mod.rs` object model, `tagfile.rs`,
`packfile.rs`, `physics.rs` rigid bodies and shapes). Collision world:
`crates/mgrr-game/src/collision.rs`. Tests:
`cargo test -p mgrr-formats --test collision -- --include-ignored --nocapture`.

The game links Havok 2010.2 (`hk_2010.2.0-r1`). Every collision in the install
is an `.hkx` member of a DAT:

| Where | Name | Content |
|---|---|---|
| `sta/<room>.dat` | `<room>_<n>_col.hkx` | the room's static collision, **world space** (R-00: `ra00_0/1`, `ra01_0`, `ra03_0/1`); only those linked by `<room>_colLink.bxm` load (`0x00935B70`) |
| `bm/ba/bh/<id>.dat` | `<id>_col.hkx` | a placed object's collision, **object space** (× its LY2 transform) |
| `pl/pl0010.dat` | `pl0010_col.hkx` | Raiden's 15 body hulls (packfile; hit volumes, not the movement capsule) |
| `em/…`, `wp/…` | `<id>_col.hkx` | enemies / weapons |

Parse rate over the install: **1,237 of 1,238** files (1,204 tagfiles, 34
packfiles); the one failure (`st2/r207_2_col.hkx`) uses tag 14, which the
reader does not know. The leaf shapes are mostly `hkpConvexVerticesShape`
(28,965 in tagfiles); also `hkpListShape`, `hkpMoppBvTreeShape` +
`hkpMoppCode`, `hkpCompressedMeshShape`, `hkpBoxShape`, `hkpCapsuleShape`,
`hkpCylinderShape`, `hkpSphereShape`, `hkpConvexTranslateShape`,
`hkpConvexTransformShape` and two `hkpStorageExtendedMeshShape`s.

## Object tree

Both containers hold the same tree:

```text
hkRootLevelContainer.namedVariants[] → "Physics Data" hkpPhysicsData
  .systems[] → hkpPhysicsSystem .rigidBodies[] → hkpRigidBody
     .name                       "<room>_ATARI_COL.M003F000_convex_VF"
     .collidable.shape           → shape tree (below)
     .collidable.broadPhaseHandle.collisionFilterInfo  (always 0 here)
     .material.friction / restitution
     .motion.motionState.transform   (4×4, column-major)
```

Shape tree: `hkpMoppBvTreeShape` → child (`hkpListShape` / mesh); list →
`childInfo[].shape`; `hkpConvexTranslate/TransformShape` → child with an
offset; leaves are hulls, boxes, capsules, cylinders, spheres and meshes.

## Binary tagfile (`1E 0D B0 CA CE FA 11 D0`)

Self-describing stream (format version 3), reverse-engineered from the files:

```text
int     : byte 0 = continue(bit 7) | value bits 1..6 | sign(bit 0),
          then 7 value bits per byte while bit 7 is set
string  : int n; n > 0 → n bytes, appended to the string table;
          n <= 0 → table entry -n (the table starts as ["", null])
tag 1   FILE_INFO  int version (3)
tag 2   METADATA   string name, int version, int parent (class index, 0 = none),
                   int member count, members: string name, int type
                   [int tuple size if type & 0x20]
                   [string class name if the base type is OBJECT or STRUCT]
tag 3/4 OBJECT     int class index, struct body (objects are numbered 1.. in
                   file order; a reference is that number, 0 = null)
tag 7   FILE_END
```

Struct body: a presence bit field over all members of the class and its
parents (parents first, `ceil(n/8)` bytes), then the present members. Types:
0 void, 1 byte, 2 int, 3 real (f32), 4/5/6/7 vec of 4/8/12/16 floats,
8 object reference (int), 9 struct, 10 string; `| 0x10` array (int count, then
the elements), `| 0x20` tuple (fixed count from the metadata). Arrays of ints
and of vec4 carry one extra int first (bytes per int = 4; floats stored per
vec4 = 3 or 4, the rest zero). Arrays of structs are column-wise: one presence
bit field for the struct class, then each present member as a run of `count`
values.

## Packfile (`57 E0 E0 57 10 C0 C0 10`)

A 32-bit memory image (`hk_2010.2.0-r1`, layout `04 01 00 01`):

| Offset | Field |
|---|---|
| 0x00 | magic, i32 user tag, i32 file version (8) |
| 0x10 | u8[4] layout: pointer size 4, little endian, reuse padding 0, empty base 1 |
| 0x14 | i32 sections (3), contents section / offset, class-name section / offset |
| 0x28 | char[16] `hk_2010.2.0-r1`, i32 flags, pad |
| 0x40 | section headers, 0x30 bytes: char[20] tag (`__classnames__`, `__types__`, `__data__`), u32 data start, then offsets (from the data start) of local fixups, global fixups, virtual fixups, exports, imports, end |

Class names: u32 signature, `0x09`, NUL-terminated name. Local fixups
`(pointer offset, target offset)`; global `(pointer offset, section, target)`;
virtual `(object offset, section, class-name offset)` — the virtual fixups
list every object and its class. `hkArray` = `{ptr, i32 size, i32 capacity |
flags}`; the `__types__` section is empty: **no `hkClass` reflection** in these
files, so the reader takes members at fixed 32-bit offsets (checked against
the tagfile versions of the same classes and the decoded geometry):

| Class | Members (offset) |
|---|---|
| `hkpPhysicsData` | worldCinfo 0x08, systems hkArray 0x0C |
| `hkpPhysicsSystem` | rigidBodies 0x08, name 0x38 |
| `hkpRigidBody` | shape 0x10, shapeKey 0x14, broadphase type 0x28, quality 0x2A, collisionFilterInfo 0x2C, name 0x78, friction 0x90, restitution 0x94, transform 0xF0 (16 floats) |
| `hkpConvexVerticesShape` | radius 0x10, aabbHalfExtents 0x20, aabbCenter 0x30, rotatedVertices 0x40 (48-byte FourTransposedPoints), numVertices 0x4C, planeEquations 0x58 |
| `hkpBoxShape` | radius 0x10, halfExtents 0x20 |
| `hkpSphereShape` | radius 0x10 |
| `hkpCapsuleShape` / `hkpCylinderShape` | radius 0x10 (cylRadius 0x14), vertexA 0x20, vertexB 0x30 |
| `hkpConvexTranslateShape` / `…TransformShape` | radius 0x10, childShape 0x18, translation / transform 0x20 |
| `hkpMoppBvTreeShape` | code 0x14, childShape 0x34 |
| `hkpListShape` | childInfo 0x18 (16-byte entries, shape first), aabb 0x30 / 0x40 |
| `hkpCompressedMeshShape` | bitsPerIndex 0x18, radius 0x28, materials 0x30, materials8 0x48, transforms 0x54 (48-byte QsTransform), bigVertices 0x60, bigTriangles 0x6C (16 B), chunks 0x78 (0x50 B), convexPieces 0x84 (0x40 B), error 0x90, bounds 0xA0 / 0xB0 |
| chunk (0x50) | offset 0x00, vertices u16[] 0x10, indices u16[] 0x1C, stripLengths 0x28, weldingInfo 0x34, materialInfo 0x40, reference u16 0x44, transformIndex u16 0x46 |

## Geometry

* **Convex hulls** are stored as vertices + plane equations, not faces. The
  triangles are rebuilt per plane: the vertices on the plane
  (`|n·p + d| < 4e-3 + 1e-5·scale`) sorted by angle around their centroid and
  fanned (`physics::convex_triangles`).
* **Compressed meshes**: chunk vertex = `offset + q × error` (q = the u16
  triple), placed by `transforms[transformIndex]` when it is not 0xFFFF;
  `stripLengths` strips first (alternating winding), then the rest of
  `indices` as a list; `bigTriangles` index `bigVertices`. A chunk with
  `reference` != 0xFFFF reuses that chunk's data.
* MOPP code is an acceleration tree over the child shape; it is not
  interpreted (the child is used directly).

## Body names

The collision layer is in the rigid body's name (all filter values are 0):
`<room>_ATARI_COL.M<material>F<flags>_<kind>` — `ATARI` = hit/collision,
`M###` surface material, `F###` flags, `convex` / `convex_VF` hull kinds.
`*_bar_*` bodies are invisible barriers (R-00: a 23 m tall wall at x = 65
closing the start area); `DEADFLOOR` is the kill plane (a sphere 100 m
below; skipped); `*_dam*` are the destroyed states of breakables (skipped).
R-00 loads 5,082 triangles from 68 bodies: the rooms' and those of 43 placed
objects (cars, lamp posts, planters, …).
