# WTA / WTP / WTB — texture tables and data

Parser: `crates/mgrr-formats/src/wta.rs` (`Wta`, `TextureSet`) and
`crates/mgrr-formats/src/dds.rs` (`Dds`).

**Sources.** Kerilk's `bayonetta_tools` templates `MGRR wta.bt` / `MGRR wtb.bt`,
checked against `pl/pl0100.dat:pl0100.wta` + `pl/pl0100.dtt:pl0100.wtp` and then
parsed across the whole install (4,915 textures in 995 WTAs + 193 WTBs, all OK).

## Where the files live

* An object `xx.dat` holds `xx.wta` (the table); `xx.dtt` holds `xx.wtp` (the data).
* Objects without textures carry a 0-entry WTA (32 bytes) and an empty `.dtt`.
* DLC copies can hold a member named after another object, e.g. `wp/wpd003.dat`
  contains `wp1003.wta`, whose data is `wp/wp1003.dtt:wp1003.wtp`.
* `pl/pl0800_us.dat` has a `pl0800.wta` that matches no WTP in the install
  (offsets past the end of `pl0800.dtt:pl0800.wtp`): an unused localized leftover.
* Standalone `.wtb` files (193, e.g. UI/font sheets) embed the data in the same file.

## Header (0x20 bytes), shared by WTA and WTB

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | char[4] | magic | `WTB\0` (also for `.wta`) |
| 0x04 | u32 | version | always 1 |
| 0x08 | u32 | count | |
| 0x0C | u32 | → u32[count] offsets | WTA: relative to the WTP start; WTB: to the file start |
| 0x10 | u32 | → u32[count] sizes | |
| 0x14 | u32 | → u32[count] flags | |
| 0x18 | u32 | → u32[count] ids | texture id hashes referenced by WMB texture refs |
| 0x1C | u32 | → info | 0 on PC |

pl0100.wta: count 45, tables at 0x20 / 0xE0 / 0x1A0 / 0x260. WTP offsets are
0x1000-aligned (`0x0, 0x56000, 0xAC000, ...`); sizes are the exact DDS file sizes.

### Flags

Values seen: 0x20000020 (4,507), 0x30000020 (119), 0x20000022 (58), 0x22 (50),
0xA0000020 (4). Per the template: 0x20000000 alpha, 0x10000000 1-bit alpha,
0x80000000 cubemap, low bits 0x3 "dummy". Bit 0x20 is set on every WTA entry seen;
its meaning is unknown.

## WTP

Plain concatenation of complete DDS files (each with its own `DDS ` header) at the
offsets above, padded to 0x1000.

## DDS contents

Formats across the install: DXT1 2,369, DXT5 2,483, DXT3 40, A8R8G8B8 18, A8 4, plus
one TGA inside `color_table.wtb` (data starts `00 00 02 00`, an uncompressed true-colour
TGA). pl0100: 45 textures, DXT1/DXT5 only, 16×16 to 512×1024, full mip chains.

`Dds` reports width/height/depth/mip count/format/cubemap and the payload slice
(after the 0x80-byte header, or 0x94 with a DX10 extension). `Dds::level(n)` returns
mip *n* of the first face; `Dds::decode_rgba8()` CPU-decodes the top mip of
BC1/BC2/BC3 and 32/8-bit uncompressed formats (for tools; the renderer should upload
BC data directly).

## Open questions

* Meaning of flag bit 0x20 and low bits 0x2.
* The info table (0x1C) is always 0 on PC; on consoles it holds GPU texture headers.
