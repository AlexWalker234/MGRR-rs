# LY2 — room object layout (`r<c><nn>.ly2`)

Parser: `crates/mgrr-formats/src/ly2.rs`. Tool: `mgrr-tool room sta/ra03.dat`.

Places instances of separate object DATs in a room: `bm` (map props: containers,
cars, palms, signs), `ba` (background art), `bh` (breakables), plus a few `et`/`em`
(effects/enemies; not drawn).

| Offset | Type | Field |
|---|---|---|
| 0x00 | char[4] | `LY2\0` |
| 0x04 | u32 | flags (always 4) |
| 0x08 | u32 | group count |
| 0x0C | u32 | extra table offset |
| 0x10 | u32 | extra entry count (12 bytes each) |
| 0x14 | group[count] | 0x14 bytes each |

Group: u32 unknown, u32 unknown (both 0 so far), char[2] prefix, u16 object number,
u32 instance array offset, u32 instance count. Object id = prefix + `%04x` of the
number (`62 6D 44 00` → `bm0044` → `bm/bm0044.dat`).

Instance (0x28 bytes):

| Offset | Type | Field |
|---|---|---|
| +0x00 | f32[3] | position |
| +0x0C | f32[3] | scale |
| +0x18 | u64 | rotation: three **signed 20-bit** angles, X bits 0–19, Y 20–39, Z 40–59; 2^20 = 360° |
| +0x20 | u32 | instance id / hash |
| +0x24 | i32 | byte offset into the extra table, −1 = none |

Extra entry: u32 0x101, u32 1, u32 hash (meaning unknown).

How the rotation was decoded: mirrored pairs of identical props store
`0x071C7`/`0xF8E39` in bits 20–39 (sum 2^20 → ±), and 0x071C7 = 2^20/36 exactly 10°.
Over all 3,870 instances the top 4 bits are always 0; 2,332 have only Y set, 131
all three axes. Rendered results agree (containers, cars and fences sit flush on
the ground and against walls in R-00).

Confirmed: **143 / 143** `.ly2` parse, 3,870 instances, object DAT found for 3,864
(`bm/bm020d.dat`, 6 instances, does not exist in the install).
