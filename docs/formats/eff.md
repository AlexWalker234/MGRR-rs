# EFF / EFT — effect packs

Parser: `crates/mgrr-formats/src/eff.rs` (`EffPack::parse(eff, eft)`).
Tools: `mgrr-tool eff <dat|core> [est id]`, `mgrr-tool eff-textures <dat|core> <tex id> re/<dir>`,
`mgrr-tool member-stats`, `mgrr-tool extract-members est re/<dir>`.

## Where they live

| Container | Member | Holds |
|---|---|---|
| object / room DAT (`pl/pl000f.dat`, `sta/ra00.dat`, `ba/ba0011.dat`, ...) | `<name>.eff` | `header.bxm`, `<id>.est` / `<id>.sst`, `<id>.wta`, `<id>.dat` |
| the matching `.dtt` (`_us` DATs: the base object's `.dtt`) | `<name>.eft` | `<id>.wtp`, `<id>.dtt` |
| event DATs (`ph*/p*.dat` → `.evn` → nested DAT) | `<name>.eff` | same |
| `core/coreeff.dat` + `.dtt` | `core.eff` / `core.eft` | the shared pack: 286 ESTs, 79 texture files, 36 models, `EffectAttr.bxm` |

Both `.eff` and `.eft` are ordinary `DAT\0` containers (`docs/formats` DAT notes in
`dat.rs`). 205 of the 890 `.eff` members in the install are zero bytes.

Member naming:

* `NNN.est` / `NNN.sst` — emitter tables (`est.md`); `NNN` is **decimal**. `header.bxm`
  lists them as `<est><data id="000" sst="0"/>...`. `.sst` has the identical layout.
* `NNN.wta` (+ `NNN.wtp` in the `.eft`) — a texture *file*: WTA table with no id table
  (ids 0); every entry is one frame of a flipbook / atlas. Referenced from `TEX+0x04` by
  the decimal number (`TEX` texture 0x31 → `049.wta`). Lookup order: the effect's own
  pack, then the core pack (`pl0010.eff` has no textures of its own).
* `XXXX.dat` (+ `XXXX.dtt`) — an effect model, `XXXX` **hex**: a small DAT with
  `efXXXX.wmb`, `efXXXX.wta` (and sometimes `_param.bxm`); textures in the `.dtt`'s
  `efXXXX.wtp`. Used by model particles (PART types 12/60 with `MJ*` blocks) and, in
  R-00, by the sea: `sta/ra00.dat` → `ra00.eff` model `0100` is a 4.4 × 4.6 km plane at
  y = 7 with material `wtr00_XbXxX`; `0102`, `0105`, `0112`, `0219` are smaller water
  surfaces of the harbour.

Room packs also come with `r<c><nn>_EffectArea.bxm` (area volumes, `WorkNo`/`AreaNo`)
which the engine (`r%03x_EffectArea.bxm`, `0x00D818E0`) uses to switch effect
"works" per area.

## Parse rates (retail install)

`cargo test -p mgrr-formats --test effects -- --include-ignored`:

| Item | Result |
|---|---|
| `.eff` packs | 890 / 890 (205 empty) |
| EST + SST tables | 9,096 / 9,096 (65,404 records) |
| texture files (WTA + WTP) | 263 / 263 |
| effect models (WMB4) | 389 / 389 |

## Open questions

* How the game picks which room-pack ESTs to run (EffectArea works, trigger
  `cActEffectRoom`, scripts). The viewer runs every looping one.
* How effect models are placed (the sea has stage-space vertices; drawn at identity).
