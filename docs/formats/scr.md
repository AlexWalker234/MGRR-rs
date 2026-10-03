# SCR — room scene container (`r<c><nn>.scr`)

Parser: `crates/mgrr-formats/src/scr.rs`. Tool: `mgrr-tool room st1/r112.dat`.

One per room DAT; holds every static map piece of the room as an embedded WMB4 with
its placement. Textures: `<room>scr.wtb` in the room's `.dtt`, shared ones in the
stage common room's `r<c>00cmn.wtb` (see `docs/stages.md`).

| Offset | Type | Field |
|---|---|---|
| 0x00 | char[4] | `SCR\0` |
| 0x04 | u16 | version: 6 (232 files) or 5 (12 files) — same layout |
| 0x06 | u16 | model count |
| 0x08 | u32 | offset of the u32 entry-offset table |
| 0x0C | u32 | 0 |

Model entry (0x88 bytes; then padding to 0x80 and usually its WMB, so entries and
models interleave):

| Offset | Type | Field |
|---|---|---|
| +0x00 | u32 | WMB4 offset (absolute in the .scr) |
| +0x04 | char[64] | name, e.g. `r112_residenceC01_residenceC01_01`, `ra00_sky_sky` |
| +0x44 | f32[3] | position |
| +0x50 | f32[3] | rotation, radians (Euler, applied X→Y→Z like MOT) |
| +0x5C | f32[3] | scale (sky domes: 8450) |
| +0x68 | u16[8] | parameters: only [0] (0, 50–90, 256, 512, 1536, 3584…) and [1] (0/16/32/64/96) seen non-zero — LOD / draw distance / flags? |
| +0x78 | u32[4] | unknown (mostly 0) |

The WMB ends at the next entry or model start (or EOF).

Confirmed: **244 / 244** `.scr` parse, **2,570 / 2,570** embedded WMB4 parse. Pieces
placed with T·Rz·Ry·Rx·S line up with each other and with LY2 objects (R-00 renders
seamlessly; text on signs is not mirrored). Many large pieces have identity
placement and world-space vertices.

Texture resolution (material slots, room `scr.wtb` + stage `cmn.wtb`/`scr.wtb`):
albedo (slot 0) **11,036 / 11,219**; nearly all misses in other slots are refs with
flags 0x63 in slots 1, 2, 4, 7, 8, 9 (light maps / env cubes / shared normal maps, not
in any WTB we load yet).
