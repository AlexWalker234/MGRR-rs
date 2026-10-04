# UID / UVD — UI layouts and atlases (`ui/ui_<name>[_us].dat`)

Parsers: `crates/mgrr-formats/src/uid.rs`, `uvd.rs`. Tool: `mgrr-tool uid ui/ui_hud_black.dat
[hud_black0022.uid]`. Playback: `crates/mgrr-ui` (`docs/ui.md`).

A UI DAT holds `<name><id %04x>.uid` layouts, one `<name>.uvd` atlas and
`mess<name>.mcd` messages (`docs/formats/mcd.md`); its `.dtt` holds the WTB textures
(`<name>.wtb` + `mess<name>.wtb` glyph sheets). The `_us` copy is English; the plain
name is Japanese for localized DATs. The exe addresses DATs by index into the name
table at `0x018B3A30` (0 test, 1 core, 2 hud, 3 hud_black, 4 hud_white, 5 pause,
6 gameover, 7 result, 8 option, 9 title, 10 chapter, ..., 14 codec, 16 vr_mission)
and builds the member name with `"%s%04x.uid"` (`0x00CC9000`).

Confirmed: **8,295 / 8,295** `.uid` (236,247 nodes, 185,539 curves) and
**613 / 613** `.uvd` (42,389 entries) parse (`cargo test -p mgrr-formats --test ui
-- --include-ignored`); 77,969 of 79,619 image/grid atlas references resolve in some
UVD of the install (46,984 in their own DAT's: layouts borrow atlases, e.g.
`hud_black` uses `hud`'s `hud_parts_*`).

## UID header

| Offset | Type | Field |
|---|---|---|
| 0x00 | u32 | node count |
| 0x04 | u32 | id-table count |
| 0x08 | u32 | state count |
| 0x0C | u32 | extra count (u32s, meaning unknown) |
| 0x10 | u32 | → nodes (0x1B0 each; = 0x24) |
| 0x14 | u32 | → id table: (u32 node id, u32 node index) |
| 0x18 | u32 | → states (0x40 each) |
| 0x1C | u32 | → extra |
| 0x20 | f32 | frame time (1/60) |

One older layout (`ui_test`'s `test0100.uid`) has a 0x1C-byte header without the
extra table (counts ×3, offsets ×3, frame time).

## Node (0x1B0 bytes; parsed by `0x00D0CAB0`)

| Offset | Type | Field |
|---|---|---|
| 0x00 | f32[3] | position (layout pixels, 1280x720, y down; z unused in 2D) |
| 0x0C | f32[3] | rotation (radians, composed Rz·Ry·Rx; HUD panels tilt ~2° about Y) |
| 0x18 | f32[3] | scale (gauges stretch a locator's x scale) |
| 0x24 | f32[4] | colour RGBA (straight alpha; multiplies down the tree) |
| 0x34 | f32[4] | colour 2 (gradient end) |
| 0x44 | i32 | parent node (−1 root); parents precede children |
| 0x48 | u32 | node id (addressed by states and code; 0 = none) |
| 0x4C | u32 | visible |
| 0x50 | u32 | depth in the tree |
| 0x54 | u32 | ? (0) |
| 0x58 | u32 | gradient mode: 0 flat, 1 top c1→bottom c2, 2 reverse, 3 left c1→right c2, 4 reverse (`0x00CAF060`) |
| 0x5C | f32 | gradient mix (>0 pulls c2 towards c1, <0 c1 towards c2) |
| 0x60 | u32[4][3] | channel groups pos/rot/scale/colour: (?, animated, noise mode) |
| 0x90 | 16 × 16 B | per-channel noise: f32 duration, u32 steps, f32 amplitude, u32 flags (`0x00CAB9F0`, random flicker) |
| 0x190 | u32 | draw type (below) |
| 0x194 | u32 | layer (0 title, 1 HUD) |
| 0x198 | u32 | extension `cUIEx<n>`: 1, 2, 3, 500, 501, 502, 1000, 1010 (factories at `0x018B5CB8`) |
| 0x19C | u32 | curve count |
| 0x1A0 | u32 | → draw data |
| 0x1A4 | u32 | → extension data |
| 0x1A8 | u32 | → curves |
| 0x1AC | u32 | → step curve |

Extensions 3 and 501 (`cUIEx0003`, `cUIEx0501`, 61,376 nodes): the "glitch"
strips. The node is cut into horizontal rows whose x offsets jump to new random
values every few frames (images `0x00CE8060` / `0x00CE8F90`, text
`cMsgPrimWorkStrip` `0x00D20740`, at most 3 rows). Extension data (u32 words,
`0x00CCF8F0` / `0x00CCFAB0`):

| Word | Meaning |
|---|---|
| 0 | rows − 1 (< 1 → 2 rows) |
| 1 | interval in frames |
| 2 | chance in percent of the large amplitude |
| 3 | 0 = grid on: 0501 draws with `uicustomobjshader` (draw mode 5, screen-pixel scanline grid), else `uicustomobjlightshader` (7) |
| 4 | red-channel offset in texels (0501; `g_RedOffset` = offset / texture size) |
| 5 | ? (60..100) |
| 6, 7 | f32 small / large amplitude in pixels |

Offsets (`0x00CB4810`): per row `(1 − 2·rand) · amplitude`, the large one with
`chance` % probability; rows slide from the previous target to the new one
over the interval (`0x00CB48A0`). Random numbers: `x · 0x19660D + 0x3C6EF35F`.
Every vertex of a strip quad takes the node's top-left colour.

## Draw data (sizes exact for every file)

| Type | Class (factory `0x00D0CAB0`) | Size | Layout |
|---|---|---|---|
| 0 | `cUIDrawLocator` | 0x18 | char[16] UI DAT name, u32 layout id, u32 param — instances another layout (`hud_black0021` × 5 = the fuel cells) |
| 1 | `cUIDrawImage` | 0x3C | f32 w, h; u32 align x, y (0 node at left/top, 1 centre, 2 right/bottom); u32 blend; u32 texture mode; u32 full-screen; u32 texture id; u32 UV id; u8 use-UV-size, filter, ?, prim variant, flip u, flip v, ?, ?; f32 crop left, top, right, bottom (texels) |
| 2 | `cUIDraw9Grid` | 0x30 | f32 w, h; f32 border x, y; u32 align x, y; u32 blend; u32 texture mode; u32 texture; u32 UV; u32 flag; u8[4] |
| 3 | `cUIDrawMessage` | 0x74 | f32 box w, h; u32 align x, y; char[16] UI DAT of the MCD; u32 message (event id if byte 0x35, else sequence number; 0 = set by code); u32 paragraph variant (+0x24, our reading: non-zero picks that paragraph of the message, e.g. "RAIDEN" in `hud_white0022` = 1 → the font-8 line); f32 letter spacing, line spacing, ? (+0x18/+0x1C/+0x20); u8 0x34 animate params (channels 16–18 drive the three floats, `0x00CCEF90`), 0x35 by-event (`0x00CB1CD0`, else by sequence `0x00CB1C40`), 0x36 paragraph variant (our reading), 0x37 ?; text effect ×2 (u32 enable, u32 blend — 0 alpha, 1 additive, 2 subtract, as image blend; u16 size, f32[4] colour; outline/shadow, drawn as 8 offset copies of the glyphs' alpha) |
| 4 | `cUIDrawString` | 0x60 | f32 box w, h; u32 align x, y; f32 spacing; u32 ?, ?; u32 MessCommon font id (0, 6 digits, 8); u8[4]; text effects as above |
| 5 | `cUIDrawMask` | 0x14 | i8[3] mode, u32[4] |
| 8 | `cUIDraw3Grid` | 0x2C | f32 w, h; f32 cap width; u32 align x, y; u32 blend; u32 texture mode; u32 texture; u32 UV; u32 flag; u8[4] |
| 9 | `cUIDrawHit` | 0x20 | input area (u32[8]) |

Blend (`cUIPrimWork+0x70`, render `0x00CCBA80`): 0 SRCALPHA/INVSRCALPHA, 1
SRCALPHA/ONE (additive), 2 reverse-subtract, −1 opaque. Texture mode
(`+0xE0` → `uibaseshader.pso` constant c223, `0x00FCEC90`): 0 RGBA, 1 white with
(r+g+b)/3 as alpha, 2 white with the texture alpha. Image quads (`0x00CE5440`,
`0x00CF9BF0`): UV rect from the UVD entry minus the crop; size = the data size, or
the cropped UV size with use-UV-size; offset by the alignment; vertices TL, TR, BL,
BR. Grids keep their caps at texel size and stretch the middle.

## Curves and states

Curve record (0x20): u32 → keys, u32 key count, u32 channel, f32 base, f32 step,
f32 start, f32 end, u32 loop. Key (8 bytes): f32 time (s), u16 value, u16 pad;
value = key × step + base, linear between keys, clamped outside (`0x00CABEC0`);
looping curves wrap t into [start, end] (`0x00CAC190`). Channels: 0–2 position,
3–5 rotation, 6–7 scale x/y, 8–11 colour, 12–15 colour 2, 16–18 draw parameters
(`0x00CC86D0`: message +0x18/+0x1C/+0x20). A group's channels apply only when the
group is animated (`node+0x64/0x70/0x7C/0x88`, `0x00CC83E0`).

Step curve (0x14 + keys): u32 → keys, u32 count, f32 start, f32 end, u32 loop;
keys (f32 time, f32 value); value of the last key at or before t (`0x00CABFF0`).

State (0x40): u32 index, f32 start, f32 end, u32 loop, u8[0x30] node ids
(0xFF-terminated). Code plays a state on the nodes it lists: their clocks jump to
`start` and run to `end`. Examples: `title0000` 0 idle (t = 1/60 looped), 1 key
pressed (letter spacing −8 → 800 px and fade over 0.5 s); `hud_black0022` 29 / 30
normal / assist layout, 0/1/2 energy colour, 16 damage shake; `core0006` 0 subtitle
fade-in.

## UVD (atlas)

| Offset | Type | Field |
|---|---|---|
| 0x00 | u32 | texture count |
| 0x04 | u32 | entry count |
| 0x08 | u32 | → entries (0x60) |
| 0x0C | u32 | → textures (0x24) |

Entry: char[64] name, u32 id, u32 texture id, f32 x, y, w, h (texels), f32
1/texture width, 1/texture height. Texture: char[32] name, u32 id (= the WTB
texture id). Ids are `crc32(lowercase name) & 0x7FFFFFFF` (`copylight` →
0x67513C10, `hud_main` → 0x6F369CC5).

## Open questions

* Extension semantics other than 3 / 501 (2 on title text, 500, 502,
  1000/1010 menus); strip word 5.
* `0x54`, the extra table, message `+0x28..+0x2B` bytes, string `[5]/[6]`.
* Subtract-blend text effects: we draw them in the complement of their colour
  (so a subtracted outline darkens by that colour); not checked in the exe.
* Numeric strings next to their labels (`hud_black0022` "FC" / "BP") are
  placed by code; we place each part at the previous one's pen end (width +
  letter spacing), which matches footage.
