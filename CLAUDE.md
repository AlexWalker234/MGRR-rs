# MGRR-rs — CLAUDE.md

A from-scratch Rust reimplementation of **METAL GEAR RISING: REVENGEANCE** (PC, Steam,
2014 build, `METAL GEAR RISING REVENGEANCE.exe`), in the spirit of the community
decompilation-driven rewrites (the MW2 and Skate 3 Rust rewrites, OpenMW, the N64/GC
decomps): behaviour is reverse-engineered from the retail executable with Ghidra and
re-expressed as idiomatic Rust, while all game content is loaded at runtime from the
player's own Steam install.

This file is the project's living guide. **Every agent updates it** when it learns
something durable (a format detail, an address, a convention, a gotcha) and when a
subsystem changes status. Keep it accurate over keeping it short; move long reference
material into `docs/` and link it from here.

---

## 1. Ground rules (non-negotiable)

1. **No game assets in the repo.** Never commit anything from `GameData/`, extracted
   files, screenshots of game content, or recordings. Assets are read at runtime via
   `mgrr-vfs` from the user's install. `re/` and `progress/` are git-ignored.
2. **No verbatim decompiler output in the repo.** Ghidra pseudo-C is a reference to
   read, not to paste. Write original Rust that reproduces the behaviour. Notes in
   `docs/re/` describe *what* a function does, its address, inputs, outputs and
   constants — not copied code. Ghidra databases stay in `re/ghidra/` (ignored).
3. **Never modify the Steam install.** Read-only access to
   `C:\Program Files (x86)\Steam\steamapps\common\METAL GEAR RISING REVENGEANCE`.
   Work on the copy in `re/bin/mgrr.exe` for analysis.
4. **Fidelity target is 1:1 behaviour.** Same formats, same constants, same update
   order, same frame timing (the game logic runs at 60 Hz), same camera, same feel.
   When the rewrite deviates on purpose (e.g. D3D9 → wgpu), say so in code with a
   `// DEVIATION:` comment and list it in §9.
5. **Parallel agents work in separate git worktrees** (owner, 2026-10-04; before that
   the rule was one agent at a time). The main checkout `C:\Users\manfi\source\MGRR-rs`
   is `main`; each parallel agent gets `C:\Users\manfi\source\MGRR-rs-<topic>` on its
   own branch, with its own `target/` and its own copy of `re/` (the Ghidra project can
   only be opened by one process, so never point two agents at the same `re/ghidra`).
   Stay inside your worktree and your assigned area; before finishing, `git merge main`
   into your branch and resolve conflicts there. The parent merges branches into `main`.
   Build with `cargo build -j 4` so parallel agents share the CPU.
6. **Progress capture after every main merge**: a screenshot and an `.mp4` recording
   go into `progress/` (see §8). The owner watches progress only through that folder.

---

## 2. The original game (what we know)

| Fact | Value |
|---|---|
| Executable | `METAL GEAR RISING REVENGEANCE.exe`, 32-bit x86 PE, MSVC, no DRM wrapper |
| Graphics API | Direct3D 9 |
| Audio | Audiokinetic Wwise (`.bnk`, `.wem`, `GameData/sound/*.wai`, `stream*.cpk`) |
| Video | CRI Sofdec2 `.usm` (`GameData/movie`, `movie_ui`) |
| Containers | CRI `CPK` (`GameData/data000..108.cpk`) holding PlatinumGames `DAT` files |
| Engine | PlatinumGames in-house engine (shared lineage with Bayonetta / Vanquish / NieR:Automata) |
| Logic rate | 60 Hz fixed |
| Steam AppID | 235460 |

### Install layout
```
GameData/
  data000.cpk   base game (core, pl, em, ba, bh, bm, wp, st*, ui, ...)   ~780 MB
  data001.cpk   base game, more stages/effects                           ~1.1 GB
  data002.cpk   Debug/ text tables (sound cue lists etc.)
  data003-006   patches / localisation
  data104-108   DLC (VR missions, Jetstream Sam, Blade Wolf)
  shader.dat, shader2.dat, shadereff.dat   compiled D3D9 shaders (DAT containers)
  movie/*.usm, movie_ui/*.usm              cutscenes / UI movies
  sound/  Init.bnk, *.bin, WwiseInfo*.wai, stream*.cpk, bgm/
```
Mount order: CPKs are mounted in file-name order, later archives override earlier ones.

### Asset naming (object id prefixes)
| Prefix | Meaning | Example |
|---|---|---|
| `pl` | player characters | `pl0010` Raiden logic+anims, `pl0100` Raiden body mesh |
| `em` | enemies | |
| `ba`/`bh`/`bm` | background art / hit / map pieces | |
| `wp` | weapons | |
| `it` | items | |
| `et` | effects | |
| `st1..stf` | stage data | |
| `ph*` | phase (level section) data | |
| `ui` | UI layouts/textures | |
| `core` | core shared data | |

A model object is a pair: `xx.dat` (wmb, wta, mot, bxm, bnk, hkx, ...) and `xx.dtt`
(wtp texture data; sometimes empty).

---

## 3. File formats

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

---

## 4. Repository layout

```
MGRR-rs/
  CLAUDE.md               this file (keep updated)
  Cargo.toml              workspace
  .cargo/config.toml      toolchain flags (gnullvm, static CRT)
  .mcp.json               Ghidra MCP server for Claude Code sessions in this folder
  crates/
    mgrr-formats/         pure parsers (bytes in, structs out), no I/O; hkx/ (Havok tagfile +
                          packfile → object model → rigid bodies / shapes)
    mgrr-vfs/             finds the Steam install, mounts CPKs, reads files; ObjectFiles (dat+dtt)
    mgrr-render/          wgpu renderer (replaces D3D9): GpuModel, Renderer, OrbitCamera,
                          material shader-name classification, offscreen capture,
                          GPU skinning (bone palette per WMB bone set), fx pass (sprites,
                          ribbons, soft depth fade), Water pipeline (`wtr`), UI pass (`ui.rs`:
                          2D quad batches in 1280x720 layout space, per-batch blend + program
                          (base / 0501 grid / 0501 light), texture modes, scanline grid,
                          drawn into a non-sRGB view; `capture_views`)
    mgrr-anim/            Skeleton (from WMB4), Motion (MOT bound to a skeleton),
                          AnimPlayer cross-fades, Pose, skinning matrices, attach.rs
                          (AttachedPart: costume parts linked to body bones)
    mgrr-stage/           resolve phase/rooms (sub.bxm), load SCR pieces + LY2 objects,
                          texture banks, GAD lighting; GpuStage → render instances;
                          costume.rs (the game's costume / blade / wig tables, Loadout per phase)
    mgrr-audio/           Wwise playback: wem decode (PCM, IMA ADPCM, Vorbis rebuilt → lewton,
                          codebooks read from the exe), FNV names/cue lists, SoundEngine
                          (events, actions, containers, 3D attenuation, 48 kHz mixer), cpal output,
                          interactive music (music.rs: switches, playlists, segments, beat/bar-synced
                          transitions, state layers), the game's BGM director (bgm.rs),
                          bus.rs (Init.bnk buses: volumes + auto-ducking; playing ids)
    mgrr-fx/              effect packs (EffectLibrary), the EST simulation (sim.rs: effect
                          instances, record emitters, object classes — billboards, trails,
                          multi bursts, ambient, lights, spawners, flares, global flags),
                          room effect areas (stage.rs), two-point strips (sword trail),
                          gpu glue to mgrr-render::fx (viewer)
    mgrr-ui/              UI packages (UID/UVD/MCD/WTB of a ui_*.dat + MessCommon), layout
                          playback (node clocks, states, curves, locator sub-layouts), quad
                          builder (images, grids, messages with the game's fonts, outlines,
                          gradients), title screen (logo movie via mgrr-movie, PRESS ANY KEY,
                          menu), player HUD (hud.rs: prologue white hud_white0022 / black
                          hud_black0022), strip.rs (cUIEx0003/0501 strips), ckmsg subtitles
                          (by sequence or radio line event), radio.rs (hud0016 radio face window),
                          damage.rs (low-life redout hud0005 / hud0018), tutorial.rs (combat manual
                          hud0004 + TutorialSet.tsd), channel noise in layout.rs, 0x8003 button icons,
                          title.rs TitleMenu (cTitleMenu levels), messwin.rs (cMessWindow core0002),
                          pause.rs (cPauseMenu pause0002, cGameOverNormalMenu), checkpoint.rs (core0011)
    mgrr-movie/           CRI Sofdec movies in pure Rust: MPEG-1 video decoder (11-bit DC), ADX
                          decoder, USM MovieStream (frames + PCM queues), 5.1 → stereo mix,
                          alpha merge; examples/movie_dump; docs/movies.md
    mgrr-d3d9/            D3D9 shader bytecode (vs/ps 3.0): parser, CTAB, disassembler, WGSL
                          translator with D3D9 semantics (pure, no I/O); docs/shaders.md
    mgrr-cut/             plane slicing of meshes into closed capped pieces (welded loops,
                          holes, earcut caps without T-junctions, attribute interpolation),
                          WMB4 batches → CutMesh, css cut-surface atlas UVs; docs/blademode.md
    mgrr-game/            the game (binary `mgrr`): Bevy 0.20 app — states Boot/Title/Loading/
                          InGame, 60 Hz FixedUpdate in ordered GameSets (original frame order),
                          one plugin per subsystem: render/ (D3dMaterial = D3D9-shaped material:
                          c0..c255 ps/vs constants, s0..s15 + 2 cube slots, shader handles; d3d.rs =
                          the game's shaders translated at load time + constant provider;
                          filter.rs = filter00 colour grading pass; WMB4 → Bevy meshes,
                          DDS → Images, stand-in WESL shaders, background pass), anim.rs
                          (mgrr-anim → joint entities), stage.rs, player/ (mod.rs costume +
                          spawn, controller.rs states / motions, combo.rs the exe's attack
                          graph / strong tree + stick commands, damage.rs the damage handler and hit reactions, motion.rs animation map + seq
                          + constants + root motion, physics.rs capsule, blade.rs Blade Mode
                          states / angles / energy), blade/ (BladePlugin: slow.rs time slow,
                          objects.rs DRInfo cuttables, pieces.rs slicing + piece meshes,
                          physics.rs Rapier piece world, cut queue, screen tone, cut line,
                          sword cuts), enemy/ (EnemyPlugin: EnemySet spawning, --spawn, waves,
                          em0010.rs the soldier (blade / rifle / RPG), em0030.rs the Gekko,
                          ray.rs Metal Gear RAY (Em0200 + the roof's Em020a), caution.rs the
                          caution manager, brain.rs the
                          Brain component, gun.rs bullets / rockets, assets.rs (+ RayClass,
                          capsule hit bodies), cut.rs CPU-skinned slicing + spine), boss/
                          (BossPlugin: the RAY battle's beats, paired events + QTE mash,
                          beams, gauge feed, BGM events, event camera, free cut; missile.rs
                          missiles + the missile run), radio/ (RadioPlugin: codec.rs the
                          codec manager (sequences, queue, talk / wait / window steps),
                          trigger.rs the phase's .trg runner + phase flags, area.rs trigger
                          areas, face.rs the 3D radio face rendered to a texture),
                          combat.rs (attack volumes both
                          ways, damage, hit effects, hit-stop, parry, target, cuts through
                          enemies / limbs / legs, Zandatsu), collision.rs (HKX →
                          triangle BVH, ray / swept-sphere queries), follow_cam.rs (game camera
                          from CameraFactor*.bxm, lock-on + Zandatsu views), fx/ (live
                          effects, attachment, room effects, gamma-space fx pass with the
                          game's blend table, tracers), ui/ (mgrr-ui + gamma-space UI pass,
                          combat.rs the battle HUD, boss.rs the boss gauges hud0022 / hud_white0023), screen/
                          (ScreenPlugin: Blade Mode / slow screens = core EST 0/1/2, esp20 camera
                          shake, blur.rs the esp09 zoom blur pass), audio.rs (mgrr-audio resource), camera.rs,
                          input.rs (pad block, key config, input scripts, --menu-at), title.rs, ingame.rs,
                          save.rs (the port's save file, checkpoints), ui/menus.rs (pause / game over,
                          Paused, gauge electricity),
                          capture.rs (headless deterministic --screenshot / --record),
                          movie.rs (AppState::Movie: scene events, USM playback, subtitles,
                          skip / pause, next stage), cutscene.rs (in-engine .evn events:
                          commands, actors, effects, sounds, RAY's end) + event_camera.rs
                          (the exe's event camera evaluator);
                          examples/ player_sim (headless controller run) + collision_map +
                          enemy_dump; docs/game.md, docs/player.md, docs/blademode.md,
                          docs/enemies.md, docs/combat.md, docs/bosses.md, docs/radio.md
  tools/
    mgrr-tool/            CLI: ls / stats / extract / extract-all / dat / model / export-obj /
                          textures / bones / mot / bxm / room / member-stats /
                          extract-members / eff / eff-textures / cpk / bnk / bnk-find / music / sound-wav /
                          wtb / uid / mcd / usm / shader / materials
    mgrr-viewer/          model viewer (winit) + headless screenshot / turntable mp4, --anim playback,
                          --stage fly-through (src/stage.rs), --effect preview + stage fx (src/fx.rs),
                          --sound audition + stage SFX from SeTrack events, --music + stage BGM (src/sound.rs),
                          --title / --ui previews and the stage --hud overlay (src/ui.rs)
    ghidra-mcp/call.py    call one tool of the project's Ghidra MCP server from a script
  docs/
    formats/              one page per file format
    re/                   reverse-engineering notes: function map, structs, shaders.md
    render.md             renderer pipeline, vertex/shader mapping, known gaps
    anim.md               skeleton/motion conventions, blending, GPU skinning
    stages.md             stage/phase/room assembly, lighting approximation, stage viewer
    fx.md                 effect system: RE map, simulation, rendering, sea, sword trail
    audio.md              sound engine: ids/names, event resolution, mixer, viewer hookup, gaps
    ui.md                 UI: exe map, drawing rules, title / HUD / subtitles, viewer, gaps
    game.md               the Bevy app: states, frame order, plugins, D3dMaterial, passes, captures
    player.md             Raiden in play mode: input, state machine, motions, constants, capsule,
                          collision, game camera (exe addresses), deviations
    blademode.md          Blade Mode: Zangeki states, slow, energy, cut angles, camera, DRInfo /
                          css / battleParameter, slicing, pieces + physics, deviations
    enemies.md            R-00 soldiers: EnemySet, what Em0010 loads, startup, action machine,
                          brain, perception, hit reactions, per-tick system, deviations
    combat.md             attack volumes, damage, parry, target / lock-on, Blade Mode through
                          enemies, spine, Zandatsu, the capture, deviations
    bosses.md             Metal Gear RAY: classes / addresses, action table, think tables,
                          hit points / parts / weak, QTE, roof, missile run, free cut, gauge,
                          music, deviations
    screen.md             screen / HUD feedback: Blade Mode + slow screens, camera shake, zoom blur,
                          low-life redout, boss gauges, gauge boot-up, batteries, combat manual, gaps
    radio.md              radio dialogue: data, exe map, codec manager rules, face window,
                          ducking, phase triggers, RAY's hint flags, R-00 conversations, gaps
    shaders.md            D3D9 → WGSL translator, D3D9 quirks, how the game crate binds constants
    movies.md             movie decoder / player, scene event table, what plays when
    cutscenes.md          in-engine events: exe camera, tracks, R-00's events, gaps
    re/functions.md       function map with translated / partial / not-started status + coverage
  re/        (ignored)    Ghidra project, exe copy, scratch extracts
  progress/  (ignored)    screenshots + mp4 recordings per milestone
```

Rules of thumb:
- Parsers in `mgrr-formats` take `&[u8]` and return owned or borrowing structs. Never
  panic on bad data; return `mgrr_formats::Error`.
- Keep platform code (window, GPU, audio device) out of format/logic crates.
- Name things after the original where the original name is known (from RTTI, debug
  strings, `Debug/` text files in data002.cpk, or community docs); otherwise use a
  descriptive name plus the address.

---

## 5. Toolchain and commands

Installed on the dev PC (user scope, no admin):

| Tool | Location |
|---|---|
| Rust stable, host `x86_64-pc-windows-gnullvm` | `%USERPROFILE%\.cargo\bin` |
| LLVM-MinGW (UCRT) — linker for gnullvm | WinGet package `MartinStorsjo.LLVM-MinGW.UCRT` |
| Git (MinGit) | `C:\Users\manfi\tools\git\cmd` |
| JDK 21 (Temurin) | `C:\Users\manfi\tools\jdk-21.0.12.1+1` (`JAVA_HOME`) |
| Ghidra 12.1.4 | `C:\Users\manfi\tools\ghidra_12.1.4_PUBLIC` (`GHIDRA_INSTALL_DIR`) |
| GhidraMCP 1.4 (GUI plugin + bridge) | `C:\Users\manfi\tools\GhidraMCP` |
| pyghidra + pyghidra-mcp (headless MCP) | Python 3.12 user install |
| ffmpeg 9 | WinGet `Gyan.FFmpeg` |
| gh CLI | WinGet `GitHub.cli` |

```bash
cargo build --workspace
cargo test --workspace
cargo run -p mgrr-tool -- stats              # per-extension counts from the install
cargo run -p mgrr-tool -- ls pl/             # list files under pl/
cargo run -p mgrr-tool -- dat pl/pl0100.dat  # list a DAT container
cargo run -p mgrr-tool -- extract pl/pl0100.dat re/extract/pl0100.dat
cargo run -p mgrr-tool -- model pl/pl0100.dat                 # WMB4 + texture summary
cargo run -p mgrr-tool -- export-obj pl/pl0100.dat re/obj/pl0100.obj   # bind-pose OBJ+MTL+DDS
cargo run -p mgrr-tool -- textures pl/pl0100.dat re/tex/pl0100     # textures -> PNG (rgb + _a alpha)
cargo run -p mgrr-tool -- dat GameData/shader.dat                  # loose DATs next to the CPKs work too
cargo run -p mgrr-tool -- bones pl/pl0100.dat                      # skeleton: index, global id, parent, positions
cargo run -p mgrr-tool -- mot pl/pl0010.dat [pl0010_0000.mot]      # list motions / dump one motion's curves
cargo run --release -p mgrr-viewer -- pl/pl0100.dat --anim pl0010_0000 --anim-dat pl/pl0010.dat
  # anim: --anim a,b (sequence) --anim-seconds 4 --fade 0.25 --anim-time <s for screenshot>
  #       --orbit <deg during --record> --root-motion; window: Space pause, R restart
cargo run --release -p mgrr-viewer -- pl/pl0100.dat                # window: drag = orbit, wheel = zoom,
                                                  # 1/2/3 lit/albedo/normals, G flip normal green
cargo run --release -p mgrr-viewer -- wp/wp1000.dat --screenshot re/shots/x.png [--yaw 60 --pitch 20]
cargo run --release -p mgrr-viewer -- pl/pl0100.dat --record re/shots/x.mp4 --seconds 10
  # more: --zoom, --focus, --view albedo|normals, --msaa 1|4, --all-meshes, --hide-groups, --hide-materials
  # env: WGPU_BACKEND=dx12|vulkan, MGRR_NO_BC=1 (force CPU texture decode)
cargo test --workspace -- --include-ignored                   # + tests over the real install
cargo run -p mgrr-tool -- bxm pha/pa10.dat pa10_sub.bxm            # binary XML as text (.bxm/.gad)
cargo run -p mgrr-tool -- room sta/ra03.dat                        # SCR pieces + LY2 instances of a room
cargo run -p mgrr-tool -- extract-all ^st re/vfs                   # bulk extract (prefix ^ / substring)
cargo run --release -p mgrr-viewer -- --stage pa10                 # R-00 start, Raiden idle; fly camera:
  # WASD, Q/E down/up, Shift fast, wheel speed, drag look, P print camera
  # --stage pa10:road_start | ra01,ra03 ; --no-player ; --costume N ; headless --screenshot/--record with
  # --camera ex,ey,ez,tx,ty,tz or --camera-path "t:ex,ey,ez:tx,ty,tz;..." (player-relative)
cargo run -p mgrr-tool -- eff core [333]                           # effect pack: ESTs / records, textures, models
cargo run -p mgrr-tool -- eff-textures core 49 re/fxtex            # flipbook frames -> PNG
cargo run --release -p mgrr-viewer -- --effect core:333 --screenshot re/shots/fx.png --anim-time 0.5 --zoom 5
  # stage fx: --fx "core:333@x,y,z@start@every@scale" (player-relative), --no-stage-fx, --no-sword,
  # --trail pl/pl000f.dat:000; --anim "name:seconds,..." sets per-motion durations
cargo run -p mgrr-tool -- bnk pl/pl0010.dat [id|name]              # Wwise bank: events + actions / one object
cargo run -p mgrr-tool -- bnk-find footstep                        # which DAT banks define matching events
cargo run -p mgrr-tool -- cpk sound/stream.cpk 10                  # loose (stream) CPK entries
cargo run -p mgrr-tool -- sound-wav pl/pl0010.dat,core.dat pl0010_se_footstep_run re/wav/f.wav --set RigidAttrTypes=conc
cargo run --release -p mgrr-viewer -- --sound pl0010_se_blade_swish_m   # play an event on the audio device
  # --sound-wav out.wav (offline), --sound-banks a.dat,b.dat, --sound-set group=value, --sound-repeat N
  # stage mode plays SeTrack SFX + --fx-sound per --fx; --no-sound; env MGRR_SOUND_VERBOSE=1
cargo run -p mgrr-tool -- music sta/ra00.dat bgm_pstart_pa10_start    # music hierarchy tree of an event / bank
cargo run --release -p mgrr-viewer -- --music bgm_pstart_pa10_start --music-banks sta/ra00.dat   # play music
  # --sound-wav out.wav --seconds 20 (offline), --music-state g=v,... --music-state-at 12:bgm_High_Low=High
  # (T:event posts), --enemy-at 8:12:combat (SB director: stealth/battle), --no-music
  # stage mode plays the phase BGM (bgm_pstart_p<phase>_<sub-phase>) with the same flags
cargo run -p mgrr-tool -- sound-wav sound/bgm/BGM.bnk,sta/ra00.dat bgm_pstart_pa10_start re/wav/m.wav --pre bgm_init,bgm_pstart --at 12:bgm_High_Low=High
cargo run -p mgrr-tool -- uid ui/ui_hud_black.dat [hud_black0022.uid]   # UI layouts / one layout's nodes, curves, states
cargo run -p mgrr-tool -- mcd ckmsg/ckmsg_pa10_us.dat --filter limo     # MCD messages decoded to text
cargo run -p mgrr-tool -- trg pha/pa50.dat                              # a phase's triggers (windows, conditions, actions)
cargo run -p mgrr-tool -- usm movie_ui/Title_Alpha.usm                  # USM streams + video headers
cargo run -p mgrr-tool -- wtb ui/ui_title_us.dtt re/uitex               # WTB textures -> PNG
cargo run --release -p mgrr-movie --example movie_dump -- movie/ev0000.usm re/tmp/m --png 100   # decode a USM
  # --yuv (raw frames), --wav (stereo mix), --audio-only; docs/movies.md
  # the game: NEW GAME plays ev0000 then pa10 (--no-movies skips scene movies), --movie 0x0020
  # (one scene event), --skip-at <s> (skip like Esc / B), --cutscene cf01@1.0 (in-engine event
  # by id at s), env MGRR_CUT_LOG=1 (event camera / actors every 20 frames); docs/cutscenes.md
cargo test -p mgrr-movie --test movies --release -- --include-ignored   # all 54 USMs (~13 min)
cargo test -p mgrr-formats --test events -- --include-ignored           # every .evn
cargo run --release -p mgrr-viewer -- --title       # title screen; any key = press,
  # Up/Down = menu, Esc; headless: --screenshot/--record, --press-at <s> (-1 = never), --title-seconds
cargo run --release -p mgrr-viewer -- --ui hud_black:22 --ui-packages hud,core --ui-state 29,7,0   # layout preview
cargo run --release -p mgrr-viewer -- --stage pa10 --hud    # + HUD and radio subtitles (demo values)
  # --hud-at "3.5:life=0.58,energy=1,cells=3,state=16", --subtitle-at "1.0:5:2.6" (s:seq[:dur]);
  # with --title and --record: title -> key press -> fade -> stage with the HUD fading in
cargo run --release -p mgrr-game                    # THE GAME (Bevy): title -> menu -> pa10 with HUD/BGM/SFX
  # title: any key, Up/Down, Enter (pad: A/Start, D-pad/stick); stage = PLAY MODE (docs/player.md):
  # WASD move (Tab walk), mouse camera (MMB reset), Space jump, LMB/RMB light/strong attack,
  # Ctrl (hold) ninja run; pad: sticks, A jump, X/Y attacks, RT ninja run; F1 fly camera
  # (WASD Q/E Shift); Esc / pad Start = pause menu. With --anim: scripted motions + orbit camera
  # title menu (docs/ui.md): STORY → NEW GAME → difficulty; Esc = back; saves in %APPDATA%\MGRR-rs
  # (MGRR_SAVE_DIR overrides); captures: --title-menu --menu-at title/5:any --menu-at 3:pause ...
cargo run --release -p mgrr-game -- --stage pa10    # straight into the stage (--title to keep the title)
  # --input-script f.input (deterministic play; format in docs/player.md), --record-input f.input
tools/playtest/playtest.sh [label] [filter]          # playtests: 20 scenarios + 3 windowed fps runs →
  # re/playtest/<label>/summary.md (docs/playtest.md). RUN BEFORE EVERY RELEASE; --playtest f.txt
  # writes one game's report (big hits, stun locks, falls, stuck enemies, tick/frame times)
cargo run --release -p mgrr-game --example player_sim -- crates/mgrr-game/examples/pa10_player.input 15
  # headless controller + camera on the stage collision: state/pos/camera per 15 ticks
cargo run --release -p mgrr-game --example collision_map -- pa10 re/shots/colmap.png 50   # collision top view
  # Blade Mode (docs/blademode.md): hold Shift (pad LT); LMB / RMB = horizontal / vertical cuts,
  # mouse / right-stick flick = free-angle cut, F = Zandatsu (hook). --blade-rules auto|prologue|cells
  # (auto: R-00 = prologue rules, no slow / drain), --fuel-cells N (extra cells for `cells`)
  # Enemies + combat (docs/enemies.md, docs/combat.md): play mode spawns the sub-phase's
  # EnemyRequest corps (pa10 start: three blade soldiers); --enemies 0,3 | none; --waves (corps
  # one after the other); --spawn "em0142:1@-6,30@180" (object[:SetType]@right,ahead[@yaw°] from
  # the start: 1 rifle, 2 RPG; em0030 = Gekko); --difficulty easy|normal|hard|very_hard|revengeance;
  # LMB with the stick toward a coming attack = parry, hold C (pad LB) = lock-on (camera + marker),
  # F in Blade Mode with a spine in reach = Zandatsu (B prompt); env MGRR_ENEMY_LOG=1 (enemies +
  # Raiden 2x/s); RUST_LOG=info,mgrr_game::enemy::gun=debug logs deflected rounds
  # Metal Gear RAY (docs/bosses.md): --stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2 (a "+"-joined
  # sub-phase union: the rooms of both, the roof included); --boss-hp 0.01 (RAY's hit points
  # ratio: weak after a few blows), --boss-start qte|roof|run|arm|final (jump to a beat; stream = run);
  # the QTE mashes X = LMB / Y = RMB (also the end's lift);
  # MGRR_ENEMY_LOG=1 adds RAY's beams, missiles and motion effects;
  # --fx-known-gaps spawns the effects of fx::KNOWN_GAPS (empty since the effects-accuracy pass)
  # effects: env MGRR_FX_LOG=1 (live effects once a second + room effect starts),
  # MGRR_FX_SKIP_KINDS=7,18 (leave PART types out); mgrr-tool eff-kinds all | core,sta/ra00.dat
  # Radio (docs/radio.md): on in play mode, run by the phase's .trg; --no-radio, --codec-at
  # 2:pa10_009 (seconds:sequence by hand); start in a later sub-phase with --stage pa10:road_start;
  # RUST_LOG=info logs every codec start / end and sub-phase change
  # MGRR_UID_SAMPLES=1 mgrr-tool uid <dat> <uid>: every curve sampled every 50 ms
cargo run --release -p mgrr-game --example enemy_dump -- em/em0142.dat   # members, hit bodies, CutInfo
cargo run -p mgrr-tool -- materials css                        # every css cut-surface material (DAT, WMB, params)
cargo run -p mgrr-tool -- model bm/bm0080.dat --params         # + c40.. material parameters
cargo test -p mgrr-formats --test collision -- --include-ignored --nocapture   # every .hkx + R-00 ground
  # headless + deterministic: --screenshot x.png --anim-time 4.6 | --record x.mp4 --seconds 15;
  # same stage/capture flags as the viewer (--anim, --camera-path, --fx, --hud-at, --subtitle-at,
  # --press-at, --title-seconds, ...), plus --no-hud, --confirm-at; env MGRR_MATERIALS=1
  # --standin-shaders (old WGSL instead of the game's translated shaders), --no-filter;
  # --costume N (costume table entry; default = the phase's: pa10 → 14 standard body),
  # --hud-style auto|white|black (default: white gauge in the prologue, black later);
  # env MGRR_DUMP_WGSL=1 writes the generated modules (models + UI) to re/tmp/wgsl/
cargo run -p mgrr-tool -- shader modelshaderois00_xxxex.pso [--wgsl]   # CTAB + disassembly (+ WGSL)
cargo run -p mgrr-tool -- shader filter                           # members whose name contains "filter"
cargo test -p mgrr-d3d9 --test translate -- --ignored --nocapture # every .pso/.vso → naga-valid WGSL
cargo test -p mgrr-d3d9 --test pairs -- --ignored --nocapture     # every shadersetting vs+ps pair
cargo test -p mgrr-d3d9 --test sampler_slots -- --ignored --nocapture  # sampler name ↔ WMB slot survey
```
Set `MGRR_GAME_DIR` if the install is not in the default Steam library.

Gotchas:
- `analyzeHeadless.bat` breaks on paths containing `(x86)`; analyse `re/bin/mgrr.exe`.
- The plain `x86_64-pc-windows-gnu` host picks up LLVM-MinGW's `gcc` and fails to
  find `-lgcc_eh`; that's why the toolchain is `gnullvm`.
- PowerShell 5.1 `Set-Content`/`Add-Content -Encoding utf8` writes a BOM and CRLF;
  use the editor tools or `[IO.File]::WriteAllText(..., UTF8Encoding($false))` for
  source/TOML files. .NET calls resolve **relative** paths against the process
  directory, not PowerShell's location: always pass absolute paths to `[IO.File]`.
- Agent shells may start in the **Steam game folder** (the session's primary working
  directory). Begin every PowerShell command with `cd C:\Users\manfi\source\MGRR-rs` (or
  use absolute paths) and never create or write any file under
  `C:\Program Files (x86)\Steam\steamapps\common\METAL GEAR RISING REVENGEANCE` — an earlier
  agent left a stray empty `model.rs` there. Files in that folder that other projects
  put there (`dinput8.dll`, `mgrcraft*`) are not ours: don't touch them either.
- Clippy (1.99) flags `chunks_exact(N)` with a constant N; use `as_chunks::<N>()`, and
  `x % n == 0` (use `is_multiple_of`).
- wgpu 30 API notes: `Instance::new(InstanceDescriptor::new_without_display_handle())`,
  `RequestAdapterOptions`/`DeviceDescriptor` need `..Default::default()`,
  `get_current_texture()` returns `CurrentSurfaceTexture::{Success,Suboptimal,..}`,
  present with `queue.present(frame)`, `SurfaceConfiguration.color_space`,
  `PipelineLayoutDescriptor { bind_group_layouts: &[Some(&bgl)], immediate_size }`,
  vertex `buffers: &[Some(layout)]`, `depth_write_enabled: Some(bool)`, `multiview_mask`.
- The Vulkan loader prints a harmless `windows_read_data_files_in_registry` warning.
- The viewer's `--record` writes frames under `./re/tmp`; run it from the repo root.
- ffmpeg 9 dropped `-filter_complex_script`: use `-/filter_complex file.txt`. In
  `drawtext`, `%` starts an expansion: pass `expansion=none` (or `textfile=`) for "93.7%".
- Agent shells block command lines containing `rd(` (the `Remove-Item` alias) even inside
  a here-string: write Python / scripts with the Write tool, not inline.
- `re/commit_msg.txt` is shared scratch: rewrite it (Write) before every `git commit -F`,
  or the commit gets an earlier agent's message.
- Player / collision: yaw is `atan2(dx, dz)` (0 = +Z) and **increasing yaw turns left**
  (seen from above, +X is left of +Z in Bevy's right-handed Y-up frame); the camera's
  mouse-right decreases it. Swept-sphere queries treat motion within ~0.006° of a surface
  as parallel — the triangulated hulls carry normal noise, and an exact `< 0` test made
  a capsule touching a wall "hit" it while stepping down (Raiden popped up and fell).
  R-00's start area is closed by an invisible 23 m wall at x = 65 (`ra03_bar_ATARI_COL`):
  the battle area's electromagnetic barrier, up only between the triggers'
  `BattleAreaOn` / `BattleAreaOff`. An area's barrier bodies are the room bodies whose
  names hold `_BA%03d` / `_ba%03d` (`ra03_bar_ATARI_COL._BA001` = area 1;
  `CollisionWorld::battle_area`); off drops them 1.2 s later.
  Lay out input scripts with `--example player_sim` before rendering.
- Pyghidra batch scripts (`re/p11/gh.py`, `re/p12/gh.py`, scratch): RTTI names are found
  with `strings Camera@@` style substrings; a vtable is `rtti <type-name-string-addr>`.
  Write their command files with `Set-Content -Encoding ascii` (a UTF-8 BOM turns the
  first command into "unknown op").
- Never pipe a capture run (`mgrr.exe --record`) into `Select-Object -First N`: the broken
  pipe kills the process before ffmpeg writes the mp4. Use `-Last N`.
- **Never run `cargo fmt`** on the workspace: the code is not rustfmt-formatted (wide
  lines) and a format pass rewrites ~70 files (merge conflicts for every agent). Never
  rewrite a source file through PowerShell arrays / `[IO.File]::WriteAllLines` splices:
  a failed `AddRange` left a 2-line file; use the Edit tool or a Python splice.
- PowerShell: don't name helper functions `R` (alias of `Invoke-History`) or `Rp` (alias of
  `Remove-ItemProperty`); quote `'@SFV'`-style chunk names (bare `@x` is splatting).
- Movies / events: Sofdec USMs use 11-bit intra DC (a stock MPEG-1 decoder fails with
  "bad dc size"); event camera `Fovy` is **radians** and only used with `Flag` bit 0
  (else 50°); event frames are 60 Hz frames within the command's cut.
- Events (16b): a command fires when its time is in (previous update, now] —
  never compare with `==` (skips jump the clock and fire the whole range).
  A motion camera key is in its parent's frame only with `Flag` bit 0: a
  built event (RAY's end) must set it, else the camera sits at the world
  origin. A key with `CommonFlag` bit 0 means "game camera" (pa10's gate is
  a playable event). Only `Rot.y` of a Move command is used. During an
  event the pause key opens the event pause menu (`cutscene::event_pause_menu`,
  outside the paused sets) and `ui::menus` does not open `cPauseMenu`. `pl0010_0022` of the waterway event is a
  37-frame step: event motions must not loop.

Blade Mode gotchas (`docs/blademode.md`):
- The prologue (category 1, flag `0x01BEA090` bit 31) has **no Blade Mode slow, no energy
  and no energy meter** (`0x0085C0E0` returns 0; white gauge). Captures that want to show
  the slow pass `--blade-rules cells`; show the drain only with `--hud-style black`, labelled.
- The black HUD's big-digit font (MessCommon font 6) draws `0` as a **slashed zero**:
  "1ØØ.Ø%" / "BP: Ø" is the game's own glyph, not broken text.
- earcut silently drops collinear boundary points; the cap then has T-junctions with the
  side triangles and re-cut pieces aren't closed. `mgrr_cut::cap::reinsert` splits cap
  triangles at those points again.
- A model's `css` material is its last material and no mesh draws it; DRInfo `Lv0` lists
  the uncut meshes, later levels the destroyed variants (hide them on the stage).
- Rapier 0.36 takes glam 0.33 `Vec3` / `Quat` directly (`Vector` = `Vec3`, `Pose`);
  `remove_body_with_colliders(handle, true)`; `PhysicsWorld` bundles the sets / pipeline.

Enemy / combat gotchas (`docs/enemies.md`, `docs/combat.md`):
- `Em0010` think functions call `requestAction` several times in one frame in priority
  order: the **last** request wins (jump slash, then combo under 3.5 m, then slash under 2 m).
- The heavy hit `0xA0001` (`Em0010_5114`) is 157 frames, so a soldier lying in it for 2.6 s
  is not stuck. The Zandatsu motion `pl0010_8550` is 308 frames with the crush SE at 3.0 s.
- Input scripts are camera-relative: `--camera` / `--camera-path` in play mode change
  where W points, and the fight plays out differently. Capture with the game camera.
- The fight is deterministic but chaotic: any change to the code or the script moves
  every later hit. Re-run with `MGRR_ENEMY_LOG=1` after edits and re-time the parries.
  Since the logic 1:1 pass a parry needs the stick pushed 1–14 frames before LMB, toward
  the target; it is perfect when the hit lands within 27 frames (Normal) of the stance.
- `FlagsTrack` bits the exe's player code reads (`0x00A8C760` on `+0x790`): Flag0 bit 0
  move cancel, 1 combo window, 5 homing, 11 parry window (stance) / slow (parried), 14–16
  hit stops, 25 special window; Flag1 bit 1 parry out of an action, 12 / 13 / 14 the
  perfect-parry window on Easy / Normal / Hard+.
- Camera: the exe's pitch `+0x360` is positive with the camera **above** looking down;
  `FollowCam::pitch` keeps the old sign (`-ax`). `ValueFlag` groups are 31 fov, 30 dist,
  29 pivot, 28 AngX, 27 AngY, 26 follow, 25 AngX delay (the old map had them shifted). The
  smoothed height is the **eye's**, not the look-at's.
- The caution table's yaw limits are squared at install and compared with the plain yaw
  (`0x00A82B40` / `0x00A89560`): 60° acts as 62.8°. Keep it.
- Raiden's light string uses 22xx units too (`2200` is a root node): 22xx is not "strong";
  the strong tree is 225x.
- Bevy systems take at most 16 parameters: group resources into tuples
  (`combat::resolve`).
- The cut soldier is baked from `Animator::world` (model space; the root transform is the
  piece pose). Passing world-space bones bakes the root in twice.
- DAT member names are not consistently cased: `em003f.dat` holds `em0030_2021.mot` and
  `Em0030_3550.mot`; `MotionLib::member` falls back to a case-insensitive match (the
  Gekko's legless motions were "not found" before).
- `hand_mac` is the soldier's **gripping** hand mesh (machete *or* gun in hand) and
  `hand_gun` the open hand — the names suggest the opposite.
- `em0030_gekko` is a raycast tag, not a sound event; the Gekko's cries are `em0030_vo_*`.
- UI layouts load as `hud%04x.uid` (hex): `hud0523` is id `0x523`. Images whose atlas id
  prints as hex in `mgrr-tool uid` live in another package's `.uvd` (the QTE buttons are
  in `core`); the draw resolves them across loaded packages.
- `cQTEButton` masks: face `0x1` A / `0x2` B / `0x4` X / `0x8` Y, shoulders `0x400000` LB /
  `0x800000` LT / `0x1000000` RB / `0x2000000` RT; `0x4000000` becomes LT ("LT HOLD").
- `pa10`'s Gekkos (corps 10 / 21) are in `Difficulty` 24 groups (Very Hard / Revengeance
  only): `--difficulty very_hard` shows them; `--spawn em0030@..` is a dev-only extra.
  `prologGekkoAppearEvent` is called only from `pa40.trg`, an unused prototype phase
  (retail R-00 = pa10 / pa15 / pa50 / pa70).
- Any soldier the cutter reaches is cut (judged by `enemy::cutinfo`); only a
  **Zandatsu-able** one (the stun `0xA0005`.., after a perfect parry) gets the Zandatsu
  kind, and the spine comes out only when the plane passes within **0.1 m** of its datsu
  target bone (2 or 3, random per soldier; the size 10 is in cm). The stunned soldier
  lies on the ground, so a button cut misses: flick a free-angle cut (`cam x y` in the
  input script) and read `cut 0.00 m from its datsu target` with `MGRR_ENEMY_LOG=1`.
- The spine is the gut object `BehaviorDatsu` (init `0x00ACDF10`), not `It0500` (an item
  class whose `0x005E8070` also loads `0x40501`'s `TexVariation.bxm`). `et0501` is a 1 m,
  41-bone chain at scale 1; its glow meshes are white until tinted (`prefogcolor_enhance`).
- `pl0010_6001`'s `SeTrack` flags both footsteps as foot 1 (`Flag` 2): don't trust the
  flag for the contact foot; `player::fx` takes the lower foot.
- `pl/pl000f.dtt` is empty (its effects' textures come from `core`): tools reading a
  pack's DTT must tolerate a missing / empty one.
- A `PART` of type 104 is an `EffectAttr.bxm` call (`FWK[0]` = `CallId`), not a drawable:
  Raiden's dust lives there (`docs/fx.md`). Each call has an `AttrAll` block (the default,
  where most ground effects are) besides `AttrList` (per attribute): read both.
- `--difficulty very_hard` and `very-hard` both work (`Cli::difficulty_index`).
- Costume parts use each other's textures (`pl1014` the helmet draws with the sheath
  `pl1013`'s `595199f5`): load the parts' texture sets as one pool, and never cache a
  texture id as missing (`TextureCache::get`), or a later model that has it draws white.
- 斬 (`hud0001`) is not a Blade Mode display: it belongs to chance slows
  (`DAT_01DC08D4`); Blade Mode with energy = slow + tone + slow sounds, without = none.

Boss gotchas (`docs/bosses.md`):
- RAY's roof (`ra1a` / `ra1d`) exists only in `btl_ray02_*`: load the union
  `pa15:btl_ray01+btl_ray02_1_start` or Raiden falls through the roof after the QTE.
  `StageDesc.subphase_starts` has every joined sub-phase's start.
- Rooms' `<room>_musen_*` collision bodies are invisible walls for **Raiden only**
  (`CollisionWorld::invisible_wall`): beams, missiles and RAY's own probes must use
  `raycast_except(.., invisible_wall)` or `ra04_musen_10` eats the laser. The trees and
  cars (`bm00b7` / `bm00b8`, placed objects: `instance.is_some()`) block beams too.
- RAY's 18 m world capsule jams against our full stage collision: RAY follows the ground
  (`Ray::move_ground`). Looping motions "finish" when they wrap (`loops > 0`), as the
  exe's `0x00A94CE0`; a wait timer that lands on exactly 0 stalls the think (set −1e-3).
- Paired events: Raiden's `Pl0010_<name>` motions come from **RAY's** DAT (map units with
  `other` = `0x20010`, `MotionLib::load_named`); his root motion is unused and his hips
  go 30–50 m above the root: frame cameras on bone `0x000`, not the root.
- QTE request masks differ from `cQTEButton_showButtons`' face bits: `0x1000` = X mash,
  `0x2000` = Y mash, `0x800000` = LT hold.
- BGM events (`bgm_*`) must be posted on object 0 so their state / switch changes reach
  the music; the vocal layer is the state `bgm_Vocal` (`bgm_MG_Ray_QTE_enter`).
- `hud0022` state 1 is a blink that ends **dark**: play state 2 after it to keep the gauge lit.
- `fx::KNOWN_GAPS` (effects the fx pass draws wrongly, skipped unless `--fx-known-gaps`)
  is empty: `pl000f` 206 / 333 are screen-space flares (`esp18` + bone -3), drawn now.
- RAY's `EffectTrack` glows (em0200 110..112, 22 m, endless) stack if a restarted motion
  does not release the previous instance: `Effects::tag_track` releases the same track's
  older instance, `release_motion` those of other motions.

Radio gotchas (`docs/radio.md`, `docs/formats/{rad,trg}.md`):
- A line id is two hashes: the Wwise event (FNV-1, `pl/plffff_us.dat`) and the subtitle's
  MCD event (`crc32(lowercase) & 0x7FFFFFFF`). Sequence names and sub-phases use the crc.
- Phases have **two** trigger lists, `<phase>.trg` and `<phase>.tgs`; `.trg` comes in
  versions 17 (32-byte headers), 16 (28) and 15 (76, named sub-phases); old `.rad` files
  (version 0) have 0x18-byte steps with hashed line ids.
- A soldier cut to pieces is **removed**, not left at 0 hit points: corps conditions track
  members seen alive (`Radio::members`) and count vanished ones as finished, or
  `pa10_009` never fires.
- `pa10_enemies.input` no longer kills all three start soldiers with the current fight
  code; capture the road call from `--stage pa10:road_start`.
- RAY's hints come from phase flags RAY's actions set (`enemy::ray::flag`), drained into
  `PhaseFlags` each frame; the boss beats map to sub-phases (`btl_ray_ev`, `btl_ray02_1`).
- The radio face is a second Bevy camera on `RenderLayers` 1 into an image; our passes
  (background, fx, filter, UI) run only on `GameCamera` views.

Bevy gotchas (`docs/game.md`):
- **Bevy 0.20.0-rc.2** on purpose: 0.19 (stable) is on wgpu 29; 0.20 shares wgpu 30 and
  glam 0.33 with our crates (one copy of each; the workspace glam moved 0.30 → 0.33).
  Builds with gnullvm + static CRT as-is. Default features off; see
  `crates/mgrr-game/Cargo.toml` for the list. Release build of the game ~5 min cold.
- `bevy::prelude::*` exports `ContextExt` (`.context()`) and `Result`: write
  `use anyhow::{Context as ContextExt, Result};` — the explicit names shadow the glob
  (`use anyhow::Context` alone gives "multiple applicable items").
- Bevy 0.20 shaders are **WESL**: `import bevy_pbr::render::forward_io::VertexOutput;`,
  `@if(DEF) { .. }`, `@group(constants::MATERIAL_BIND_GROUP)` (= 3). `Shader::from_wgsl`
  gets no preprocessing (no `#ifdef`, no imports). Shader paths must be unique
  (`embedded://mgrr_game/...`).
- No render graph: passes are systems in the `Core3d` schedule
  (`.in_set(Core3dSystems::MainPass).after(main_transparent_pass_3d)`) with
  `ViewQuery<..>` + `RenderContext`; non-view work in `RenderGraph`
  (`RenderGraphSystems::Render`, `.after(camera_driver)`).
- API changes met: `RenderCreation::Automatic(Box<WgpuSettings>)`, `World::insert_non_send`,
  `SystemState::get_mut` → `Result`, `BindGroupLayoutDescriptor` +
  `PipelineCache::get_bind_group_layout`, `RenderPass::set_vertex_buffer` wants a wgpu
  `BufferSlice` (`(**buffer).slice(..)`), `ExtractResource<RenderApp>` is generic.
- Bevy's mesh vertex shader skins normals with the **inverse transpose** of the blended
  joint matrix and normalises per vertex; the viewer does neither. Our materials use
  `render/shaders/model_vs.wesl` (the viewer's `vs_main` on Bevy's bindings) — 51.8 → 59 dB.
- The viewer's fx pass binds **white** when an effect has no mask texture; binding the
  colour texture again squares the alpha (faint trails).
- Bevy doesn't flip culling for mirrored (negative-determinant) transforms (neither does
  the viewer); tangent w is flipped via the mesh flags.
- Captures: `TimeUpdateStrategy::FixedTimesteps(1)` + `ScheduleRunnerPlugin::run_loop(0)`
  + `WinitPlugin` disabled = one 60 Hz tick per update; `synchronous_pipeline_compilation`
  plus a warm-up gate (`PipelineCache::waiting_pipelines() == 0`) so no frame misses a
  pipeline. `--anim-time` is rounded to a tick (the viewer evaluates exact times).
- Assets added or modified in `PostUpdate` **after** `AssetEventSystems` reach the render
  world one frame late: order such systems `.before(bevy::asset::AssetEventSystems)`.
- In `PostUpdate` the fixed-step clock has already advanced: the frame shows tick
  `tick − 1` (`GameClock::shown_seconds`).
- Bit-exact parity with the viewer needs its f32 arithmetic: evaluate the motion script
  from scratch per tick (`skin_at`), step the title by `t − (t − 1/60)`, chain sound
  windows from the previous tick's end, and give the listener `normalize(target − eye)`
  (not `Transform::forward()`).
- `mgrr-audio`: a new bank's objects override earlier banks', but loading a bank that is
  already resident is a no-op, so load order decides whose objects win (core.bnk vs
  pl0010.bnk: the footsteps' attenuation). The game loads each state's banks into a
  fresh engine in the viewer's order.
- Runtime WESL that imports Bevy modules needs the full paths
  (`bevy_pbr::render::mesh_view_bindings::view`, `bevy_pbr::render::mesh_functions`,
  `bevy_pbr::render::skinning`); a bad import leaves the pipeline waiting forever and a
  capture never starts (run captures with a timeout while iterating).
- `Edit` refuses files changed by a PowerShell write since the last `Read`: re-read first.

Shader gotchas (`docs/shaders.md`, `docs/re/shaders.md`):
- Material shader name → (vso, pso) comes from `shadersetting.bxm` (`use_vsoname`,
  `use_psoname` → that row's `shader_pso`), not from the name pattern.
- Bind samplers by CTAB **name**: WMB slot 2 is the normal map in `ois` (s3) and `skn`
  (s2); `A_Occ_sampler` (the stage's baked light map) is slot **7**, sampled with UV2;
  slot 1 of stage materials is a UV-checker placeholder (`31184d4b`). Flag-0x63 texture
  refs live in `core.dtt` → `pre_texture.wtb`.
- The game renders in **gamma space**: translated materials sample UNORM textures and end
  with `mgrr_gamma_out` so the sRGB target stores the game's bytes; post passes copy the
  frame to `Rgba8Unorm` first (bytes kept) like the UI pass.
- `g_WorldArray` relative reads cover 256 bones (our joint indices are skeleton indices,
  not bone-set slots); direct reads of c184+ must not hit that range (`direct_count`).
- `siv` stage shaders have no direct light (light map × saturate(ambient_rate +
  shadow·ambient_rate_rate)); `g_ShadowUse` = 1 means "fully lit", 0 reads the mask.
- Shadow passes are extra cameras (cascades on `RenderLayers` 2, the Z map on 3) drawing
  per-material twins that are children of each draw (they inherit its visibility);
  `D3dMaterial::depth_target` drops blending for their `R32Float` targets. The
  receiver's bias (GAD margin × 0.1 / 0.25 in far-normalised depth) is metres: few
  cascade shadows show on light-mapped stages, by design (`docs/re/shadows.md`).
- Light-buffer overrides must come after the bone-palette relative ranges in the
  generated module (`*_crel`), or c184+ palette reads hit them (black triangles).
- `wtr` model shaders are a depth-faded water fog overlay, not the sea surface.
- Captured PNGs are RGB: the frame's alpha channel holds the shaders' masks.

Format gotchas (models):
- WMB4 batch indices are relative to `Batch::vertex_start` (draw with base vertex),
  not to the vertex buffer start.
- The extra vertex buffer of skinned formats always begins with a colour, even when
  the colour flag (0x10000) is clear (format 0x337).
- Material texture lists are (slot, texture-ref index) pairs counted by the u16 at
  +0x12 — not the 8 flat slots the public 010 template shows.
- WMB texture refs with flags 0x63 are never in the object's own WTA (shared
  textures); don't treat a miss as an error.
- A WTP is found in `<same stem>.dtt`; DLC copies may need `<member stem>.dtt`
  (`wp/wpd003.dat` → `wp/wp1003.dtt`). `pl/pl0800_us.dat`'s WTA matches no WTP.
- Header bounding boxes (model and per mesh) are centre + half-extents.

Format / animation gotchas (`docs/formats/mot.md`, `docs/anim.md`):
- MOT data offsets are relative to the **record's own start**, not the file or
  the record table. Constants (encoding 0) store the f32 in the offset field.
- Three MOT versions exist (`0x20120405`, `0x20111109`, `0x20110412`); the oldest
  has a 0x14-byte header without name. Encoding 8 keys are 5 bytes (BE u16 frame).
- `pghalf` is s1 e6 m9, bias 47 — not IEEE half.
- MOT bone ids are global ids → `Wmb::bone_by_id`; −1 = root motion. Motions for a
  character live in a different DAT than its mesh (pl0010 vs pl0100).
- Euler order X→Y→Z (`Rz·Ry·Rx`), local = `T·R·S`, animated translation replaces
  the bind offset; WMB4 bind pose has no rotation (inverse bind = −bind_world).
- `0x7xx` bones near hands/feet are motion-driven helpers, not toes/fingers; the
  `0x5xx` twist bones are not in any motion.
- Raiden is **several objects** (`docs/re/player.md`): `pl0100` is the prologue's
  standard body *without* hair / visor / sheath / proper face — those are `pl0101`,
  `pl0104`, `pl0103`, `pl0106`, linked to body bones; `pl1010` is the Custom Body used
  from R-01 on. Hair textures in `pl0100` are 16×16 placeholders replaced by the wig
  object `pl10f7`'s (same name with the wig prefix). A part bone without a link sits at
  the origin unless posed by the part's own `<name>_0000.mot`; the sheath `pl0103` is
  unskinned and needs its bone 1's frame, or it sticks out horizontally.
- `mgrr-tool` output piped into `Select-Object -First N` exits 255 (broken pipe), harmless.
- Windows Application Control occasionally blocks freshly built **release** test
  executables (os error 4551); run `cargo test` in the dev profile instead.
- Python lives at `%LOCALAPPDATA%\Programs\Python\Python312\python.exe` (no `py` launcher).
- A stray `%TEMP%\ghidra` folder shadows the Java `ghidra` package and pyghidra dies
  with `RecursionError`: run pyghidra scripts / `tools/ghidra-mcp/call.py` from the
  repo root or the scratch folder, never from `%TEMP%`.
- PowerShell: backticks inside **double-quoted** strings are escapes (`` `a `` = bell,
  `` `r `` = CR) — never put Rust/Markdown code spans in `"..."` replacement strings;
  `R` is an alias of `Invoke-History`; quoting JSON for native exes is mangled.
  Use the Edit tool (or a Python script file) for source edits.

Stage gotchas (`docs/stages.md`, `docs/formats/{bxm,scr,ly2}.md`):
- BXM is **big-endian** (unlike everything else on PC); `.gad` uses magic `XML\0`.
- A stage = common room `r<c>00` (sky, `.gad`, `cmn.wtb`) + the phase's `RoomNo`
  rooms from `ph<c>/p<c><nn>_sub.bxm`. R-00 is `sta`/`pa10` (not `st1`, which is R-01).
- SCR WMB offsets are absolute; entries and WMBs interleave. Rotations: SCR radians,
  LY2 packed signed 20-bit angles (2^20 = 360°). Both compose as T·Rz·Ry·Rx·S.
- LY2 object id = prefix + `%04x` of the LE u16 (`44 00` → `bm0044`).
- Objects borrow textures from sibling objects (`bm00bb` uses `bm00ba.wta`); search
  every loaded bank as a fallback.
- Sea/water is not in any `.scr`: it is effect model 0100 of the common room's `.eff` (`wtr` material); stage alpha cutouts come from the
  albedo's WTA alpha flags on `siv`/`sis` shaders.
- `{:x?}` on a `BTreeMap<_, usize>` prints the **counts** in hex too.

Effect gotchas (`docs/fx.md`, `docs/formats/{eff,est}.md`):
- `.eff`/`.eft` are DATs; EST and texture ids are **decimal** (`TEX` 0x31 → `049.wta`),
  effect model ids **hex** (`0100.dat`). Textures: own pack first, then `core/coreeff.dat`.
- Effect WTAs have no id table: entries are flipbook frames, addressed by index.
- Identify EST blocks by **slot** (table index), not tag: `MJCM` appears twice.
- `PART+0x08` is not the trail variant; the blue/red layer bits are at `PART+0x20`.
- MOVE polar velocity (flag 0x20000) uses angles in units of 1000° (const 17.4533 at
  `0x016DF430`, a double); without it, particles all fly along +X.
- Ghidra float constants used by x87 code are often **doubles** (`re/scripts/pefind.py f32`).
- Effect sizes are large (metres, HDR colours up to 8); smoke uses a separate mask
  texture for alpha (DXT1 colour frames).
- The fx pass samples the depth buffer: targets' depth has `TEXTURE_BINDING` and the
  main pass stores depth when effects are drawn.
- An EST is a record **hierarchy**: only group 0xFF records start with the effect; the
  rest are started by spawner objects (types 1 / 2 / 18). Starting every record (the old
  sim) plays every colour variant and child at once.
- Spawners can be gated by global effect flags that type-105 objects set while alive
  (`0x01B78874`, test `0x009D4800`): core 006 has four variants of which one plays.
- Effects draw in **gamma space** (the game blends on a gamma back buffer): textures are
  uploaded as raw UNORM, the pass blends on an `Rgba8Unorm` copy of the sRGB frame.
  Linear-space blending made additive glows far too bright and alpha smoke too dark.
- Flipbooks without the loop / hold bits (`TEX+0x20`) **kill** the object at the end;
  flipbook speed `TEX+0x1C` is frames × 0.01 per game frame.
- Many records have no lifetime and never fade (screen glows, ambient volumes): their
  owner ends them. Attach effects to an owner / motion, or they live forever (there is
  no safety clear any more, as in the exe). Game objects stop their effects through the
  effect controller: by EST id (`Effects::stop_id`, `0x00EAA5B0`, e.g. Raiden's Idle /
  Run enter stop the gear-up EST 8) or all of them (`stop_all`, `0x00EAA6E0`, the
  enemies' member controllers); a controller's death only detaches its objects.
- `esp07` ambient particles keep world positions wrapped into a box that follows the
  camera; drawing them in emitter space puts a smoke wall in front of the camera.
- Effect sound ids (`esp25`) are three shorts combined as `(s0*10000 + s1)*10000 + s2`,
  which is the Wwise event id; reading FWK u32 1 alone gives a wrong id.
- Effect models (types 11 / 12) pick a `Vfx<00|10|20|30>_<S/X>B..` shader from the name
  table at `0x018DAFB0` (resolved via `shadersetting.bxm`); `x87` `ROUND` in effect
  code runs in chop mode, so flipbook frames truncate.
- Effect areas overlap on purpose: R-00's areas 10 and 20 share one volume and are
  switched by phase scripts (`0x00D81E90`); playing every area the camera is in fogs
  RAY's fight. `fx::forced_areas` holds the known switches.
- Room `.sst` haze / glows are endless objects ended by their area
  (`EffectInstance::persistent`, `Effects::update_areas`).
- `_us` DATs share the base object's `.dtt` (`pl0800_us.dat` → `pl0800.dtt`).
- Raiden's sword: `pl/pl0102.dat` on pl0100 bone `0x700` (= `PartsNo` 1792 in seq
  AttackTracks), blade along +Z.

Sound gotchas (`docs/audio.md`, `docs/formats/{bnk,wem,wai}.md`):
- Wwise ids = FNV-1 32 of the **lowercase** name; names come from `Debug/sound/**/*.txt`
  (Shift-JIS) and `Debug/sound/Wwise_IDs.h` in data002.cpk.
- Sound objects live in one bank while their media can be in another: Raiden's swish
  sounds are in `pl0010.bnk`, the blade layer's wems in `pl/pl0102.dat`'s bank; his voice
  events in `pl/ple010_us.dat`. `mgrr-tool bnk-find` finds the bank of an event.
- Bank `Sound`: offset/size fields exist only when stream type ≠ 1. Prefetch (type 2)
  wems in a bank are truncated heads — play the `stream*.cpk` copy.
- RanSeq `mode` 0 = random, 1 = sequence in MGR:R's data (not the other way round).
- dB_96_3 attenuation curves store `linear gain − 1`, not dB.
- The Vorbis codebook library is read from the user's exe (598 packed books); nothing
  codebook-related is in the repo.
- `WwiseInfo.wai` is an event → max-radius table, not a stream index; the stream CPKs
  have ordinary TOCs (`sound/stream/<wem id>.wem`) and are not mounted in the VFS index.

Music gotchas (`docs/audio.md` "Music", `docs/formats/bnk.md`):
- Stage BGM banks are `BGM_<room>.bnk` in the stage's **common room** DAT
  (`sta/ra00.dat`), not the phase DAT (R-00's `BGM_pa10.bnk` is empty). The game
  posts `bgm_pstart_p%03x_%s` = phase number in hex + `_` + `SubPhase` name
  (`bgm_pstart_pa10_start`).
- Prefetch music sources (stream type 2) keep a head under the source id in the
  bank; the full file is the stream entry named by `file_id`, not `source_id`.
- Byte-exact consumption is not proof: a field order error in the music switch
  still consumed exactly. Sanity-check values (`music_hierarchy_consistent`).
- Segments that don't override their meter inherit the parent's: R-00's Main
  segments store 120 bpm but play at the switch's 115 bpm.
- A Play on a music object must resolve when posted (not at the next block), or
  the event's trailing SetSwitch (Intro → Main) is lost.
- Layers are custom states (type 1, Volume −96 dB); transitions come from
  `Init.bnk`'s `STMG` (Low → High 1 s, High → Low 5 s). Interpolate linear gain.
- Decoded music is big (165 s stereo ≈ 63 MB as f32): `preload_music` decodes a
  start event's media up front so the realtime callback does not stall.

Screen / HUD gotchas (`docs/screen.md`):
- R-00's boss gauge is **`hud_white0023`** (`cEnemyEnergyGaugePrologue`), not `hud0022`: bosses feed
  the prologue class when `0x01BEA090` bit 31 is set. Its bar is hit points / maximum (no 0.009).
- `esp20`'s `FWK` byte 4 = 1 (the common case: core 333's explosion) is the **axis** shake (eye /
  target offsets from the `PSSA` / `RTSA` sines), not the triangle shake.
- Screen-space (bone -3) records of core 000 / 002 give **width × height**; a flare's children
  give width × aspect. Type 13 (the Blade Mode hexagons) repeats its texture.
- The combat manual's texts are in the **phase's ckmsg bank** (not a UI MCD); `TutorialSet.tsd`
  in `core/coreui.dat` is empty, the DLC UI packs carry the table. `TutorialStart` (pa10: id 0)
  comes from `pa10.trg` at 2.08 s.
- Black-gauge batteries show value / max every frame: no slide (Zandatsu refills at once).
- `MGRR_NO_SCREEN_FX=1` removes the Blade Mode / slow overlays (A/B), `MGRR_FX_LOG=1` logs shakes.

UI gotchas (`docs/ui.md`, `docs/formats/{uid,mcd,usm}.md`):
- `ui/ui_<name>_us.dat` is the English copy; the plain `ui_<name>.dat` of a localized
  package is Japanese. Same for `ckmsg/ckmsg_<phase>_us.dat`. The exe names packages by
  index into the table at `0x018B3A30` (1 core, 2 hud, 3 hud_black, 9 title, ...).
- Layout member ids are **hex** (`hud_black0022.uid` = layout 0x22, `"%s%04x.uid"`), but
  `mgrr-tool uid` prints node ids in **decimal** (state lists too).
- MCD `0x8001 f`: the argument is a **font id**, and the space is that font's width (not
  a pixel count, not a kerning value). Glyph codes 0x4000+ index MessCommon
  (`core/coreui.dat`), not the file's own glyph table.
- UID colours are RGBA floats with **straight** alpha that multiply down the tree.
- Extension 501 (`cUIEx0501`, 61k nodes) is the glitch-strip effect, not a glow. Drawing
  it as a blurred/added copy looks wrong. It is rows with random x jitter plus, drawn by
  `uicustomobjshader`, the **scanline grid** (`core/coreui.dtt` `grid_tex_01`, id
  `0x17BA07CF`, 8x8, point/repeat, tiled per screen pixel: `g_GridScale` c71 = target
  size / 8) and a red-channel offset. Without the grid the HUD looks flat and washed out.
  Extension data (`UidNode::extension_data`): rows − 1, interval, chance %, grid off, red
  offset, ?, small / large amplitude (`strip.rs`).
- `hud0022` is the **boss** gauge (`cEnemyEnergyGauge`). Raiden's is `hud_black0022`
  (`cDryCellGauge2`) from R-01 on; the prologue (R-00, player category 1) uses
  `hud_white0022` (`cEnergyGaugeWhiteRaiden`, no Blade Mode meter).
- Message draw data byte 0x34 = channels 16–18 drive letter spacing / line spacing (the
  static value is often the *end* value, e.g. 800); 0x35 = the id is an event id, else a
  sequence number; the u32 at **+0x24** = paragraph variant (non-zero picks that paragraph:
  the white gauge's "RAIDEN" is variant 1, font 8). Message id 0 = text set by code.
- A text effect's second u32 is its **blend** (0 alpha, 1 additive, 2 subtract), not a
  kind. A subtract outline drawn in its own colour tints text green: we use the complement.
- Layout node ids → instance index through the table at layout `+0x86 + 2·id`; runtime
  node fields: pos.x `+0x360`, scale.x `+0x370`, visible `+0x3B0` (for reading gauge code).
- HUD numbers are two strings (integer right-aligned against the decimal ".7%"): the
  integer's x = decimal x − (decimal width + letter spacing), or the two overlap / gap.
- Layouts borrow atlases across packages (`hud_black` uses `hud`'s `hud_parts_*`): look an
  atlas id up in the own package's UVD first, then in every loaded one.
- Code plays states on **individual nodes** (`0x00CE4CE0`), not on everything a state
  lists. Playing a title-menu state on the whole layout fades every entry.
- The title logo is a movie (`movie_ui/Title_Alpha.usm`), not a texture. Its alpha stream
  is limited range (16–235).
- The UI pass draws into a non-sRGB view of the sRGB target. Every surface or capture
  texture it draws to needs `view_formats: [format.remove_srgb_suffix()]`.
- UI text "effects" are not outlines: they are the two glyph **passes** of `cMsgPrimWork`
  (mode 3 = skipped, so a block printed `false` before is still drawn); the font texture has
  the thin fill in alpha and a thick blurred copy in RGB, the mode picks one. The shadow
  offset (`tail`) is an f32 pair, not u32s.
- Menu entries and system messages are found by **label**: `TITEL_SEL_xx` (messtitle),
  `CORE_SYS_MES_xx` (messcore, index table `0x0188EC60` skips 36..41 and 59..60),
  `PAUSE_MSG_xx` (messpause); event = `crc32(lowercase label) & 0x7FFFFFFF`
  (`mgrr_formats::mcd::label_hash`).
- `pause0000` is the cutscene pause (SKIP / CONTINUE); the in-game pause menu is `pause0002`.
  `hud0018` is the redout (`cDamageDisp`, `0x00D226C0`), not a body-line mark (`hud0008`).
- Pausing freezes `GameClock::tick` but not `total`: captures count frames by `total`;
  anything timed in a paused menu must step itself (the menus step 1/60 per call).
- The port's save lives in `%APPDATA%\MGRR-rs\save` (or `MGRR_SAVE_DIR`); captures use an
  in-memory save unless `MGRR_SAVE_DIR` is set, so the user's progress never leaks into them.

Rendering gotchas (`docs/render.md`):
- WMB4 data is right-handed, Y up, characters face +Z (left arm at +X); front faces are
  **clockwise** — use `FrontFace::Cw`. No mirroring needed.
- Draw only batch-data group 0 by default: pl0100's group 3 is alternate geometry (the
  cyborg skull under the face) that pokes through the skin.
- Hide `*_dam1`/`*_dam2`/`danmen*`/`*blood*` meshes for the default undamaged look.
- Albedo alpha on characters is a specular mask, not opacity. Flag `t` in a shader name
  means specular-power map, not alpha test.
- Material `parameters` are the pixel-shader constants from **c40** on (c41 = specularParam).
- WMB texture slot numbers are semantic ids, not D3D9 sampler registers.
- Skinned draws pass `1 + bone-set palette offset` as `first_instance`; the shader
  uses `instance_index` to find the palette (0 = unskinned). Keep instance count 1.

---

## 6. Reverse-engineering workflow (Ghidra + MCP)

- Ghidra project: `re/ghidra/MGRR.gpr`, program `mgrr.exe` (image base `0x00400000`).
  Auto-analysis has been run headless.
- **MCP**: `.mcp.json` registers `pyghidra-mcp` (headless; opens the project directly)
  so Claude Code sessions started in this folder get decompile / xref / symbol tools.
  For interactive use, GhidraMCP's GUI plugin + `bridge_mcp_ghidra.py` also works when
  Ghidra is open with the plugin enabled.
- Without MCP, use `pyghidra` scripts in `re/scripts/` (ignored) to dump a function.
- **Token-saving scripts** (`docs/re/workflow.md`, `tools/re/`): batch decompiles with
  constants inlined (`K:` + `gd.py`), the x87 tracer, `tsv.py` for the function table,
  `check.sh` for merge / build / test. Use them instead of reading raw dumps.

Process per feature:
1. Find the entry point: string xrefs (file names like `"pl0100"`, `".wmb"`, debug
   strings), RTTI class names (`.?AV...@@`), or D3D9 calls.
2. Rename the function in Ghidra, record it in `docs/re/functions.md`
   (`address | name | subsystem | status | notes`).
3. Describe structs in `docs/re/structs.md` (field offsets, types, meaning).
4. Implement in Rust; tag the item with the original address:
   ```rust
   /// Original: `0x00A1B2C0` (cModel::BuildMeshes). Builds GPU batches from WMB4 meshes.
   ```
5. Verify against the retail game where possible (same output for the same file, same
   numbers in a debugger) and write a test that uses the real asset when the install
   is present (`#[ignore]` tests that need game data; run with `--ignored`).

---

## 7. Subsystem queue (one agent at a time, top to bottom)

Status: ✅ done · 🔨 in progress · ⏳ queued

| # | Subsystem | Status | Exit criteria |
|---|---|---|---|
| 0 | Tooling, Ghidra analysis, VFS (CPK/UTF/CRILAYLA/DAT) | ✅ | `mgrr-tool stats` lists every file in the install |
| 1 | **Models**: WMB4 + WTA/WTP textures | ✅ | Raiden (`pl0100`) loads with all meshes, bones, materials, textures |
| 2 | **Rendering**: wgpu renderer + viewer, screenshot/record harness | ✅ | Viewer renders Raiden textured; `progress/` gets PNG + MP4 |
| 3 | **Animation**: MOT, skeleton, skinning | ✅ | Raiden idle/run animations play skinned |
| 4 | **Stages**: map pieces (`bm`/`ba`/`st*`), layout | ✅ | A stage loads and renders around Raiden |
| 5 | **Particles / effects** (`.eff`, `.est`) | ✅ | Sword trail + spark effects render |
| 6 | **Sounds**: Wwise banks, wem decode, SFX playback | ✅ | Footsteps / sword SFX play |
| 7 | **Music**: stream CPKs, interactive BGM layers | ✅ | Stage BGM plays with Wwise state switches |
| 8 | **UI**: fonts, HUD, menus (`ui/`) | ✅ | Title screen + HUD render |
| 9 | **Bevy port**: `mgrr-game` Bevy app (ECS, window, input, VFS asset loading; stage, Raiden, fx, UI, audio wired in) | ✅ | `mgrr-game` boots title → pa10 with HUD, BGM and SFX, at parity with the viewer |
| 10 | **Shaders**: the game's D3D9 SM3 bytecode (`shader*.dat`) translated to WGSL at load time, D3D9 constant/sampler/render-state emulation | ✅ | Raiden + pa10 drawn by the game's own shaders (hair, specular, light maps, post FX match) |
| 10b | **Prologue look + HUD fix**: R-00 Raiden in the standard body (costume 14: pl0100 + hair / visor / sheath / face parts, pl0102 blade), white prologue gauge, HUD drawn with the game's translated UI shaders, strips and scanline grid | ✅ | prologue Raiden and both gauges match gameplay footage |
| 10c | **Rendering 1:1** (R-00, decompile-first): the light manager (areas, Work blend, categories, ranked point / effect lights, fog table), `ShaderSign.dat` switches, filter00 driving, directional shadow maps with the game's caster / Z-map / receiver shaders, effect models (11 / 12 / 32) with the `Vfx*` settings | 🔨 part 1 ✅ | coverage 32 / 54 rows translated (`docs/re/functions.md`, `docs/re/lights.md`, `docs/re/shadows.md`); next: glare / `kido` / DOF (`0x00EBBFD0`), material blend / alpha-test states, water with scene depth, shells (60) |
| 11 | **Player**: input, Raiden controller (walk/run/**ninja run**/jump/attacks/parry/weapons), game camera, Havok `.hkx` collision | ✅ | Raiden playable on pa10 with the game's controls and camera (`docs/player.md`) |
| 11b | **Player follow-ups** (🔨 logic 1:1 pass: combos, parry / perfect parry, hit stop, air velocity, `Camera::StateNormal`, part 2: the jump's rise, the damage handler and reactions, QuickTurn, directional / skill attacks translated — `docs/re/functions.md`): ~~the exe's attack / combo table~~, Turn state, parkour beyond low / middle vaults (high obstacles, wall run, slide, dive roll, cliff jumps, `TwoStageJump`), ~~camera angle / distance code~~, the other `Camera::State*` classes (`StateLockOn` located: `0x00DD1CF0`), wall steering `0x00DCC900`, `VibTrack`, `hkpCharacterProxy` parameters (slope, step), ~~the jump's rise~~, ~~Raiden's damage handler `0x00C04430`~~ (reactions `0xD1`..`0xD4` as rules + data, driving them needs the hit flag words), ~~light hold / directional / dash attacks~~ (their later states left), sub-weapons, ~~the Blade Mode cut plane `0x00BD43F0`~~ (part 3: the plane effect's frame; the sword's cutter and the aim stick `0x00BD5F40` left), the camera's override slots / state blend / sway translated but not driven, `StateLockOn` and wall steering left | 🔨 | movement and combo timing match footage frame for frame |
| 12 | **Blade Mode**: free-angle cuts (real-time mesh slicing + cut surfaces), time slow, energy, objects cut and falling | ✅ | Objects cut like the game (`docs/blademode.md`); enemies / Zandatsu → 13 |
| 12b | **Blade Mode follow-ups**: the exe's enemy cut rules (13 slices whole CPU-skinned bodies), `ZangekiMove` / `Hold` / `Chance` / `HugeCut` / `Intercept` states, Ripper Mode, blade-plane disc effect + ZanDisp, slow-motion for effects / sounds / world objects, exact cut planes from the slash motions, `param.bxm` flags (`CutFixed` …), cut-face effects + debris (`ModelCutCtrl_callCutFaceEffect`, `DebrisExplodeParameter`), `.sop`, energy refill, the exe's piece limits / separation, Havok-like piece physics tuning | ⏳ | cuts, pieces and effects match footage frame for frame |
| 13 | **Enemies / AI**: `em*` behaviours, damage, hit reactions, parry, Zandatsu targets | ✅ | R-00's opening blade soldiers (`em0142`, `Em0010`) fight Raiden from the exe's action machine; parry / perfect parry, damage both ways (HUD life), Blade Mode cuts through them, spine + Zandatsu (`docs/enemies.md`, `docs/combat.md`) |
| 13b | **Enemies part 2**: rifle / RPG soldiers, the Gekko (`em0030`), limb / leg cuts, hit effects + hit-stop, lock-on camera + marker, battle HUD (斬 / 奪 / button prompt), Zandatsu camera, waves, difficulties | ✅ | rifle bursts + RPG rockets (deflected in a ninja run, explosions), the Gekko's walk / kicks / stomp / combo / jump slam / leg cuts / legless states / Zandatsu, soldiers' arms / legs / head cut off, `CameraFactorEnemy` lock-on, `hud0523` marker, `hud0001` / `hud0060` / `hud0530` (`docs/enemies.md`, `docs/combat.md`) |
| 13c | **Enemy follow-ups** (🔨 logic 1:1 pass: ~~the caution manager's update~~, ~~exact perfect-parry window, hit-stop lengths~~, ~~group messages~~, ~~the Zandatsu's short / jump choice and reach~~ translated; part 3: ~~sight sharing~~, ~~the bullet objects' rifle round / rocket / RAY pods~~, the search-point stack without its reader): the caution manager's noise, level drops (the stack's reader), search, return, notice run-to; ~~the gun aim layers (`+0x1590`)~~ (branch `enemy-aim`); the gun thinks' cover / side walks; the other `BehaviorBulletBase` kinds; knock-down / launch from Raiden's strong attacks; the exe's cut permission + `CutInfo` regions + `.sop` (`BehaviorDebrisEmActor`); the Zandatsu's own prompt request and camera state, `et0501` motions; the effect PART types enemy ESTs use (electrolyte / blood sprays); the lock-on camera / marker updates (`LockOnHeightBase`, look-up / look-down limits); Raiden's knock-downs; `em0140` / `em0220`; UI stencil masks; triggers / `GenerateType` waves (with 15) | 🔨 | every R-00 enemy behaves as in footage |
| 14 | **Bosses part 1: Metal Gear RAY** (R-00) | ✅ | RAY fight playable start to finish: `Em0200` action machine (roar, walk, hops, leap, charge, stomps, arm / blade slams, tail, jump, head laser + laser 2, shoulder / arm missiles, barrage, reactions), part pools, weak state, blade slam parried into the full QTE (struggle / throw / lift mash, run up the arm, arm cut), the roof body `Em020a` (missiles, laser, the stream), the missile run, the last paired event, the free cut in Blade Mode (RAY in halves), `hud0022` gauge "MG RAY <MOD.>", BGM beats with the vocal layer, cutscenes stubbed as fades (`docs/bosses.md`) |
| 14b | **RAY follow-ups** (🔨 roof run pass, branch `ray-roof-run`: ~~the run's trigger and missiles~~ (hit points < 11, actions 0xE / 0xF, bullet kind 4 with the landed-on stop), ~~the left-arm QTE (`9050`..`9083`)~~ from `pa15`'s `btl_ray02_2_start` script — `docs/re/functions.md` roof 4 / 20, 11 partial): ~~the `em0205` left hand~~ and Raiden's Blade Mode window in that QTE; the tower after it (`0x0054A690`, Raiden's fall `908a`, actions 0x10..0x14); ~~the severed arm object `em0201`~~ (its body chains left); the stream's `NEWTOWER` paths (`0x00551D10`, 5-frame interval, real speed); roof cycle entries ~~6 / 7 / 8 / 9~~ (side steps `0x00555980`, pod salvos `0x00556010`, arm shots `0x00557130`; ~~the side steps' eases, the salvo's stagger stop~~; the lane-y ease, the salvo's steps 4 / 5 (no caller) and the stream hand-over left) and the move's descent; ~~the scripted end (`90A4` / `90AC`) instead of the free cut~~; posture-layer + stomp-layer blending, head IK, ~~the leap curve `0x00AFB2B0`~~; the 18 m proxy's collision filter; the `0xBA` laser bullets' drawing; the event cameras and cutscenes (`btl_ray_ev`, with 16); Raiden's face motions (`Pl0106`); ~~fx known gaps: lens flares~~ (drawn since 14fx) | ⏳ | the RAY fight matches footage beat for beat |
| 14f | **Feedback fix pass** (owner items 1–5): Blade Mode weak-point markers (`hud0025`) and the exe's Zandatsu rule (soldier stun `0xA0005`.., datsu target bone + 0.1 m test, the `et0501` gut posed by its motions on the cut half, in the left hand; Gekko, RAY markers); no Gekko in R-00 below Very Hard; ninja run gears / mirrored units / lean blend / foot-phase stops / release grace; Raiden's footstep, landing, gear-up and slide effects (`EffectAttr` calls); Blade Mode with energy (slow, tone, slow sounds) vs without (the prologue), 斬 only on chance slows; the Custom Body's sheath texture | ✅ | each item from the exe (`docs/combat.md`, `docs/player.md`, `docs/enemies.md`, `docs/blademode.md`) |
| 14fx | **Effects accuracy**: the EST record hierarchy (groups, sub-ids, start delays, spawners `esp01` / `esp02`, flares `esp18`, global effect flags `esp105`), the blend table per record in a gamma-space fx pass, flipbook rules, soft particles, camera near / far / pitch fades, bone / screen / camera attachment, trail particles, GPU multi bursts, lights, ambient volumes (`esp07`), room effect areas + `.sst` (R-00's fires and smoke), `EffectTrack` release, RAY's missiles / QTE / parry effects | ✅ | RAY's fight without wrong swirls / washes, its parry / QTE flares drawn; R-00's fires, smoke columns, embers and haze placed from the exe's area data; 22 / 50 PART types (71 % of records) simulated (`docs/fx.md`) |
| 14fx-b | **Effects follow-ups**: ~~effect models (11 / 12 / 60), bouncing debris (32), effect sound ids (25), strips 5 / 34, tiles 13, trails 3 / 24, global value 114, per-particle projection 19~~ (translated in part 2, `docs/fx.md`; models handed to the renderer as `ModelDraw` with the resolved `Vfx*` shader); left: the model renderer drawing `Effects.models`, distortion / shimmer, types 6 / 21 / 29 / 31 / 36 / 44 / 47 / 50, game objects calling `fade_owner` so the 10 s cleanup can go | ⏳ | every effect type of R-00 and RAY drawn |
| 14s | **Screen and HUD effects**: Blade Mode / slow screens (core EST 0 / 1 / 2: hex frame, vignette, starburst, esp09 blur), esp20 camera shake (triangle + axis shakes), esp09 zoom blur (translated `espshaderscreenblur`), low-life redout (`hud0005` / `hud0018`, <30 % / <10 %, redout SE + BGM), RAY's prologue gauge `hud_white0023`, white gauge boot-up timing, instant battery display + full flash + battery SEs, combat manual (`hud0004`, `TutorialSet.tsd`, button icons), UI channel noise | ✅ | each from the exe (`docs/screen.md`); follow-ups: white-gauge colours vs footage (render-list order / grid opacity), `cBodyLine` boot lines, esp09 `g_Blur`, `cDepressionScreenDisp`, checkpoint / ALERT / radar / combo-log HUDs, extensions 2 / 502 / 1000 / 1010 |
| 14c | **Bosses part 2**: Sam (R-00's end), then Blade Wolf, Mistral, Monsoon, Sundowner, Metal Gear EXCELSUS, Armstrong (+ DLC bosses) | 🔨 Sam part 1 (branch `sam`: `Em0020` with the R-00 rules, picker, attacks, reactions, counters, the finish, `pa50`'s three fights; `docs/re/functions.md` 17 / 34 translated, 15 partial, 2 not started; paired events / grabs / dodges left) | each boss fight playable start to finish |
| 14r | **Radio dialogue**: codec sequences (`.rad`), the phase triggers that start them (`.trg` / `.tgs`), voice + subtitle + the `hud0016` face window with the 3D speaker, bus ducking | ✅ | R-00's radio calls play from the game's own triggers (pa10's Boris calls incl. the limo call with his face, RAY's hints from RAY's flags, pa70's train calls) with the music ducked (`docs/radio.md`) |
| 14r-b | **Radio follow-ups**: the codec call menu (`cCodecMenu`, `Codec_<n>st.rad`, forced codec windows), subtitle paging, the face shader / blinks / point light, starters of `pa10_ENM_1` / `pa15_008` / Sam's taunts, RAY's battery flag 0x2E and roof flag 0x33, the mission-flow actions (with 15) | ⏳ | every radio call of the game plays as in footage |
| 15 | **All stages + mission flow**: R-00 … R-07, phases, triggers, checkpoints, codec calls, results screens | ⏳ | every chapter playable in order |
| 16 | **Movies**: USM decoder in pure Rust (`mgrr-movie`: MPEG-1 with Sofdec's 11-bit DC, ADX 5.1 + voice), the scene event table and request / task (`0x016A3030`, `0x00C1D5B0`, `0x00C30000`), `AppState::Movie` (letterbox, audio via mgrr-audio, skip / pause, event subtitles `ui/ev%04x_us.dat`), triggers `SceneMovie` / `MoviePlay`, title logo without ffmpeg | ✅ | NEW GAME → ev0000 → pa10, R-00's movies between sub-phases; 54/54 USMs decode (`docs/movies.md`) |
| 16b | **In-engine cutscenes** (`.evn`), decompile-first: the event work's frame `0x00E80A30` and its executors translated (fire range + `LaunchSkipAct`, Move `0x00E80030` with `PosAct` 1–6 / interpolation / scale / motions by `Flag` / speed / release / hide, Raiden's face motions `pl0106`, camera arcs + hand / roll jiggle + roll + `CommonFlag` game camera, Effect slots / Sst, Graphic rate ease → event GAD filter + screen fade, Se / Bgm, Control playable / codec, Vib envelopes), `cEventPauseMenu` logic + skip; R-00's events from the triggers (pa10 gate playable, cf01, waterway, roof ev0100, RAY's end with its motion camera fixed); left for R-00: the event GAD's lights / fog in the materials, listener presets, the pause menu's UI, motion flag `0x8000000`, the motion key's parent-tilt roll (`docs/cutscenes.md`, `docs/re/functions.md` 46 / 71 translated, 20 partial, 5 not started) | 🔨 | every event plays as the exe interprets it |
| 17 | **Front-end + saves**: menus, customisation, shop, saves, difficulty, VR missions, DLC (Sam, Blade Wolf) | 🔨 part 1 ✅ | part 1 (decompiled 1:1, `docs/ui.md`, `docs/re/functions.md`): `cTitleMenu` levels from the save (CONTINUE / STORY → NEW GAME → difficulty, EXIT) with the system message window (Exit / New Game reset / Easy Assist / Play Tutorial), pause menu, game-over menu (world frozen), the port's save file + checkpoints at `isRestartPoint` sub-phases + CONTINUE, CHECKPOINT HUD, the UI text passes (cream white-gauge text), white-gauge body lines, black-gauge electricity. Follow-ups: OPTIONS (key config, audio, display, subtitles: `cOptionMenu` `0x009BF9E0`), CHAPTER / VR / COLLECTION / CUSTOMIZE / CUTSCENES / CODECS screens, HELP, ~~combat log (`hud0039`)~~ (branch `r00-enemies`), battle results (`hud0040`), ALERT counter (`hud0051`), results screens (`ui_result`), the frame-sampling backdrop `cUIEx1000`, the UI render-list order, the combat manual's box opacity, mouse menus |

Scope (owner, 2026-10-04): the whole Steam game as a working Rust port on **Bevy** —
every stage, enemy, boss, ninja run, Blade Mode, cutscenes — with the game's own
shaders translated rather than imitated. The standalone `mgrr-viewer` stays as a dev
tool; new gameplay code goes into the Bevy app.

Each agent's handoff checklist:
- [ ] Code builds, `cargo test --workspace` passes, clippy clean on new code.
- [ ] `docs/formats/*` / `docs/re/*` updated with what was learned.
- [ ] This file: §3 table, §7 status, §10 log entry, any new gotchas.
- [ ] Commit on `main` with a descriptive message (local repo; nothing pushed publicly).
- [ ] Progress capture into `progress/` (§8) for main merges.

---

## 8. Progress capture

After each main merge (end of a subsystem, or a visible milestone):
- `progress/YYYY-MM-DD_NN_<subsystem>.png` — screenshot from the viewer/game
  (`mgrr-viewer --screenshot <path>` once the viewer exists).
- `progress/YYYY-MM-DD_NN_<subsystem>.mp4` — 10–20 s recording. The viewer writes
  frames to a temp folder and encodes with
  `ffmpeg -framerate 60 -i frame_%05d.png -c:v libx264 -pix_fmt yuv420p out.mp4`.
- Look at the screenshot yourself (Read tool) to check it shows what you expect before
  calling the milestone done.

Exact commands (from the repo root, release build; Raiden front 3/4 + 10 s turntable):
```powershell
cargo build --release -p mgrr-viewer
.\target\release\mgrr-viewer.exe pl/pl0100.dat --screenshot progress\2026-10-03_01_models-rendering.png
.\target\release\mgrr-viewer.exe pl/pl0100.dat --record progress\2026-10-03_01_models-rendering.mp4 --seconds 10
.\target\release\mgrr-viewer.exe wp/wp1000.dat --screenshot progress\2026-10-03_01_extra.png --yaw 60 --pitch 20
# Animation milestone: idle 4 s, cross-fade into the ninja-run loop; 60 deg orbit
.\target\release\mgrr-viewer.exe pl/pl0100.dat --anim pl0010_0000,pl0010_0021 --anim-dat pl/pl0010.dat --anim-seconds 4 --anim-time 4.45 --yaw 60 --screenshot progress\2026-10-03_02_animation.png
.\target\release\mgrr-viewer.exe pl/pl0100.dat --anim pl0010_0000,pl0010_0021 --anim-dat pl/pl0010.dat --anim-seconds 4 --yaw 20 --record progress\2026-10-03_02_animation.mp4 --seconds 10
# Stages milestone: R-00 (pa10), over-the-shoulder still + 15 s default fly-through
.\target\release\mgrr-viewer.exe --stage pa10 --screenshot progress\2026-10-03_03_stages.png --camera-path "0:-1.6,2.0,-3.5:0,1.4,8" --anim-time 1.0
.\target\release\mgrr-viewer.exe --stage pa10 --record progress\2026-10-03_03_stages.mp4 --seconds 15
# Particles milestone: attack chain with sword trail, sea, explosions (core:333)
$anim="pl0010_0000:0.8,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2123:1.6,pl0010_2124:1.85"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --camera-path "0:-2.2,3.6,-6.5:5,0.2,22" --fx "core:333@3,0,8@2@4@0.6" --screenshot progress\2026-10-03_04_particles.png --anim-time 6.08
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@2@4@0.6" --record progress\2026-10-03_04_particles.mp4 --seconds 13 --camera-path "0:2.6,1.6,3.0:0,1.1,0.5;3.5:-2.8,1.9,2.6:0,1.1,0.5;6:-1.6,3.4,-5.2:5,0.2,22;9:-0.6,4.0,-4.8:5,0.2,22;13:-2.0,2.8,-3.8:3,0.6,14"
# Sounds milestone: run in place, attack chain, two explosions; mp4 has an AAC track
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;7:-1.6,3.4,-5.2:3,0.4,10;10:-0.6,4.0,-4.8:3,0.4,10;14:-2.0,2.8,-3.8:2,0.6,8"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@6@4@0.6" --record progress\2026-10-03_05_sounds.mp4 --seconds 14 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@6@4@0.6" --screenshot progress\2026-10-03_05_sounds.png --camera-path $path --anim-time 6.6
# Music milestone: pa10 stage BGM (Intro -> Main/Low), enemy in combat at 8 s -> SB director posts
# bgm_pa10_statusSB_battle -> High layer; Blade Mode layer 14.5-17.5 s; PNG = frame + soundtrack spectrum
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85,pl0010_0000:2.0,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;8:-1.6,3.4,-5.2:3,0.4,10;11:-0.6,4.0,-4.8:3,0.4,10;14:-2.0,2.8,-3.8:2,0.6,8;17:3.0,2.2,-3.0:0,1.0,3;20:4,6,9:0,1,0"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --enemy-at 8:12:combat --music-state-at 14.5:bgm_Zangeki_Enter --music-state-at 17.5:bgm_Zangeki_Exit --record progress\2026-10-03_06_music.mp4 --seconds 20 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --no-sound --screenshot re\shots\music_frame.png --camera-path $path --anim-time 8.6
ffmpeg -i progress\2026-10-03_06_music.mp4 -lavfi "showspectrumpic=s=1600x300:legend=0:scale=log:fscale=log:color=intensity" re\shots\music_spec.png
# then vstack the frame (scaled to 1600x900) over the spectrum with drawbox/drawtext markers
# UI milestone: 8 s title (logo movie, PRESS ANY KEY, key press at 6 s, menu, fade) -> pa10 with
# the HUD (demo values: hit at 3.5 s, energy charge, cell gained at 5 s) and two radio subtitles
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;7:-1.6,3.4,-5.2:3,0.4,10"
.\target\release\mgrr-viewer.exe --title --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --title-seconds 8 --press-at 6.0 --record progress\2026-10-03_07_ui.mp4 --seconds 15 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-03_07_ui.png --camera-path $path --anim-time 4.6
.\target\release\mgrr-viewer.exe --title --press-at -1 --screenshot progress\2026-10-03_07_ui_title.png --anim-time 6.5
# Bevy port milestone: the same scenes from the Bevy game (`mgrr`); the title is confirmed at
# 7.4 s (decide animation + sound), then pa10. Same $anim / $path as the UI milestone.
cargo build --release -p mgrr-game
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-04_08_bevy.png --camera-path $path --anim-time 4.6
.\target\release\mgrr.exe --title --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --title-seconds 8 --press-at 6.0 --record progress\2026-10-04_08_bevy.mp4 --seconds 15 --camera-path $path
# parity: ffmpeg -i a.png -i b.png -lavfi "[0]format=rgb24[a];[1]format=rgb24[b];[a][b]psnr" -f null -
# Shaders milestone: the Bevy-port frame with the game's translated shaders (+ --standin-shaders for
# the comparison, hstacked with ffmpeg drawtext labels), then 15 s of pa10 with an explosion
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-04_09_shaders.png --camera-path $path --anim-time 4.6
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;8:-1.6,3.4,-5.2:3,0.4,10;11:-0.6,4.0,-4.8:3,0.4,10;13:0.6,1.8,-2.2:0,1.3,0;15:2.6,1.7,2.2:0,1.2,0"
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --record progress\2026-10-04_09_shaders.mp4 --seconds 15 --camera-path $path
# Prologue look + HUD (10b): standard-body Raiden, white gauge with a hit; $anim as the UI milestone
.\target\release\mgrr.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --no-sound --screenshot progress\2026-10-04_10_prologue.png --camera-path "0:1.5,1.75,2.3:-0.1,1.35,0" --anim-time 0.75 --hud-at "0:life=1" --hud-at "0.2:life=0.74" --subtitle-at "0.1:5:2.6"
.\target\release\mgrr.exe --title --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --hud-at "0:life=1" --hud-at "1.4:life=0.78" --hud-at "3.0:life=0.52" --hud-at "5.2:life=0.92" --title-seconds 8 --press-at 6.0 --record progress\2026-10-04_10_prologue.mp4 --seconds 15 --camera-path "0:1.5,1.75,2.3:-0.1,1.35,0;2.5:2.6,1.6,3.0:0,1.1,0.5;4.5:-2.8,1.9,2.6:0,1.1,0.5;7:-2.4,2.4,-3.0:0.5,0.9,3"
# black gauge sample for the HUD comparison (crops of before / after / black stacked with ffmpeg):
.\target\release\mgrr.exe --stage pa10 --hud-style black --anim $anim --anim-dat pl/pl0010.dat --no-sound --screenshot re\p10b\g_black.png --camera-path "0:0.5,1.2,2.0:0,1.4,-6" --anim-time 6.0 --hud-at "0:life=0.937,energy=1,cells=0,bp=23459"
# Player (11): play mode from an input script (run, ninja run + vaults over two cars, jump,
# light / strong chains, camera turns); PNG = 2x2 sheet of four screenshots (xstack)
$in="crates\mgrr-game\examples\pa10_player.input"
.\target\release\mgrr.exe --stage pa10 --input-script $in --record progress\2026-10-04_11_player.mp4 --seconds 20
foreach ($t in "3.65","5.12","9.95","11.45") { .\target\release\mgrr.exe --stage pa10 --input-script $in --no-sound --screenshot "re\p11\shots\shot_$t.png" --anim-time $t }
ffmpeg -i re\p11\shots\shot_3.65.png -i re\p11\shots\shot_5.12.png -i re\p11\shots\shot_9.95.png -i re\p11\shots\shot_11.45.png -filter_complex "[0]scale=960:540[a];[1]scale=960:540[b];[2]scale=960:540[c];[3]scale=960:540[d];[a][b][c][d]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0" progress\2026-10-04_11_player.png
# Blade Mode (12): palm + car cut in Blade Mode, pieces falling, light attacks through them;
# white prologue gauge, fuel-cell rules so the slow shows (the real prologue has none);
# PNG = 2x2 of mp4 frames; extra labelled clip with the black HUD for the energy drain
$in="crates\mgrr-game\examples\pa10_blade.input"; $m="progress\2026-10-04_12_blademode.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script $in --blade-rules cells --fuel-cells 8 --record $m --seconds 20
ffmpeg -ss 3.4 -i $m -ss 11.3 -i $m -ss 13.5 -i $m -ss 16.5 -i $m -filter_complex "[0:v]scale=960:540[a];[1:v]scale=960:540[b];[2:v]scale=960:540[c];[3:v]scale=960:540[d];[a][b][c][d]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0[v]" -map "[v]" -frames:v 1 progress\2026-10-04_12_blademode.png
.\target\release\mgrr.exe --stage pa10 --input-script $in --blade-rules cells --fuel-cells 5 --hud-style black --record re\p12\black_full.mp4 --seconds 14.5
ffmpeg -ss 7.5 -i re\p12\black_full.mp4 -t 7.0 -vf "drawtext=fontfile='C\:/Windows/Fonts/arial.ttf':text='--hud-style black (later-chapter HUD, not the prologue gauge)\: Blade Mode energy drain, FC LOW -> EMPTY':x=(w-text_w)/2:y=h-60:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.6:boxborderw=8" -c:v libx264 -crf 18 -pix_fmt yuv420p -c:a aac -b:a 192k progress\2026-10-04_12_blademode_hud_black.mp4
# Enemies (13): pa10's three blade soldiers: spotted -> battle BGM, perfect parry, Blade Mode cut,
# spine + Zandatsu, light chains, one hit taken, a second perfect parry, both killed; PNG = 3x2 frames
$in="crates\mgrr-game\examples\pa10_enemies.input"; $m="progress\2026-10-04_13_enemies.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script $in --record $m --seconds 25
ffmpeg -ss 3.2 -i $m -ss 4.8 -i $m -ss 6.4 -i $m -ss 8.0 -i $m -ss 17.3 -i $m -ss 22.9 -i $m -filter_complex "[0:v]scale=960:540[a];[1:v]scale=960:540[b];[2:v]scale=960:540[c];[3:v]scale=960:540[d];[4:v]scale=960:540[e];[5:v]scale=960:540[f];[a][b][c][d][e][f]xstack=inputs=6:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0[v]" -map "[v]" -frames:v 1 progress\2026-10-04_13_enemies.png
# Enemies part 2 (13b): a Gekko (leg cut, body cut, B prompt, Zandatsu close-up), a rifle soldier
# (ninja run deflecting rounds, lock-on marker, chain, cut) and an RPG soldier (rockets, leg cut);
# PNG = 4x4 frames of the mp4
$in="crates\mgrr-game\examples\pa10_13b.input"; $m="progress\2026-10-05_13b_enemies.mp4"
.\target\release\mgrr.exe --stage pa10 --enemies none --spawn "em0030@0,7@180" --spawn "em0142:1@-6,30@180" --spawn "em0142:2@6,32@180" --hud-style white --input-script $in --record $m --seconds 30
$f=@(60,102,150,258,320,474,690,770,790,834,936,1062,1100,1204,1356,1680); $sel=($f | % { "eq(n\,$_)" }) -join '+'
ffmpeg -i $m -vf "select='$sel',scale=480:-1,tile=4x4" -frames:v 1 progress\2026-10-05_13b_enemies.png
# RAY (14): run A = the fight through the QTE (entrance, leg slashes, RAY leaping away, the
# blade slam's slow, perfect parry, struggle / lift mash, run up the arm, arm cut, landing);
# run C = the roof from the stream (missiles, the missile run, the last QTE, the free cut, the
# halves, the outro fade); the mp4 = 11 cuts of both (45 s), the PNG = a frame every 2.5 s
$st="pa15:btl_ray01+btl_ray02_1_start"; $ex="crates\mgrr-game\examples"
.\target\release\mgrr.exe --stage $st --boss-hp 0.01 --input-script "$ex\pa15_ray_fight.input" --record re\p14\cap_a2.mp4 --seconds 50
.\target\release\mgrr.exe --stage $st --boss-start stream --subtitle-at "999:5" --input-script "$ex\pa15_ray_roof.input" --record re\p14\cap_c2.mp4 --seconds 23
$segs=@(@(0,0.5,7.5),@(0,13.0,15.5),@(0,18.0,23.0),@(0,24.0,26.0),@(0,30.0,33.0),@(0,37.5,41.5),@(0,42.0,43.0),@(0,45.0,47.5),@(1,1.5,6.0),@(1,6.5,12.5),@(1,14.0,21.5))
$f=''; $cat=''; $i=0; foreach($s in $segs){ $f+="[$($s[0]):v]trim=$($s[1]):$($s[2]),setpts=PTS-STARTPTS[v$i];[$($s[0]):a]atrim=$($s[1]):$($s[2]),asetpts=PTS-STARTPTS[a$i];"; $cat+="[v$i][a$i]"; $i++ }; $f+="${cat}concat=n=$($i):v=1:a=1[v][a]"
ffmpeg -i re\p14\cap_a2.mp4 -i re\p14\cap_c2.mp4 -filter_complex $f -map "[v]" -map "[a]" -c:v libx264 -crf 20 -pix_fmt yuv420p -c:a aac -b:a 192k progress\2026-10-05_14_ray.mp4
ffmpeg -ss 1.0 -i progress\2026-10-05_14_ray.mp4 -vf "fps=1/2.5,scale=480:-1,tile=6x3:padding=4:color=black" -frames:v 1 progress\2026-10-05_14_ray.png
# Feedback fix pass (14f): A = ninja run (footstep sparks, gear-up, jump landing, slide stops,
# lean), B = prologue fight (perfect parry -> stun, Blade Mode marker, cut through the datsu
# target -> spine, Zandatsu in hand + crush), C = B in the Custom Body; RAY marker frame from
# run C of 14; the mp4 = A 0.7-9.0 + B / C 4.0-13.5 with drawtext labels; PNG = 3x3 labelled
# frames / crops (ffmpeg xstack; frame times 6.6 / 7.45 / 8.0 s of B, 1.05 / 3.1 / 5.65 s of A)
$ex="crates\mgrr-game\examples"; $t="re\p14f\cap"
.\target\release\mgrr.exe --stage pa10 --enemies none --input-script "$ex\pa10_14f_run.input" --record "$t\A.mp4" --seconds 9
.\target\release\mgrr.exe --stage pa10 --input-script "$ex\pa10_14f_fight.input" --record "$t\B.mp4" --seconds 13.6
.\target\release\mgrr.exe --stage pa10 --costume 0 --blade-rules cells --hud-style black --input-script "$ex\pa10_14f_fight.input" --record "$t\C.mp4" --seconds 13.6
.\target\release\mgrr.exe --stage pa15:btl_ray01+btl_ray02_1_start --boss-start stream --input-script "$ex\pa15_ray_roof.input" --record "$t\ray.mp4" --seconds 16 --width 1280 --height 720
# Radio (14r): A = pa10 start (pa10_000, HINT_ATK, HINT_ITEM from the triggers), B = from road_start
# (the limo call with Boris's face, then WALL2 from area 4), C = the RAY fight (pa15_000, RAY's hints,
# "Split it wide open!"); the mp4 = 7 cuts (37 s), the PNG = 3x3 frames
$A="re\radio\cap\segA.mp4"; $B="re\radio\cap\segB.mp4"; $C="re\radio\cap\runC.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script crates\mgrr-game\examples\pa10_enemies.input --record $A --seconds 21
.\target\release\mgrr.exe --stage pa10:road_start --input-script crates\mgrr-game\examples\pa10_radio_road.input --record $B --seconds 15
.\target\release\mgrr.exe --stage $st --boss-hp 0.01 --input-script "$ex\pa15_ray_fight.input" --record $C --seconds 50
$segs=@(@(0,0.6,3.4),@(0,9.9,20.4),@(1,0.0,14.2),@(2,0.0,3.6),@(2,10.4,12.4),@(2,17.5,19.3),@(2,37.9,40.2))
# ... same trim / atrim / concat filter as the RAY capture, inputs $A $B $C → progress\2026-10-05_radio.mp4
ffmpeg -ss 1.6 -i $A -ss 11.5 -i $A -ss 16.5 -i $A -ss 1.0 -i $B -ss 5.4 -i $B -ss 10.3 -i $B -ss 1.5 -i $C -ss 11.2 -i $C -ss 39.0 -i $C -filter_complex "[0:v]scale=640:360[a];[1:v]scale=640:360[b];[2:v]scale=640:360[c];[3:v]scale=640:360[d];[4:v]scale=640:360[e];[5:v]scale=640:360[f];[6:v]scale=640:360[g];[7:v]scale=640:360[h];[8:v]scale=640:360[i];[a][b][c][d][e][f][g][h][i]xstack=inputs=9:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0|0_h0+h1|w0_h0+h1|w0+w1_h0+h1[v]" -map "[v]" -frames:v 1 progress\2026-10-05_radio.png
```
**Audio in recordings**: stage `--record` renders the sound engine offline in lockstep
with the frames (800 samples per 60 Hz frame) to `audio.wav` in the frame folder and
muxes it with `-c:a aac -b:a 192k`. Check it with
`ffmpeg -i x.mp4 -af volumedetect -vn -f null -` (not silent, max below 0 dB) and
`showwavespic` for a picture of the track.

To eyeball an mp4, tile frames with ffmpeg (`-vf "select='eq(n\,245)+eq(n\,256)',tile=2x1"`)
and Read the PNG.

---

## 9. Deliberate deviations

| Area | Original | Rewrite | Why |
|---|---|---|---|
| Graphics API | Direct3D 9 | wgpu 30 (D3D12/Vulkan), forward pass + 4x MSAA | portability; the game crate draws with the game's own shaders translated to WGSL at load time (`docs/shaders.md`); the standalone viewer keeps its approximation WGSL (`crates/mgrr-render/src/model.wgsl`) |
| Translated shaders | D3D9 pipeline: standard projection, D24 depth, per-draw bone-set palettes, render states from `ShaderSign.dat` | `g_Proj` = Bevy's reversed-Z infinite projection; bone palette = the whole skeleton (relative range widened to 256 bones); render state inferred (texkill → alpha-to-coverage cutout + double-sided, `gla` → blend, else opaque back-face culled); `wtr` overlays drawn by the stand-in water | Bevy's depth convention and skinning; `ShaderSign.dat` not decoded (`docs/re/shaders.md`) |
| Shader constants | engine light manager per object (apply flags/groups/categories, room point lights, hemisphere effects, shadow maps, exposure) | the light manager translated (`mgrr_stage::light`, `render::lights`: areas, Work blend, categories, scale columns from `ShaderSign.dat`, ranked point / effect lights, fog table × `hdr_range`) through one storage buffer; directional shadow maps with the game's caster / Z-map / receiver shaders (`render::shadow`) | Work / fog blend linear (inferred); `g_ShadowUse` 0 for every managed draw (source `+0x364` not traced); mask cleared to 1; no texel snapping, shadow blur or spot / point shadows; hemisphere / exposure terms not ported |
| Post-processing | glare (`filter01..08`), auto exposure (`kido_*`), DOF, SSAO, colour filter | only the colour filter (`filter00.pso` translated, GAD `<Filter>`; tone curve from `pnt` as a monotone cubic — the original curve builder is not traced) | glare (`0x00EBBFD0` / `0x00EBDF20`, `0x00EB0A90`, `0x00EAE060`), `kido` and DOF are located (`docs/re/functions.md`), not translated |
| Viewer lighting | stage lights, shadow maps, post FX | model viewer: camera-relative key/fill + hemisphere ambient; stages: `.gad` Work 0 key/fill/ambient + linear fog, no light maps/shadows | first approximation; `docs/render.md`, `docs/stages.md` |
| Depth | conventional D3D9 projection | reversed-Z, infinite far plane | precision over 8 km sky domes |
| Effects | `espShader*` D3D9 effect shaders, 50 object classes, engine-driven placement | one sprite / ribbon WGSL shader with the game's blend table, mask modes and soft fade in a gamma-space pass; 36 of 53 PART types simulated (effect models handed to the renderer as `ModelDraw`; no distortion; camera shake and the zoom blur in `crate::screen`); lights handed to the light manager (no glow sprite, as the exe); ambient haze soft-faded; `EffectTrack` effects released on motion change / restart (inferred); camera-relative bones -4..-13 inferred; sword trail driven by AttackTrack windows; sea / waterway drawn by the stand-in water pipeline (`fs_water`) while their room effect runs | `docs/fx.md` (§7 14fx-b) |
| Audio | Wwise 2012 runtime (buses, RTPCs, HDR, own audio thread) | `mgrr-audio`: bank-driven events/containers/attenuation, bus volumes + auto-ducking from `Init.bnk` (per 800-frame block), no bus effects/RTPCs/HDR, stereo 48 kHz software mixer + limiter, cpal output, Vorbis via rebuilt packets + lewton | `docs/audio.md` |
| Music | Wwise 2012 interactive music runtime | `mgrr-audio::music`: switches/playlists/segments/clips, sync points from the segment meter, transition rules with fades, custom-state layers ramped in linear gain, 3 s scheduling look-ahead; no stingers, same-time/random-cue entries, music RTPCs; the game's BGM director re-implemented in `bgm.rs`, fed by the game's soldiers (`EnemyPresence`) or scripted (`--enemy-at`, viewer and game) | `docs/audio.md` |
| Effect sounds | `esp25` objects post the Wwise event `(s0*10000 + s1)*10000 + s2` | the game posts `esp25` cues through `SoundQueue` with the effect's position (`SoundPositions`) | ids from the exe, verified on `em0200_se_dmg_spark` |
| UI blending | D3D9 UI blended in gamma space on the backbuffer | `mgrr-render::ui` draws into a non-sRGB view of the sRGB frame (same 8-bit maths); 1280x720 layout space scaled uniformly and centred | keeps the game's colours with a linear-light 3D pass |
| Movies | CRI Mana 1.57d (Sofdec MPEG-1, ADX, sub-audio voice, CRI's 5.1 downmix) on its own threads | `mgrr-movie` (own decoder, bit-exact demux, 65–81 dB PSNR vs ffmpeg) on a worker thread; 5.1 → stereo as L + C/√2 + Ls/√2 and the voice at −3 dB (*inferred*), played as a PCM stream on the master bus; skip with Esc / B then Confirm (in-engine events run `cEventPauseMenu`'s logic, `crate::cutscene::PauseMenu`); title logo decoded the same way (no ffmpeg) | the CRI library is not decompiled (`docs/movies.md`) |
| In-engine events | `Event::*` slots (8), read units, the event work's executors, the lighting manager's GAD blend, `cEventPauseMenu` pausing the game | one event at a time, loaded synchronously; executors as the exe except: stage objects moved by bone 0, `CollisionAct` / `EventRno` / `NullAct` / ModelControl / listener presets not applied, other objects' sounds on object 0, the event GAD blended into the screen filter only (materials bake their lights), roll = up turned about the view direction (*inferred*), motions play once (`0x8000000` not traced), skip target = the end (*inferred*), the pause menu not drawn (the world stops while it is open), gauges hidden while the player is locked (*inferred*); end camera blend smoothstep; RAY's end = a built event (Raiden `90A4` falling from RAY's locator, hot cut faces *inferred*) after the free cut | `docs/cutscenes.md`, `docs/re/functions.md` |
| UI effects | `cUIEx*` extensions (3/501 strips on 61k nodes, 2/500/502/1000/1010), channel noise (`0x00CAB9F0`) | 3/501 strips from the exe's data, LCG and the translated `uicustomobj*` shaders (game); the viewer's `ui.wgsl` mirrors them; other extensions and channel noise ignored; subtract text effects drawn in the complement colour (inferred) | not reverse-engineered in full yet |
| UI game logic | `cDryCellGauge2` / `cEnergyGaugeWhiteRaiden`, `cCkMsgDisp`, `cTitleMenu` driven by player state, radio scripts, saves | play mode: life from the player (enemy damage, Zandatsu refill), energy / fuel cells from Blade Mode, subtitles from the radio; else HUD values scripted (`--hud-at`; white life slide and lost-life segment as the exe); subtitle cues (`--subtitle-at`); gauge boot-up body lines (`cBodyLine`) not drawn (timing as the exe); item row / BP gain / pickups hidden; fixed title menu entries; PRESS ANY KEY fades in 0.3 s after the logo | no damage / energy / radio scripts yet |
| Player controller | `Pl0000` + `StateMachineFactoryPl0010` states, `Pl0000` attack actions | `player::controller::Act` (Idle/Walk/Run/Stop/NinjaRun/NinjaStop/Jump/Fall/Land/Vault/Attack) with the exe's motions, turn function and constants; attacks from the exe (`player::combo`: the light node graph, the strong tree, rush, specials; homing; run at stick 900); parry / hit stop / air velocity from the exe; the light hold / directional / dash attacks, the jump's take-off speed and gravity, string reset on leaving the attacks inferred | parkour states, damage handler `0x00C04430`, jump rise not traced (`docs/player.md`) |
| Character physics | Havok `hkpCharacterProxy` (capsule 1.8 / 0.35, gravity × 5 × 0.75) in an `hkpWorld` | the same capsule swept as 3 spheres through our BVH of the HKX triangles (collide and slide, 0.3 m step, 50° slope, 0.25 m snap — inferred), world gravity 9.8 inferred | proxy cinfo not recovered; MOPP not interpreted |
| Game camera | `cCameraGame` state machine (`Camera::StateNormal` …) | `follow_cam.rs`: `Camera::StateNormal` translated (factor work + ease curve, stick response, automatic pitch / yaw, distance, angle smoothing, eye smoothing, pivot offset, wall test); the camera cast's Havok filter approximated (`musen` walls skipped); lock-on still an inferred overlay | `StateLockOn`, wall steering `0x00DCC900`, blends / override slots / sway not translated (`docs/re/functions.md`) |
| Cut piece physics | Havok 2010.2 `hkpWorld`; debris objects (`BehaviorDebrisBase`, `0x00923FF0`) | Rapier 0.36: HKX triangles as fixed trimeshes (one per placed object), a convex hull per piece, Raiden a kinematic capsule; the exe's debris cinfo (friction 0.5, restitution 0, damping 0 / 0.05, mass ≥ 0.05), push (`0x005E1870`) and 10 s life with collisions off near its end; gravity 9.8 and the mass (density 400) inferred, the fade not drawn | Havok is proprietary; its world setup not traced |
| Mesh cutting | `MeshCut_*` (`0x00977DD0`) on a 30 MB `CUT WORK` heap; the cutter object `Pl001c`; `ModelCutCtrl` boxes | `mgrr-cut` (own algorithm: split, welded loops, earcut caps); at most 400 pieces (the debris handle list); the cut request's reach tested per cut box as the exe (`mgrr_cut::cutter`; the `Pl001c` sweep's own touch test not reproduced); 8 cm min and tall objects keeping their base inferred | `docs/blademode.md` |
| Blade Mode cut plane / look | blade sweep of the slash motion; blade-plane disc effect, ZanDisp, filter changes | the plane of `0x00BD43F0` with the cutter's request radius (3 m, 5 m in the event QTE); while a slow runs (exe: `Pl0000_updateSlow` starts the screen effect, so the prologue's slow-less Blade Mode is untoned) a blue tone through `filter00` (inferred colour / saturation); a glowing cut line; css cap UVs by box projection onto the atlas view (inferred) | not traced yet (§7 12b) |
| Time scale | per-group scales for every object, effect and sound (`0x00E03A70`) | Raiden's motion at the player rate; the piece world, the enemies and the effects at the world rate | sounds slow with 12b |
| Enemy AI | `Em0010` / `Em0030` actions + `cEnemyCautionStateManager` + group tactics, the game's RNG | the blade / rifle / RPG soldier's and the Gekko's actions, brains and hit reactions from the exe (gun thinks simplified); the caution manager's update translated (`enemy/caution.rs`; eye 1.6 m at the body yaw, one line-of-sight ray, `SetInfo` cones over rows 1–2 inferred), corps members within 30 m alerted together (inferred), per-enemy xorshift RNG, horizontal capsule separation | level drops, noise, group sharing not traced; deterministic captures (`docs/enemies.md`) |
| Projectiles | `BehaviorBulletBase` / `Em0010RPGBullet` objects | the exe's speeds / drag / ranges / spreads, along the gun's barrel that the soldier's aim node points (`enemy-aim`), tracer streaks, deflected by the ninja run / sword, rockets exploding (core 333 ×0.25, 3 m blast); the aim's target point Raiden + 1.2 m, no recoil layer | the `"balkan"` sweep, the blast and the aim target bone not traced |
| Lock-on / battle HUD | `Camera::StateLockOn`, `cLockOnMarkerDisp`, `cQTEButton` / `cEffectZanDisp` / `cEffectDatsuDisp` updates | the lock-on camera translated (`lockon_cam.rs`: the pull-back `+0x120` not driven, the escape view's height fit inferred, extents from capsules); the layouts' states in an inferred order; the B prompt while a spine is in reach; Zandatsu close-up camera inferred | updates not traced (`docs/combat.md`) |
| Combat hit tests | Havok shape casts of `AttackTrack` shapes against `_col.hkx` hit bodies | capsules / boxes (shape meaning inferred) against the hulls' bone-space boxes and Raiden's capsule; one hit per window | consumer not traced (`docs/combat.md`) |
| Enemy cutting / Zandatsu | `ModelCutCtrl` with `CutInfo` regions, the pieces judged by `Em0010_cutEvaluate`, the main piece a skinned cut model, debris actors; the Zandatsu-able flag (`+0x68C`) of the stun reactions; the gut object `BehaviorDatsu` | soldiers: `CutInfo` box states from the bind positions of the skinned vertices (the clusters' vertex mapping not ported), the exe's judgement / main piece / reactions; death kinds slice the whole body into debris (the main piece's death motion as a cut model not drawn), survivors hide whole limb segments (the far half carries them); Gekko legs by joints; the gut as the exe (bone 2 / 3, 0.1 m test, bone pose, scale 1, `0001` at 2× → `0002`, riding the half) but no cloth, its hand attach inferred, dropped spines removed after 1 s; hit / cut effects inferred | the skinned cut-model drawing is not ported |
| Weak-point markers | `cWeakPointDisp` parts fed from the enemy info manager's Zan target list | `ui/weakpoint.rs` runs the exe's part states / sizes; fed with the Zandatsu-able enemies' datsu targets (RAY's body forced during the free cut); lit = the aim plane within the target's size | the list's feeding not traced (`docs/combat.md`) |
| Ninja run / player effects | `DashStatePl0010` with the blend node, QuickTurn; foot contacts `+0x594` / `+0x598`; ground attributes | gears, foot phase, lean blend, mirrored units and release timer as the exe; root motion blended across fades (Raiden); QuickTurn = ground turn; contacts from the footstep `SeTrack` events at the lower foot; every attribute call on attribute 0 | contact test and surface attributes not traced (`docs/player.md`) |
| Boss flow (RAY) | phase trigger scripts, in-engine cutscenes (`btl_ray_ev`, the roof intro, the ending), event cameras; the scripted end `90A4` / `90AC` | `boss_tick` director with the same beats (fight → QTE → fade → roof → the run (hit points < 11, exe) → the left-arm QTE → last QTE → `90a4` / `Em020b`'s `90ac` (exe) → fade; the tower between the left-arm QTE and the end skipped); `btl_ray_ev` (cf01), the roof intro (ev0100) and RAY's end now play as in-engine events (16b); event camera framing Raiden's hips against RAY's chest (inferred distances); the end scripted as the exe (`0x0054C9B0`: RAY hides, the split body `Em020b` plays `90ac`); RAY's hands `em0201` / `em0205` play their motions on RAY's root (attach *inferred*) | cutscenes are 16, event cameras not traced (`docs/bosses.md`) |
| RAY movement / attacks | 18 m Havok proxy; `0xBA` laser bullets; `NEWTOWER` missile-stream paths; posture + stomp layer blends | ground follow under the root (walls 12 m up stop it); beams as additive cylinders through placed objects and `musen` walls; the run's missiles as the exe (kind 4); the run camera's look points (`+0x3F10`, `0x00DAD840`) not; the bell tower `ba0017` falls as the exe but its collision stays; the shoulder stream (`R2_STREAM`, inferred) no longer started; the nearest layer's motion; incoming cue for RAY volumes within 6 m and a 24 m weak lunge (so the parry is reachable); roof cycle entries 6 / 7 / 9 skipped | proxy filter, bullets and paths not traced (§7 14b) |
| Radio | codec manager + `cCodecRealTimeDispParts` (face drawn in the UI with `uicustomobjmodelradioshader`, random blink / glance motions), the per-frame trigger update, the codec call menu | sequences, queue and steps as the exe (`radio/codec.rs`); the face model rendered with its own translated shaders by a second camera into a texture (FOV 24° inferred, point light off, talk / idle motions looped); trigger windows / delay / repeat from the data (update loop not found); mission-flow actions only logged; no codec call menu, no subtitle paging | `docs/radio.md` |
| Effect known gaps | the game's lens-flare effects (`pl000f` 206 / 333) | drawn as screen-space flares (`esp18`); `fx::KNOWN_GAPS` is empty (`--fx-known-gaps` kept); flare facing limits and occlusion helpers approximated by a depth test at the source pixel | `docs/fx.md` |
| Screen effects | camera shake object `0x01DC5F60` (`cCameraShakeOld` / axis), `esp09` draw work `g_Blur`, the UI render list | `crate::screen`: the exe's request / triangle-wave maths; axis shake offsets from the `PSSA` / `RTSA` sines (field layout and evaluation inferred, target 4 m ahead); `g_Blur` = (0, −1, −2, −3)·0.02·width; Blade Mode tone through `filter00` in Blade Mode and slows (footage); screen-space sizes w × h with pixel size velocities, type 13 tiled per pixel; combat manual layout and position from footage; button icons from the pad column only | not traced (`docs/screen.md`) |
| Costumes | costume / blade / wig from the save, category per phase, DLC and unlock checks; parts linked by the engine's attach code | `mgrr_stage::costume` reproduces the tables and the phase → category → costume choice with a default save (costume 0, wig 0, blade 0); unlinked part bones posed by the part's `_0000.mot` frame 0 and the unskinned sheath drawn in its bone 1's frame (inferred); no damage variants (`_dam1/2`) yet | the save keeps costume / blade / wig (`save.rs`) but no customize screen sets them yet |
| Animation sampling | per-encoding evaluators (table `0x018CF9C8`), frames split floor / ceil (`0x00E24230`), Hermite `0x00E24360`, seconds → frames `0x00E2D850` | the same curve maths (`mgrr_formats::mot::Curve::sample`: per-frame curves lerped floor → ceil, keyed curves Hermite with unscaled tangents); not ported: the 1/512 frame snap of units with flag `0x100000`; cross-fades as linear blend + slerp (the blend nodes are partly translated: grid / ring) | sampler traced 2026-10-06; the cross-fade node not yet |
| Architecture | 32-bit x86 | 64-bit | struct layouts are re-declared, never `transmute`d from 32-bit memory |
| Engine runtime | PlatinumGames engine (own task/scene system) | Bevy 0.20 app (`mgrr-game`): ECS + schedules; game logic runs in a 60 Hz `FixedUpdate` with the original update order kept as ordered `GameSet`s (`docs/game.md`) | owner's choice (2026-10-04); behaviour must still match 1:1 |
| Bevy rendering | D3D9 draws with per-material shader pairs into a gamma-space back buffer | Bevy's material pipeline with `D3dMaterial` (c0..c255 ps/vs constants, s0..s15 + cube slots, translated shader pair, vertex input mask, cull/alpha state); translated shaders store gamma values in Bevy's sRGB target (`mgrr_gamma_out`); background / effects / UI as `Core3d` passes; the effects, filter and UI passes work on `Rgba8Unorm` copies of the frame (copied back), effects before the filter as in the game | Bevy's target is sRGB; effects use their own WGSL (not the translated `espshader*`) |
| Loading | streamed, with a loading screen | `Loading` state loads the whole stage in one blocking system (~3 s, mostly BGM decode) | no async loading yet |
| Sound engine per state | one Wwise instance for the whole game, banks loaded/unloaded per scene | a fresh `mgrr-audio` engine per game state (title, stage), each loading its banks | deterministic per-state sound, viewer parity |
| Title menu | `cTitleMenu` entries lead to their screens; NEW GAME's tutorial `PEF3_START`, the DLC stories | levels, questions, NEW GAME (ev0000, then pa10 `btl_01_start`) and CONTINUE (straight to the checkpoint) as the exe; OPTIONS / CHAPTER / VR / COLLECTION / CUSTOMIZE / CUTSCENES / CODECS return to the menu, the tutorial and DLC stories start R-00; no mouse; captures script the key press and the confirm (`--press-at` / `--confirm-at`) or the whole menu (`--title-menu --menu-at`) | screens not ported yet (§7 17) |
| Saves | the game's save block in `Documents` (several records, autosave icon) | the port's own text file `%APPDATA%\MGRR-rs\save\slot0.sav` (clears, checkpoint, difficulty, assist, story, costume / blade / wig, BP, play time); no VR / collection / codec records | never touch the user's real saves |
| Game over | `0x00C29A50` from the player's death states | life 0 → `bgm_Mission_Failed_Enter1`, the menu after 2.5 s (*inferred*: no death motion yet) | player death states not ported |
| UI text | `cMsgPrimWork` + `fontshader` (kinds 3–5: overlay / dodge / screen font shaders) | the two passes with the base font shader maths; kinds 3–5 drawn as alpha | not traced |

---

## 10. Progress log (append newest at the bottom)

- **2026-10-03** — Project created. Tools installed (Rust gnullvm, LLVM-MinGW, Git,
  JDK 21, Ghidra 12.1.4, GhidraMCP, pyghidra-mcp, ffmpeg, gh). Ghidra headless analysis
  of the exe. `mgrr-formats`: @UTF, CPK, CRILAYLA, DAT. `mgrr-vfs` mounts all 12
  `GameData` CPKs (8,390 files). `mgrr-tool` CLI.
- **2026-10-03** — Subsystem 1 (Models) done. `mgrr-formats`: `wmb` (WMB4: vertex
  groups/layouts, batches, batch-data groups, meshes, bones + id translate table,
  bone sets, materials, texture refs, `validate()`), `wta` (WTA/WTP/WTB →
  `TextureSet`), `dds` (header + BC1/2/3 CPU decode). All 1,241 WMB4 files and all
  4,915 textures in the install parse. pl0100: 15 meshes, 16,786 verts, 25,229 tris,
  95 bones, 15 materials, 45 textures. `mgrr-tool model` / `export-obj`. Docs:
  `docs/formats/wmb4.md`, `docs/formats/wta-wtp.md`. Next: Rendering.
- **2026-10-03** — Subsystem 2 (Rendering) done. `mgrr-render` (wgpu 30, Vulkan/DX12):
  WMB4 upload (expanded 60-byte vertices, u16 indices, base-vertex draws), BC1-5 textures
  uploaded as-is with mips (CPU decode fallback), per-material bind groups, depth, 4x MSAA,
  opaque/cutout/blend pipelines, WGSL albedo + tangent-space normal map + key/fill/ambient.
  `mgrr-viewer` window + `--screenshot` / `--record` (ffmpeg). `shader.dat` decoded:
  all 318 material shader names map to `modelshader*.pso`; CTAB names give flag letters
  and material params = constants from c40 (`docs/re/shaders.md`). Group 0 / damage-mesh
  visibility rules. Captures: `progress/2026-10-03_01_models-rendering.{png,mp4}`,
  `_extra.png` (wp1000 RPG). Next: Animation.
- **2026-10-03** — Subsystem 3 (Animation) done. `mgrr-formats::mot`: all 13,914 MOTs
  in the install parse (versions 2011-04-12 / 2011-11-09 / 2012-04-05, encodings
  0–8, pghalf, record-relative offsets; one retail curve has a −inf base). MOT bone
  ids = WMB global ids via the translate table (all pl0010 records resolve on
  pl0100). New crate `mgrr-anim`: Skeleton (translation-only bind, `T·R·S`, euler
  X→Y→Z — idle ankles move < 5 mm vs 15 mm for the reverse order), Motion sampling
  at 60 fps with Hermite curves, AnimPlayer cross-fades, skinning matrices.
  `mgrr-render`: bone indices/weights in the vertex, palette storage buffer per
  WMB bone set, `first_instance` = palette base, vertex-shader LBS. Viewer
  `--anim/--anim-dat/--anim-seconds/--fade/--anim-time/--orbit/--root-motion`;
  `mgrr-tool bones` / `mot`. Docs: `docs/formats/mot.md`, `docs/anim.md`.
  Captures: `progress/2026-10-03_02_animation.{png,mp4}` (idle → ninja run).
  Gaps: `0x5xx` twist bones undriven, no IK/physics/motion events. Next: Stages.
- **2026-10-03** — Subsystem 4 (Stages) done. `mgrr-formats`: `bxm` (BE binary XML,
  19,975/19,975 incl. `.gad`), `scr` (244/244, 2,570/2,570 WMB4), `ly2` (143/143,
  3,870 instances, 20-bit packed angles). Stage assembly worked out: common room
  `r<c>00` + phase `_sub.bxm` RoomNo/PlayerPos. New crate `mgrr-stage` (resolve,
  load pieces/objects/texture banks, GAD Work-0 lighting + fog, `GpuStage`).
  `mgrr-render`: instances with per-object transforms (bind group 3, packed
  `first_instance`), frustum culling, reversed-Z, fog, `TextureLibrary`, stage
  cutouts with alpha-to-coverage. Viewer `--stage` (fly camera, scripted
  `--camera-path`), tool `bxm`/`room`/`extract-all`. R-00 `pa10`: 47 pieces + 45
  objects, 318k tris, albedo 386/386. Captures `progress/2026-10-03_03_stages.{png,mp4}`.
  Gaps: no sea/water (effect?), no light maps/shadows/collision, `.gad` Work
  selection, SCR params/LOD. Docs: `docs/stages.md`, `docs/formats/{bxm,scr,ly2}.md`.
  Next: Particles.
- **2026-10-03** — Subsystem 5 (Particles / effects) done. `mgrr-formats`: `eff`
  (packs, 890/890, 263/263 texture files, 389/389 models) and `est` (9,096/9,096
  tables, 65,404 records, typed PART/MOVE/EMIF/TEX/FWK views). RE: block table
  `0x018D7AB8`, type factory `0x00ECB5E0`, `espEmt10` emitter/particle functions,
  `cEspStrip2p` (`docs/fx.md`). New crate `mgrr-fx` (EffectLibrary, 60 Hz PART-0
  simulation, two-point strip trail). `mgrr-render`: `fx` pass (instanced sprites,
  ribbons, additive/alpha, soft depth fade in a second pass), `Water` pipeline for
  `wtr` materials. R-00 sea = `ra00.eff` model 0100 (animated waves). Viewer:
  `--effect`, stage ambient effects, `--fx`, Raiden's sword (pl0102 on bone 0x700)
  with the blade trail from AttackTrack windows, `--anim name:seconds`. Tool:
  `member-stats`, `extract-members`, `eff`, `eff-textures`. Captures
  `progress/2026-10-03_04_particles.{png,mp4}`. Gaps: blend modes guessed, only type 0
  + strips, effect placement/triggering not modelled. Next: Sounds.
- **2026-10-03** — Subsystem 6 (Sounds) done. `mgrr-formats`: `bnk` (Wwise v72/v70:
  BKHD/DIDX/DATA/HIRC/STID; sounds, actions, events, random/sequence, switch, layer,
  actor-mixer, attenuation typed; 449/449 banks, every object consumed exactly), `wem`
  (RIFF, codec detection, `vorb` header), `wai` (event → max radius), `sfs`
  (SeFootstep/SeCollision); `Cpk` reads ITOC-only archives; `Vfs::read_any` (loose
  GameData files) and `open_loose_cpk` (sound/stream*.cpk). New crate `mgrr-audio`:
  PCM / Wwise IMA ADPCM / Wwise Vorbis decoding (ww2ogg-style packet rebuild + lewton,
  codebook library located in the user's exe: 598 books) — 17,129/17,129 wems decode
  (9,618 in banks, 7,511 streamed; all non-prefetch lengths match the headers); FNV-1
  names from the Debug/sound cue lists + Wwise_IDs.h; `SoundEngine` (event actions with
  delays, Play/Stop/SetSwitch/SetState, random/shuffle/sequence/continuous/switch/layer
  containers, randomised volume/pitch/LPF, loops, max instances, WAI culling, 3D
  attenuation curves + equal-power panning from the camera, 48 kHz mixer + limiter,
  800 samples per 60 Hz tick), cpal output. Viewer: `--sound` audition, stage mode posts
  SeTrack events from the motions' `_seq.bxm` (footsteps, swings, cloth, voice) and an
  explosion per `--fx`; `--record` renders audio offline in lockstep and muxes AAC.
  Tool: `cpk`, `bnk`, `bnk-find`, `sound-wav`. Captures
  `progress/2026-10-03_05_sounds.{png,mp4}` (audio mean −24.2 dB, max −2.2 dB). Gaps:
  no bus hierarchy/RTPCs/effects, effect↔sound link and surface materials not from
  game data, Wwise runtime not mapped in Ghidra. Next: Music.
- **2026-10-03** — Subsystem 7 (Music) done. `mgrr-formats::bnk`: custom states
  (type 1), music segments (meter, stingers, markers), tracks (sources incl. prefetch
  file ids, clips with play-at/trims, sub-tracks, clip automation), music switches and
  random/sequence playlists with v72 transition rules (single src/dst ids, always-present
  transition-segment block), `STMG` (state-group transition times, game-parameter
  defaults); 449/449 banks still exact (820 segments, 1,105 tracks, 103 switches, 299
  playlists, 702 states, 1,637 rules) and a consistency test (all references resolve, all
  142 streamed music files in `stream*.cpk`). `mgrr-audio::music`: music instances with a
  navigation cursor, beat/bar/grid/cue/exit-synced switch transitions (most specific rule,
  fades, pre-entry/post-exit, transition segments, jump-to), looping playlists scheduled
  on exit cues, state-driven layers ramped over STMG times, clip timeline mixing from
  streamed media; SetGameParameter actions; 450/450 BGM music events start, 448 audible.
  `mgrr-audio::bgm`: the game's BGM director from Ghidra (`bgm_init` at boot,
  `bgm_pstart_p%03x_%s` at phase start `0x00D5E1A0`, stealth/battle status machine
  `0x009C9570`/`0x009CA910` posting `bgm_p%03x_statusSB_*`). R-00 plays
  `bgm_pstart_pa10_start` (Stage_Prologue: Intro → Main, Low/High/PercLoop layers on
  `bgm_High_Low` / `bgm_Zangeki`). Viewer: `--music`, `--music-state(-at)`, `--enemy-at`,
  stage BGM; tool `music`, `sound-wav --pre/--at`. Captures
  `progress/2026-10-03_06_music.{png,mp4}` (enemy in combat at 8 s → High layer; music-only
  null test identical before 8 s, +4.5 dB / +9.8 dB above 3 kHz after; mix mean −21.4 dB,
  max −2.9 dB). Gaps: no stingers, bus states (`bgm_Filter`, volume-down) inaudible, no
  RTPCs, enemies scripted. Next: UI.
- **2026-10-03** — Subsystem 8 (UI) done.
  - **Parsers** (`mgrr-formats`):
    - `uid`: UI layouts. 8,295/8,295 parse (236,247 nodes, 185,539 curves). Exact
      draw-data sizes per type. Includes the old 0x1C header of `test0100.uid`.
    - `uvd`: atlases. 613/613 (42,389 entries). 77,969 of 79,619 atlas references
      resolve.
    - `mcd`: messages and glyphs. 2,021/2,021 (448,928 messages, 11.98 M glyph codes,
      all mapped). Event ids are `crc32(lowercase label) & 0x7FFFFFFF`. English
      decodes.
    - `usm`: chunk walk and stream extraction. 54/54 movies (MPEG-1, plus an alpha
      stream for the logo).
  - **RE** (`docs/ui.md`):
    - package name table `0x018B3A30`, node parser `0x00D0CAB0`;
    - curve / state / primitive / text functions, blend and texture modes
      (`uibaseshader.pso` c223);
    - the gauge, subtitle and title classes;
    - `cTitleMenu`'s cursor logic (`0x009B50A0`).
  - **`mgrr-render::ui`**: quad batches in 1280x720 space, alpha / additive /
    subtract / premultiplied / opaque blending, RGBA / luma-alpha / alpha-only
    texture modes, drawn into a non-sRGB view (`capture_views`).
  - **New crate `mgrr-ui`**:
    - packages, MessCommon and ckmsg banks;
    - layout instances with per-node clocks, states, curves and locator sub-layouts;
    - a quad builder for images, 3/9-grids, gradients, messages and strings with
      the game's fonts and outlines;
    - `TitleScreen` (logo USM via ffmpeg, PRESS ANY KEY with its press animation,
      menu with the game's focus states, title BGM `bgm_pstart_pf09` + SFX);
    - `PlayerHud` (`hud_black0022`: life, energy, fuel cells, FC/FULL, damage
      shake);
    - `Subtitles` (`core0006` + `ckmsg_<phase>`).
  - **Viewer**: `--title`, `--ui`, `--hud`, `--hud-at`, `--subtitle-at`, and a
    title → stage recording prelude.
  - **Tool**: `wtb`, `uid`, `mcd`, `usm`.
  - **Captures** `progress/2026-10-03_07_ui{.png,_title.png,.mp4}`. The mp4 is 15 s,
    with title BGM then stage audio; mean −20.9 dB, max −3.3 dB.
  - **Gaps**:
    - glitch strips and the other extensions not drawn;
    - no title 3D background (rf04 sword model);
    - HUD numbers hidden;
    - values and cues scripted;
    - the R-00 prologue really shows `hud_white0022`;
    - logo decode depends on ffmpeg.
  - Next: Movies.
- **2026-10-04** — Scope widened by the owner: full game port on Bevy (all stages,
  enemies, bosses, ninja run, Blade Mode, cutscenes) and the game's own shaders
  translated. §7 queue re-planned: Bevy port → shaders → player → Blade Mode → enemies →
  bosses → all stages → movies/cutscenes → front-end/saves. Next: Bevy port.
- **2026-10-04** — Subsystem 9 (Bevy port) done. New crate `mgrr-game` (binary `mgrr`)
  on **Bevy 0.20.0-rc.2** (same wgpu 30 / glam 0.33 as our crates; workspace glam
  0.30 → 0.33). `docs/game.md`.
  - **App**: states Boot → Title → Loading → InGame; game logic in a 60 Hz
    `FixedUpdate` with ordered `GameSet`s mirroring the original frame (main loop
    `0x00A52510`: pad `0x00A1E8A0`, UI list `0x00D20CF0`, object fibers `0x00DD8DA0`,
    ray casts `0x00907360`, view constants `0x00FC1520`, sound manager `0x00E5DA00`);
    one plugin per subsystem; keyboard + gamepad menus; orbit / fly camera.
  - **Rendering through Bevy**: `D3dMaterial` (D3D9-shaped: ps/vs `c0..c255`,
    `s0..s15`, fragment/vertex shader handles in the pipeline key, cull/alpha state;
    `register_runtime_shader` for subsystem 10); WMB4 draws → Bevy meshes (CCW
    rewound), DDS → `Image`s (BC + mips, CPU fallback), WESL ports of the viewer's
    model / water / vertex shaders, skinning with joint entities (mgrr-anim pose,
    object joint for unweighted vertices); stage pieces/objects/banks/GAD lighting/fog,
    sea; `Core3d` passes for the sky gradient, effects (sprites, ribbons, soft fade)
    and the UI (gamma-space blending on an `Rgba8Unorm` copy of the frame).
  - **Audio**: mgrr-audio engine as a resource ticked in the `Sound` set (cpal device
    interactive, offline 800 samples/tick in captures), listener = camera, a fresh
    engine per state.
  - **Captures**: `--screenshot` / `--record` headless and deterministic (no winit,
    one tick per update, synchronous pipelines + warm-up gate, image target, tagged GPU
    readback → ffmpeg, lockstep soundtrack muxed as AAC); viewer-compatible flags.
  - **Shared crates**: `mgrr-render::model::{material_shading, build_draws}`,
    `camera::{look_at, perspective_infinite_reverse}`; `mgrr-ui::UiTextureSink`
    (renderer-agnostic texture upload), title `decide` + logo frame accessors.
  - **Parity**: the pa10 HUD frame is 59.0 dB PSNR from the viewer's; the title
    screenshot and the recorded title frames (until the confirm) are identical; the
    stage soundtrack is sample-identical. Fixed on the way: Bevy's
    skinned-normal maths (own vertex stage), white effect mask, asset changes ordered
    before `AssetEventSystems`, absolute motion-script evaluation, chained sound
    windows, the viewer's f32 title step, listener from eye/target (table in
    `docs/game.md`).
  - **Captures** `progress/2026-10-04_08_bevy.{png,mp4}`: the mp4 is 15 s (title, key
    press at 6 s, CONTINUE confirmed at 7.4 s with its animation and sound, pa10 with
    HUD, subtitles, BGM, SFX, sword trail); mean −20.9 dB, max −3.9 dB.
  - **Gaps**: approximation shaders (next: subsystem 10), blocking loads, scripted
    Raiden, logo movie still via ffmpeg.
  - Next: Shaders.
- **2026-10-04** — Subsystem 10 (Shaders) done. `docs/shaders.md`, `docs/re/shaders.md`.
  - **New crate `mgrr-d3d9`** (pure Rust): D3D9 vs/ps bytecode parser (all SM3 opcodes,
    `dcl` semantics, `def*`, relative addressing, predicates, modifiers), `CTAB` reader,
    `fxc`-style disassembler (`mgrr-tool shader <name> [--wgsl]`) and a WGSL translator with
    D3D9 semantics (rcp/rsq of 0 → FLT_MAX, |x| in rsq/log/pow, nrm/sincos/cmp/lrp/dp2add,
    mova rounding, out-of-range relative reads = 0, texkill, texldp/b/l/d, vPos/vFace,
    half-pixel offset, optional alpha test). **1,835 / 1,835** `.pso`/`.vso` of the three
    DATs translate to WGSL that naga validates; 754 / 755 `shadersetting` vs+ps pairs link
    and validate (1 names a missing member).
  - **RE**: `0x00A3B200` graphics startup (`shadersetting.bxm` → shader table
    `0x00FB2B80`, `ShaderSign.dat` → `0x00FB73D0` feature bits), device wrapper and the
    VS/PS constant shadow arrays (`0x01F134D0` / `0x01F126D0`, setters `0x00F995E0`,
    `0x00F99620`, transposed matrices `0x00F9E7B0`), view constants `0x00FBA300` (c0..c15,
    right-handed look-at `0x00DE01A0`), the per-draw constant block `0x00FC9CE0` /
    `0x00FB0190` / `0x00FC85F0` (c40 material, c61 lights, c76 offsets, VS fog/points/
    hemisphere), bone palette `0x00F91FC0`, vertex declarations `0x00F905E0..`, sRGB states
    (gamma-space rendering), GAD light manager `0x00A40E10` (polar/azimuth light angles,
    premultiplied colours), GAD property tables, the filter / fog parser `0x00A476E0`.
  - **Game** (`render/d3d.rs`, `render/filter.rs`): every model material (Raiden, sword,
    map pieces, objects) is drawn by its translated vs+ps pair: constants by CTAB name
    (matrices / bone palette / view-space light direction from Bevy's view, mesh and skin
    bindings per draw; GAD lighting, ambient, fog and engine switches on the CPU), WMB
    slots bound by sampler name (baked light maps = slot 7), shared textures and cube maps
    from `core.dtt` `pre_texture.wtb`, the game's vertex encodings (UBYTE4N tangents /
    colours, raw weights), gamma-space output; the GAD colour grading (`filter00.pso`:
    tone curve LUT, desaturation, colour, add gradient) as a post pass. `--standin-shaders`
    keeps the old WESL for A/B, `--no-filter`.
  - **Captures** `progress/2026-10-04_09_shaders.{png,mp4}` (same camera as `_08_bevy`; 15 s
    with an explosion), `_09_shaders_compare.png` (stand-in | translated).
  - **Gaps**: shadow maps, glare / exposure / DOF / SSAO, `ShaderSign.dat` render states,
    per-object light/fog selection, the sea and effects / UI shaders (own WGSL), room point
    lights. Next: Player.
- **2026-10-04** — Subsystem 10b (Prologue look + HUD fix), after owner feedback: the
  HUD looked bad and R-00 Raiden must have the MGS4-style standard body, not the Custom
  Body.
  - **RE** (`docs/re/player.md`): costume table `0x018A9828` (body, hair, helmet, sheath,
    face per costume), phase → player category `0x00C13DE0` (`0xAxx` → 1, the prologue),
    category → costume `0x00C23E90` (1 → 14), blade `0x009C7E10` (prologue: index 9 =
    `pl0102`), parts setup `0x00BBD320` + bone links `0x00A8C5F0`, wig hair textures
    (`0x018A9980`, `pl10f7`), prologue flag hiding `saya_arm`. Gauges: white
    `cEnergyGaugeWhiteRaiden` (`0x00D3C4E0` / `0x00D3C7D0` / `0x00D24020` life slide,
    lost-life segment, `0x00D14440` numbers) and black `cDryCellGauge2` (`0x00D13D50`
    numbers, `0x00D2CFE0` FC state); `cUIEx0003/0501` strips (data, LCG, offsets),
    UI draw modes `0x00CCBA80` (0 `uibaseshader`, 5 `uicustomobjshader`, 7
    `uicustomobjlightshader`), grid scale `0x00FCF010`; text effect field = blend,
    message paragraph variant at +0x24.
  - **Code**: `mgrr_stage::costume` (tables, `Loadout::for_phase`, parts + links, hair
    swaps), `mgrr_anim::attach` (`AttachedPart`), game `player.rs` and viewer stage mode
    spawn body + parts + blade per phase (`--costume N`). `mgrr-ui`: `hud.rs` two styles
    (white prologue / black), numbers, FC / BP rows, `strip.rs`, `UidNode::extension_data`,
    node position overrides, text effect blends; `mgrr-render::ui` programs + grid (viewer);
    game UI pass draws with the three translated UI pixel shaders (`ui/render.rs`),
    `--hud-style`.
  - **Captures** `progress/2026-10-04_10_prologue.png` (standard-body Raiden, white gauge
    after a hit), `_10_prologue.mp4` (15 s title → pa10, life 100 → 78 → 52 → 92 %),
    `_10_hud_compare.png` (old vs new gauge, black gauge, notes on the reference footage).
  - **Gaps**: gauge boot-up blinks, item row / BP gain / pickups, damage costume
    variants, strip jitter timing not compared frame by frame, the white panel a little
    lighter than footage over a bright sky. Next: Player.
- **2026-10-04** — Subsystem 11 (Player) done: Raiden is playable on R-00 (`docs/player.md`).
  - **HKX** (`mgrr-formats::hkx`, `docs/formats/hkx.md`): Havok 2010.2 binary tagfiles
    reverse-engineered from the files (varint / string table / metadata / bit-field
    structs / column-wise struct arrays) and 32-bit packfiles (fixups; no reflection in
    the install, members at fixed offsets); rigid bodies, hulls rebuilt from plane
    equations, boxes / capsules / lists / MOPP children, compressed meshes
    (quantised chunks, strips, transforms, big triangles). 1,237/1,238 files parse.
  - **Collision** (`mgrr-game::collision`): rooms (world space) + placed objects' `_col`
    (× LY2 transform) → triangle BVH; rays, swept spheres, sphere contacts. R-00: 5,082
    triangles, 68 bodies, 0.08 s.
  - **RE** (60 Ghidra renames, `docs/player.md` tables): player state machine factory
    `0x00B91CC0` (all state ids), Idle / Walk / Run / Dash (ninja run) / Jump / FreeFall /
    Landing / TwoStageJump enter-execute functions, animation map lookup / play / cancel
    window, `pl0010_constant.bxm` reader `0x00BC9930` (+0x40D4 block), turn function
    `0x00A984B0` (threshold, 15° rate ramp, rate / max per state), CharacterControl capsule
    1.8 / 0.35 and gravity × 5 × 0.75 (`0x00C02660`), pad update / XInput / keyboard merge /
    default key config / action masks / 10-tick press buffers, `FlagsTrack` reader,
    `CameraFactor_readData`, `Camera::StateNormal` (pivot follow 1.4 m at ViewFollowH/V,
    look-at height smoothing 0.2 / 1.7 m).
  - **Code**: `input.rs` (pad block, PC bindings, XInput layout, `--input-script`,
    `--record-input`), `player/` (`controller.rs` states + transitions + vaults + attack
    chains, `motion.rs` animation map / seq tracks / constants / root motion / speed
    tracks, `physics.rs` capsule collide-and-slide), `follow_cam.rs` (CameraFactor entry
    selection, easing, exe follow, mouse / stick, wall probe), HUD life from
    `PlayerStatus`, SFX at the player, sword trail from the blade's AttackTrack window,
    sheathed blade on the sheath bone, `F1` fly camera; `mgrr-anim` `Motion::sample_root`.
    Examples `player_sim` (headless route planning) and `collision_map`.
  - **Captures** `progress/2026-10-04_11_player.mp4` (20 s from
    `crates/mgrr-game/examples/pa10_player.input`: run, camera turn, ninja run with a low
    vault over the white car and a middle vault onto the blue one, run along it, camera
    orbit, running jump, 5-hit light chain, 2 strong attacks, run + jump with the blade
    drawn; HUD, BGM, SFX) and `_11_player.png` (2x2 sheet: two vaults, jump, attack).
  - **Gaps** (§7 row 11b): combo table (chains inferred), Turn / QuickTurn, high parkour,
    the camera's angle / distance code and other states, proxy parameters, jump speed /
    world gravity inferred, `EffectTrack` / `VibTrack`. Next: Blade Mode.
- **2026-10-04** — Subsystem 12 (Blade Mode) done: objects are cut in Blade Mode and by
  sword swings, and the pieces fall (`docs/blademode.md`).
  - **RE** (52 Ghidra renames): the `Zangeki*StatePl0010` states (ids 0x30–0x46; Zangeki
    enter / execute / exit `0x00BF1210` / `0x00BD2570` / `0x00BD2F70`, Ready, Idle, Yoko,
    Tate, Cut), the player slow (`0x00B85350` start, `0x00BC27A0` update, `0x00B7AA80`
    end, time groups `0x00E03A70`), entry slow modes from `0x0085C0E0` (prologue → none),
    Blade Mode slow `0x00BBC0E0` (180 frames, `0xFB` / `0xFC` rates 0.8 / 0.4), ready slow
    (`0xFD` 0.3, frames 2–12), drain `0x00BF24F0` (`0xDC` 3.85 / frame), fuel cells
    (`0x00BE8060`, last-first `0x00BC3000`, 400 / 280), angle lists (`+0x318` / `+0x31C`),
    screen line `0x00B92AF0`, 30° slash sectors `0x00BD3AF0` (maps 0xF2–0x107), cut at
    slash frame 5 / next from 11, SlashAim camera, `DRInfo` levels (`0x0092AEB0`), the
    engine's MeshCut / ModelCutCtrl functions, `css` cut-surface materials (596).
  - **Code**: new crate `mgrr-cut` (closed capped slicing, re-cuttable, css atlas UVs);
    `mgrr-formats::battle_param`; game `player/blade.rs` (`Act::Blade`: enter / exit on the
    held binding, ready slow, button / stick cuts, energy + HUD, SFX + `bgm_Zangeki_*`,
    aim camera), `blade/` (`BladePlugin`: DRInfo cuttables, slicing, piece meshes with the
    object's own translated materials, Rapier pieces on the HKX collision, cut objects'
    collision disabled, break / hit sounds, blue tone, cut line, sword-swing cuts, the
    `ZandatsuTarget` / `TickOut::zandatsu` hook); `CollisionWorld` per-instance disable;
    `--blade-rules`, `--fuel-cells`; tool `materials`, `model --params`.
  - **Captures** `progress/2026-10-04_12_blademode.mp4` (20 s, `pa10_blade.input`: palm
    trunk cut with button and stick cuts, run to the car, six Blade Mode cuts, light
    attacks through the pieces; white gauge, BGM Blade Mode layer, SFX; mean −20.8 dB,
    max −1.2 dB),
    `_12_blademode.png` (2x2), `_12_blademode_hud_black.mp4` (7 s, labelled: the energy
    drain on the later-chapter HUD).
  - **Gaps** (§7 row 12b): Zandatsu / enemy cutting, Move / Hold / Chance / HugeCut states,
    Ripper Mode, the disc effect + ZanDisp, world / effect slow, exact cut planes,
    `param.bxm` flags, cut-face effects, `.sop`. Next: Enemies.
- **2026-10-04** — Subsystem 13 (Enemies) done for R-00's opening soldiers: three `em0142`
  blade soldiers spot Raiden, fight him and are parried, cut in Blade Mode and
  Zandatsu'd (`docs/enemies.md`, `docs/combat.md`).
  - **RE** (35 Ghidra renames): `Em0010_startup` `0x00B53390` (capsule 1.9 / 0.5, hit points
    from battle params 0x37 / 0x38, weapons by `SetType`, attack interval 0xB1, start
    routines), `Em0010_requestAction` / `updateMain` / `setWait`, the action handlers (walk,
    notice, waits, run, strafe, turns, steps, five slashes, light / heavy / parried
    reactions, knock-down, death + vanish), `Em0010_thinkBlade` `0x00B54DB0`,
    `Em0010_canAttack`, notice / found callbacks, `Em0010_onHit`, the enemy manager's shared
    attack cooldown, `Pl0000_tryParry` `0x00B8CD60`, `Pl0000_enemyHitCheck`,
    `Pl0000_createDatsuTarget`, `ZangekiDatsuPl0010_enter`; `EnemySet` / `SetInfo` readers;
    `AttackTrack` records (`0x00E42550`).
  - **Code**: `enemy/` (`set.rs` EnemySet + EnemyRequest, `assets.rs` class / body / hit
    bodies / weapon, `em0010.rs` the soldier, `cut.rs` CPU-skinned bake + spine, `mod.rs`
    EnemyPlugin), `combat.rs` (attack volumes both ways, damage from battle params,
    stagger, parry / perfect parry, auto-target / lock-on, cuts through soldiers, spine,
    Zandatsu), controller acts Guard / Parry / Damage / Zandatsu (500 hit points, HUD life,
    30 invincible frames, Zandatsu crush refills life + energy), `AttackSeq` in the seq
    reader, `MotionLib::add_dat`, `physics::CapsuleShape`, BGM director fed by
    `EnemyPresence`, `--enemies`, `MGRR_ENEMY_LOG`, example `enemy_dump`.
  - **Blade Mode slow in R-00**: kept off. The exe gives the prologue none (12's
    `0x0085C0E0`); the perfect-parry (0.1 / 45 frames) and Zandatsu (0.01 / 180 frames)
    slows run. Footage was not compared.
  - **Captures** `progress/2026-10-04_13_enemies.mp4` (25 s, `pa10_enemies.input`: noticed
    at 0.5 s, battle BGM at 1.2 s, perfect parry, Blade Mode cut through the stunned
    soldier with the spine exposed, Zandatsu with the crush at 10 s, light chains, one hit
    taken (life 92 %), a second perfect parry, both remaining soldiers killed; white gauge,
    BGM, SFX + voices; mean −15.8 dB, max −0.1 dB), `_13_enemies.png` (3x2 frames).
  - **Gaps** (§7 row 13b): rifle / RPG soldiers, Gekko and pa10's later corps, caution
    manager, the exe's cut permission / `CutInfo` / limbs, Zandatsu prompt + camera +
    effects, lock-on camera, perfect-parry window, hit effects. Next: Bosses.
- **2026-10-04** — **Enemies part 2 (subsystem 13b) ✅** (`docs/enemies.md`, `docs/combat.md`).
  - **Gekko** (`em0030`, class in `em003f.dat`): the exe's action table (`Em0030` startup
    `0x00B722B0`, request `0x00B66B20`, dispatcher `0x00B73E60`, think `0x00B73040` /
    `0x00B73910`, kicks / stomp / stuck stomp / combo / jump slam, stagger, heavy hits,
    parried, death + core explosion), leg cuts (`0x00B688A0` states 7..0xF → falls
    `35x0`, legless lie / crawl / attack), Zandatsu through the core.
  - **Gun soldiers**: rifle (`wp0040`: think `0x00B57760`, burst `0x00B46D20`, reload) and
    RPG (`wp1003`: "RPG FIRE" `0x00B477B0`, rocket `0x00B38500`), guns on the back
    (bone `0x520`) / in the hand, `hand_mac` / `hand_gun` rule; `gun.rs` projectiles with
    tracers, `SeBullet` sounds, muzzle flashes, deflection in a ninja run / with the sword,
    rocket explosions (core 333) with blast damage.
  - **Cuts**: soldiers' limbs (arms drop the weapon, head kills, legs floor them; battle
    parameter `0x7A`), Gekko legs, `_DEC` caps; hit effects (core 50 / 52 / 53 / 55 / 93),
    hit-stop 2 / 4 frames (inferred), motions' `EffectTrack` events, debris bursts.
  - **Camera / HUD**: `CameraFactorEnemy.bxm` lock-on view, `hud0523` lock-on marker,
    `hud0001` 斬 / `hud0060` 奪 (`cEffectZanDisp` / `cEffectDatsuDisp`, inits `0x00D23640` /
    `0x00D23540`), `hud0530` button prompt (`cQTEButton`: `0x00D151F0` states, `0x00D01B60`
    mask → nodes) showing B with a spine in reach, Zandatsu close-up camera (inferred);
    UI mask nodes skipped.
  - **Also**: `--spawn`, `--difficulty`, `--waves`; battle parameters per difficulty;
    group alert within a corps; case-insensitive DAT members; `MGRR_UID_SAMPLES`;
    25 Ghidra renames (`Em0030_*`, `Em0010_rifleBurst` / `rpgFire` / `fireRocket` /
    `cutEvaluate`, `cQTEButton*`, `UiLayout_loadUid`, `*DispBase_init`,
    `CameraFactorEnemy_readLockOn`, `Pl0000_requestHintButton`).
  - **Captures** `progress/2026-10-05_13b_enemies.mp4` (30 s, `pa10_13b.input`, white HUD,
    BGM / SFX: Gekko leg cut 1.7 s, body cut + B prompt 4.3 s, Zandatsu 4.9 s, ninja run with
    two rounds deflected 12.8 s, lock-on chain on the rifle soldier, rocket explosion
    13.9 s, rifle soldier cut 15.6 s, second rocket, RPG soldier's leg off 20.1 s),
    `_13b_enemies.png` (4x4 frames).
  - **Gaps** (§7 row 13c): caution manager, gun cover tactics, bullet objects, the exe's
    cut permission / `CutInfo`, the Zandatsu's own prompt request + camera, enemy EST PART
    types, lock-on update details, `em0140` / `em0220`, triggers. Next: Bosses (RAY, Sam).
- **2026-10-05** — **Bosses part 1: Metal Gear RAY (subsystem 14) ✅** (`docs/bosses.md`).
  - **RAY** (`enemy/ray.rs`): `Em0200`'s action table from the exe. The think tables are
    `0x00AF91B0` / `0x00AFFFF0`, with near / mid / far patterns and difficulty limits.
    - Moves and attacks: walk, hops, leap, charge, roar, stomps (foot by distance),
      shoulder missiles, barrage, arm slam / stuck, blade slam with the 60 f world slow,
      head laser, laser 2 sweep, arm missiles, tail, jump / body press, reactions.
    - Hit points, part pools (`0x26` / `0x27` / `0x28`) and the weak state (`+0x2F90`).
    - Hit kinds (vtable 76) and capsule hit bodies by part.
  - **QTE** (`0x00B00770` + `boss/`): the weak blade slam parried → paired motions.
    - Raiden plays `Pl0010_*` from RAY's DAT on locator `0xF00`.
    - X / Y mash weight (+2 a press, −0.1 a frame), throw, lift, the `RUNSLASH` run up
      the arm, the arm cut in 0.0421 slow motion, teleports, the arm's meshes hidden, the
      `qterh` cap shown.
  - **Roof** (`Em020a`): attack cycle (laser, missiles, move), the missile stream, the
    missile run (`boss/missile.rs`: hop targets within 12 m / ±60°, hop curve and
    progress from the exe), the last paired event with mash, the free cut in Blade
    Mode, RAY cut in half.
  - **HUD / music**: the `hud0022` boss gauge "MG RAY <MOD.>". BGM events on object 0:
    the vocal layer at both QTEs (`bgm_MG_Ray_QTE_enter`, `ray02_2` / `_3_start`), the
    Zangeki SP enter / exit, Disappeared.
  - **Also**:
    - Stage union ids (`pa15:btl_ray01+btl_ray02_1_start`) and `subphase_starts`.
    - `CollisionWorld::invisible_wall` / `raycast_except`.
    - Scripted player acts (`Act::Event` / `MissileRun`).
    - `--boss-hp`, `--boss-start`, `--fx-known-gaps` (`fx::KNOWN_GAPS`: the `pl000f`
      206 / 333 lens flares are skipped).
    - 56 Ghidra renames (`Em0200_*`, `Em020a_*`, `Pl0000_*MissileHop*`,
      `cEnemyEnergyGauge_readBoss`).
  - **Captures** `progress/2026-10-05_14_ray.mp4` (45 s, 11 cuts of
    `pa15_ray_fight.input` and `pa15_ray_roof.input`): entrance, leg slashes, RAY
    leaping away, the blade slam's slow, perfect parry, struggle, lift, run up the arm,
    arm cut, landing; roof missiles, missile run, last QTE, free cut, halves, fade. Gauge,
    BGM with the vocal layer, SFX; mean −14.7 dB, max 0 dB. Also `_14_ray.png` (6x3
    frames).
  - **Gaps** (§7 row 14b): the left-arm QTE and the `em0201` arm, the `NEWTOWER` stream
    paths, roof cycle entries 6 / 7 / 9, the scripted end, posture blending, the proxy,
    the laser bullets, event cameras / cutscenes, the lens flares. Next: Sam.
- **2026-10-05** — **Feedback fix pass (14f) ✅** (owner items 1–5; `docs/combat.md`,
  `docs/player.md`, `docs/enemies.md`, `docs/blademode.md`, `docs/fx.md`).
  - **Weak points + Zandatsu rule**: `ui/weakpoint.rs` runs `hud0025` parts as the exe's
    `cWeakPointDispParts` (`0x00CF3100`: 10 / 11 m, lit → state 2 +
    `core_se_btl_zangeki_mark`, cut → 1 + 3, size formula), Blade Mode only. A soldier is
    Zandatsu-able only in the stun reactions `0xA0005` / 6 / 8 (`+0x68C`; 10 s lying,
    no death at 0 HP), entered from the perfect parry (mapping inferred). Datsu target:
    bone 2 or 3 at random, size 10 cm (`0x00B34E20`); the gut needs the plane within
    0.1 m (`0x00C51ED0`) and starts at the bone's world pose, scale 1 (`0x00C5F540`),
    plays `0001` at 2× → `0002` (`0x00AE4160`), rides the cut half (`0x00AE11F0`), drops
    when Blade Mode ends; glow tinted blue; held in the left hand, crushed at 3.0 s.
    Gekko target bone 7 / `et0520`; RAY's body marked during the free cut. The old
    "stunned or ≤ 40 % HP" and 0.35 m chest rules are gone.
  - **Gekkos**: `0x00CA6270` keeps a group when `Difficulty & (1 << difficulty)`; pa10's
    are Very Hard / Revengeance only; `prologGekkoAppearEvent` is only in the unused pa40
    prototype. Default Normal; `--spawn` dev-only; `very_hard` accepted.
  - **Ninja run**: `DashStatePl0010` enter / execute (`0x00BC9C70` / `0x00BDD4E0`): moving
    entry into the loop (5-frame blend), start motion + EST 9 from a standstill, gear 2 → 3
    after 100 frames (gear-up + EST 9 / 8), 10-frame release grace, lean blend node with
    ±60 side units (`0x00BA9ED0`), foot-phase choice of loops / gear-up / stops
    (`0x00BA9E10`), gear-3 slide stops with EST `0x20` / `0x21`. Mirrored map units now
    play mirrored (`Skeleton::mirror_map`, `BoneTransform::mirrored`, `Pose::mirror_from`).
  - **Footstep effects** (`player/fx.rs`): EST 10 at each ninja-run / landing / vault
    contact, 10 / 11 on the knees with RT, landings 15 / 7, gear-up, slides; type-104
    `PART`s call `EffectAttr.bxm` (core 110 / 115 / 118 dust); motion `EffectTrack`s
    moved here from `combat.rs`. The run's own EST 12 is empty (no run dust in the game).
  - **Blade Mode look** (with energy vs without): the screen tone and the slow's sounds
    follow the slow (`Pl0000_updateSlow` `0x00BC27A0`), so Blade Mode with energy is
    slowed and toned, without energy (empty bar, or the prologue, which has no energy
    system) real time and untoned; no per-costume layout exists. The 斬 kanji is a chance
    slow's (`Pl0000_slowZanDispOn`; Blade Mode's own slow passes 0): it no longer shows
    for plain Blade Mode (`Slow::zan_disp`, `start_chance`).
  - **Custom Body sheath**: `pl1013` drew flat white because `TextureCache` cached the
    helmet `pl1014`'s miss of the sheath's atlas `595199f5`; misses are no longer cached
    and the parts share one texture pool.
  - **Captures** `progress/2026-10-05_14f_fixes.mp4` (27 s: ninja run with sparks, the
    jump landing, slide dust and the lean; prologue parry → marker → free-angle cut
    through the target → spine → Zandatsu in hand → crush; the same in the Custom Body),
    `_14f_fixes.png` (3x3: Blade Mode without energy (prologue) and with energy (Custom
    Body) with the soldier marker, RAY's marker, marker / spine zooms, spine in hand,
    kick-off, gear-up, slide dust). Scripts
    `pa10_14f_run.input`, `pa10_14f_fight.input`.
  - **Gaps**: the marker list's feeding, the stun's flag producer, the gut's cloth, hand
    attach and `naizou_syo` pickup, the QuickTurn, ground attributes; `pa10_13b.input`
    needs re-timing (a weakened soldier is no longer cut whole). Next: Sam (14c).
- **2026-10-05** — **Radio dialogue (14r)**, worktree `radio-dialogue` (`docs/radio.md`).
  - **Formats**: `rad.rs` (`Codec_<phase>.rad`, versions 0 / 1), `trg.rs` (`.trg` / `.tgs`,
    versions 15–17, condition / action class tables from the factories), `bnk::Bus`
    (`Init.bnk` buses: volume, max duck, duck list). Every file of the game parses
    (`cargo test -p mgrr-formats --test radio -- --include-ignored`).
  - **Codec manager** (`0x01B36100`, `radio/codec.rs`): one sequence at a time, FIFO of 16
    without duplicates; talk = voice event + subtitle (MCD event of the line id) + face
    motion, ≥ 1000 ms and until the voice ends; waits `s.ms`; window steps open / close the
    `hud0016` face window; ended list for `CodecSeqEnd`.
  - **Triggers** (`radio/trigger.rs`, `area.rs`): sub-phase windows, delays, Sequence /
    And / Or / Disordered with NOT, Once / Time / Area (three prim kinds) / corps / flags /
    CodecSeqEnd / IsAnyCodec / difficulty; actions CodecStart / End / EndAll, FlagOn /
    Off, GenericFlag, Subphase. RAY's actions set the hint flags (`enemy::ray::flag`);
    the boss flow's beats map to sub-phases.
  - **Sound**: `mgrr-audio::bus` — routing by `OverrideBusId`, bus volumes, auto-ducking
    (VOICE_RADIO: BGM −6 floored at −3, SE −6); playing ids. Voices from `plffff.bnk`.
  - **UI**: subtitles by line event; `mgrr_ui::radio::RadioWindow` (the exe's blink / open /
    hold / close sequence, name plate, face SE); ext 500 nodes draw a texture; Boris's
    `ui0201` head rendered by a second camera (layer 1) into it with `RadioModelParam`.
  - **R-00**: pa10's 11 voice sequences (9 with triggers that hold in the port), pa15's 20
    (11 reachable in the RAY fight), pa70's 2; pa50's 3 wait for Sam.
  - **Captures** `progress/2026-10-05_radio.mp4` (37 s: pa10_000 "Take out those
    hostiles!", HINT_ATK, HINT_ITEM, the limo call with Boris's face, WALL2, RAY's entrance
    call, "Now, Raiden! Bring it down!", "Stop that blade!", "Split it wide open!"; music
    ducked under each line) and `_radio.png` (3x3 frames).
  - **Gaps** (§7 row 14r-b): codec call menu, subtitle paging, face shader / blinks,
    untraced starters, mission-flow actions.
- **2026-10-05** — **Effects accuracy (§7 14fx) ✅** (`docs/fx.md`, `docs/formats/est.md`;
  branch `fx-accuracy`). Owner: RAY had many wrong effects; R-00's smoke and fire must stay.
  - **Record hierarchy** (`mgrr-fx/src/sim.rs` rewritten): effect instances start only
    their group's records (PART+0x14, sub-id +0xC) after each record's start delay
    (EMIF+8, `0x00F12490`); spawners `esp01` / `esp02` start groups, core or own-pack
    effects; `esp18` flares start screen-space children at their projected source or
    the sun; `esp105` global flags gate spawners (`0x009D4800`). The old sim played
    every record of an EST at once — RAY's parry showed all four colour variants of
    core 006 as giant red / white swirls.
  - **Objects**: billboards, trail particles, GPU multi bursts (formula of
    `espshadermultimoveparticle*.vso`), lights (glow on surfaces), ambient volumes
    (`esp07` box around the camera), flipbook die / loop / hold, random flips, camera
    near / far / pitch fades, bone / root / world / screen / camera attachment; world
    time scale. `mgrr-tool eff-kinds` counts the types: 22 / 50 simulated, 71 % of
    records (`esp104` = hit proxies, not drawn).
  - **Drawing** (`fx/render.rs`, `fx.wgsl`): gamma-space pass before the filter with
    the blend table `0x016DFCF0` per record (alpha, additive, subtract, multiply, max,
    screen, pre-multiplied …), mask modes, soft particles, manual depth test, flare
    occlusion; textures raw UNORM.
  - **Room effects** (`mgrr_fx::stage`): `EffectArea` + `Sst` BXMs → the `.sst` tables
    playing while the camera is inside (R-00: fires, smoke columns, embers, sparks,
    sun flares, haze), with the phase scripts' area switches (`0x00D81E90`: R-00's
    thick plaza dust only before the waterway, none in RAY's fight).
  - **Characters**: `EffectTrack` effects attach to bones (`PartsNo`, `ControlType`)
    and are released when the motion changes or restarts (RAY's QTE glows stacked into
    a yellow wash); RAY's missiles fly with their own trail / smoke and explode with
    `wpb002` / `wpb003` blasts; the RPG no longer uses the laser sight as smoke.
  - `KNOWN_GAPS` emptied (the `pl000f` 206 / 333 flares draw).
  - **Captures** `progress/2026-10-05_fx_accuracy.png` (6 before | after pairs: R-00
    street smoke / fires / dust, RAY leg hits, the arena's burning building, missiles,
    QTE sparks, QTE landing) and `.mp4` (31.5 s, 1920×540 side by side: R-00 street,
    RAY entrance, arena fires / missiles, QTE; base commit `1e25891` vs this branch).
  - **Gaps** (§7 14fx-b): effect models, debris, distortion, screen post effect, camera
    shake, sound ids, unidentified types.
- **2026-10-05** — **Screen and HUD effects (§7 14s) ✅** (`docs/screen.md`; branch `screen-hud`).
  Owner: effects on the screen in reaction to play, RAY's gauge like the R-00 footage, Blade Mode
  look, instant Zandatsu refill, full-gauge electricity, the combat manual.
  - **RAY's gauge**: `Em0200_preUpdate` feeds `cEnemyEnergyGaugePrologue` (`hud_white0023`, bottom
    right: "MG RAY <MOD.>", percentage, bar) in the prologue; 5-frame blink-in + state 5
    (`0x00D2E0D0`), white life slide in hit points, 60-frame lost part (`0x00D237C0`).
  - **Blade Mode / slow screens**: core EST 0 / 2 on Zangeki enter (`0x00BD9220`), EST 0 / 1 on a
    slow (`0x00BC27A0`): hexagon frame, vignette, starburst, esp09 blur; the blue tone follows Blade
    Mode or a slow (footage).
  - **Camera shake**: `esp20` → `cCameraShakeOld` (`0x00DB1FC0` / `0x00DA3B30` / `0x00DA3CA0`) and the
    axis shake (`0x00DA39C0`); explosions, RAY's stomps and hits shake from their EST data.
  - **Zoom blur**: `esp09` with `espshaderscreenblur.pso` translated at boot (`screen/blur.rs`).
  - **Low-life redout**: `cDamageDisp(Prologue)` `hud0005` / `hud0018` below 30 % / 10 % life, its
    state machine (`0x00CEB800`), `core_se_btl_redout_in/out`, `bgm_Redout_Enter/Exit`; UI channel
    noise (`0x00CAB9F0`) for its glitch blocks.
  - **Gauges**: white boot-up timing (`0x00D3C7D0`), black batteries shown instantly with the
    colour / lost / full sounds and the full flash (node 93 + cell outlines, `0x00D2CFE0`).
  - **Combat manual**: `hud0004` from `TutorialSet.tsd` + the ckmsg bank, `TutorialStart` routed from
    the phase triggers, set 0x10 in R-00's Blade Mode, rows lit by their inputs; `0x8003` button
    icons from the `core` atlas (`0x00CF8890` tables).
  - **Tools**: `mgrr-tool uid` prints layer / noise / extension data, `MGRR_EFF_MOVE=1 mgrr-tool eff`
    prints MOVE and FWK / FVWK / sine blocks.
  - **Captures** `progress/2026-10-05_screen_hud.mp4` (30 s: R-00 fight with the manual, parry slow
    screen + blur, Blade Mode screen, Zandatsu; RAY with the prologue gauge and shakes; the redout;
    the black HUD's refill) and `_screen_hud.png` (3x2 incl. our RAY gauge over the owner's reference).
  - **Gaps**: white-gauge colours vs footage (render-list order / `cUIEx0501` grid opacity),
    `cBodyLine`, esp09 `g_Blur`, sine field meanings, `cDepressionScreenDisp`, checkpoint / ALERT /
    radar / combo-log HUDs, extensions 2 / 502 / 1000 / 1010.
- **2026-10-05** — **Front-end, saves and HUD follow-ups (§7 17 part 1)**, branch `frontend`,
  decompile-first (`docs/ui.md`, `docs/screen.md`, `docs/game.md`, `docs/re/functions.md`).
  - **Title menu**: `cTitleMenu` (`0x009B50A0`, lists `0x009A6590` / `0x009A6BA0` / `0x009A6EE0`)
    in `mgrr_ui::title::TitleMenu`: save-driven levels (CONTINUE / STORY / VR / OPTIONS / EXIT …,
    NEW GAME, the difficulties with VERY HARD / REVENGEANCE unlocks), the exe's cursor / decide /
    cancel states, the questions through `cMessWindow` (`core0002`, `CORE_SYS_MES_xx`): Exit game,
    New Game reset, Easy Assist, Play Tutorial; NEW GAME starts `pa10` / `btl_01_start` with the
    difficulty, CONTINUE the checkpoint.
  - **Pause / game over**: `cPauseMenu` (`pause0002`) and `cGameOverNormalMenu` (`gameover0000`)
    with their sounds and questions; the world stops (`ui::menus::Paused`, game tick frozen,
    frames counted); RESTART / RETRY reload the checkpoint.
  - **Saves**: `save.rs` — the port's own file under `%APPDATA%\MGRR-rs`, checkpoints at the
    phase start and `isRestartPoint` sub-phases (`0x00D4F310` / `0x00D5E5E0`), the CHECKPOINT HUD
    (`cCheckPointDispParts`, `core0011`); `StageDesc::restart_points`.
  - **HUD**: the UI text renderer decompiled (`cMsgPrimWork` `0x00CCCCD0`, `fontshader`): two
    glyph passes with a font-channel selector — the white gauge's text is cream as in footage;
    the white gauge's boot-up body lines (`hud0009` / `hud0008`); the black gauge's electricity
    (core EST 355 while charged, `0x00D426F0`; anchorless screen-space EST records now place in
    pixels, y down).
  - **Tools**: `--menu-at [title/]s:action`, `--title-menu`; `mgrr-tool uid` prints text passes.
  - **No owner captures** (owner's direction: decompile first, videos when asked); internal
    checks in `re/fe/cap`.
  - **Gaps**: §7 17 follow-ups (options and the other front-end screens, combat log / results /
    ALERT HUDs, `cUIEx1000`, render-list order, manual box opacity).
- 2026-10-05 — **Subsystem 16: movies** (+ 16b in-engine cutscenes, partial).
  - **`mgrr-movie`**: pure-Rust MPEG-1 decoder (Sofdec's 11-bit intra DC from the
    `IDCPREC` user data, MPEG-2 DC size codes 9–11), ADX decoder (5.1 + mono voice),
    `MovieStream` (frames + PCM queues), stereo mix, alpha merge. All 54 USMs decode
    (218,139 frames, audio exact); 65–81 dB PSNR against ffmpeg. The title logo no
    longer needs ffmpeg.
  - **Player** (`movie.rs`): the exe's scene event table / request / task (30-frame
    fades, `bgm_ev%04x_start`, skip), `AppState::Movie` with letterbox, audio as a PCM
    stream in `mgrr-audio`, pause / skip, event subtitles (`ui/ev%04x_us.dat`: MCD +
    `_seq.bxm` 60 Hz frames). NEW GAME → ev0000 → pa10; triggers `SceneMovie` /
    `MoviePlay` / `RoomEvent` from `.trg` (R-00: ray01 → train_start ev0020 →
    btl_sam_movie ev0030 → ev0040).
  - **Events** (`cutscene.rs`, `event_camera.rs`, `mgrr_formats::evn`): every `.evn`
    parses (53 scene + 259 phase / room); the exe's event camera translated 1:1
    (active key, InterType / InterTarget, weight + acceleration, fixed / motion keys,
    Fovy radians); Move / Effect / Se / Bgm / Control partial; R-00's pa10 gate,
    `btl_ray_ev` (cf01), waterway, roof intro and RAY's end (Raiden falling between the
    halves, glowing cut faces, embers) replace the fade stubs. Function map with status
    in `docs/re/functions.md` (33 / 50 translated).
  - **Captures** `progress/2026-10-05_16_movies.png` / `.mp4` (title → ev0000 with
    subtitles → skip → pa10).
- 2026-10-05 — **Subsystem 16b: in-engine events, executor pass** (decompile-first).
  - **RE**: the event work's per-frame update `0x00E80A30` and every executor it calls:
    fire test `0x00E76BA0` (range + `LaunchSkipAct` 2 / 3), Move `0x00E80030`
    (`0x00E76120` place sources, `0x00E7FBC0` / `0x00E7EBE0` motion naming by `Flag`,
    speed / release, hide `0x00E70980`, collision `0x009333B0`), interpolation
    `0x00E7CDD0`, Effect `0x00E7C490`, Graphic `0x00E7C560` (→ the lighting manager's
    GAD blend `0x00A28C40`) and fade `0x00E7CAF0`, Se `0x00E79F70`, Bgm, Control
    `0x00E80720` / custom `0x009325B0` (radio by name), Vib `0x00E710F0`, the camera's
    `CommonFlag` path, arcs `0x00E74C40` / `0x00E74E40` / `0x00E6F970` / `0x00E6FBE0`,
    jiggle `0x00E701F0` / `0x00E699D0` / `0x00E81F40` (tables `0x018D02A0`), and
    `cEventPauseMenu` `0x009A5930`; record layouts with offsets in `docs/formats/evn.md`.
  - **Code** (`cutscene.rs`, `event_camera.rs`): the frame in the exe's order; pause menu
    + skip; Raiden's face motions on the `pl0106` part; event GAD filter blend; screen
    fade (`UiState::event_fade`); pad rumble; roll on the game camera (`CutsceneCamera::up`);
    RAY's end camera now in Raiden's frame (it was at the world origin).
  - **Coverage** `docs/re/functions.md`: 33 / 50 → 46 / 71 rows translated (20 partial,
    5 not started). Verified headless with `MGRR_CUT_LOG` and internal captures (the
    waterway's jiggle / roll, cf01's face, RAY's end; `em0200` 149's `esp08` light does
    not change RAY's-end frames — the bright column is its flame-pillar records).
- **2026-10-05 — Effects runtime part 2** (branch `fx-1to1`, 14fx-b): translated effect
  models 11 / 12 (`esp_model.rs`: texture / UV animation, fresnel / distortion curves,
  ModelShaderJack, `Vfx*` shader key, world matrix modes) handed to the renderer as
  `ModelDraw`; shells 60; bouncing debris 32 (`esp_debris.rs`, ray callback); strips
  5 / 34 (`esp_strip.rs`); tiles 13 (`esp_tile.rs`); trails 3 / 24 (`esp_trail.rs`);
  global value 114; per-particle projection 19; `esp25` sounds posted with the exe's id
  formula; `fade_owner` (owner stops `0x00EDBE30`) for game objects. Coverage
  `docs/re/functions.md`: 152 / 426 translated, 67 partial.
- **2026-10-05 — Effects runtime part 3** (branch `fx-1to1-c`): the effect controller's
  stops (`Effects::stop_id` `0x00EAA5B0`, `stop_all` `0x00EAA6E0`; the model's
  motion-bound list `+0x7A0` traced in `0x00AA36F0`) and Raiden's state stops (Idle /
  Run enter → EST 8, Blade Mode exit → EST 0x5F); the 10 s cleanup of endless objects
  removed (a debug report remains); strips 6 (bone chain, `0x00EEDD30` bands) and 21
  (camera-facing trail); trails 27 (jitter), 29 / 50 (bone chains), 31 (rope), 33
  (bone-space history). Coverage `docs/re/functions.md`: 176 / 433 translated, 56
  partial; types 38 / 53. Not yet: 36, 44 (local screen blur), 47 (model parts), 26 /
  100 / 114 readers, the enemies' member-controller stops.
- 2026-10-05 — **Gameplay logic 1:1 pass** (branch `logic-1to1`, 11b / 13c, decompile-first).
  - **Camera** (`follow_cam.rs`): `cCameraGame` / `Camera::StateNormal` translated — the
    factor work and its ease curve (`0x00DC25C0`, `0x00DBAFD0`, `0x00DB51C0`,
    `0x00DA58C0`), the corrected `ValueFlag` groups, stick / mouse response
    (`0x00DB9880`), automatic pitch / yaw (`0x00DD0E40`), distance (`0x00DBD4B0`),
    angle smoothing and limits (`0x00DC4950`), eye height smoothing (`0x00DB36C0`), pivot
    offset (`0x00DB9090`) and the wall test (`0x00DCAD20`). Not yet: `StateLockOn`, wall
    steering, blends.
  - **Raiden** (`player/combo.rs`, `controller.rs`): the light string is the exe's random
    35-node graph with link units, the strong attack its X / Y state tree, rush and
    specials; parry from the fresh-stick buffer and target cone, the stance's bit-11 window,
    the perfect parry by difficulty (Flag1 bits 12–14), the parry hit stop; Raiden's
    blows have no hit stop (only Flag0 bits 14–16 windows); run at stick 900; air
    velocity from `Pl0000_jumpVelocity`.
  - **Enemies** (`enemy/caution.rs`): `cEnemyCautionStateManager`'s update (suspicion
    after 20 frames of sight, meter, reflex cone to battle, levels 1–4 with the exe's
    table).
  - Coverage in `docs/re/functions.md` (camera 65 %, Raiden 48 %, caution 43 %
    translated). RAY's follow-ups (14b) were not reached in this pass.
- 2026-10-05 — Rendering 1:1, part 1 (branch `render-1to1`):
  - **Light manager** (`mgrr_stage::light`, `render::lights`): graphic areas, the
    Work blend, object categories / fog indices from the object id, scale columns from
    `ShaderSign.dat` (`mgrr_formats::shadersign`), ranked room and effect (type 8)
    point lights, the fog table × `hdr_range`, the filter00 registers; all per-draw
    light / fog registers read one storage buffer.
  - **Shadow maps** (`render::shadow`): the cascade fit `0x00A45A50`, caster / Z-map
    twins of every material (`D3dShaders::shadow_pair`) on extra cameras, the
    translated `ModelShaderNewShadowReceiver` with the exe's stencil / MIN blend into
    the screen-space mask read through `Shadow_Tex_sampler`.
  - **Effect models** (`render::fx_models`): `Effects::models` drawn with the `Vfx*`
    settings; the fx-pass stand-in is off.
  - Coverage 32 / 54 rendering rows translated (59 %); the glare / `kido` / DOF chain
    is located (`0x00EBBFD0`, `0x00EBDF20`, `0x00EB0A90`, `0x00EAE060`), not ported.

- 2026-10-05 — **Gameplay logic 1:1 pass, part 2** (branch `logic-1to1-b`, 11b / 13c / 14b).
  - **Jump** (`controller.rs` `JumpWork`): `JumpStatePl0010` translated — no take-off
    speed: the air motion's root translation lifts Raiden, the proxy's gravity is
    compensated for the first 10 frames of air, landing from `GroundTest` (0.36 m) once
    descending, FreeFall below the start height. The inferred 13.2 m/s is gone.
  - **Damage** (`player/damage.rs`): `0x00C04430` — reaction levels from the hit level
    (the attack's `AttackTrack` `Power`; the battle parameter's 4th int is `HitStopTime`,
    named by `0x00D75D00`), light-hit / flinch counters, the 300-frame weight window and the
    stagger, air knock-downs, knock-backs / knock-downs with get-ups, death, low-life hit
    stop. The soldiers' Power-0 slashes no longer stagger Raiden (the exe's rule).
  - **Attacks**: the directional attack `0x61`, the stick command detector `0x00B84E50`,
    the skill-gated dash / reverse / hold attacks (locked on a new save); **QuickTurn**
    from the ninja run's flick test (the inferred ground-rate reversal is gone).
  - **Zandatsu**: 10 m reach with the B prompt, the short Zandatsu (`8571..8573` / `8585`)
    for a spine ≤ 1.8 m up, else the `8550` jump (`0x00BE6620`).
  - **Enemies**: the caution manager's group messages to the corps (notice / battle)
    replace the inferred 30 m alert. Located, not translated: drop-back stack, noise,
    sight sharing, bullet objects (`0x00AE8970`, `0x00AD3BE0`).
  - **Camera**: `CameraFactorEnemy` lock-on records read in full with the group fallback;
    `StateLockOn`'s update structure mapped (its screen-space helpers not translated).
  - **RAY**: roof cycle entries 6 / 7 (side steps, `0x00555980`); 8 / 9 located.
  - Coverage (`docs/re/functions.md`): camera 23 / 34, Raiden 25 / 41, caution / guns
    9 / 23, Zandatsu / cut 0 / 4 (3 partial), RAY roof 2 / 5.

- 2026-10-05 — **Gameplay logic 1:1 pass, part 3** (branch `logic-1to1-c`, 11b / 13c / 14b).
  - **Blade Mode plane** (`player/blade.rs`): `0x00BD43F0` translated — root + 1.35 m up,
    roll = the screen line's angle + π, the aim pitch `+0x374` (±84°), Raiden's rotation;
    it is the cut's plane *effect* (kind 5, ×2), the port cuts with that plane (the
    sword's cutter was not located; the camera-plane inference is gone).
  - **Bullets** (`enemy/gun.rs`): the bullet description and pool read out; rifle round
    0.8 m a frame, drag 0.998, range 100, damage 3, spread ±1.5° / ±3.5° off screen; rocket
    1.2 m a frame with the 0.96 decay + boost, homing (min(0.1 × angle, 3°)), range 300,
    exploding at its end; RAY's pod bullets (`0x00ADAA00`). The inferred 90 / 30 m/s
    are gone. DEVIATION: aimed at Raiden (the gun's aim layers are not blended).
  - **RAY roof** (`enemy/ray.rs`): actions 8 (`0x00556010` pod salvos) and 9
    (`0x00557130` arm shots) translated with the gun bone's pitch and phase flag 0x33;
    our stream action moved off id 0x108.
  - **Enemies** (`enemy/caution.rs`): sight sharing (`0x00A88C40`), the search-point
    stack (translated, not fed), the `SetInfo` views over rows 1 / 2 only when their
    distance is above 0 (`0x00B2EC00`).
  - **Raiden**: reaction rules for levels 7..9 (`0xD1` / `0xD4`) and the knock-flying
    behaviours' data (not driven: no attack sets those hit flags); the short Zandatsu's
    `Datsu_Blend` node as a real 3-way blend.
  - **Camera** (`follow_cam.rs`): override slots, the state blend and the hand-held sway
    translated as functions (not driven); `StateLockOn`'s frame read, not translated.
  - Not reached: the lock-on update, wall steering `0x00DCC900`, the noise test, RAY's
    18 m proxy filter, the left-arm QTE / `em0201`, the `NEWTOWER` paths.
  - Coverage (`docs/re/functions.md`): camera 23 → 26 / 34, Raiden 25 / 41 → 25 / 42
    (15 partial), caution / guns / bullets 9 / 23 → 15 / 31 (13 partial), Zandatsu / cut
    0 / 4 → 2 / 7, RAY roof 2 / 5 → 3 / 6 (0 not started).

- 2026-10-06 — **RAY roof run + left-arm QTE** (branch `ray-roof-run`, 14b; second PC
  `AlexDesktop`, decompile-first with a headless Ghidra query script).
  - **RE**: the roof body's hit handler `0x0054F6A0` (hit points < 11 → 10, action 0xE,
    RAY to (310, 17.45, 212.5), phase event 2), its message handler `0x00547250`, the
    run's salvos `0x0054B430` / `0x0054BC30` (lane table rebuilt from x87 stores),
    bullet kind 4 `0x00AD97E0` (RAY's arm missiles: launch, homing, the landed-on
    stop), `pa15`'s sub-phase scripts (`0x00D66830`: `btl_ray02_2_start` → `0x00D59630`,
    which starts the left-arm QTE at z 182.5 via `0x00B8FBA0`), the QTE's RAY side
    `0x00558D60` and Raiden's side (`Pl0000` `0xF8` `0x00548800`, Raiden's action
    table at `0x00C054D4`), Raiden's ride `0x00BA5950`.
  - **Code**: `Ray::start_run` / `run_pods` / `run_loop` / `arm_qte`, `missile.rs` kind 4
    for every arm missile (RAY01's too: the inferred 50 m climb is gone),
    `Stage::ArmQte` in `boss_tick`; `--boss-start run|arm`; example
    `pa15_ray_run.input`. The inferred half-hit-point stream trigger is gone.
  - **Coverage** `docs/re/functions.md`: roof 3 / 6 → 4 / 20 translated, 11 partial,
    5 not started. Verified headless (9 hops → QTE `9050`..`9083` → the end) and by a
    capture. Gotcha: the exe never registers QTE area id 5; message 0xE comes from
    the phase script, so search `pa15.cpp` scripts before calling content unused.
- 2026-10-06 — **Soldier gun aim** (branch `enemy-aim`, 13c; second PC).
  - **RE**: the aim `+0x1590` (`0x00B295A0` / `0x00B297B0`: pitch bone 5 → target × 4/π,
    ±1, eased 0.1) and the waits / walk as 1-D blend nodes (`0x00B2AB60` "ASS WAIT",
    `0x00B2AC70` "ASS WALK", `0x00B2AFC0` "RPG WAIT": `FUN_00A9F4C0` + three
    `FUN_00A9F600` children whose 4th argument is the position −1 / 0 / +1,
    `FUN_00A947E0` the parameter). The rifle wait's centre is `2402`, not `2405` (that
    is the −1 child).
  - **Code**: `Soldier::update_aim` / `play_aim` (as `motion::Lean`); rounds and
    rockets leave along the gun's bone-0 +Z instead of at Raiden's chest. Debug log
    `RUST_LOG=mgrr_game::enemy=debug` prints each shot's angle off Raiden (1–5° in
    the 13b scenario).
- 2026-10-06 — **Fix: NEW GAME had no enemies and no way out of the plaza** (branch
  `fix-new-game-enemies`). NEW GAME starts `pa10:btl_01_start`, whose sub-phase has no
  `EnemyRequest`: the soldiers come from the triggers' `EnemyByNumber` (0xE), which the
  runner skipped, and the plaza's barrier (`ra03_bar_ATARI_COL`) was always solid. Now
  every corps a phase's `.trg` requests is placed at load and held hidden (wave
  `HELD_WAVE`) until its `EnemyByNumber` (`enemy::CorpsRequests`); `BattleAreaOn` /
  `BattleAreaOff` (0x92 / 0x93) switch the `_bar_` bodies (held off at load). Checked
  headless: btl_01 → corps 0 → killed → btl_01_end → road_start, barrier off, corps 1.
  DEVIATION: the area → barrier link is not traced (every `_bar_` body follows any area).
- 2026-10-06 — **Jetstream Sam, part 1** (branch `sam`, 14c; second PC). `Em0020`
  (`enemy/em0020.rs`) from the exe: the R-00 rules (3000 hit points held every frame,
  the clock and its marks from battle parameters `0x57` / `0x58`, distance bands), the
  idle / taunt / battle wait / turn thinks, the attack picker `0x004334E0` and its
  R-00 branches, slashes, rush, combo, thrust, lunge, run-in and dash, the damage
  records (flinch → guard stance → counters, knockback, parried recoil), the finish
  (phase flag 7 → room event `cf00`). `pa50.cpp`'s sub-phase script and steps
  (`radio::pa50_script`): fight 2 at half life ending in flag 0xE (ev0040), the duel
  flag 0x10 with Raiden at 1 hit point. Also: `mgrr-tool trg`; pa50's empty `ra43.dtt`
  loads. Coverage `docs/re/functions.md`: 17 / 34 translated, 15 partial, 2 not
  started. Gotcha: `DAT_01BEA090` bit 0x10 is Sam's duel, set by `pa50.cpp`; phase
  flag 0xE comes from a phase step with no xrefs (`0x00D47AA0`), found by searching
  the call sites of `0x00C81E40` with `PUSH 0xe`.
- 2026-10-06 — **Effect renderer faults** (branch `fx-faults`, second PC; `docs/fx.md` "Fault
  fixes"). The giant mirrored wedges on slashes and the parry slow's full-screen warps were
  shimmer quads drawn at full alpha: without a mask texture the mask slot is the colour
  texture (`0x00F26B40`), not white. The white glow on Sam / the floor after his finish was
  the `esp08` glow sprite (the exe draws nothing for lights, `0x00F00AD0`) of pl000f 368,
  which also never ended (released effects now stop their owner-ended objects). The long
  white sheet beside pa50's train was R-00's sea, drawn always: water models now show only
  while a room effect draws them (`011.sst` sea, `004.sst` waterway). Checked on pa10 / pa50
  captures and against the owner's retail copy (hit arc + zoom blur).
- 2026-10-06 — **Sam, part 2** (branch `sam-2`, 14c; second PC; `docs/bosses.md`). His dodges
  from the exe (`0x0041D7E0` under attack, `0x0041BE30` choice with the four probes of
  `0x0041D320`, the side `+0x1104`, dodges `0x80000`..`0x80002`, cornered `0x80005`, the
  dodge slash `0x3000F`). After his finish a lethal blow knocks Raiden back instead
  (`0x0041EE70` arms `+0x10B8`, the hit hook `0x004213B0` forces `0xC9` and sets `+0x121C`),
  which ends fight 2 (`0x0041DBB0`, both branches now). The duel: `TeleportIndex`
  (`pa50_pos.bxm`) puts Raiden in front of Sam; `pa50`'s step 4 (`0x00D51AB0`) ends it
  after Sam's knock-back with ev0042 (phase `0xF07` not ported: then the title). ev0040
  now returns to the stage at `btl_sam_2_end`. Gotcha: Sam's `AttackTrack` `Power` is 0
  everywhere; his knock-backs come from the hit hook, not the hit level.
- 2026-10-06 — **Sam's grabs** (branch `sam-3`, 14c). His hit hook (`0x004213B0`) turns the
  thrust / lunge / counter into the grabs `0x30015` / `0x30017` / `0x3002A`; Raiden's side
  (`0xF0` / `0xF1` / `0xF7`) plays `em0020.dat`'s `Pl0010_92b0` / `92c0` / `a648`+`a649`
  placed by their root on Sam, takes parameter `0x18` / `0x35` damage on Sam's flag-56
  windows (one-frame windows: search the time range crossed, not the current frame), then
  gets up or dies (`enemy::sam_grab`). `MGRR_SAM_PICK=<hex action>` forces Sam's picks.
- 2026-10-06 — **Playtests** (`docs/playtest.md`, `tools/playtest/`, `--playtest`). Every build is
  played by 20 headless scenarios + 3 windowed frame-rate runs before release. First run's fixes:
  the enemies' hit records (class attack builders, vtable +0x130: level 5 default, 7 / 10 and the
  `+0x8C` / `+0x90` flag words per `No`; `enemy/hits.rs`) replace `Power` as the hit level, so
  enemy blows flinch / knock Raiden back as in the exe; per-difficulty damage for every class;
  RAY's laser hits once per shot; no hits on a dead Raiden; floorless enemies keep their height;
  32-bit cube maps (effect model reflections) and 16-bit DDS formats load; Gekko `other` = self.
  Frame rate: shadow-caster / Z-map twins are frustum-culled (RAY's fight 41 → 21 ms a frame).
  Profiling: `--exit-after N`, `MGRR_RENDER_DIAG=1`, `--features bevy/trace_chrome` + `RUST_LOG=info`.
- 2026-10-06 — **Sam: wall leap and duel repel** (14c). `0x30021` is a wall leap, not a throw
  (`0x00429D20`: to the walkway's side, up, a dive at Raiden; `0x00AC80A0`'s first argument is the
  **root-motion scale**, not the playback rate); picked in `0x0041BE30` by a chance with the
  camera's `+0x1E4` (`DAT_01BEB8C0` = the camera). In the duel's first 700 frames Sam's blows
  repel Raiden (`0xF3`, `0x0041B990`) without damage; Sam waiting after that is the exe's.
- 2026-10-06 — **Lock-on camera** (`lockon_cam.rs`, 11b). `Camera::StateLockOn` translated from
  `0x00DD1CF0` and its ~40 helpers: three views (main / mirror / escape) of the Raiden → enemy
  line, screen-space framing (`0x00DBF6E0`), turn-in / direction window / look rows / distance /
  height under two eases, wall flips by sphere casts, the 0.08 spherical blend. Gotcha: the
  view struct is `+0x10` flags + a projection frame (viewport, proj, view, eye `+0xA0` …); its
  `this` is `view + 0x10` for the screen helpers, `view` for the steps.
- 2026-10-06 — **Enemy item drops** (branch `r00-enemies`). `enemy/item.rs` from the exe: the
  class drop `0x00ACF6E0` (once per set slot, gut taken, `ItemAlias`, rate tables
  `<class>_ItemRate.bxm` + keys `0x00B347F0` / `0x00B67800`, roll `0x00950700`, ground check
  `0x009568F0`), `itemlist.bxm` / `ItemGenericParam.bxm` / `ItemCureParam.bxm` with the exe's
  defaults (`0x0094EAF0`), the viscera item `It0500` / `It0510` (splash, fall, landing, glow,
  pick-up volume 1.5 × 2 m, life + energy gain, blink / vanish). R-00's blade soldiers carry
  `ItemAlias` FallViscera (the radio's "self-repair units"); `SetInfo` now reads `ItemAlias`,
  `Free0`, `DropItem*`, `VisceraTableNo`. Gotcha: `0x0094DF20` looks items up by `Id`, the
  possessions / `ItemAlias` by the `Alias` hash; rate-table items other than viscera
  (InfoChips etc.) are rolled and logged, not spawned yet.
- 2026-10-06 — **Em0010 blade fight 1:1 + deflect effect** (branch `r00-enemies`). The blade
  thinks by action (`0x00B54DB0`, strafes `0x00B55850` / `0x00B55C60` / `0x00B56070`, run
  `0x00B56420`, run-to `0x00B567C0`) run before the action; sight = the caution manager's
  suspicion bit, kept at level 4; the four move-area probes (`0x00B37D40`) and the wall check
  gate strafes; turns / steps / slashes / `SetWait` / the waits from their handlers (the jump
  slash scales its root motion, not its speed; the run has no 3 m stop). Deflected rifle
  rounds use the exe's hit effect: `EffectAttr` call 1286 (the bullet's `AttrCallId`)
  attribute 230 → core 66 (`0x00AA07C0`), not core 52's full-screen flare. Gotcha: thinks
  test step 0 (= the action's first frame), so they run before the action handler.
- 2026-10-06 — **RAY: the left-arm QTE's Blade Mode, the roof's props, Em020a triage** (branch
  `r00-ray`). Raiden's `0xF8` window (`Pl0010_9050` flag 0x20, battle parameter `0x104`: a
  140-frame 0.01 slow with 斬, LT in (1, 90)) → `0x00B89C20` → action 0x46 → kind `+0x40C8` = 8 →
  `ZangekiEventQte` (0x34, event `0x24`: `ZangekiIdle`, LT does not end it; `Et000d`'s `9051` / 15
  frames / action 0x37 `+0x87C` do) → back to `0xF8` step 4 and RAY's step 4 (`Blade::event`,
  `Controller::start_event_blade`, `boss::arm_window`). The bell tower `Ba0017` (`boss::props`):
  skinned from `ba0017.dat`, felled by `btl_ray02_2_start`'s script at z 117.5 (`0001`, pieces pulled
  toward Raiden), put back at 102.5 / the QTE. `TOWER` (`Ba0012`) and `Ba0105` read: nothing of
  them moves in R-00. The 70 untracked `Em020a` functions triaged. Gotchas: `+0x40C8` is Raiden's
  kind, written by many states (8 = event QTE); `0x0051FFD1` belongs to `Em01a0` (not R-00);
  `+0x3F04` / `+0x3F10` are the run camera's look point, not hop targets nor a radio bar.
- 2026-10-07 — **Blade Mode cutter and debris physics** (branch `r00-ray`, 12b). The cutter is an
  object, `Pl001c`: `0x00BB9F50` builds the plane matrix (the frame the plane effect uses) and hands
  it to the blade (`0x005EE330`); `Pl001c` stands there and sweeps its `AttackTrack` shape 3 (10 ×
  0.5 × 0.3, half a turn about the normal), sending the cut to what it touches (`0x005EFBF0`). Port:
  `CutCommand::in_cutter` (10 m disc in the plane) for Blade Mode cuts. Debris
  (`BehaviorDebrisBase`): friction 0.5, restitution 0, angular damping 0.05, mass ≥ 0.05, the push
  −m·(n.x, 0.2 n.y, n.z) from the mean cut-face normal (`0x005E1870`), life 10 s with the last 2 s
  fading and collisions off at alpha 0.8 (`0x005DDA00`), at most 400. Gotchas: `0x00BD43F0` is only
  the plane *effect*; the cut runs as a staged job (`0x00A1CD90`) and creates object `0x42000` per
  piece; `hkpRigidBodyCinfo` friction is at +0xA0 and restitution at +0xA8 (`0x0118F7B0`).
- 2026-10-07 — **Enemy cutting from `CutInfo` + the combat log** (branch `r00-enemies`). Soldiers
  are cut as the exe judges them (`enemy::cutinfo`): `CutInfo.bxm` boxes, per-half box states
  (`0x00976700`), `Em0010_cutEvaluate` `0x00B392C0`, the main piece `0x00ACF1D0`, the kind's
  reaction `0x00B4C530` (death kinds slice the body into debris; legs `0xA001A`, arms
  `0xA001B` / `C`, feet `0xA001E`, belt `0xA001F` keep the soldier with its lost limb segments
  hidden). Any Blade Mode cut whose cutter disc reaches a soldier cuts it, healthy or not (the
  20-damage "healthy torso" deviation is gone). Enemy debris gets the exe's push (`cut_push`).
  The game work's chain (`crate::gamework`: hits `+0x34`, parts `+0x38`, kills `+0x44`, 6 s timer
  `0x00C2C2D0`) feeds `cChainCombo` (`mgrr_ui::chain`, `hud0039` "COMBAT LOG": PARTS / KILLS
  counting up). Gotchas: `ClsInfo`'s `VertexNum Index` is the box's *slot* in `BoxList`
  (0..39), the box checks (`0x0043F830`) take the box *index*; `hud0039`'s HITS row (id 1) is
  hidden at setup and never shown; a hidden UI node hides its children (`0x00CF6B20` skips
  nodes deeper than a hidden one); the parts' code positions (`+0x360` / `+0x364`) are
  offsets from the file's.
- 2026-10-07 — **Blade Mode from the docs, part 1** (branch `r00-ray`, 12b). The cutter's reach
  (`mgrr_cut::cutter`): the request's sphere (3 m, 5 m in some states) per cut box with the exe's three
  tests (`0x00973B50`), replacing the 10 m disc; stage objects' cut boxes from the WMB4 cut section
  (`+0x6C`, `mgrr_cut::wmb::CutData`); cuttable = the cut-control rule (`0x009FD240`: cut data, radius
  ≥ 0.1), so `ba0053`, `bm00b0`, `bm00c3` (no `DRInfo`) are cuttable too; `_param.bxm` flags
  (`ObjParam`, `CutZanMode` honoured); the `DRInfo` damage work (`DamageWork`, fed by `ObjectHits`);
  the debris manager (`blade::debris`: Blade Mode's end explodes R-00 soldiers' pieces at once — `Em0010`
  has no `DebrisExplodeParameter`; queues / delays for the 22 classes that have one); cut-face effects
  (`EffectAttr` call 0 per face); the debris fade drawn through `prefogcolor_enhance.w`. Gotchas: an
  object's cuttability comes from its WMB cut section, not its `DRInfo`; `prefogcolor_enhance` (c77)
  `.w` is the model shaders' output alpha; `debrisExplodeParameter`'s unit k belongs to class k of the
  list at `0x018865B8` (unit 0 is the Gekko's, not a default).
- 2026-10-07 — **RAY's end and hands from the exe** (branch `r00-ray`, 14b). The end is scripted
  (`0x0054C9B0` / Raiden's `0xFB` `0x005495E0`): after `90a2` RAY plays `0x8B` `90a4` and hides, the
  split body `Em020b` (`em020b.dat`) shows and plays `0x8F` `90ac`, phase event 4 at frame 490 — the
  Blade Mode free cut is gone. RAY's hands as objects (`boss::props::RayProp`): `Em0200RightHand`
  (`em0201`: `0000` → `90c5` / `90c6` / `90c7` in QTE1, `m017_01` shown when the arm comes off) and
  `Em020aLeftHand` (`em0205`: `9050`..`9054`, the left arm hidden from the QTE's start, deleted on
  `9054` frame 142). Roof: the side steps slide only in their start unit, by the exe's `_CIpow` rates
  (0.2 / 0.3, read from `0x0163E060` / `0x0163DE18`) to the lane − 3 m; the salvo stops on Raiden's
  stagger (`vtable +0x354` = action `0xD0`). Read, not ported: the tower (`0x0054A690`: needs Raiden
  on a tilted face), the stream's paths, the laser bullet object (`0x00AD09E0` / `0x00ACAF30`), the
  hand's body chains. Gotchas: animation map ids are decimal in the BXM (`0x8B` = 139 = `90a4`);
  `_CIpow` takes ST1 ^ ST0, the doubles `0x3FC99999A0000000` etc. are the bases (0.2).
- 2026-10-07 — **R-00 enemies from the docs** (branch `r00-enemies`). Raiden's hit records
  (`raiden_hits.rs`, looked up by attack number with `BattleParams::by_key`; the old lookup by
  record id read the wrong rows) reach the enemies through `Brain::raiden_hit`. `Em0010_onHit`
  ported as `Soldier::on_hit`: the guard stance and its block / counter (`0x110001..3`,
  `0x10003`), the guard rolls and chance by difficulty rank `+0x1B60`, instant kills, and the
  reactions `0xA000B` / `0xA0015` / `0xA000C` / `0xA000F` / `0xA0014` / `0xA0017` / `0xA0018` /
  `0xA0012` → `0xA0009` / `0xA0019` / get-ups `0xA0010` / `0xA0011`. The invented "stagger
  gauge → heavy hit" is gone (`+0x174C` is never read). The guns' shot motions play on layer
  2 (`0x325` / `0x327`). Battle areas follow their own `_BA%03d` bodies through the battle
  region manager (`0x00401DE0` / `0x00401EB0` / `0x00401980`). Gotchas: `0x00AC8170` is
  "the attacker is Raiden" (`+0x4C0` bit 0x10, set by his init), not a facing test;
  `0x00AC4780` returns the difficulty; Em0010's `0x10003` shares the jump slash's handler
  with unit `+0x19A2`; looping units end the exe's waits when they wrap (`loop_done`).
- 2026-10-07 — **Enemies, part 2** (branch `r00-enemies`). The Hard strafe / wait flip
  (~1,250 requests a minute) came from `+0xDD4` bit 22 being taken as always set: it is
  `0x00B3FF10`'s "target point straight ahead", cleared when the target is out of sight
  and the navigation has not arrived (or in sight beyond 20 m); the thinks' turns, lost-target
  strafes and the run-to depend on it (`Soldier::direct`; Hard fuzz run now ~110 requests).
  Hit stops on a hit / block, 2 / 5 / 8 invincible frames, the block push and the dying
  soldier's hold + vanish (`0x00B345B0`) from the exe; the Gekko's hit handler `0x00B6BE30`
  with Raiden's records (`Gekko::on_hit`: leg counter → `0x60000`, damage stun meter, heavy
  hit only for kind 0x56 at level 10, `0x60003`). Gotcha: `BehaviorAppBase` vt +0x220 is
  the invincibility timer `+0x8D8`, not a gravity factor (the docs' "gravity 5" was wrong).
- 2026-10-07 — **Enemies, part 3** (branch `r00-enemies`). `pa10_enemies.input` re-timed (perfect
  parries at ticks 223 / 474; the prologue gives no spine, so its Zandatsu is only attempted).
  Gekko: armour breaks by part (`0x00B67A90`), the hit part from the touched hit body (inferred
  bone chains), `0x60002` / `0x60006` / `0x70007` / `0x80003`. Sam: Raiden's records through
  `0x00434F00` (`Sam::on_hit`), hit stop, invincibility from his handlers' vt +0x220 calls. Sam's
  "gravity" rows are velocity decay (`+0x894` −= 9.8 / (dt × 60) × n), not vt +0x220.
  Unresolved: the launch's `+0xA20` / `+0xA24` (written by the reactions, no reader found in the
  engine or enemy code).
- 2026-10-07 — **Enemies, part 4** (branch `r00-enemies`). The enemies' attack power is read by
  the battle parameter's `+0x2C` key (`0x00AC8520` → `0x00D75420`), not the record id: soldier
  attack 4 deals 40 on Normal (was 60), Sam's counter grab 60 (was a 100 fallback). The victim's
  result word for Raiden's `+0x27D0` comes back from `Brain::raiden_hit` (`HitReply`). Sam: the
  counter throw `0x30019` with Raiden's `0xED`, the dash / wall-leap invincibility steps mapped.
  Gotcha: enemy `battleParameter` tables hold two kinds of records — attacks keyed at `+0x2C`
  and plain parameters by id; `BattleParams::get` is only right for the second kind.

### 2026-10-08 — Codex: RAY part QTE and sword cuts

Merged r00-enemies and r00-ray into main locally; new fixes remain uncommitted.
- Sword cutting now includes isolated planted missiles, and NinjaRun slash overlays
  3f60/3f61 supply swing identity independently of the base run. Regression test covers
  once per swing, airborne exclusion, and retry after miss without scenery/pieces.
- Original 00BDD4E0 restarts layer-3 helper 146 on active buffered slash combos; fixed.
- Part Blade Mode restores aim_yaw as well as yaw. During cutting the aim camera owns
  the view (DEVIATION: authored Et000d camera still unported). Forced part captures also
  enter the reaction required by qte_area. Blade-slam area now displays B+Y prompt.
- Successful part cuts now deal original completion damage. 00AF6E90 loads offsets
  1FD8/1FDC/1FE0/1FE4 from float parameter IDs 2E/30/2F/31 through 00AC8570,
  difficulty via 00AC4790. 00AFFFF0 uses head=2E, tail=30, leg and leg weapon=2F,
  arm weapon=31; vt+30C (00A8EE30) subtracts damage, then completion clamps HP<2 to 1
  and sets weak flag14. Previously Rust only changed meshes/flags, never HP.
  Actual Normal data: head/leg/arm weapon 850, tail 1000. Do not use HP integer column.
- Tests: 100 game +20 fx pass, 27 game tests ignored. Explicit ray_assets passes against
  installed data and verifies positive part damage. Attack-key test and beam assertion
  absolute-error fixes are included. git diff --check passes.
- progress/2026-10-08_codex-part-after.mp4 visually checked: camera now faces armor while
  cutting, cut=true, returns at tick1036. That recording predates damage implementation.

Unfinished: weapon regions 13/14/17/19 have no cuttable target; completion only checks
sliced armor debris, so follow-up windows repeat. Missile repair drops unimplemented.
00AE5AD0 arms +7B0 cut object via +108(1), +114(+B9C), removes missile when +8 is true.
Generic bullet callback 00ACCB40 dispatches 00AC5D00 using +1120, default -1 in startup;
writer/cut-specific reward remains unknown. Do not assume alias23A6F56D is the reward.
Et000d 005CF880 actions25..34 end on motion end OR LT release OR optional timer, then
005CBEF0 delay and action37 sets +87C. Rust still ends on Blade Mode exit. 00BD1D40
constants30/50 are CAMERA ANGLE LIMITS, not cut radii. Attack selection not retuned.
Natural blade-slam entry, full phase-one QTE completion and broader Blade polish remain.
Read-only Ghidra evidence: ignored re/codex-qte*.txt. Use relative output paths for
analyzeHeadless (absolute paths containing Steam's parentheses break .bat parsing).
- Final release rebuild passed. The damage capture
  progress/2026-10-08_codex-part-damage.mp4 logged region16 cut=true,
  HP 3000 -> 2150 at tick1036, then returned to combat. This validates the
  850 damage through the actual armor-cut/part-completion path.

### Playable WIP package follow-up (2026-10-11)
- Follow-up weapon regions now spawn cuttable original wp0200/wp0201 bind geometry;
  left weapon capture confirmed cut=true and HP3000->2150. Full cRayBattery AI and
  animated gun behavior remain unfinished. Latest approach position moves outside
  the weapon bounds; compiled but not visually rechecked.
- Planted missile cut now drops one mechanical repair unit; capture verified drop
  and pickup. This implements user-requested behavior; native reward probability
  remains unresolved. Ninja-run missile fixture added but not captured yet.
- Part availability regression covers armor/weapon completion bits. Latest release
  builds successfully; game tests 101 passed, 27 ignored.
- Packaged target/publish/MGRR-rs-2026-10-11-ray-wip.zip with Play.cmd,
  Play-RAY.cmd and README. Binary includes current uncommitted changes.
  GitHub posting blocked: gh CLI has no authenticated account.

### PC QTE input and verification (2026-10-11)
- Default QTE prompts now show actual PC bindings and press/hold/repeat wording.
  Controller activity selects the existing pad art. Text is a temporary PC
  presentation until native huda530 layout mapping is ported.
- RAY's blade-slam area now consumes the existing X execution-key press; the
  F+RMB/controller chord still works. --boss-start slam exercises this entry.
- 103 game tests passed (27 ignored); final release rebuilt successfully.
- progress/2026-10-11_pc-slam.mp4: scripted keyboard X enters the real slam area
  at tick104, starts QTE at105. PC prompt screenshot visually checked.
- progress/2026-10-11_pc-qte.mp4: mouse-input phase-one sequence completed at
  tick1825 (75 presses), arm removed, returned to Idle/roof at31.5seconds.
  This sequence capture preceded the X shortcut; the dedicated slam capture
  verifies the shortcut in the updated binary.
- progress/2026-10-11_pc-ninja.mp4: Ctrl+W and LMB (no Blade Mode) sliced planted
  missile at tick56 and spawned a repair unit. State remained NinjaRun.
- Still unfinished: full weapon AI/animation, authored QTE camera/placement,
  original missile reward probability, and broader Blade Mode polish.


### 2026-10-11 RAY guns, slash deduplication and authored QTE camera

- `combat.rs`: hit-history pruning now keeps both base and overlay tracks and clears only when a track ends, rewinds, or changes loop. Previously every ninja-overlay hit was forgotten each tick. Regression test covers sustained overlay, restart and removal.
- `enemy/ray.rs`: native 00AFCA49..87 scales damage by body category. Startup 00AF7082..B8 loads 2A body, 2B core, and **2C for both armored legs** (not 2D). Normal leg scale .8; exposed parts use 1. Name-to-category mapping remains inferred from hit-body names and armor flags.
- `boss/battery.rs`: original wp0200/wp0201 models and animations attached to native bones 111/110/112/113. Native wait/open/fire/close, 60-round magazines, 10-frame refill, 6..8-frame normal cadence. Sound from core SeBullet IDs17/18: em0200_se_atk_armgun_fire; muzzle EST wp0200:1 / wp0201:0 from EffectBullet. Parent action enable schedules, projectile spread/sweep, roof-run behavior remain approximate; this is not a full cRayBattery port.
- 00B00770 steps 16..21 force the right arm battery and refill it: 00B01004 uses owner+1C80, initialized at 00AF7ED0 and attached to bone111 at 00AF7F11. Connected this to Qte1 and target Raiden's animated hips instead of stationary cutscene placement root.
- `boss/props.rs`: right/left detachable arm attachment at native parent bone16 (startup 00AFFE60/00AEA400), preserving prop motion.
- `boss/mod.rs`, RayAssets: sample original Pl0010 partner MOT camera eye/target/FOV tracks from em0200/em020a in the player's placement frame. Recorded phase-one sequence now shows arm slicing; fallback camera remains where MOT has no camera.
- PC prompts use original atlas PC keycaps/mouse and reticle sprites instead of plain text boxes. PC bindings preserved. Layout/pulse remains reconstructed rather than a full huda530 state port.
- Evidence kept ignored under re/codex-scales.txt, codex-qte-guns.txt, codex-battery-link-bone.txt, ray-bullet-sounds.txt and ray-bullet-fx.txt. Initial integration: 104 unit tests pass, original RAY asset test passes, phase-one QTE completes at31.5s, screenshot re/ray-arm.png shows slicing at23s. Final forced-fire capture pending below.
- Still unfinished: full tower/fall transition after left-arm QTE, complete gun enable schedules, weapon-QTE cut geometry and wider Blade Mode fidelity. Do not describe these as finished.
