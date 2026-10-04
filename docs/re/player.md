# Raiden's costumes and parts (reverse-engineering notes)

How the retail exe decides which models make up the player and puts them
together. Implemented in `mgrr_stage::costume` (tables, rules) and
`mgrr_anim::attach` (bone links); used by `mgrr-game` (`player.rs`) and the
viewer's stage mode.

## Phase → player category (`0x00C13DE0`)

| Phase number | Category | Meaning |
|---|---|---|
| `0xAxx` (R-00: `pa10`, ...), `0xEF3`, `0xEF4` | 1 | prologue (Standard Body) |
| `0xF01`, `0xF04`, `0xF06`, `0xF09..0xF0B`, `0xF15`, `0xF30..0xF34` | 2 | title / menus |
| `0x380` | 3 | |
| `0x740` | 4 | |
| `0x750` | 5 | |
| `0xExx` (VR missions) | 6 (`0xE40`: 7) | |
| `0xCxx` | 8 | Jetstream Sam DLC |
| `0xDxx` | 9 | Blade Wolf DLC |
| anything else | 0 | story chapters |

The phase number is the hex of the phase name (`pa10` → `0xA10`, as in the BGM
event `bgm_pstart_p%03x_%s`).

## Category → costume, blade, wig (`0x00C23E90`, `0x009C7E10`)

Called at phase start (`0x00A53AE0` step 1, with `0x018B91A0` = the phase):

* costume (`0x01BEA028`): categories 0 / 4 the saved costume (`0x01BE9FB4`);
  3 / 5 the saved costume, but the Custom Body (0) becomes 13; 6 / 7 costume 0;
  8 / 9 costumes 15 / 16 (the DLC characters); **every other category — the
  prologue — costume 14**;
* wig (`0x01BEA014`, hair texture set): the saved one (`0x01BE9FB0`), 0 for the
  forced costumes, none for the DLC characters;
* blade (`0x01BEA000`, index into `0x018A99C0`): category 1 → 9 (`pl0102`),
  5 → 5, 6 / 7 → 0, 8 → 10, 9 → 11, else the saved blade (8 is mapped to 0);
* category 1 sets bit 31 of `0x01BEA090` (the "prologue" flag: hides the body's
  `saya_arm`, maps object `0x10010` to `0x10100` in `0x00931FA0`, flags the
  blade connection `0x00A9E140(4, 1)`).

`0x00C24200` loads the costume's five objects (`0x018A9828 + costume · 20`) and
the wig (`0x018A9980 + wig + group · 4`, group `0x01BE9FAC`: 1 for costumes 5,
7, 14; 2 for 8; 3 for 9; else 0).

## Tables

Object ids: bits 16+ = type (1 `pl`, 2 `em`, 3 `wp`), low 16 bits = number
(`0x10100` = `pl0100`).

Costumes (`0x018A9828`, body / hair / helmet / sheath / face; `-` none):

| # | Body | Hair | Helmet | Sheath | Face | Notes |
|---|---|---|---|---|---|---|
| 0 | pl1010 | pl1011 | pl1014 | pl1013 | pl1017 | Custom Body (a new game's default) |
| 1 | pl1030 | pl1031 | pl1014 | pl1013 | pl1037 | |
| 2 | pl1040 | pl1041 | pl1014 | pl1013 | pl1047 | |
| 3 | pl1050 | pl1051 | pl1014 | pl1013 | pl1057 | |
| 4 | pl1080 | pl1081 | pl1084 | pl1083 | pl1087 | |
| 5 | pl1070 | pl1071 | - | pl1013 | pl1077 | |
| 6 | pl1060 | pl1061 | pl1014 | pl1013 | pl1067 | |
| 7 | pl0100 | pl0101 | pl0104 | pl1013 | pl0106 | Standard Body as a costume choice |
| 8 | pl10a0 | pl10a1 | pl10a4 | pl1013 | pl10a7 | DLC |
| 9 | pl1300 | - | - | pl1013 | - | DLC |
| 10 | pl1200 | pl1201 | pl1014 | pl1013 | pl1207 | |
| 11 | pl1220 | pl1221 | pl1014 | pl1013 | pl1227 | |
| 12 | pl1210 | pl1211 | pl1014 | pl1013 | pl1217 | |
| 13 | pl1090 | pl1091 | pl1014 | pl1013 | pl1097 | |
| 14 | pl0100 | pl0101 | pl0104 | pl0103 | pl0106 | **prologue** (Standard Body) |
| 15 | pl1406 | pl1401 | pl1402 | pl1404 | pl1405 | Jetstream Sam |
| 16 | pl1505 | - | - | - | - | Blade Wolf |

Blades (`0x018A99C0`): pl1012 (HF blade), pl3001, pl3000, pl3002, pl3003,
pl3005, pl1301, pl3004, pl3007, **pl0102** (prologue), pl1403, pl1501.
Wigs (`0x018A9980`): group 0 pl10f3 pl10f0 pl10f1 pl10f2, group 1 pl10f7 pl10f4
pl10f5 pl10f6, group 2 pl10fb pl10f8 pl10f9 pl10fa. Hair texture names
(`0x018A9A80`, 3 per group): `pl0010_hair0_def_al`; `pl0100_hair_a_al`,
`_b_al`, `_c_al`; `pl0100_hair_a_al`, `_b_al`.

The other `pl01xx` objects (`pl0110` black/gold body without head, `pl0111`
face, `pl0112`..`pl0115`) are loaded by the cutscene/event player `0x005F0C90`
(`pl0800` context), not by the costume system.

## Parts setup (`0x00BBD320`)

Connections are made with `0x00A8C5F0(slot, parent model, child model, parent
bone id, child bone id)` (connection object `0x00A8B0F0`): the child's bone
takes the parent's bone matrix.

| Part | Links (parent ← child) | Notes |
|---|---|---|
| hair | body 4 → 0, body 5 → 1 | the `0x6xx` bones are cloth (`_clp.bxm` / `_clw.bxm`) |
| helmet | `pl0104`: 5 → 5; `pl10a4`: 5 → 1, 4 → 0; others 5 → 0 | |
| sheath | body `0x710` → 0 (`0x711` for costume 14) | meshes named `connect` hidden |
| blade | sheath `0x700` → blade 0 | sheathed; gameplay holds it on body `0x700` |
| face | 3 → 3, 4 → 4, 5 → 5; `pl0106` also 6, `0xA`, `0x500` | body meshes containing `face` / `eye_blow` hidden |

Body: `pl0100` hides meshes containing `_dam1` / `_dam2`; the prologue flag hides
`saya_arm`.

Hair textures (`0x00C13FF0` / `0x00C140A0`): for each of the group's three names,
the texture `crc32("<body><name>") & 0x7FFFFFFF` is replaced by
`crc32("<wig><name>") & 0x7FFFFFFF`: `pl0100pl0100_hair_a_al` (`0x5D09295A`, a
16×16 placeholder in `pl0100`'s WTA) by `pl10f7pl0100_hair_a_al` (`0x554C7EF2`,
128×128 in `pl10f7`), likewise `_b_al` / `_c_al`.

## What the rewrite infers

* Unlinked part bones keep the part's own default motion `<part>_0000.mot`
  (frame 0): `pl0103_0000` turns the sheath's bone 1 by (150°, 20°, 0°) so it
  hangs down and back from the hip; `pl0104_0000` is the visor's bind pose.
* `pl0103`'s mesh is unskinned (no bone sets, the batch data has no bone
  reference); drawn in the frame of bone 1 it hangs like the sheath in gameplay
  footage, in the frame of bone 0 it would stick out forwards.
* The blade stays in the hand (no sheathing logic until the player controller).
