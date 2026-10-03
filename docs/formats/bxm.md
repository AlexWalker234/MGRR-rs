# BXM — PlatinumGames binary XML (`.bxm`, `.gad`, `.seq`, `.sas`, `.sae`, `.sab`, `.vca`)

Parser: `crates/mgrr-formats/src/bxm.rs` (`Bxm::parse` → tree of `Node`).
Tool: `mgrr-tool bxm <vfs path> [dat member]` prints it as indented XML.

Magic `BXM\0` (most files) or `XML\0` (`*.gad` graphic area data). **Everything is
big-endian**, even on PC.

| Offset | Type | Field |
|---|---|---|
| 0x00 | char[4] | `BXM\0` / `XML\0` |
| 0x04 | u32 | flags (0) |
| 0x08 | u16 | node count |
| 0x0A | u16 | data count |
| 0x0C | u32 | string table size |
| 0x10 | node[count] | 8 bytes: u16 child count, u16 first child index, u16 attribute count, u16 data index |
| … | data[count] | 4 bytes: u16 name offset, u16 value offset (into the string table; 0xFFFF = none) |
| … | strings | NUL-terminated, Shift-JIS (mostly ASCII) |

A node's own name/value is data entry `data index`; its attributes are the next
`attribute count` entries. Children are the consecutive nodes from `first child index`.
Node 0 is the root.

Confirmed on **19,975 / 19,975** binary XML files in the install (loose and inside
DATs: 19,786 `.bxm`, 41 `.gad`, 80 `.seq`, 32 `.sas`, 21 `.sae`, 11 `.vca`, 4 `.sab`)
by `cargo test -p mgrr-formats --test stages -- --ignored`. Layout cross-checked
with the public DatsuEditor `BxmFile.cs` (Aura39).

Open questions: the `flags` word is always 0; values are always text (numbers are
written as decimal strings, e.g. `<PlayerPos>37.7 10.0 -100 129</PlayerPos>`).
