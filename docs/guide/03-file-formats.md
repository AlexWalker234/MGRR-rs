# §3. File formats  (moved out of CLAUDE.md)

All PC data is little-endian **except** CRI `@UTF` tables (big-endian).
Implemented parsers live in `crates/mgrr-formats`.

| Format | Ext | Status | Notes |
|---|---|---|---|
| CRI CPK | `.cpk` | ✅ | `"CPK "` + `@UTF` header; `TOC ` table; offsets relative to `min(TocOffset, ContentOffset)` |
| CRI @UTF | (inside CPK) | ✅ | BE columnar table, optional XOR obfuscation (m=0x655f, t=0x4115) |
| CRILAYLA | (inside CPK) | ✅ | backwards bit-stream LZ; 0x100-byte raw prefix stored at end |
| Platinum DAT | `.dat` `.dtt` `.eff` `.evn` | ✅ | `DAT\0`, offsets/ext/names/sizes tables |
| WTA/WTP | `.wta` `.wtp` | ✅ | WTA (`WTB\0` header) = offsets/sizes/flags/ids tables, WTP = concatenated DDS; `docs/formats/wta-wtp.md` |
| WTB | `.wtb` | ✅ | same header, data in-file (offsets from file start); one TGA in `color_table.wtb` |
| DDS | (inside WTP/WTB) | ✅ | header reader + CPU BC1/2/3 decode (`dds.rs`); DXT1/DXT5 dominate |
| WMB4 | `.wmb` | ✅ | 1,241/1,241 parse; vertex layout from format flags, u16 tri-lists relative to batch vertex start; `docs/formats/wmb4.md` |
| D3D9 shaders | `shader*.dat` → `.pso` `.vso` | ✅ | 1,835/1,835 vs/ps_3_0 parse (`mgrr-d3d9`) and translate to WGSL that naga validates; 754/755 material vs+ps pairs; `shadersetting.bxm` (shader name → pair), `ShaderSign.dat` (feature bits, not decoded); `docs/shaders.md`, `docs/re/shaders.md` |
| MOT | `.mot` | ✅ | 13,914/13,914 parse; 3 versions, records (bone id, track, encoding 0–8: const / per-frame / Hermite with pghalf-quantised keys), offsets record-relative; `docs/formats/mot.md` |
| BXM | `.bxm` `.gad` `.seq` `.sas`… | ✅ | 19,975/19,975 parse; **big-endian** node/data/string tables, `BXM\0` or `XML\0` magic, Shift-JIS strings; `docs/formats/bxm.md` |
| SCR | `.scr` | ✅ | 244/244 (2,570 embedded WMB4); room map pieces: name + pos/rot(rad)/scale + WMB offset; `docs/formats/scr.md` |
| LY2 | `.ly2` | ✅ | 143/143, 3,870 instances; `bm`/`ba`/`bh` object placements, rotation = 3 × signed 20-bit angles; `docs/formats/ly2.md` |
| GAD | `.gad` | 🔨 | `XML\0` BXM; `Work` blocks: 8 dir lights (polar/azimuth angles), ambient, hemisphere, apply scales, 16 `FogParam`, `Filter` (tone curve, saturation, colour) read in full (`mgrr_stage::gad`); Work selection, room lights, glare/exposure unused (`docs/stages.md`, `docs/re/shaders.md`) |
| HKX | `.hkx` | ✅ | Havok 2010.2 collision: 1,237/1,238 parse (1,204 binary tagfiles — self-describing, reverse-engineered — and 34 32-bit packfiles read at fixed member offsets; 1 tagfile uses an unknown tag 14); rigid bodies + hulls (rebuilt from plane equations), boxes, capsules, lists, MOPP children, compressed meshes; `docs/formats/hkx.md` |
| BNK | `.bnk` | ✅ | 449/449 (v72, some v70), every HIRC object consumed exactly; events/actions/sounds/containers/attenuations, custom states, music segments/tracks/switches/playlists (+ transition rules) and `STMG` typed; `docs/formats/bnk.md` |
| WEM | `.wem` | ✅ | 9,618 in banks + 7,511 in `sound/stream*.cpk`; all Wwise Vorbis (fmt 0x42, `vorb` at fmt+0x18) except 1 PCM; 17,129/17,129 decode (`mgrr-audio`); `docs/formats/wem.md` |
| WAI | `.wai` | ✅ | per-event max audible radius (event id, f32) — not a stream index; `docs/formats/wai.md` |
| SFS | `SeFootstep*.bin` `SeCollision*.bin` | 🔨 | `sfs\0`, 24/32-byte records keyed by (object, category), ending in a `RigidAttrTypes` switch / Wwise id; middle fields unknown (`docs/formats/wai.md`) |
| CPK (sound) | `sound/stream*.cpk` | ✅ | normal TOC, files `sound/stream[/English(US)]/<wem id>.wem`; mounted with `Vfs::open_loose_cpk` (ITOC-only CPKs also parse now) |
| UID | `.uid` | ✅ | 8,295/8,295 (236,247 nodes, 185,539 curves): UI layout = node tree (0x1B0-byte nodes: TRS, two RGBA colours, gradient, parent, id), typed draw data (locator/image/9-grid/message/string/mask/3-grid/hit, exact sizes), keyed u16 curves per channel, states = time windows played on node ids; `docs/formats/uid.md` |
| UVD | `.uvd` | ✅ | 613/613 (42,389 entries): atlas rects (texels) + WTB texture ids; ids = `crc32(lowercase name) & 0x7FFFFFFF`; `docs/formats/uid.md` |
| MCD | `.mcd` | ✅ | 2,021/2,021 (448,928 messages, 11.98 M glyph codes all mapped): messages → paragraphs → lines of (glyph code, kerning) u16 pairs, `0x8001 f` = space of font f's width, codes 0x4000+ = `core/coreui.dat` MessCommon; symbol/glyph/font/event tables; `docs/formats/mcd.md` |
| USM | `.usm` | ✅ | 54/54 demux and decode (218,139 frames, `mgrr-movie`): BE 0x20-byte chunk headers (`CRID`/`@SFV`/`@SFA`/`@ALP`), `@UTF` stream headers; MPEG-1 video with Sofdec's **11-bit intra DC** (`IDCPREC` user data) (+ MPEG-1 alpha stream for the title logo), 0x40 zero bytes before each payload; `docs/formats/usm.md` |
| ADX | (inside USM `@SFA`) | ✅ | CRI ADX type 3 v4, unencrypted; channel 0 = 5.1 (L, R, Ls, Rs, C, LFE), channel 1 = mono English voice; `docs/formats/adx.md` |
| EVN | `.evn` (+ `ev%04x.evn` in phase / room DATs) | 🔨 | 53/53 scene + 259/259 phase/room events parse (3,299 commands): `CutList` / `ObjList` / `StateData` BXM + `ev%04x_<Kind>Seq.seq` commands with the launch header; camera and the per-frame executors (Move, Effect, Graphic, Se, Bgm, Control, Vib) interpreted from the exe, record layouts with offsets; ModelControl / Actor not used; `docs/formats/evn.md`, `docs/cutscenes.md` |
| EFF/EFT | `.eff` `.eft` | ✅ | 890/890 packs (205 empty); DATs of `NNN.est/.sst` (decimal), `NNN.wta`/`.wtp` texture files, `XXXX.dat`/`.dtt` effect models (hex); fallback `core/coreeff.dat`; `docs/formats/eff.md` |
| EST/SST | `.est` `.sst` | ✅ | 9,096/9,096 (65,404 records); `EFF\0` + 23 typed blocks per record (PART/MOVE/EMIF/TEX/...; table at `0x018D7AB8`); PART type = object class `esp<NN>` (50 types, 22 simulated), group / sub-id / start delay / blend / flipbook / fades decoded; FWK per type; `docs/formats/est.md`, `docs/fx.md` |
| EffectArea / Sst | `r<room>_EffectArea.bxm`, `r<room>Sst.bxm` | ✅ | sphere / prism volumes with `AreaNo` (+ `CommonFlag` bit 31 = player) → `.sst` ids played while inside (`0x00D818E0`, `0x00D814C0`, `0x00D80C30`; `mgrr_fx::stage`) |
| battleParameter | `<obj>_battleParameter.bin` | ✅ | `u32` count + 76-byte records (id, 6 × i32, f0..f3, u32, 4 × per-difficulty f0, 3 × u32); `pl0010`'s holds the Blade Mode slow rates, drain, fuel cell sizes (`mgrr_formats::battle_param`, `docs/blademode.md`) |
| DRInfo / css | `<obj>_DRInfo.bxm`, `css*` materials | ✅ | BXM damage levels `Lv0..4` (hp, collisions, meshes, effect, sound, command) = what is cuttable; the last WMB material `css00/01_*` (unused by meshes) draws cut faces from a 3-view atlas (`docs/blademode.md`) |
| EnemySet | `<phase>_EnemySet.bxm` (+ `<phase>_sub.bxm` `EnemyRequest`) | ✅ | BXM `NewEmSetRoot` → 32 `Corps` → `GroupList` (`Difficulty` bit mask) → `SetInfo` (`Id`, `Trans`, `Rotation`, `SetType`, `SetFlag`, `SetRtn`, `Hp`, `ReflexView*` / `ScoutView*`); read by `0x00C2A370` / `0x00CA1790` (`enemy/set.rs`, `docs/enemies.md`) |
| AttackTrack | (in `<motion>_0_seq.bxm`) | 🔨 | 0x40-byte records via `0x00E42550`: times, `No` (battle param; 0 = "attack coming" area), `Shape`, `Dir`, `Power`, `PartsNo` (bone), `Offset` / `Rot` / `Size`; shape meanings inferred (`docs/combat.md`) |
| CutInfo | `CutInfo.bxm` (in the body DAT) | ✅ | `BoxList` boxes (index, bind-pose max / min) + `ClsInfoList` clusters (box *slot* → vertex count); `enemy::cutinfo` judges soldier cut pieces with them (`docs/combat.md`) |
| CameraFactorEnemy | `CameraFactorEnemy.bxm` | ✅ | lock-on camera per enemy object range (`LockOnDistMin/Max`, `AngXBase`, `DirYMin/Max`, ...; `follow_cam::LockOnTable`) |
| RAD | `Codec_<phase>.rad` (in `ckmsg/ckmsg_<phase>_us.dat`) | ✅ | radio sequences: `RAD\0`, 0x24-byte records (number, kind, entries, hash, name[16]), 0x20-byte steps (0 window, 1 talk → line id = voice event + subtitle event, 2 wait); version 0 = 0x18 steps with hashed lines; all parse (`docs/formats/rad.md`) |
| TRG | `<phase>.trg` / `.tgs` (in `pha/<phase>.dat`) | ✅ | phase triggers: header (id, repeat, from / to sub-phase, delay s), condition and action blocks (`size, type, params`; composites Sequence / And / Or / Disordered, Array); versions 15–17; all parse (`docs/formats/trg.md`) |
| SOP/EXP | `.sop` (enemies, e.g. `em0010.sop`) | ⏳ | unknown; not needed for R-00's soldiers (CPU-skinned slicing instead) |

Write a `docs/formats/<name>.md` page for each format as it is implemented: field
tables with offsets, how it was confirmed (file sample, Ghidra function address), and
open questions.
