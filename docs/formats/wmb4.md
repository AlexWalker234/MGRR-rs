# WMB4 — MGR:R model format (`.wmb`)

Parser: `crates/mgrr-formats/src/wmb.rs` (`Wmb::parse`). Tool: `mgrr-tool model <dat>`,
`mgrr-tool export-obj <dat> re/<out>.obj`.

**Sources.** Starting point: the public 010 Editor templates `MGRR wmb.bt` /
`MGRR wmb base.bt` in Kerilk's `bayonetta_tools` (`binary_templates/`). Every field
below was then checked against retail `pl/pl0100.dat:pl0100.wmb` by hex dump, and the
parser + `Wmb::validate()` cross-reference checks were run over **all 1,241 WMB4 files**
in the install (`cargo test -p mgrr-formats --test models -- --include-ignored`).
Where the template and the data disagree, the data wins (noted below).
No Ghidra function has been matched to the loader yet.

All values little-endian. Offsets are absolute file offsets; an offset of 0 means
"section absent". Sections are not guaranteed to be aligned (pl0100 materials start
at an odd offset).

## Header (0x6C bytes, data starts at 0x80 in practice)

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | char[4] | magic | `WMB4` |
| 0x04 | u32 | unknown | always 0 |
| 0x08 | u32 | vertex format | bit flags, see below |
| 0x0C | u16 | unknown | always 0 |
| 0x0E | i16 | unknown | -1 (most), 0, 1, 2, 3, 5, 0x20 |
| 0x10 | f32[3] | bbox centre | |
| 0x1C | f32[3] | bbox half-extents | pl0100: centre (0, 0.916, -0.025) ± (0.959, 0.923, 0.222) equals the vertex min/max exactly |
| 0x28 | u32,u32 | vertex groups | offset, count |
| 0x30 | u32,u32 | batches | offset, count |
| 0x38 | u32 | batch-data descriptor | offset |
| 0x3C | u32,u32 | bones | offset, count |
| 0x44 | u32,u32 | bone id translate table | offset, **size in bytes** |
| 0x4C | u32,u32 | bone sets | offset, count |
| 0x54 | u32,u32 | materials | offset, count |
| 0x5C | u32,u32 | texture refs | offset, count |
| 0x64 | u32,u32 | meshes | offset, count |

## Vertex format flags (header 0x08)

| Bit | Attribute | Encoding |
|---|---|---|
| 0x1 | position | 3 × f32 |
| 0x2 | UV | 2 × f16 (IEEE half) |
| 0x4 | normal | u32 packed: x bits 0–10, y 11–21 (signed 11-bit, /1023), z 22–31 (signed 10-bit, /511) |
| 0x100 | tangent | 4 × u8, (v − 127) / 127; w = bitangent sign |
| 0x10 / 0x20 | bone indices / weights | 4 × u8 each; weights / 255 sum to 1 |
| 0x200 | UV2 | 2 × f16 |
| 0x10000 | colour | 4 × u8 |

Formats present in the install (count of files): 0x7 (15, all with zero vertices),
0x107 (145), 0x137 (117), 0x337 (3), 0x10107 (85), 0x10137 (92), 0x10307 (615),
0x10337 (169).

**Layout rule** (confirmed from buffer strides `(next offset − offset) / count`
for every vertex group in the install):

* Main buffer: position, UV, normal, tangent; then bone indices + weights if skinned.
* Unskinned: colour then UV2 follow in the main buffer (0x10107 → 28 B, 0x10307 → 32 B).
* Skinned: colour/UV2 go to the **extra buffer**, which always starts with a colour,
  even for 0x337 whose colour bit is clear (extra stride 8 = colour + UV2;
  0x10137 → 4; 0x10337 → 8). 0x137 has no extra buffer.

## Vertex group (0x1C bytes each)

| Off | Type | Name |
|---|---|---|
| 0x00 | u32 | vertex buffer offset |
| 0x04 | u32 | extra vertex buffer offset (0 = none) |
| 0x08 | u32[2] | unknown, always 0 |
| 0x10 | u32 | vertex count |
| 0x14 | u32 | index buffer offset |
| 0x18 | u32 | index count |

Indices are always **u16**, triangle lists (every batch's index count is a multiple
of 3). pl0100: one group, 16,786 vertices, 75,687 indices; buffers at 0xA0 / 0x832E0 /
0xA3F70, packed back to back.

## Batch (0x14 bytes)

| Off | Type | Name |
|---|---|---|
| 0x00 | u32 | vertex group |
| 0x04 | i32 | vertex start |
| 0x08 | i32 | index start |
| 0x0C | u32 | vertex count |
| 0x10 | u32 | index count |

Indices are **relative to the batch's vertex start**: in pl0100 every batch's
indices span exactly `0 .. vertex_count-1`. Draw with `base_vertex = vertex_start`.

## Batch-data descriptor + groups

The descriptor is 4 × (u32 offset, u32 count). Each group is an array of 0x10-byte
entries:

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | u32 | batch index | |
| 0x04 | u32 | mesh index | back-reference, always matches the mesh that lists it |
| 0x08 | u16 | material index | global material index |
| 0x0A | u16 | bone set index | 0xFFFF = unskinned |
| 0x0C | u32 | unknown | 0 or 0x100 |

Group usage over the install: group 0 in 1,224 files, 1 in 151, 2 in 54, 3 in 67.
pl0100 uses group 0 (23 entries) and group 3 (2 entries, both for mesh `body`).
Meaning of groups 1–3 is unknown (render pass / LOD / shadow are candidates).
Rendering pl0100 shows its group 3 batches are alternate geometry for `body` (the
cyborg skull under the face skin and darker limb surfaces, bone sets 11/12); drawn
together with group 0 they poke through the skin, so the renderer draws group 0 only
(`docs/render.md`).

## Bones (0x20 bytes)

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | i16 | bone id | global id, e.g. 0x500; resolves via the translate table |
| 0x02 | i16 | unknown index | often equals the local index, not always (pl0100 bone 6 → 60) |
| 0x04 | i16 | parent | local index, −1 = root; parents always precede children |
| 0x06 | i16 | unknown | always 0 |
| 0x08 | f32[3] | local position | offset from parent |
| 0x14 | f32[3] | world position | bind-pose model-space position |

No rotations are stored: the bind pose is translation-only.

## Bone id translate table

Flat i16 array, size given in **bytes** in the header (pl0100: 736 B = 368 entries).
Three levels of 16 entries; each non-negative entry is the flat index of the next
level's block:

```
l1 = t[(id >> 8) & 0xF]; l2 = t[l1 + ((id >> 4) & 0xF)]; local = t[l2 + (id & 0xF)]
```

Confirmed: for every bone of every WMB4 file, `translate(bone.id) == bone index`.

**MOT records use the same global ids** (`docs/formats/mot.md`): an animation
for Raiden (`pl/pl0010.dat`) is applied to his body (`pl/pl0100.dat`) by
translating each record's bone id through this table; all 234 bone records of
`pl0010_0000` resolve. Id families on pl0100: `0x000`–`0x016` body, `0x1xx`/`0x2xx`
right/left fingers, `0x5xx` helper/twist bones (not in motions), `0x7xx`
attachment/IK helpers, `0x900`/`0xF00`/`0xFFE`/`0xFFF` root-level helpers.

## Bone sets (0x8 bytes header each)

u32 offset, u32 count → `count` × u8 local bone indices. A vertex's bone index is an
index into its batch's bone set. Max size seen is 48 (0x30). `em0701`/`em0801` contain
0xFF entries (unused slots).

## Materials (0x18 bytes)

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | u32 | shader name offset | NUL-terminated, e.g. `ois00_xbxeX`, `skn21_xbXxX` |
| 0x04 | u32 | texture list offset | |
| 0x08 | u32 | unknown | always 0 |
| 0x0C | u32 | parameters offset | |
| 0x10 | u16 | unknown | mostly 8; also 0–0xE, 0x4008 |
| 0x12 | u16 | texture count | number of (slot, texture) pairs |
| 0x14 | u16 | unknown | always 0 |
| 0x16 | u16 | parameter count | number of f32 (12–40, multiples of 4) |

The texture list is `count` × (u32 sampler slot, u32 index into the texture-ref
table). **Deviation from the template**, which reads it as 8 flat u32 slots: in the
data the u16 at 0x12 is the pair count and the pairs are coherent (slot 0 occurs in
every material; texture indices ascend per material). Slots seen: 0 (albedo, in all
materials), 1, 2 (normal map), 3, 4, 7, 8, 9, 0xA.

## Texture refs (0x8 bytes)

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | u32 | flags | 0–0xF or 0x63 |
| 0x04 | u32 | texture id | matches the WTA id table |

Refs with flags 0x63 are never in the object's own WTA (0 of 5,886) — they are
shared textures (env maps, common detail maps) provided elsewhere. Other refs
resolve in the own WTA for pl0100; install-wide many do not (see open questions).

## Meshes (0x44 bytes)

| Off | Type | Name |
|---|---|---|
| 0x00 | u32 | name offset (NUL-terminated, e.g. `body`, `face_dam0`, `cut-L-arm`) |
| 0x04 | f32[6] | bbox centre + half-extents |
| 0x1C | 4 × (u32 offset, u32 count) | per batch-data group: u16 list of entries in that group |
| 0x3C | u32,u32 | u16 list of material indices |

(The template reads the group 1/2 lists from the group 3 offset; that is a template
bug.)

## pl0100 (Raiden body) summary

15 meshes, 1 vertex group (16,786 verts, 25,229 triangles), 25 batches, 95 bones
(6 roots), 13 bone sets, 15 materials, 34 texture refs, 45 textures in the WTA.
Exported OBJ renders as Raiden in T-pose (facing +Z, Y up, metres).

## Open questions

* Meaning of batch-data groups 1–3 and of the 0/0x100 field.
* Header 0x0E, material 0x10, bone 0x02, texture-ref flags.
* Where flags-0x63 textures come from (likely `core/` or a global WTB; only ~19% of
  unresolved ids were found in any WTA/WTB in the install, so some may be
  generated at runtime).
* `bh/bh2000.dat` contains `em0300.wmb` with magic `WMB2` — not parsed (one file).
* Index format: always u16 in retail; no u32 flag observed.
