# MCD — messages and their glyphs (`.mcd`)

Parser: `crates/mgrr-formats/src/mcd.rs` (`Mcd`, `TextDecoder`, `label_hash`).
Tool: `mgrr-tool mcd ckmsg/ckmsg_pa10_us.dat [--filter limo]`.

Where: every UI DAT (`ui/ui_<name>_us.dat` → `mess<name>.mcd`), radio/subtitle lines
(`ckmsg/ckmsg_<phase>_us.dat` → `ckmsg_<phase>.mcd`, codec calls
`ckmsg_codec_<n>st`), cutscene captions (`ui/ev<nnnn>_us.dat`), and the shared font
`core/coreui.dat` → `MessCommon.mcd` (+ `MessCommon.wtb` in `coreui.dtt`). Each
MCD's glyph sheet is the WTB of the same name in the matching `.dtt`.

Confirmed: **2,021 / 2,021** MCDs parse; 448,928 messages, 11,979,646 glyph
codes, **every one** resolves through the local or MessCommon symbol table.
English decodes correctly (`PRESS ANY KEY`, `Raiden, the limo is in trouble!`;
`cargo test -p mgrr-formats --test ui -- --include-ignored`).

## Layout

Header (0x28): five (u32 offset, u32 count) pairs — messages, symbols, glyphs,
fonts, events.

| Record | Size | Fields |
|---|---|---|
| message | 0x10 | u32 → paragraphs, u32 paragraph count, u32 sequence number, u32 event id |
| paragraph | 0x14 | u32 → lines, u32 line count, u32 variant (0, 1: one paragraph per font size of the same text), u32 character count, u32 font id |
| line | 0x18 | u32 → text, u32 0, u32 characters, u32 characters + 1, i32 line height (= font height), i32 0 |
| symbol | 8 | u16 font id, u16 character (UTF-16), u32 glyph index |
| glyph | 0x28 | u32 texture id (WTB), f32 u0, v0, u1, v1, f32 width, height (texels; the font cell incl. padding), f32 above, below, horizontal (unused by our layout) |
| font | 0x14 | u32 id, f32 width, height, below, horizontal |
| event | 8 | u32 event id, u32 message index — sorted by id |

Text is a u16 stream (`0x00D11C90` builds the glyph items):

* `code, kerning` — a glyph. `code < 0x4000`: glyph index in this file;
  `0x4000 + i`: glyph `i` of MessCommon (so `0x406A` = MessCommon glyph 106 =
  'A' of font 8). `kerning` (i16) is added after the glyph.
* `0x8000` — end of line.
* `0x8001 f` — a space as wide as font `f`'s width (`0x00CB1B60` looks the font up).
* other `0x80xx arg` — controls, counted over all files: `0x8003` (24,358,
  an inserted value), `0x8006` / `0x8007` (14 each, highlight colour on / off),
  `0x8008` / `0x8009` (2,244 each); `0xFFFE` (121) and `0xFFFF` (8) also occur.
  The renderer skips them all.

Fonts (id: width x height):
* MessCommon: 0 (15x23, uppercase and digits), 6 (36x58, digits), 8 (18x39,
  uppercase menus).
* Other files also declare 2 (16x39), 3 (11x39, mixed-case subtitles) and
  10 (11x39).

Layout (`0x00D1E780`):
* pen += glyph width + kerning + letter spacing (the spacing is the UID node's);
* a space adds the font width + letter spacing;
* lines advance by line height + line spacing.

Event ids are `crc32(lowercase label) & 0x7FFFFFFF`. Examples:
* `OPTION_MSG_31` → 0x1C2EE6D2, which is in `messoption.mcd`'s event table;
* `pa10_0000` → seq 297 of `ckmsg_pa10.mcd`, "Head to the limousine.".

UI layouts reference messages by event id or by sequence number
(`docs/formats/uid.md`).
