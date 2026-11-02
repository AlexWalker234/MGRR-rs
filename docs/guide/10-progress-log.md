# §10. Progress log (append newest at the bottom)  (moved out of CLAUDE.md)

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
- 2026-10-12 — **Codex's work committed and trimmed** (main). Codex's uncommitted RAY part-QTE /
  battery / sword-cut work is committed (`613c790`); removed as not from the exe (owner rule):
  the planted missile's repair-unit drop and the hand-built PC QTE prompt (keycap placement,
  pulse, PRESS / HOLD text) — QTE prompts draw the native `hud0530` layout again (`5d2e077`).
  Kept: the part-cut camera uses the Blade Mode aim camera while `Et000d`'s own camera is
  unported (marked DEVIATION in `boss/mod.rs`).
- 2026-10-12 — **Big files split into modules** (main, pure move, no behaviour change):
  `player/controller/` (base, reactions, attacks, enter, scripted, blade_mode, air, parkour,
  tower, tick, jump, tests), `enemy/ray/` (base, tick, attacks, think, execute, moves, qte,
  phase2, guns, damage), `enemy/em0010/` (base, tick, execute, think, guns, cuts, damage,
  reactions), `mgrr-fx/src/sim/` (base, step, children, draw). Moved methods are
  `pub(super)`; 103 + 20 lib tests pass.

### 2026-10-12 — Raiden camera / Blade Mode batch (branch `r00-raiden`, docs only)

Decompiled and documented (`docs/re/camera_raiden.md`, status `documented`), nothing
ported (stopped early for the token budget): `0x00BBC8F0` is the gate of the Zangeki
**spine aim** (three 0xE0 aim controllers on bones 1..3, ±10° pitch toward 2.6 m along
the half-aim-pitch direction), not blade-plane effects; the writers of the camera
override slots (trigger block `0x00C775F0` / `0x00C783E0`), state blend (`0x00DA8810`
callers) and sway (`cActCamFlag` "HANDSHAKE", `0x00C7FA10`) — R-00's triggers use none
beyond `CameraAngle`; the missing cases of `0x00DD0E40` (high target, airborne,
run button, `0x00DB57D0`); the wall steering `0x00DCC900` / view slide `0x00DCA7C0`;
the lock-on pull-back `+0x120` condition (Raiden grounded, vertical velocity ≤ 0) and
its step `0x00DBFE60` (tan 50°). Left to port: §2b, §3, §4 of that file; the aim
controller `0x00A83330` for §1.
- 2026-10-12 (r00-ray, docs only; stopped early for the token budget): RAY follow-ups read and
  written up in `docs/re/ray_followups.md` — the right hand's break (`0x00B00540`: Raiden's
  eight `RUNSLASH` windows in `0x00AEDDA0` set the bits that split bones `0x17`/`0x900..0x907`
  into rigid bodies of 20 kg at −3·g m/s; `0x00AE4860` is one compound body per group, not a
  constraint chain; `0x00B00100` hides a group and plays effect 0x18 / 0x19 when it lands),
  the 1-D blend node (weights linear = `Lean`; children synced by fraction of the first
  child's length — the remaining difference), head IK (bone `0x17`'s controller is never
  updated: nothing left), the lane height `+0x20E8` (a y, not z: action 2 / the move drop
  4 m, laser / steps / salvo / arm shots ease back), the stream modes and `0x00ADD9D0`'s
  control points, and the tower (`0x0054A690`, actions 0x12..0x14, `0x0054AAD0`,
  `0x00D60590`, `0x00D59E90`, `0xF9`). Nothing ported yet.
- 2026-10-12 — **Sam: finish grab, struggle, walkway leap** (branch `r00-enemies`). Ported
  `0x00425630` (`0x200004`), `0x0041A2D0` (`0x200005`), the struggle think `0x00425760`
  (transitions only) and `0x00434F00`'s finish-grab request into `enemy/em0020/finish_grab.rs`;
  the walkway leap `0x00431D40` into `enemy/em0020/walkway.rs`; the engine Bezier path
  (`0x00A56C00`, `0x00A572F0`, `0x00A57720`, `0x00A57A00`, `0x00A5E090`, `0x00A581B0`) and
  Sam's arc `0x00422440` into `enemy/bezier_path.rs`. Neither action can start in R-00 (the
  exe sets `+0x12B8` = 0 with 3000 hit points; no requester of `0x10007` exists). Gotcha: the
  exe's Simpson length uses 12 samples over 11 steps (a remainder compared with 7 always adds
  one), so a straight segment measures 32/33 of its length. Left for the next helper: the
  soldiers' cover / side walks, search / level-drop stack and hearing (`enemy/em0010/`).
- 2026-10-12: soldiers' hearing (`0x00C46EF0` / `0x00D92360`, `enemy/search.rs`) wired into the caution update (fed false), search-run arrival and end pushes ported; no level drop exists in the search functions (see docs/enemies.md).
- 2026-10-12: RAY roof lane height `+0x20E8` ported (`enemy/ray/lane.rs`): action 2 drops 4 m, the move eases down after frame 100, laser / side steps / salvo / arm shots ease y back; `move_ground` no longer follows the ground for `Em020a` (settle `0x00547760` and the head-hit interrupt not ported).
- 2026-10-12: RAY right hand breaks into bodies (boss/hand_break.rs): RUNSLASH press windows -> slash bits -> bone groups of 20 kg hull bodies, hidden with effects 0x18/0x19 near the ground; not playtested in a full fight.
- 2026-10-12 (camera): wall steering `0x00DCC900` + view slide `0x00DCA7C0` and the lock-on pull-back `+0x120` (`0x00DBFE60`, gated on grounded and `vel_y <= 0`, `PlayerStatus.vel_y` added) ported in `camera_steer.rs`, hooked from `follow_cam.rs` / `lockon_cam.rs`. Not built: work `+0x155` off switch, `0x00DB57D0` halving, readers of steering offset `[1]` / weight `[2]`; the slide's final-view write and the view yaw (offset ignored) are inferred.
- 2026-10-12 (camera): auto pitch `0x00DD0E40` high-target (>3 m above Raiden) goal, airborne unscaled velocity and airborne run-button case, and the `0x00DB57D0` yaw halving ported (`camera_steer.rs`); inferred: sign of `g` (pitch of eye-target), airborne = not grounded, target y = the camera target; `FollowCam::walk_flag` (+0x265C) is never set yet (walk action not hooked).
- 2026-10-12: RAY roof stream `+0x2268` modes 1 / 2 (`0x00551D10` incl. pod 5, `0x00552BE0` fully read incl. its second timer) and the `0x00ADD9D0` Bézier paths ported in `enemy/ray/stream.rs`; kind-9 flight and `NEWTOWER` frame not built.
- 2026-10-12: RAY's tower ported (enemy/ray/tower.rs, boss/tower.rs): think 178/151/90, tilt ramp, actions 0x12-0x14, restore, btl_ray02_2_end/_3_start flow into Raiden's fall/run, ends at 55 m; NEWTOWER objects, 0xF9 paired motion, event camera and stream 2 not built (docs/re/ray_followups.md 6b).
- 2026-10-12 (raiden): Blade Mode spine lean ported (player/spine_aim.rs): bones 1/2/3 lean with half the aim pitch (+/-10 deg limit, eased, halved on the bone), released with the Blade state; bone-frame rotation, slow-rate dt inferred
- 2026-10-12 (raiden): Raiden +0x265C walk flag traced (0x00BBEF10/0x00BA6960 set, 0x00B93700 clears per frame) and ported: Controller::walk_flag -> PlayerStatus -> FollowCam::walk_flag (halves camera yaw follow); docs/re/camera_raiden.md 2c.
- 2026-10-12 (ray): motion::Lean now keeps every blend child at the same fraction of its own length with the node length from its first child (0x00E2EAF0); RAY's stomp node clocks on unit 0x55; module doc's stale head-IK/nearest-weight lines fixed.
- 2026-10-12 (raiden): gun soldiers' cover / side walks re-read against the exe (0x00B57760, 0x00B57F20, 0x00B51D50, 0x00B47100, 0x00B57C10, 0x00B583C0): the exe has no cover behaviour; the side / back walks are already ported and match; walk thinks marked translated, the rest (patrol, lost weapon, camera link, comrade RPG, weapon switch) noted unbuilt in docs/enemies.md.
- 2026-10-12: RAY roof-stream missiles fly (kind 9 `0x00AD8570`): arc-length walk of the Bézier path, slowed by Raiden, `boss/stream_missile.rs`; tower callers still pending (`MGRR_RAY_STREAM` test hook).
- 2026-10-12 (raiden): Sam's finish grab completed from the exe: outcomes 0x200006 / 0x200007 (finish_outcome.rs), the struggle think with the X-mash presses + prompt, Sam's locator-bone placement of Raiden (Motion::sample_locator), Raiden's action 0xF5 (controller/sam_struggle.rs, enemy/sam_finish.rs); unit-tested, unreachable in R-00.
- 2026-10-12: RAY's tower is the default: NEWTOWER / ba0018 drawn (boss/newtower.rs: appear, _before/_after swap, gareki hide, tilt 0001 scrubbed by Raiden's height, bone-0 draw), keyed collision follows the leaning bones (CollisionWorld::move_bodies) so Raiden runs the face down to 55 m; --ray-tower is a no-op.
- 2026-10-12 (enemies): found R-00's caution drop: the global alert director `0x00C49270` (meter countdown, drop entries `0x00A885D0` / `0x00A88600`), ported as `enemy/alert.rs` (not wired live: Raiden's parameter loader not found); the noise adders `0x00C601E0` / `0x00C60180` have no callers, so no event posts noise (`enemy/noise.rs`, hearing stays fed empty).
- 2026-10-12 (raiden): RAY's tower camera ported from the exe: cCameraGame mode 4 (`0x00DC1AB0`, goals `0x00B7FE80`, request `0x00DC1300`, `0xF9`'s snap + 10°/20°/80° start) in `tower_cam.rs`, run by `camera.rs` during the run; the "event camera" of RAY's actions 0x12–0x14 is effect 4 (laser charge, em0200 EST 4). NEWTOWER / ba0018 Havok bodies off until the appearance (`0x00404370` / `0x00A99170` / `0x00A8F690`). Notes: ray_followups.md §6e.
- 2026-10-12 (ray): RAY's roof-stream callers wired from the exe: restore 0x0054AAD0 -> mode 1, action 0x13 step 4 -> 0x005483F0 mode 2, 90 m think stops it; NEWTOWER bone 1 matrix (0x00547990) passed to Ray::newtower; MGRR_RAY_STREAM hook removed.
- 2026-10-12 (ray): kind-9 stream missiles get their stage hits from the exe (0x00ACBBE0 capsule setup, 0x00ACB320 radius-0.1 stage sweep each frame, hit ends it next frame via vtable +0x308); the exe has no blast radius there (effect only), so path missiles hurt Raiden by contact (1.6 m, inferred) only.
- 2026-10-12 (ray): RAY hand break leftovers: the RUNSLASH blend node (units 0x115/0x11E = Pl0010_9067/9069, weight w += (target - w)*0.3 on the integer frame), GameWork::hit(0) per press, layer 0xB from the hkpGroupFilter pair table (collision_layers.rs, 0x008FD8F0) applied to the hand bodies; filter 0x80 consumer not found and bone toggles (inferred write guard) not ported.
- 2026-10-12 (r00-blade helper): owner's Blade Mode / ninja-run report investigated from the exe, nothing ported (no unguessed rule found). Ninja run + jump: the free-run input `0x00C07A90` takes a jump press (not while `+0x4170` marks a parkour move) through `0x00B94500(1,0,1)` and leaves the free run for the action jump (4, then 5), `0x0086EFB0` also requests a ninja-run jump (0x100009), so the exe allows it; our `Act::Jump { ninja: true }` (JumpStatePl0010) is not what the exe starts. Blade Mode cut damage: gate in `0x00B35B80` read (see functions.md), meaning of its record flags open. Slow: `0x00BC27A0` / `0x00B85350` / `0x00BBC0E0` match `blade/slow.rs`; effects and the camera not compared.
- 2026-10-12 (r00-raiden): Engine camera states: camera_core.rs / camera_hw.rs / camera_state.rs (look-at, view record, Euler placement, frustum planes + sphere/box tests, perspective, project/unproject, per-frame matrices, override slot/timer, snap behind, mode dispatch); 62 rows -> 43 translated, 8 partial, 11 replaced, 0x00DB8650 / 0x00DC0F70 left documented (x87 aliasing).
- 2026-10-12 (ray): RAY roof small state machines ported: head pool (0x00548500/548550/54ADC0/54AE90/54AF10/54C910/5549F0/558D10) + effect timer 0x005486C0 + foot hysteresis + lock point, roof actions 3 / 0xC / 0xD / 0x10 / 0x11 / 0x15 / 0x19 (ray/roof_pool.rs, roof_acts.rs); R2_MISSILES now fires only while a pool head is on Raiden; 25 TSV rows updated.
- 2026-10-12 (r00-perf): R-00 haze bisected to `ra00` 024.sst record 0 (esp07 ambient, 40 sprites, alpha 0.8); port matches `0x00F2F020` / `0x00F0DD70`, nothing reduced (docs/fx.md). Added `MGRR_FX_SKIP_SST`, Mesh3d counts under `MGRR_RENDER_DIAG`.
- 2026-10-12 (r00-perf): perf traced (RAY 36 ms/frame render-world bound: instance writing 9 ms + preprocess bind groups 8 ms; pa10 p50 19 ms); numbers in docs/playtest.md, no code optimisation landed.
- 2026-10-12 (r00-blade): Blade Mode cut vs blow from the exe (`blade::cut_gate`): soldiers sever only in Blade Mode with a slow mode (`0x00B35B80`: cut control `+0xC` = 1 from `0x00B53390`, `+0x810` never set, context `+0x528` via `0x00AC8350`) or record flags 0x600 / 0x40000 / 0x20000; Gekko only with armour off and a running slow (`0x00B6C7B0`); refused cuts land the cutter's record (No 0x34) as an ordinary blow. R-00 has no energy, so only Blade Mode entered during the perfect parry's slow severs; that slow now starts with the parry (`0x00B96FA0` first frame, inferred flag timing).
- 2026-10-12 (enemies): pick-up marker for ground items from the exe: `cItemTargetCursor` (`0x00D30ED0` / `0x00CBB410` / `0x00D01450`, layout `hud0002`) in `ui/pickup.rs`, fed by the viscera's registration (`0x0094D560`); no full-health pick-up condition and no probability on gut / alias drops exist in the exe (drops already follow `0x00ACF6E0`)
- 2026-10-12 (r00-raiden): Soldier corpse vanish timing: the killing blow starts the dying timer (240 + 0..120 frames, 0x00B3B5C0 / 0x00B345B0 / 0x00B3BAF0) and the death action's step 2 vanishes the body right after its motion (+0..60 frames, 0x00B3F320); the port waited a further 180 frames (about 8 s); now 4-6 s as retail (Soldier::kill, vanish_now).
- 2026-10-12 (r00-raiden): Enemy cut-section blood: the inferred core 93 + 52 (soldiers) / 50 + 55 (Gekko) per cut replaced by the exe's cut-face request, EffectAttr call 0 of the object (core 15 / 19) once per piece face (combat::section_effects, 0x00A1C5B0 / 0x009F26B0). Per-blow effect was already data-derived; Raiden-hit core 93 left (exe call not traced).
- 2026-10-12 (ray): the segue between RAY's bodies restored: after the arm cut the phase's trigger list runs on (btl_ray_ev, btl_ray01_end, city .. waterway_end, pa15.trg) instead of the director jumping to the roof; the director's Stage::Walk waits for btl_ray02_1_start and then sets up the roof (docs/bosses.md Flow).
- 2026-10-12 (ray): the arm cut's slow (90C6, TimeManager_setGroupScale) no longer draws the player's slow screen / blue tone / slow sounds: Slow::start_scripted keeps the world rate but PlayerStatus.slowed stays false (owner report; the tone was a rewrite stand-in tied to Pl0000_updateSlow, which the script's scale never starts).
- 2026-10-12 UI helper: panels (combat manual / log / results) no longer transparent: 3-/9-grid nodes drawn with uibaseshader (exe 0x00CFB8E0), not the 0501 scanline grid; ALERT counter + radar located (cRadarMap 0x00D3E590/0x00D43400, cAttentionDisp 0x00CD5A40), not ported (docs/ui.md).
- 2026-10-12 UI helper: combat log HITS counter fixed (exe 0x00D2A6E0 never hides id 1; hiding it hid the whole counter); radar = hud0512 (cRadarMapBase 0x00D258F0), ALERT digits 0x00CD6290, state machine 0x00D3E950 documented in docs/ui.md, not ported (counter layout / map texture / feed not found).
- 2026-10-12 (ray): QTE 1 slash report investigated, not fixed: during a RUNSLASH window Raiden's hips fall to the ground because Pl0010_9069 has no hips translation / root track and the blend fills it from the bind pose; the exe's missing-channel rule is untraced (docs/bosses.md, open item).
- 2026-10-12 (raiden): soldiers that lose legs / arms no longer lie still: legless `0x6000x` and armless `0x5000x` actions ported (`em0010/limbless.rs`: crawl, blade, rifle fire, turns, light hit, death), set by the cut kinds; give-up test, armoured variants and legless knock-backs not ported.
- 2026-10-12 RAY part QTE Blade Mode: landing flag 0x20 starts the 250-frame strong slow, ZangekiIdle at once (no ready pause), bgm_Zangeki_SP_Ray1_Enter/_Exit by kind +0x4C4 (0x00BFFF20, 0x00BCFF40, 0x00B92D70); stuck RAY shoulder missile is a cuttable piece (halves with the wpb002 model; inferred from cut object +0x7B0).
- 2026-10-12 (r00-enemies): Gekko actions group (0x00B63370..0x00B6CCE0): notice `0x20000` on being found (`0x2B`, then the combat wait), the second front kick `0x50001` / `0x40008` (`0x63` -> `0x64`) and the kick chain think (`0x00B6BB80`: at frame 45 of `0x50000` within 8 m, second kick, then stomp `0x50003` / `0x50004` alternately; frame-crossing test and the unmodelled parry block bit inferred), jump gated by SetFlag 0x80, hit-kind filter and SetWait variant as pure `em0030/rules.rs` (8 translated, 7 partial, 4 replaced; wire, patrol/route, jump entrance and the leg-cut thinks remain documented).
- 2026-10-12 (ray): QTE 1 slash fixed: blend-node bone sampling follows 0x00E3C4C0 (a child gives a bone channel only when it has it: per channel with node flag 0x80000, which RUNSLASH's children carry, else per bone; unweighed channels keep the last pose), so Pl0010_9069 no longer pulls Raiden's hips to the ground (motion::blend_children, Motion::channel_bits).
- 2026-10-12 (ray2): Blade Mode slow traced end to end (docs/blademode.md "How the groups reach objects"): the port's world / player rates match the exe's four cumulative speed channels; camera smoothing (0x00DAAEB0 / 0x00DC52A0) reading the world speed is the one known gap; est_dump prints shader / rate / sub id.
- 2026-10-12 UI helper (radar/ALERT, pass 2): ALERT counter = hud0544 on hud0512 node 80; display machine 0x00D3E950 (+0x00D02CD0/0x00D02F20/0x00CBDA30, setters 0x00CBD9A0..0x00CBDAD0) and digits 0x00CD6290 ported as logic in ui/alert.rs (not drawn yet); fed only by the director 0x00C49270 (modes 2/4 alert, 5 caution, 1/3 countdown x60); director params for Raiden stay 0 (loader 0x00C20290 only from the DLC player base 0x00AC2180); radar map is a render-to-texture top-down view (0x00C46690/0x00C2FD40), not a file. Open: drawing, director wiring, radar render (docs/ui.md).
- 2026-10-12 UI helper (radar/ALERT, pass 3): `hud0512` + `hud0544` drawn (`ui/radar.rs`, boot 0x00D322E0, counter 0x00D3E950) and fed by the alert director via soldier level rises (`enemy/alert.rs` `AlertState`, queries 0x00C3C970..0x00C3D150); capture matches `alert_radar.png` (red ALERT 99.99); not done: radar map render 0x00C46690, icons, director effect on soldiers (docs/ui.md).
- 2026-10-12 (ray): RAY's tower charge effect (em0200 EST 4 on RAY's bones, started at 0x12/0x13 step 2 and 0x14 frame 190, stopped with fade 60) wired; head-down think gate read from the exe; hands rows closed (docs/re/ray_followups.md 6e).
- 2026-10-12 (r00-enemies): Gekko wire / grab chain / zone request ported as pure rules with tests (`em0030/wire.rs`, `grab.rs`, `requests.rs`): `Em0030Wire` startup, hit kinds 0x32/0x33, hit records 0x16/0x17, grab, hold and pull steps, drop; start-a-grab kind to action; the 0xA0002 tug of war; zone request `0x00B68090`; Gekko execs `0x40007`, `0x30000`, `0x5000A` (wire events queued, not an entity yet). Not wired: the wire entity, Raiden's side (his Y prompt / hurt / release), the AI never requests `0x5000A` or the zone.
- 2026-10-12 (r00-perf): skinned draws are frustum-culled by their posed joints' boxes (Bevy `DynamicSkinnedMeshBounds` + margin, `render::cull_draw`) instead of `NoFrustumCulling` (935 -> 3 in RAY's fight; captures identical; render world 27.5 -> 26.1 ms a frame, `docs/playtest.md`); `tools/playtest/trace_top.py` aggregates Chrome traces.
- 2026-10-12 (r00-perf): R-00 haze re-audited against the exe (esp07 box wrap, blend 0 state, soft flag absent, area-10 flag test; setters still not found), no mismatch that adds or removes smoke; findings in `docs/fx.md`.
- 2026-10-12 (ray2): Blade Mode cut effects: a cut face asks EffectAttr call 0x100 (not call 0) and a debris explosion call 0x400 (not core 131); EM0142 / Gekko / RAY make nothing, EM0010 core 70 / EST 7; FrameCallBan (call 0: 8 frames) ported as fx::call_ban. Live effects after one soldier cut 278 -> 18 (core 015 / 099 about 110 / 146 -> 0 / 0; the 12-piece explosion core 131 x ~940 particles gone). Camera slow (0x00DAAEB0 / 0x00DC52A0) still open.
- 2026-10-12 (r00-ui, radar map, read only): the radar map is the flat mesh `ui/ui<phase>0.dat` (R-00: `uia100`, one 129-vertex mesh) drawn through a dedicated perspective camera by the matrix of `0x00C2FD40`; scale 0.00015 x zoom, base yaw +pi/2 for 0xA10; documented in `docs/ui.md`, render pass not ported yet (camera FOV, shader, mask, icon colours still to read).
- 2026-10-12 (ray2): Blade Mode camera slow: 0x00DAAEB0 / 0x00DC52A0 ease by pow(0.1 or 0.2, world rate) but are dead code (no call, jump or pointer in the image), so the live camera has no speed-dependent smoothing and follow_cam already matches; nothing ported, docs/re/camera_raiden.md 2d. Live lead: override-slot countdown 0x00DA9260 (ChanceSlow).
- 2026-10-12 (r00-ui, radar map): `ui/radar_map.rs` draws the radar map mesh (`ui/uia100.dat`) through the exe's radar camera (FOV 50 deg, near 0.1, eye (0,0,10)) into the UI pass, clipped to the 180 x 180 mask; Raiden's position / camera heading drive the matrix `0x00C2FD40`; enemy markers and the alerted zoom not ported (`docs/ui.md`).
- 2026-10-12 (r00-enemies): Gekko wire is live: AI throws 0x5000A, wire entity (wp030b), catch -> Raiden 0xE4 tug with mash prompt, hurt and release (enemy/gekko_wire.rs); verified in pa10 with a spawned Gekko; camera/weapon calls and zone producers still open.
- 2026-10-12 (r00-perf 3): identical model materials share one asset (`add_deduplicated`): RAY render schedule 23.8 -> 15.0 ms/frame, pa10 17.7 -> 11.0 ms, captures pixel-identical (docs/playtest.md).
- 2026-10-12 (r00-raiden, legless knock-backs): `em0010/knockback.rs` ports the legless `0x6000B..0x60012` (`0x00B49AA0`..`0x00B4A2E0`, `0x00B32700`), the hit handler's legless block, the give-up test `0x00B34F30` in the four limbless thinks and the `0xB000A` fade (`0x00B2F940`); the armoured variants are not R-00's; hang time and fade alpha drawing open.
- 2026-10-12 (r00-ui, radar markers): enemy markers on the radar (`ui/radar_icons.rs`: L / M / S parts by object id, box clamp `0x00CBE040`, layouts `hud0517` / `0516` / `0511`, no alert recolour in the data) and the exe's map zoom (`ZoomState`: 2.0 start, 1.0 while Raiden free-runs, 1.8 after; not alert-driven), fed by `RadarMarks` from `enemy_tick`; capture shows the soldier dots; docs/ui.md.
- 2026-10-12 (r00-blade, alert params): the alert director's parameters for Raiden are zero (only 0x00C20290 writes them, called from PlBaseDLC init 0x00AC2180 for ids 0x11400 / 0x11500; Raiden is Pl0000); with zero parameters the director drops the soldiers in three frames (0x00A88530 / 0x00A885D0 / 0x00A88600) once none in battle is in sight; applied by Soldier::director_command (gate 0x00B321D0 partly inferred, return actions 0x20 / 0x21 not ported); Params::from_table ports the DLC loader.
- 2026-10-12 (r00-ray2): esp07 box centre now uses the full 3D look direction (0x00F0DD70, camera +0x1B0/+0x1C0); area 10's flag bits 9/10 are keyboard Tab/Enter (0x01B7B7C0 = key state, 0x00DDB010), not a story flag: no start-of-R-00 setter, haze unchanged.
- 2026-10-12 (r00-ray, vitals): `player/vitals.rs` ports Raiden's life figures (max / set / refill / <10 % / <30 %), can-take-damage, kill, damage scale, jump / airborne / on-ground tests, air-dash / fall / land choices (0x00B7C980..0x00B7FD70, 24 rows); `BattleParams::int_for_difficulty` / `scale_for_difficulty` (0x00B7ED30 / 0x00B7EE70; the int column truncates like __ftol, not rounds); the <30 % hit stop uses `Life`.
- 2026-10-12 (r00-ui, radar leftovers): objective markers (`radio/objective.rs` table of `<phase>_ObjectivePos.bxm` fed by `ObjectivePosSet`; Dest / Free parts `hud0513` / `0514` in `ui/radar_icons.rs`, box clamp as the enemy parts), `DAT_01DC0EC8` = jamming flag (0 in R-00), armoured-id skip ported (cannot hit in R-00), action `0x7A` = free-run strong attack (no port counterpart, zoom unchanged); capture shows the pa10 objective on the radar edge (docs/ui.md).
- 2026-10-12 perf pass 4 (r00-perf): identical batch meshes share one asset (`render::model::add_mesh_deduplicated`, `MGRR_NO_MESH_DEDUP=1` off); pa10 mesh+material pairs 2606 -> 1824, RAY 3542 -> 3313, frame time within noise; captures identical.
- 2026-10-12 (r00-blade, alert drops): soldiers' side of the director's drops: full gate `0x00B321D0` (`0x100005` is follow-a-path, not the slash; guard bits / `+0x1740`, `+0x1B24`, `SetType` 8, event bit), callbacks `0x00B2BB20` / `0x00B491F0` / `0x00B490E0` request `0x20` / `0x21` / 7 / `0xB000A` / `0xC0007` (`em0010/post.rs`: sheathe + draw `+0xFA4`, hold, hunt, walk to the post, give up), head mark reset (`0x00A87680`); `0x00A884F0` / `0x00A88BE0` not live (all callers pass 0; first-blood radio needs `+0xD44` 0x800000, never set). Nav / route walk / shield units not ported.
- 2026-10-12 (r00-raiden, give-up leftovers): `render/fade.rs` draws an object's mesh alpha (`0x00AC8FD0` -> c77 `.w` via `0x00FB0190`; soldier give-up `0x00B2F940`, Gekko death, debris share it); launch hang time `em0010/hang.rs` (`0x00AC41B0`, `+0xA20` / `+0xA24`); `0x00AC48E0` = game work `+0x4C` counter (`GameWork::retreat`); `0x00B3B110` as `datsu_follow` (not called: combat applies the piece kind at once).

- 2026-10-12 (r00-ray helper): the jump out of the ninja run is the action jump 5, not `JumpStatePl0010`: `0x00C07A90` -> `0x00B94500(1,0,1)` (action 4) -> 5 (take-off `0xCF`, air `0x7D`, steering goal 0.24 with the run button, fall `0xD`, landing `0xE` -> `0x64`); `ActionAir::run`, `Act::Jump` lost its `ninja` field and the invented JumpWork code is gone; the jump input's free-run entry now precedes the jump outside the run. `0x0086EFB0` is DLC (`Pl1400` / `Pl1500`) code. vitals `airborne` / `on_ground` wired (Sliding post, UnevenCliff slot 6); the other four belong to the 0x5E skill branch and actions 0x38..0x3A. Ignored tests `ninja_run_jump_is_action_5`, `plain_jump_is_action_4`, `run_button_before_jump_enters_the_run`; `player_sim` run: 6025 -> 6021 -> Land 6023 -> NinjaRun. (`ninja_run_anyway_high_jump` fails before and after.)
- 2026-10-12 (r00-blade helper, soldier start routines): `em0010/entry.rs` ports the `SetRtn` tail of `Em0010_startup` (`0x00B53390`: routines 0/2/3/6/7/9/0xB/0xC), the drops `0x100000`/`0x100002`/`0x100004` (`0x00B409E0`/`0x00B40DD0`/`0x00B41380`: pa10's walkway soldiers now jump down instead of standing; pa15's `em0140` jump down), the walk exec/think `0x00B29370`/`0x00B410E0` (the opening soldiers turn to Raiden and attack from the walk); `drop_lock` gates caution changes (`0x00B321D0`), `no_ground` is `vt+0x314`. Ledge thinks `0x00B41BB0`/`0x00B45AA0` and the `0x00B41B10` jump-backs stay documented: their navigation/flag sources (`0x00B2EA70`.., `+0xD94`) have no data here.
- 2026-10-12 (r00-ray, air leftovers): tower actions `0x38` (`0x00BA48C0` brake) and `0x39` (`0x00BA4EC0` jump, `Act::TowerBrake` / `TowerJump`) with the run's inputs `0x00B7FD70`, `0x00B7FCB0`, `0x00B7FD30` (the helpers' `+0xD0C` is the left stick's y, not a vertical speed); the long-fall re-jump (`+0x2C5C` forced-rise timer: fall `0x00BC03D0` after 120 proxy air frames, dive `0x00C09520` after 60); action 5's `+0x13F8` (effect-machine latch `0x00B954D0`) and `+0x26D4` (`0x00B7F9E0`, manager mode 2) traced, no port needed; `ninja_run_anyway_high_jump` fixed: the exe's anyway jump is 3 m + radius, a 5 m wall is hopped at, not climbed (the test's expectation was wrong). Ignored tests `tower_run_brake_and_jump`, `long_fall_rejumps`.
- 2026-10-12 (r00-raiden, targeting): `player/targeting.rs` ports the lock / forced / attack target handles (`0x00B794F0`, `0x00B85D20`, `0x00B856E0`, `0x00B86010`, `0x00B85AE0/BE0`, `0x00B7B180/B310/B380`, `0x00B7EBA0`, `0x00C4E710/DF80`) and replaces the nearest-enemy pick in `combat.rs`; lock-on is a toggle on RB / E (`+0xE08`; sub-weapon is LB / C `+0xE3C`, the input had them swapped); right-stick target switch (`0x00C57F00`) not ported
- 2026-10-12 (r00-enemies, lock-on targeting): target switch `0x00C57F00` / sort `0x00C152E0` (`neighbour_part`; screen-x order of the parts on screen within reach + 15 m) driven by the flick bits `0x100000` / `0x200000` (`pad::RS_*`: pad right stick past 600, keyboard A / D, mouse speed-ups, as `0x00DDAAC0` / `0x00A1D9E0` derive them), `+0x1370` aim copy set by `0x00B86010` (now called as each attack action starts, owner position for the kept attack target), `0x00B7B380` / `0x00B7EBA0` body fallback (`vt+0x210` null for R-00) and aim copy, `vt+0x1D8` = the input handlers' `+0x68C` (`wide_action`: aerial attacks and specials, not ground combos), `vt+0x1F4` = `+0x6B4` (soldier update), lock camera on the object root (`0x00DB5A00`, RAY no longer its leg point); marker position source not found.
- 2026-10-12 (r00-raiden, free-run strong): action `0x7A` (`0x00B9D430`, unit `0x4B`) and its follow-up `0x79` (`0x00B9D240`, unit `0x2A9`) ported as `Act::FreeStrong` (`controller/freestrong.rs`): the strong press with the run held no longer enters the `0x51` chain; inputs `0x00C0B9F0` / `0x00C0B820` (parry, hit + press -> `0x79`, Blade Mode, chooser in flag 1, jump flag 28, free run flag 17, move cancel), turn window flag 5, radar zoom leads on it. Zangeki jump variant, mode 5 and the `+0x314` side writes not ported.
- 2026-10-12 (r00-ray, sub-phase order + camera factor conditions): `phase_order.rs` (`0x00D4EF90/D45910/D45980/D4F0B0/D4F120/D45A70`, phase-id groups `0x00D466F0/D46710/D46780/D467A0`); `follow_cam.rs` `select_ctx` evaluates `0x00DAEB80`'s full conditions (`0x00DA32D0/3330/3390/3440/34C0`, object ids, sub-phase bounds); `pa15` effect areas 20 / 8 by the real sub-phase order and re-run on each sub-phase change (`0x00D66830`; `waterway_start` itself keeps 20 on, `end` turns it off). Not traced: the area predicate of `0x00DA3440`, the situation-bit writers; `0x00D450C0` is phase 0x118 only (not R-00).
- 2026-10-12 (r00-ray2, soldier ledge jumps): traced the thinks' sources: nav link flags (`0x00A8D3D0` → link `+0x824` flags from `<phase>_path*.bin`, loader `0x00C75F70`/`0x00C74490`) are all 0 in pa10/pa15, and `+0xD94` is the OR of `<phase>_territory.bxm` `soFlag0..3` (`0x00C49A40`, `0x00C3DAC0`), which R-00 lacks: `0x120000`/`0x120004`/`0x26`/`0x27` cannot start in R-00 (ignored test `r00_path_links_have_no_flags`). Ported the data-free ledge: floor check `0x00B33C90`, `0x00B2E9B0`, jump `0x120001` `0x00B43870` (`em0010/ledge.rs`), from thinks 7/0x22 (`0x00B41BB0`/`0x00B45AA0`, all weapons), 0x13/0x14 and think 0xA `0x00B41B10`. Not ported: `0x00B35500`, `+0x1B18` (`0x00B355E0`), the gun run thinks. docs/enemies.md "Ledge jumps".
- 2026-10-13 (r00-ui, lock-on reticle): Raiden's lock-on marker is `cEnemyTarget` (`hud0021` / prologue `hud_white0021`; flags from `0x00B85D20`, requests `0x00CD3050`, slot pass `0x00D3BDB0`, part `0x00CFF320`) in `ui/enemy_target.rs`, replacing the `hud0523` use (`cLockOnMarkerDisp` = "enemy locking onto Raiden" warning, unused in R-00); `LayoutInstance::hold_state_start` (`0x00CDF240`, inferred); docs/ui.md, docs/combat.md.
- 2026-10-12 (r00-ray, fx group 1): filter Work lerp 0x00EAC200 (points rounded, curve after the lerp), DOF keyframe block (GAD <Dof>, 0x00EB0240/0x00EB0300/0x00EAB260/0x00EAB330/0x00EAB5E0/0x00EB0210, render/dof.rs, no DOF draw yet), eye adaptation + saido exposure term (0x00EACE00/0x00EAE710, render/exposure.rs, no luminance feed: DAT_018D5DF4 and the kido target not found), effect controller detach 0x00EAA840.
- 2026-10-12 (r00-blade, Blade Mode states group 1): slash chains vs the exe: Yoko/Tate index reset unless chained (`+0x30C`/`+0x314`), Yoko line direction from the Tate index bit (`0x00B92AF0`), Tate line `0x00B92A30`, button cut line `0x00BBAD20`; Yoko/Tate press buffers (Tate wins at 80), ZangekiCut window-only decision + hold from frame 35 + end at 100 (`0x00BB2B40`); Yoko has no hit wait (exe quirk); cuts no longer re-arm the slow (only frame 60 after a hit with a deep slow, 5x time left); Ready exit slow (`0x00BD2460`); Hold snaps `+0x3F8` by param 0x101 (2°) instead of easing and clears the stroke counters (`0x00BE2560`/`0x00BB5FA0`). TSV: 10 translated, 10 partial.
- 2026-10-13 (r00-enemies, Sam lock-on + radar neighbours): Sam's lock part (`0x004357E0` → `0x00C151F0`/`0x00C57830`, root reach 100 radius 1 priority 0) is registered only when `DAT_01BEA090` bit 0x10 is clear at his startup; the duel's Sam (corps 2, placed after `0x00D51790` sets the bit) has none in the exe either, so no lock-on on him is the game's behaviour; `Sam::lock_part` now latches the flag at the first tick (a Sam started before keeps his part). Radar: `0x00C46690`/`0x00CBE3E0` have no position dedup or distance cull (keyed by object, 10 S slots), 1 m ≈ 2 px, so neighbours' dots overlap (game behaviour); assignment factored into `radar_icons::enemy_slots` with a test. docs/bosses.md, docs/ui.md.
- 2026-10-12 (r00-raiden, tower lean + Zangeki jump): tower brake 0x38's lean blend positions confirmed from the exe (0x00A9F600 -> 0x00A94640 -> 0x00E3FEA0 -> 0x00E3E820 -> 0x00E33A10 stores the integer positions (0, 0, -1/0/+1) as floats; 0x00A947E0 sets (0, 0, lean)); 0x4AF is the node's first child (`LeanFirst::Left`), the *inferred* note dropped. Free-run strong's Zangeki jump traced (0x00B7DF20 / 0x005CBB20 / Et000d action 4 0x005CCB80 / event-8 QTE 0x00BCDBC0 case 8, 0x00BCF000, 0x00BF9C40), documented in docs/player.md, not ported (needs Et000d action 4's motion and event-8 placement); mode 5 is the entry gate and +0x314 the execute's per-frame vtable call, neither part of the jump.
- 2026-10-12 (r00-ray, fx group 2): exe tone curve ported (mgrr_stage::tone: 0x00EB4790 builder, StaticSpline<float,18> 0x009D2F00 / 0x009D3240 + factor table 0x00E13A40, LUT upload 0x00EAC880; replaces the guessed monotone cubic; rebuilt per frame from the Work and the adapted luminance). Auto exposure fed: 0x00A2F510 luminance pass (filter03.pso translated, 64-tap centre average into one texel, async readback -> LumaFeed) -> 0x00EAE710 / 0x00EACE00 -> curve + g_Saido term (render::exposure::drive_exposure). DAT_018D5DF0/F4/F8 = filter manager 0x018D19C0 +0x4430 hdr_range / +0x4434 1/hdr_range / +0x4438 lum. 0x00FCDF50 / 0x00FCE0E0 / 0x00FCDFC0 are FilterScrShot constant setters, not exposure (documented). Not done: hexagonal-blur DOF draw, glare chain.
- 2026-10-12 (r00-blade, Blade Mode group 2): the cut is made in the cutter's per-frame matrix (`0x00BBC390`, `blade::cutter_frame`: Raiden's root, pitch, the stored line angle, 1.35 m up, no shift by the line's middle; `+0x3A4` / `+0x3B0` only in event set-up 0x1D); Raiden's attack frames (`0x00BBE290`, `player::attack_collision`): entry frame, mirrored entries (partner bone, Offset.x / Rot.y negated), the hit direction by `Dir` (13 cases, jump table `0x00BBEB58`) as the victim's attack yaw instead of Raiden→enemy; instant-death hits through invincibility (`0x00BBDC50`, death 0xDA; tower branch action 0x3C not); Datsu exits level Raiden (`0x00BBC960`); model set-up `0x00BBD320` confirmed in `mgrr_stage::costume`. Not R-00: `0x00B8C400` (sd0800..2, none placed), the plane effect `0x00BD5700` (context `+0x520` set only by `0x00BDA7A0`, caller unreferenced). Documented: `0x00BBC7F0` (Zandatsu flag `DAT_01DC08BC`), `0x00BBDEC0`. docs/blademode.md re-saved as UTF-8 (6 stray cp1252 bytes). TSV: 4 translated, 1 partial, 2 documented, 2 not R-00.
- 2026-10-12 (r00-enemies, Raiden energy group): `player::energy` ports the cell queries (0x00BC2F00 / 0x00BC3100 / 0x00BC3230 / 0x00BC32B0 / 0x00B878B0 / 0x00BDA140 / 0x00BDA170), the drain factor 0x00BC4C20 (0x18D = 0.24 on Normal while cell 0 is not full: the last bar now drains at 0.924 a frame, the cells at 3.85), the drain clock 0x00BC3000 / 0x00BF24F0, the regen + gauge state 0x00BE8330 (regen 0 in the data, not wired), and energy from hits (0x00BDA310 -> 0x00BDA230 -> 0x00BDA1B0: 5 x 0xDB 2.8 x 0x18E 2.2 on the main bar, soldiers only: the victim's vtable +0x23C traced for Em0010); `player::arc_path` = 0x00BC6E00 (7 points, two cubic Beziers; RAY's hops use it); `player::effect_zones` = 0x00BC39F0 / 0x00BC3B00 / 0x00BC3C20 / 0x00BC3690 (no adder ported). Inputs (0x00BBED70 ..), glow 0x00BC3DC0, deflect window 0x00BC44D0, pick-up prompt 0x00BC8C50, marked enemy 0x00BC8DE0, blade contact 0x00BC8A30 stay documented.
- 2026-10-12 (r00-raiden, free-run strong Zangeki jump): ported the trigger in 0x00C0B9F0 (gates 0x00BC32B0 / 0x00BDA140 / 0x00416D50(0)), 0x00B7DF20 + 0x005CBB20 (Et000d placed at Raiden, action 4), Et000d action 4 0x005CCB80 / 0x005CBF20 / 0x005CBEF0 (et000d_7500.mot loaded from et/et000d.dat: 301 frames, root 6 m +Z at the world rate; 15-frame wait; 0x37 sets +0x87C), event 8 enter 0x00BCDBC0 case 8 (slow ease 0.3, 0x2AB `7503` from frame 6, then air stance 0x13E), set-up 0x00BCF000 (kept yaw), execute 0x00BF9C40 (kept Et000d position, end: 0.1 m above it, Fall, EST 0xE stop). New `player/et000d.rs`, `controller/zangeki_jump.rs`; test free_strong_zangeki_jump_trigger_to_end. Not ported: the 1 % target drift, the Zandatsu placement (bone 5), Et000d's camera. Correction: 0x00BE6620 in 0x00BF9C40 is the Zandatsu request, not a cut.
- 2026-10-12 (r00-perf, effect start/stop group): manager stop `0x00F430B0` is by EST id / pack across the whole manager, not by owner (`Effects::fade_owner` replaced by `stop_global`); script stops `0x00DFFCD0` / `0x00DFFD60` (`script_stop` / `script_stop_fade`), model stop by record `0x00A8C9F0` (`stop_record`), controller stop every `0x00EAA750` / virtual `0x009D4750` / bullet end `0x009E85D0` (`stop_every` / `controller_stop` / `end_owner`, PART 0x65 kept), detach `0x00EAA840` (`detach_owner`); EST lookup by number / 1000 (`0x00F4B6D0`, no `.est`→`.sst` fallback); controller parameters `0x00EAA7B0` / `0x00ED4CA0` and request setters documented, not ported (no consumer). `0x009CF0E0` is the manager getter. fx 21 + game 298 tests (after merging main; main's `detach_owner` kept).
- 2026-10-12 (r00-perf, effect controllers / request): ported the controller stops by pack / pack+id (`0x00EAA610` / `0x00EAA670`), kills by id / pack / both (`0x00EAA4B0` / `0x00EAA500` / `0x00EAA550`), kill-all with argument 0 (`0x00EAA8C0`), `0x009D4730`, the `0x00F41B10` start gates (manager flags 2 / 8, pack 0xFFE, start counter) and the request record (`EffectRequest`; `+0x94` is the controller, not a colour; .sst stops use id 1000+N); wired the member controllers of soldiers (`+0xFD0` gun, `+0x10C0`, `+0x1170`, `+0x15D0`, `+0xE90`), Gekko (death / armour / explosion) and RAY (`+0x16F0` eye). Not wired: bullet end `0x009E85D0`, OvercomeBridge / `bh0063` script stops, RAY `+0x3010` / `+0x1BC0`. See `docs/fx.md`.
- 2026-10-12 (r00-raiden, Zangeki exits / slash blend / camera group): ported the slash blend set 0x00BB9B10 with 0x00BD3AF0's mixing (blade::slash_motion: 1000 clip, set alone at 0.99 within 100 of centre, else sector at distance/900 + set at the rest, air remap 0xFC..0x107 -> 0x126..; MotionPlayer::slash lays the units over the lead motion; root motion of the set not mixed, DEVIATION). Corrected the "Et000d Blade Mode camera": 0x005CA330 is the size scale of Et0006 (zangekiEffect, class 0x01B35260, Raiden +0x4BC; init 0x005CA030, update 0x005CA350, refresh 0x00BBB050), not a camera and not Et000d; its EST pack was not found (no et0006 .eff). Documented the exits 0x00BB5E40 (Hold slots fades 10/0/10), 0x00BB8640/0x00BB88D0 (Tate/Yoko), 0x00BB6A70; set-ups 0x00BB4C70..0x00BB5510, 0x00BB56A0, 0x00BB5830, 0x00BB60C3..0x00BB67B3, 0x00BB6B30 are not reached in R-00. 303 tests.
- 2026-10-12 (r00-enemies, Raiden energy follow-up): hit energy for every R-00 class (the victim's `vtable +0x23C` is `0x004ED8F0` = 1 in `Em0010` / `Em0020` / `Em0030` / `Em0200` / `Em020a`; RAY's take-hit `0x00AFC7E0` / roof `0x0054F6A0` relay the word 1 through `0x00A8CDE0`: `Ray::relays_hit`); slash deflect window `0x00BC44D0` (`+0x2C04` = 10 frames from the slash enters 0x00BE5280 / 0x00BE5C40 / 0x00BE1500; 0x00894820 / 0x00895240 are Pl1400, 0x008C97A0 / 0x008CA270 Pl1500: not R-00) in `controller::cut_deflect`, read by the rifle rounds; glow sphere `0x00BC3DC0` + start / stop `0x00B7D9E0` / `0x00B7DA00` + inside test `0x00B89380` in `player::glow` (the start is the AR toggle `0x00C2C1B0`: not wired, no AR Mode); hit effect `0x82` (`0x00BC34F0`, from `0x00C04430`) and effect-at-Raiden `0x00BC33F0` / `0x00BC3470` (colour not carried; their 13 callers not wired); `0x00BE8330` now ticks every frame. Energy HUD `0x00BC2BD0` stays documented (the HUD already reads energy / cells).

- 2026-10-12 (ray2, Blade Mode mesh cutting): `mgrr-cut` now follows the exe's MeshCut: eps-1e-5 vertex sides `0x00970120`/`0x0097A740`, edge t `0x009702E0`/`0x0097A8D0`, corner-walk split + quad fan `0x0096F200`/`0x0096F360`, cap loops (1e-10 segment drop, nearest-end links, 16-loop limit) `0x0097EAA0`/`0x0097E930`/`0x0097EC70`, hole pairing `0x0097C180`/`0x0097C4A0`/`0x0097C2F0`/`0x00D8D890`, ring/bridge `0x00979E80`/`0x0097EDC0`, ear clipping `0x0097F600` (+`0x0097F0B0`/`0x0097F2A0`/`0x0097F3E0`/`0x0097F590`; earcut removed), cut-surface views (WMB cut table 2/4, `0x00A0EC70`/`0x00A0F210`) with view pick `0x0097C5A0`, UV `0x0097CAD0`, tangent `0x0097C8E0`, cap normal `0x0097F830`. Not ported: per-cluster cap groups (table 3) and the per-group loop limit, kind2 per-box caps, skin-weight merge. cut 16 + game 301 tests.
- 2026-10-12 (r00-ui, Raiden overcome / slips / event set-ups group): reachability traced (every `0x00D82510` call + literal state stores): OvercomeMissile / TrainToTrain / QuickDash / SlipFall / SlipLanding / TwoStageJump never requested, event-QTE set-ups `0x00BB35C0`..`0x00BB4850` serve types R-00 never raises (R-00: 8 / 9 / 0x16 / 0x24) -> 25 rows `not R-00`; Zandatsu exits `0x00BB3420` / `0x00BB2E30` ported (`controller/datsu_exit.rs`: reward for an uncrushed gut, jump exit R3 camera reset via `FollowCam::request_reset`); doc fix: `0x0093BDD0` there is the reward, not a re-parent. ZangekiCut exit `0x00BB2BC0` left to Blade Mode.
- 2026-10-13 (r00-raiden): Et0006 ported (`player::et0006`): its ESTs are **core** 240/249/241/239 (`0x005CA350` starts with pack argument 0 = `CORE`, `0x00F4A7A0`), placement maths of `0x005CA350` + refresh `0x00BBB050` (look-at 3 m ahead, pitch / roll by the aim and the cut angle), modes (Zangeki enter 0, no slow 1, mode 2 refused), 10-frame stop; controller size scale `0x005CA330` in the fx runtime (`Esp::draw_size`, Zangeki jump 2 / 0.65 / 1); Hold exit eases the held pose out over 10 frames (`0x00BB5E40`, fader `0x00E22FD0`); slash root motion = weighted mean of the slots (`0x00E2ED00`); slash ground flag per `0x00BE5C40` / `0x00BBC850`. Not: the stroke ZangekiCut offsets (`0x00BB9F50` globals), the costume `0xF9` choice.
- 2026-10-12 (r00-perf, effects: RAY's controllers + destruction): RAY's laser EST 5 now lives on its bullet's controller (`+0x1130`, key `controller_of(RAY, 0x1540)`; start `0x00ACFE20`, stop `0x00AD0A90` = virtual `+8` (30,0,0) → stop-all) and the cylinder stand-in is removed (the `esp28` beams were already the drawing); `0x009E85D0` is not on the laser path (bullet state 0x37) — it ends the straight bullets' shot ESTs, which the rewrite's tracers do not start. RAY `+0x3010`: stomp EST 0xCE on locator 0xF00 (`0x00AFB740`), stops at stomp start / step 4 / parry and the actions' start clean-up `0x00AED150`. RAY `+0x1BC0`: EST 3 on the cut part's bone (roof `0x00554D40`, replacing a misread "event camera"; `0x00AFB7A0`'s trigger `+0x21B0` not traced), stopped at the QTE starts. Enemy removal / `EnemyClearByNumber` run the controllers' destructor `0x00EAA9B0` (`Effects::destroy_character`; `0x009D4730` is virtual +4). Soldier request rate checked against `0x00B57760` / `0x00B51D50`: matches (the reload request queue of `0x00B39F00` stays unported). game 322 tests.
- 2026-10-13 (r00-ray, shaders: DOF draw + glare): glare 0x00EBDF20 / 0x00EB0A90 / 0x00EAE060 / 0x00EAE450 ported (render::glare: filter05/02/01/08 translated, G 320x176, P/Q/R, added x 1/hdr_range after filter00; --no-glare, MGRR_GLARE_DEBUG); opaque materials get enhance w = 0 (0x00FB0190) so the frame alpha is the glare mask; DOF draw 0x00EBA2B0 (HexagonalBlur1/2/3) and 0x00EBB5E0 documented but unreachable in the PC exe (no xref / vtable / pointer), not drawn; 0x00A28C40 is a 13-float light-block lerp (0x0189F6F0), not the filter Work. Tests 316 ok.
- 2026-10-12 (r00-blade, Blade Mode group 3): attack collision shapes from the shared builder `0x00A9F960` (not `0x00BE6E90`, which only builds the record): sphere / capsule centred ±`Size.y` (`0x00A6B450`) / box half `Size` (`0x00D787D0`) / cylinder, no collision for `No` 0/2/3 or `Shape` 3 (`combat::volume`, `attack_collision::makes_collision`; Raiden's blade capsules now 0.1..0.9/1.5/2.9 m); mirror partner = the model's pair list `0x00A96170` (`MIRROR_PAIRS`, off-list bones keep their id; replaces the geometric map for attacks); Shape-3 slash-record feed `0x00BBE290` (`slash_feed`, outside Blade Mode) → RAY roof `+0x2260` (`0x0054F6A0`, `Ray::slash_record_hit`); Raiden's DefenseCol sets 0/1/3 from `0x00C02660` (`attack_collision::DEFENSE`), the deflect window's set 3 ("MISSILE_", 1.9 m, r 0.9 on bone 0) now gates the rifle deflect. Checked: the slashes' Zandatsu branch / `0x00BBBEF0` and Intercept are not R-00; seq flag 0x40 = layer-0 node `+0x64` bit (writer from the map's `mirror` not found, still inferred); event 0x24's aim `0x00BCF3E0` documented, not ported. game 319 tests.
- 2026-10-12 (r00-enemies, Raiden AR Mode / bound effects / deflect answers): AR toggle `0x00C2C1B0` (skipped under `DAT_01BEA090` bit 31: never on in R-00; gates not modelled), pad press `+0x53E8` (`0x00B93790`, D-pad up), allowance `+0x53EC` (`vtable +0x3F0` `0x00AC0D80` from the idle / walk / run / jump / fall / landing inputs) in `controller::ar_mode`; the glow sphere now ticks and is started / stopped by the toggle; phase 6 has no writer and the objects' `0x00A8E350` has no caller (dead); the AR look = effect objects' enable test `0x009D5B00` bits `0x200000` (AR only: em0012 EST 380) / `0x100000` (hidden in AR: ra00 8/21/22/24, RAY 44/82/84) in `mgrr_fx::esp::ar_hides` + HUD readers (documented), no post filter; slot 248 `0x00BC3470` binds to a Raiden `cEspControler` (not a colour): `FxEvent::ctl` / `FxStop::ctl` / `fx::owner_player_ctl`, wired for the deflect `0x2B` (`+0x3730`), the duel arm `0x1BD` (`+0xC40`, `0x00C064C0`) and glow EST 7 (`+0x39F0`); other callers not R-00 (table in `docs/ar_mode.md`). `0x2000` answers: no R-00 melee class reacts (`0x00B45DC0` / `0x00431AE0`→`0x00422E80` / `0x00B6B850` / `0x00AE9670` / `0x00547CB0`); `gun::deflects` now = free-run window `+0x2BD0` (3 frames, `0x00BC4200`) or the slash window (Blade/Guard/Parry/Attack inference removed). mgrr-tool `est-survey` kind -1000 = all. game 321 + fx 23 tests (after merging main); Raiden's controller keys follow main's `fx::controller` scheme.
- 2026-10-12 (ray2, Blade Mode mesh cutting group 2): cut-data clusters (table 3, `0x00A0ED40`: 0x3C-byte records, cap mesh / batch / ranges) tag the WMB triangles; caps per cap group with the 16-loop limit per group and the group's cap-mesh view set, none without one (`0x009814C0` / `0x00981860`; DEVIATION removed); per-triangle split points (`0x0097DF20`) and the skin merge (`0x0097AED0`); cap vertices: view UV in both UV sets, colour white, split skin (`0x0097A000`); cutter frame for the cap rings (`0x00D8B880` +0x40, `CutCommand::frame`); per-box (collision) cap `cap::box_cap` (`0x009722C0` .. `0x00972BF0`, not used by the game). R-00 car: 19 groups, 1 without views, 23 loops, 349 cap tris (was 21 / 358 as one group). Not ported: the cut-group state gate per cluster. cut 19 + game 315 tests.
- 2026-10-12 (r00-ui, Raiden Zandatsu group): the jump Zandatsu `0x00BEF020` / `0x00BEF4C0` ported (`controller/datsu_jump.rs`): `0x521` `8580` → `0x522` `8581` (Raiden at gut − R·(−0.192, 2.913, 2.073), locator `0xF00` kept on the gut to frame 52, grab, proxy off) → `0x523` `8582` (floor ray under bone 0, crush at `Flag0` bit 11 = frame 40, end → Idle), replacing `8550` with the crush at 3.0 s; the ground Zandatsu already crushed at bit 11 (`0x00BF0530`). `SeqData::flags_at` gets a 1e-4 s tolerance (one-frame windows were missed by rounding: 40/60 < 0.666667). Exits: the short one zeroes `+0x890`; the remaining fields mapped in `datsu_exit.rs` (Blade Mode work cleared by `blade = None`, 斬 globals by `slow.end()`; camera blend / shake, `DAT_01BEA060`, proxy layers not built). Event QTE 9 identified (`0x00C07A90` during `0xAB` `6062`, `Et000d` "6062", enter case 9 chance slow, set-up `0x00BB39D0`, execute `0x00BFA4F0`), documented, not ported (needs `et000d.rs` / `zangeki_jump.rs`); type 0x16 comes only from action `0x43` `0x00BC7740` (`d120` / `d125`, the `em0120` object chain `0x40`..`0x43`, never requested in R-00) -> `not R-00`. Test `jump_zandatsu_crushes_at_8582_flag11`.
- 2026-10-13 (r00-ray, final pass): the exe's final pass `FilterShaderGather(Noise)` (0x00A20B10 -> 0x00EB84F0, uploads 0x00EB1010 / 0x00EB22A0 / 0x00EB2340) replaces filter00 + our glare add (render::filter: both shader2.dat shaders translated at boot; c184 MulColor / c185 AddColor / c186 Saido / c187 BloomColor / c188 brightness option 5 x 0.2 / c189-190 noise; LUT point-sampled; glare G as s1; noise = pre_texture.wtb entry 12 (DDS Bgr8 decode added), m_noiseParam / m_noiseCol parsed from the GAD <Light>, offset drift per game frame, plain variant in Blade Mode). Deviation removed. pa10 before/after in re/shots/gather_*.png: no blow-out (>=250 luma 7.0% -> 4.7%), noise streaks visible at the GAD strength 0.14. 24-bit model textures (spec-power LUTs) still not loaded: decoding them turns the pa10 hair pink, left for the material group.
- 2026-10-13 (r00-blade, event QTE 0x24 RAY's left arm): the aim / placement `0x00BCF3E0` traced (x87) and ported (`player::event_aim`, `controller/event_arm.rs`): stick × 2e-5 into `+0x60` / `+0x64` (±30° from the context's `+0x104` / `+0x108`, 0 → 1e-4), Raiden swung on a 1.5 m radius around a point 1.5 m above `Et000d`'s bone 0 (= his start; `et000d_9051` is identity), facing turned about his up; `vtable +0x220(2)`, aim pitch 0; the end restores `Et000d`'s rotation and asks the R3 reset. The "camera" calls of the set-up / end (`0x008E5C50(0x1F / 6)`, `0x008E6D00`, `0x008E0B70`, `0x008E3C10`) are the character proxy's (the port's `pinned`). Not ported: `0x00E36AC0(0,0)`, the globals / context fields (`Et0006` and the camera blend / shake came with main). `x87sym.py` no longer crashes on a `0x00DDBAA0` call with an empty stack.
- 2026-10-13 (r00-enemies, Raiden defence volumes): the body DefenseCol (set 0, 1.3 m / r 0.3 on bone 0) is now his hurtbox for enemy attack volumes and shots (`attack_collision::body_hurtbox`; `0x00C04430` takes set-0 records via `0x00AC2080(0)`); set 1 = the free-run deflect `0x00BC4200`; `+0x384` bits 0 / 1 = the collision manager `0x00D7DC80` pair gate (`pair_gate`); `0x00ADD6D0` touch filter + attacker word (`touched_by_attack`, not wired: no R-00 shot has a set-0 DefenseCol); `+0x784` capsule scale (`volume_scaled`, 1 for Raiden) and the `+0x38C` sweep (`Volume::sweep`, never set for AttackTrack volumes). Writer of `+0x560` and reader of record word `+0xC` not found. 379 lib tests (48 ignored).
- 2026-10-13 (r00-ui, Raiden camera / chain Zandatsu group): `crate::camera_blend`: the state blend `0x00DA8810` / `0x00DB8AD0` / `0x00DA0060` (start = last final view, lerp to the camera's view over the frames, after the port's overlays) and the direct-view slot `cCameraGame +0x580`'s entry blend `0x00DB3E80` / `0x00DB3ED0` / `0x00DB3F20` / `0x00DC4FC0` (it is not a shake; the slot's writer was not found, so it is stored, never entered); Raiden's calls go through `Controller::cam_req` → `PlayerStatus::camera_req` → `FollowCam::apply_blends`: Zandatsu inits (80), short 20 / 40, jump 0 / 10 then 0, 0, jump exit 0, event `0x24` end `0x00BFDBD0` (0, snap). `controller/datsu_chain.rs`: the chain Zandatsu (`Flag1` bit 0, a waiting gut within 5 m `0x00BD5D10` → window timer 100, slow (180, 0.01, 0.01); counting while the player rate ≤ 0.01; B inside (100 − 99, 100 − 10) → `0x00BE6620`: exit + next Zandatsu, `+0x370` + 1, chain fades / camera frames; prompt in the window), `Flag0` bit 22 gut effect `0x00AE24F0` (EST `0xAE` at the gut), the crush's slow (short stop + (180, 1, 1), jump stop), the Datsu slow hold `0x00BBC2A0` / `0x00BBC310`, the gut attached only from the grab frame (`0x00AE4660`: jump `8581` f52, short f36) on bone `0x700` (was `0x009`); the jump enter's "DatsuJump::SafeCheck" (gut moved to the first `FlagValue` bit-2 wall between 1.5 m above Raiden and it) and the landing fallback `+0xB4` (height at the init). Not done: `ZangekiOnParts` `0x00BFFF20`'s 8 blend calls and the QTE end `0x00B96B30` (30) (their states are RAY / not ported as phases), the camera kind `+0x8C8` eased blend, the short's `+0x3C..+0x40` locator walk, the gut-floor ray `+0xC0`, `DAT_018B56B4` / `DAT_01DC08BC`. Tests: game 329 + `jump_zandatsu_chains_on_b_in_the_window`, camera_blend 2.
- 2026-10-13 fix2: RAY's boss gauge hides once the roof body's run starts (exe `0x0054A0A0` / `0x00AEAFE0` feed rule: hp > 0 and `+0x4A0`); the inferred blue Blade Mode `filter00` tone removed; the Blade Mode entry burst (core 000 / 002, `0x00BF1210` → `0x00BD9220`, unconditional) kept, its shimmer strength checked against `0x00F45E40` / `espshadershimmer.pso`.
- 2026-10-13 (ray2, Blade Mode mesh cutting group 3): cut-group gate ported: WMB cut table 0 (`0x00A0E8D0`, `CutData::cut_groups`), box `+0x3C` group (`0x00974AA0`), group states (`0x00A1C430` 3, `0x00974900`, fold `0x00971FC0`: any box not 3/−1 → 2), abort with no group in state 2 (`0x00A1B2B0`), clusters cut only when their cap mesh's group is 2 (`0x00981360` / `0x00980A70`; `CapGroups::cluster_uncut` / `none_cut`); an uncut cluster's piece *inferred* (`0x00976060` not traced); R-00 props all `CG_DEFAULT`. Cluster `+0x22` = batch material, `+0x24` → piece batch record byte, `+0x28` u32 array (meaning not traced); cap mesh `+0` = WMB mesh index (`0x00A06F70`). Re-cut caps: exe makes each cap group a new piece cluster copying the source cluster's cap mesh / material / bone set (`0x0097BD80` ← `0x0097E150` ← `0x00977DD0`); port tag kept (*inferred* which cluster / list). Per-box segments: parts' split records (`0x00970600`, `0x009707E0`) in slices of the box's buffers (`0x00973C90`), pairs 2i/2i+1 (`0x00974640`, `0x009722C0`). cut 20 (+1 ignored) tests, check fast 320.
- 2026-10-13 (r00-enemies, projectile hit volumes group): the rocket's blast is the exe's impactWave (`enemy::impact_wave`: `0x00ACB220(damage, 2.0, 0.5)` → `0x00A94010`, `CollisionImpactWave` group 5 growing 1 → 2 m at 1 m a frame, 0.5 s, level 10, `+0x8C` `0x10100010`, `+0x90` `0x2000000`, Raiden's body + soldiers once each; replaces the guessed 3 m / half / quarter blast); RAY's pods make no blast (`0x00ACBE80`); rocket / pod hit capsules from `0x00ACB020` (0.3 m r 0.05 / 3.0 m r 0.3, with the `+0x560` sweep) replace the stage-sweep radii; the "attack coming" areas use Raiden's receiver (`player::warning`, `0x00C63390` / `0x00C64890` / `0x00C30FD0`: r 0.3 ±0.95 m on bone 0); the Gekko wire grab and RAY's laser shot test the body `DefenseCol`; the collision group pair table `0x00D791E0`; `+0x560` written by `ShapeCapsule` `0x00A6B450` (the −Y end's last place; port sweep fixed), cylinder sweep `0x00D788E0` ported; record `+0xC` reader still not found (`docs/combat.md`).
- 2026-10-13 (r00-blade, Blade Mode leftovers): slash set-up `0x00BB9F50` writes `DAT_01D618B4` / `B8` = clipped line middle / 900 (`blade::setup_offset`, `Et0006::slash_offset`); the stroke `Et0006` branch (`0x00BBB050` offset after `+0x568`, `0x005CA350` up shift while ZangekiCut runs) ported, DEVIATION removed; `0x00BD3AF0`: kind 0x13 half speed shown unreachable (child enters set the kind 1 / 0xF), `0x00E25500(1/30)` = `Animation::HandIk` (`+0x3BF0`) fade-out (no hand IK in the port); OnParts kind 0xF now gives the air slash set (`0x00BBC850`); seq flag 0x40 writer found: map-id plays `0x00AA3F60` / `41C0` / `42D0` / `43E0` OR 0x40 from the entry mirror (`0x008D8050`), node flags `+0x64` from `0x00E339B0`.
- 2026-10-13 (r00-ui, camera blend callers / short Zandatsu walk): `ZangekiOnParts` `0x00BFFF20`'s camera calls wired into `boss::Stage::PartQte` (jump 20 + direct 20 snap, landing end 60 + direct 60 snap, phase 6's first frame 60, kick 15 + direct 15 snap, landing every frame 0 / 0, end 5 for area kind 0xC else 25 + snap; its timed overrides `0x00DC1270` not driven); the QTE end `0x00B96B30` (state blend 30) runs from the return to neutral `0x00BE86F0` on the first frame of every reaction but `0xCC` (`Controller::neutral_camera`: `start_reaction`, `0xD2` / `0xD6`); the event states `0x00BF8BD0`..`0x00BFED00` are event types R-00 does not use, `0x00B8D3B0` is action `0x60` (not ported), `0x00BF75D0` blends only for area kind 5. Camera kind `+0x8C8`: no `0x00DC1270` call passes 2 (or 3), so the eased blend is dead and the straight blend is the game's. The direct-view slot's writer found: `0x00DA4F60` (`+0x40` roll, `+0x44` fov), from the event camera `0x009323A0` (asks a 0-frame entry every frame: a cut) and the motion camera tracks `0x00E3A2C0` → `0x009330F0`; who enables a motion's camera tracks was not found. The short Zandatsu's locator walk `0x00BF0530` (frames 0..40: root k = frame / 40 toward the locator `0xF00` on the gut, y the enter's floor ray 10 m, yaw k toward the gut; `controller/datsu_short.rs`). `combat.rs`'s EST 174 at the gut's appearance removed: `0x00AE24F0`'s only R-00 callers are the Zandatsu states' bit 22. Not found / not ported: the gut bone id `+0x980` (taken as the gut's position), the motion-camera enable, `0x00B96B30`'s other writes and its `core_se_btl_qte_out` cue, `0x00BC14E0`. Tests: game 335.
- 2026-10-13 (r00-raiden, event QTE 9): the vault's Zangeki ported (`controller/zangeki_vault.rs`, `et000d.rs` action 9 `0x005CC060`, set-up `0x00BB39D0`, execute `0x00BFA4F0`, enter `0x00BCDBC0` case 9, aim `0x00BCF3E0` through main's `player::event_aim` on `Et000d`'s moving bone 0, `EventAim::place_on`): trigger `0x00C07A90` in MiddleOverJump's `0xAB` (`6062`) Flag0 bit 23 with LT, the energy gates and a slow already running (`0x00416DB0`); the em0140 chance-slow branch needs `Flag1` bit 0, absent from `pl0010_6062`, so it never fires in R-00. `Et000d` `6062` (31 frames, bone 0 → (0, −0.285, 1.056), X 130°→180°) carries Raiden upside down in the strong-rate chance slow (180, held) while LT is held, then 15 frames, then the fall with the rotation levelled (yaw = asin(sin yaw), the exe's Euler split) and the R3 reset. Not ported: AvoidMiddleOverJump + the ninja run's enemy search (`0x00BDD4E0` / `0x00C272E0`) + `Em0010` `0xA000E`, proxy layers, prompt. Tests `vault_zangeki_event9`, `et000d_6062_from_the_install`, `action9_runs_while_held`; lib 340 passed (after merging main).
- 2026-10-13 (ray2, Blade Mode mesh cutting group 4): piece build traced (`0x009773C0` → `0x009772A0` → `0x00976060`, entries `0x00974F40`, models `0x009764D0` / `0x00976410` / `0x00975270`): pieces per cap mesh and side, slots per cut group and side, slots joined to the parent group's (`CutGroup::link`, same side + bounds overlap `0x00D8D820`; joint flags `0x00975200` when disabled, not ported). An uncut cluster (group in 3) goes whole into its cap mesh's side-3 piece, its own model: `SliceResult::whole` / `CapGroups::uncut_models` replace the inferred majority side (the game rides it on the above piece). All-on-plane box ported: cut parts parsed (`0x00A0F440` / `0x00A0F390`, box `+0x50` / `+0x54`), `part_state` (`0x00970120`), `box_state` fold (`0x00971ED0` / `0x00973EE0` / `0x00973C90`), `fold_groups` (`0x00971FC0`); the game does not run the per-cut fold yet. Caps: new clusters of the piece's cap mesh (`0x0097A2B0`: view material, cap mesh `+6` bone set, no source cluster) appended after the list's clusters (`0x00975AE0`); port tags caps with a cluster of their own list. `0x00975790` = batch array copy. Tests `all_on_plane_box_keeps_its_group`, `uncut_pieces_join_a_touching_parent`.
- 2026-10-13 (r00-blade, hand IK): Raiden's `Animation::HandIk` `+0x3BF0` ported (`player/hand_ik.rs`: fader `0x00E25450` / `0x00E25500` / `0x00E230E0` / `0x00E2CDC0` / `0x00E22F60` / `0x00E22FD0`, solve `0x00E32520` with the arc `0x00DE1080`; left arm 0xB / 0xC / 0xD onto bone 0x730 after the spine lean); R-00 fades wired: ZangekiMove enter (in, 0), ZangekiHold enter / execute `0x00BE2410` / `0x00BE2560` (5-frame delay after a slash, in over 20 frames), slash enter `0x00BD3AF0` (out 1/30), Zangeki exit and the Datsu inits (out, 0); not wired: OnParts end (1.0), event types 0x11 / 0x17 / 0x18; not found: the reader of `0x00A95FB0`'s `+0xE4..EC` and of `DAT_01D61850 +0x50..+0x60` (`docs/blademode.md` "Hand IK"). 346 lib tests.
- 2026-10-13 (r00-ui, motion camera tracks / timed override): motion camera tracks ported (`motion_cam.rs`: `0x00E30A10` data — mot flag bit 1, pseudo-bones `0x7000`/`0x7001`, roll 14 / fov 15; `0x00E3A2C0` control, mode 0 = one frame; `0x00E342F0` layer average; `0x00DBDFF0` owner transform), switched on every frame by the part QTE (`0x00BFFF20` phases 1/4/8/9), the jump Zandatsu (`0x00BEF4C0` phases 1/3) and the short Zandatsu (`0x00BF0530`); the camera's direct mode (`0x00DCD850`/`0x00DD1A30`) now enters `DirectBlend` and arms the 16-frame return override. Timed override `0x00DC1270`/`0x00DC1410` (+ end frames `+0x770` = `DAT_01BEA940`) ported in `camera_state::OverrideTimer::step` and driven by `ZangekiOnParts`. QTE end `0x00B96B30` posts `core_se_btl_qte_out`. Not found / not ported: who sets the short Zandatsu target's `+0x980`, event `0x24`'s track call (`+0x30`), up/roll, the t = 0 snap `0x00DC0FF0`. Lib tests 352 pass, 54 ignored (after merging main; +1 install test in motion_cam).
- 2026-10-13 (ray, motion blur / screen blurs): documented, not ported: the velocity list `0x00A30B00` (slots 0x47..0x4A: `0x00A20440`, `0x00A2EB50`, `0x00A2EBE0`, `0x00A2EC40`, `0x00A2F0C0`) runs on PC with the Motion Blur option on (`DAT_01B6EFB8` 0 = default, ps_3_0; switch `0x00A30620` → `0x01B83C38 + 0x80 / + 0x7C`), but its result is read by nothing visible: the colour blur `ModelShaderBlur.pso` (`0x01F8BB78`) is never drawn, `0x00A2F820` has no caller, the DOF is unreachable and effect texture 0xFD (velocity) is used by no record in core / ra00. SSAO objects never used; HDAO `0x00A205F0` gated by `DAT_01BE5550` (never written); outlines are effect-shader table entries (`0x016E3478..`). Radial blurs in R-00 = `EspShaderScreenBlur` effects (already ported). No code change, no screenshots (nothing drawn). `docs/re/shaders.md` "Motion blur / velocity passes".
- 2026-10-13 (r00-raiden, AvoidMiddleOverJump): Raiden's state 6 ported (`controller/avoid_vault.rs`: enter `0x00BA9180`, execute `0x00BDD120`, post `0x00BC97C0` / `0x00BB90C0`, slot 6 `0x00BA9290`, exit `0x00BA9340`) with the ninja run's request during `0x36` / `0x37` (`0x00BDD4E0`) and the enemy search `0x00C272E0` (nearest listed enemy, distance² 0.2..3, ±30°, then 0x24 accepted + soldier-family object id); `0xAA` at root scale (1, 2, 1) sends message 0x24, delivered by `combat.rs` to `Em0010` (`enemy/em0010/vault_over.rs`: vt+0x14C `0x00B2FE10` / vt+0x150 `0x00B40880` for 0x24, action `0xA000E` `0x00B36870`: `0x1D7`, battle, item release, `SetWait`); event 9 now also reachable from its `0xAB`. Not ported: the lock-on marker `0x00B7B380`, `0x008E0C00`, vt+0x274 (`+0xA48`), the `0x20170` gun motion / shield RPG drop (not R-00), the em0140 chance slow (no `Flag1` bit 0 in `pl0010_6062`). Tests `ninja_run_vaults_a_soldier`, `vaulted_over_with_the_install` + 2 unit tests; lib 345 passed.
- 2026-10-13 (r00-raiden, action inputs): the per-action input handlers of the actions the port has ported in `controller/action_inputs.rs`: `0x61` `0x00C09930` (the follow-up phase 2 / 3 of `0x00B9A3D0`, bit-25 → `0x6C` / hold `0x53`, window-gated chooser, `0x00B89F30` Blade gate), `0x69`..`0x6C` `0x00C0A340` (flag-`0x2B` air branch → `0x00B86B00(1,0,1,1)`), `0x6E` `0x00C0A9A0`, the heavy reaction `0xC6` `0x00C0FBA0` (no walk / run / Blade Mode any more); the other 30 handlers (`0x62`, `0x68`, `0x6D`, sub-weapon / held-stance / custom-weapon actions, `0xF`..`0x17`) marked "not in port" with reasons; `vtable +0x1D4`, the forced event, `+0x2620` and the chooser flag entries 2/5/8/9 not modelled; docs/player.md "Action inputs".
- 2026-10-13 (r00-fix, RAY fight owner bugs): esp07 scatter `0x00F2F020` + effect colour table `0x00F45840` (washed-out haze), UI scissor masks `0x00CFB4D0`/`0x00CF9000` (radar grid over the screen), radar gate `0x00C2EAF0` (hidden in btl_ray02_2/3 and on results), colLink `0x00935B70` (unlinked `ra1a_2_col.hkx` was the invisible wall after phase 1), RAY tail-cut flag 0x56.
- 2026-10-15 (batch 6, Em0010 soldier groups): request dispatch / box leave / UI spawn (`b37_request`); startup, weapon attach, burst/leap states and hit/tick slices `0x00B4C8D0`..`0x00B52690` (`b4c_startup`, partial `0x00B4D490`, `0x00B4F530`, `0x00B50E00`, `0x00B522F0`); weapon tick, state dispatchers, slot predicates and thinks `0x00B52750`..`0x00B59580` (15 translated); helpers `0x00B2ED20`..`0x00B34C00` (partial `0x00B2FEC0`, `0x00B342F0`); legless/armless/shield `0x00B4AE90`..`0x00B4C3F0` (13 translated, `0x00B4B1F0` partial: exe leaves `+0x5C` uninitialised); `0x00B48F90` translated; `0x00B388B0` / `0x00B388C0` replaced (thunks of `0x00B32100`). Still documented: `0x00B47D30`, `0x00B48420`, `0x00B2E150`, `0x00B334C0`, magazine group (gap notes in functions.md "Em0010 leftovers"). 680 tests.
- 2026-10-18 (batch 8, R-00 TSV groups): effect controller / start-stop and effect resource rows (fx); Zangeki event-QTE set-ups, enters/exits and ring list `0x00BB4C70`..`0x00BB98C0`; skill gates / Pl0000 virtuals / bone pins `0x00B865A0`..`0x00B88E20` (5 translated, 13 partial); Pl0000 helpers `0x00B7C5B0`..`0x00B7F980` (12 translated, 4 partial); narrow scaffold / Overcome states (`player/parkour_narrow.rs`, 17 translated, `0x00BAF730` partial: path follow supplied by the caller); engine Raiden-side helpers (idle/move dispatch, Zandatsu start and ray, attached/paired motion; 11 translated, 5 partial). TSV: 2523 translated, 740 partial, 3389 documented. 829 tests.
- 2026-10-18 (batch 9, R-00 TSV groups): parkour posts (`parkour_posts.rs`, 13 translated, partial `0x00BCB5B0` OvercomeBridge post); items / life (`neutral_reset`, `weapon_fades`, `parry_targets`; 9 translated, partial `0x00BE9E40`, `0x00BEA700`, `0x00BEC070`); parkour executes (`overcome_executes.rs`, `context_buffer.rs`, `zangeki_root.rs` with `0x00BE5120` wired into `Controller::enter_blade`; 13 translated); QTE areas (`raiden_main_update.rs`, `raiden_qte_inputs.rs`; 10 translated, partial `0x00C064C0` main update: push-out sweep, decay factor and debug hit-stop not ported); event-QTE set-ups (`event_qte_setups.rs`, 9 partial behind the unimplemented `EventSetupHost` trait); thrown weapon / QTE start (`sai_update.rs`, `qte_start.rs`, `zangeki_cut_execute.rs`, `zangeki_context.rs`, `pl_pre_post.rs`); Zangeki / event-QTE wrappers (`pl0000_frame.rs`, 18 translated, partial `0x00BF1BA0` StateMachineContextPl0010 constructor); engine filter / DOF / screen fade `0x00EA9E60`..`0x00EC4790` (`fx::esp_controller`, `render::screen_fade`). New w-lane deviations: QTE pair push-apart `0x00BEE8D0` and Pl0000 post-update `0x00BF2CC0`. Correction: `0x00BF26F0` is Pl0000 slot 190 instant death, not a camera exit. TSV: 2614 translated, 747 partial, 3291 documented. 938 tests.
- 2026-10-19 (Gekko / Raiden helpers `0x00B6CDB0..0x00B7B440` + Zangeki jump): Em0030 exec bodies as effect lists (`enemy/em0030/exec_bodies.rs`, 12 translated, partial `0x00B6F5F0`, `0x00B6F890`, `0x00B70070`, `0x00B70150`); Raiden helpers `helpers_b7a.rs` (`0x00B7A760`, `0x00B7B270`, `0x00B7B440` translated, `0x00B7A260` partial). The free-strong Zangeki jump's execute `0x00BF9C40`: the target drift's anchor / 1 % step / screen test (`TickOut::zangeki_pull`; the target's gates, projection and move left to the caller; the `+0xCC` reset not found) and the Zandatsu placement (Raiden's own bone 5 x / z, his height, `+0x1C0`). Correction: the drift moves the lock target, not Raiden. TSV: 2809 translated, 808 partial, 3035 documented. 993 tests.
- 2026-10-19 (batch 10, R-00 TSV groups): managers (`enemy/path_load.rs`, `small_free_fns.rs`; 6 translated, 1 partial, 9 documented: x87 rows `0x00C2DE50` / `0x00C2DFF0` / `0x00C44940` / `0x00C450D0` / `0x00C45FD0`, `0x00C74490`, `0x00C26680`, `0x00C26760`, `0x00C49A40`); model drawing helpers (`model_draw/bounds.rs`, 63 translated, partial `0x00A15310`; DEVIATION `0x00A10CF0` leaves +0x1C unwritten); Blade engine object base part 7 (`obj_base_ac2.rs`, `0x00ACA650`..`0x00ACFE20`: 6 translated, 32 partial, 10 documented for ambiguous copies, stack-struct args, phantom / physics internals, x87 root motion, bone-matrix records; DEVIATION effect-attr volume +0x58C unwritten); model draw batches / palettes (`model_draw/batches.rs`, 11 translated, 11 partial through `PaletteTexBackend`; the exe's null-setting / out-of-range / null-buffer crashes skipped); builder rows `0x00A0ACC0` translated, `0x00A0AE50` partial. TSV: 3954 translated, 974 partial, 1717 documented, 7 left. 1278 tests.
- 2026-10-19 (batch 11, R-00 TSV groups): Blade Mode resets (`controller/blade_resets.rs`, 15 translated, partial `0x00B8DAA0`, `0x00B8DE70`, `0x00BF6DA0`; DEVIATION `0x00B8C170` keeps no +0xBC0 lock); enemy Zan queries (`enemy/zan_query.rs`, 9 translated), texture LOD (`fx/tex_lod.rs`: `0x00EC8050` translated, `0x00F416F0` partial: word-0 merge of the ten category bits), cut reach (`cut_reach.rs`: `0x00C450D0` translated, `0x00C2DFF0` partial: w lane); the DatsuSetTable "left" rows (`blade/datsu_gut_ops.rs`, 6 translated, `0x00ACDF10` partial: effect-work words 0x9B4..0x9BC); Raiden Blade Mode exits (`controller/blade_exits.rs`: `0x00BB2BC0`, `0x00BF8BD0`, `0x00BD3340`, `0x00B8AF00`, `0x00BBDEC0` translated; DEVIATION velocity / move w lanes). Still documented: `0x00B90310` (needs `0xDE2BC0` / `0xDE28E0`), `0x00B93330`, `0x00B99D60`, `0x00BF4E00`, `0x00BD1D40`, `0x00BD7640`, and the x87 rows `0x00C64410`, `0x00C61BC0`, `0x00C2DE50`, `0x00C44940`, `0x00C45FD0`, `0x00C51ED0`, `0x00C52BB0`, `0x00C5B080`, `0x00C5E700`, `0x00C5FB10`, `0x00C5FD80`, `0x00C74490`, `0x00C49A40`, `0x00C26680`, `0x00C26760`. TSV: 3991 translated, 980 partial, 1681 documented, 0 left. 1309 tests.
- 2026-10-19 (batch 12, R-00 TSV groups): Raiden Blade Mode rows (Blade Mode manager / lock-target / weak-point plane test, `player/blade_aim.rs` Zangeki aim `0x00BD7640` partial: the look-at, camera write and wall raycasts stay with the caller); marker / phase rows (`phase_area.rs`, `enemy/zan_marker_update.rs`); model draw partials (`model_draw/batches.rs`, 16 translated); Blade engine object base part 7 (`obj_base_ac2.rs`, 12 translated: `Bullet::setup_capsule_1` `0x00ACBBE0`, `setup_pod` `0x00ACBE80`, `follow_carrier` `0x00ACC6E0` with the `Ac2Engine` beam calls; `0x00ACD060` `a34` sign-extended through i16; not wired into the game beam / RAY pods yet); fix: spawn-object `SO_PROPS` offsets of `0x00C13030`. Open: turn direction `0x00DDCFE0` (`0x00C45FD0`), the `0x20060` tie-break (`0x00C52BB0`), the `+0x40` byte compare (`0x00C74490`), `weak_point_plane_test` not wired into `MarkerHost`, `0x00C5B080` x87 frame math, strings `0x016A31D8` / `0x0163D0AC` (no raw data), `0x00A0DE70` takes `0x00A289A0` as a bool, the ECX of `0x00A0C7B0`'s call to `0x00A06520`, `0x00ACB780` params, `boss::spawn_debris` without `PartsModel::attach`, `0x00AD1950` partial. TSV: 4047 translated, 949 partial, 1656 documented. 1366 tests.
- 2026-10-19 (batch 13, blade 7): render-cut set-up (`mgrr-cut/src/render_cut.rs`: box-state fold, index checks, cluster / cap-mesh set-up, render-cut start, piece totals, group links, box fit, CutModel/CutParts plan), cut-job worker stage tables, cut-control creation gate + 0x400000 draw flag, `0x00ACF1D0` +0x20 priority quirk and piece outputs; data: palm DRInfo (bm00b3, bm00bb) level 1 = CUTOFF
- 2026-10-19 (batch 13, blade 8): enemy cut permission (`enemy/cut_permit.rs`, `Enemy::cut_permit`: soldiers cut on, `SetType` 0x14 off; Gekko creation words; combat routes soldier / Gekko cut entries through `0x00AC8CD0`); live gut driven by the ported `BehaviorDatsu` updates (`blade/datsu_live.rs`: dispatcher mode 0, kinds 0 / 3, follow, take); `Et0006` mode 0 EST `0xF9` from the costume (R-00 = 14); `0x005D7710` owner resolved (self); draw flag `0x400000` not wired (no pass table). Open: `0x00AE11F0` box search, cloth, `0x00AC89D0` owner.
- 2026-10-20 (Gekko legs / effect stops): `enemy/em0030/legs.rs` (leg permits, gate `0x00C158C0`, cooldown `+0x48`, walk goal, alert nudge, aim point); effect stop `0x0043F5B0` in eight bodies; `0x40001` think wired; legless mirrors; death unit / armour. 17 rows translated.
- 2026-10-20 (batch 13, R-00 TSV groups; priority Blade Mode / Raiden / effects first): Blade Mode states (`player/blade_states.rs`, `zangeki_tick.rs`, `blade_hold.rs`: Zangeki context = Raiden's +0x7D0 work, cut power 3, Zandatsu start / slow 0.3, hit-stop park, cut units, Hold / Ready latches); debris (`blade/debris_budget.rs`, `debris_object.rs` floor catch + early explosion, DRInfo `blade/damage_rigid.rs` rewritten from the exe); cut permission (`mgrr-cut/permit.rs`: DRInfo `CUTOFF` blocks further cuts, palm bm00b3 / bm00bb level 1 = CUTOFF; enemy permit `enemy/cut_permit.rs`); live Datsu gut updates, Et0006 0xF9 for costume 14; effects (esp28 beam, tex LOD mask, cEspControler, enable / pause test, attr requests, foot effects, noise time; `0x00A4A2D0` is a PC stub); Raiden event QTE context (+0x500 handshake not reached in R-00), typed pad work + key config, live action / aerial / free-run / duel inputs (`controller/exe_inputs.rs`), knock-flying integrator (`knock_air.rs`), body states live (`body_wire.rs`: Idle / Landing / Dash, exe +0x5080 free-run exit), HighJump / short cliff / wall grabs / tower live; lock targets (C52BB0 tie-break, C74490 +0x40 byte, C45FD0 turn sign, C5B080 frame_pos, MarkerHost plane test); then the rest of R-00: every Object base / Blade engine documented row, loaders (`obj_read/`, `obj_res.rs`, `mgrr-formats dat_query.rs`), small functions, Game system 2 / physics wrappers / main loop, motion / chain physics, frame pacing (1/3 ms ticks), materials (`model_draw/materials.rs`), graphics / light pool, UI / HUD / radar (`ui/ui_ctrl.rs`, `ui/radar_ctrl.rs`, `area_geom.rs`), pad devices, save image, Gekko (`em0030/exec_states.rs`, `legs.rs`, `vt_slots.rs`, `parry.rs`), Sam (`em0020/` exe-order ports). Tools: `check.sh merge` resolves TSV / appended-doc conflicts (`tsv_merge.py`, new `keep_both.py`). Open: Blade Mode rumble source, lock-on camera calls in 0x00BD2570, +0x178 line-list cap (0x00BB98C0), cutter hit callback (first hit from blade_cut_entered); Raiden rows needing engine objects (model tint / draw lists, sound object, entry lists, player manager), Sai spawn / equip, OvercomeBridge state; floor-snap DEVIATION (debris may jitter); draw flag +0x364 0x400000 has no pass table; most new engine / UI / motion / loader code is not yet called by live systems; Datsu ride cut-box search; the five post-control constraints 0x00E3AC00..0x00E3BAB0; cloth step 0x00A01350; light work 0x00A424B0 five gaps (needs Work +0x228 block); Gekko SetInfo offsets, async probe rays, time groups; duplicate `0x00D51790` (`battle2::pa50_script` vs `radio::pa50_script`). TSV: 5373 translated, 934 partial, 182 documented. 1764 tests.
- 2026-10-20 (batch 14, blade 1): Blade Mode open items from batch 13: the "rumble" of the slashes is Raiden's per-cut speed set (vtable +0x214 = `0x00B87120`, battle-parameter record 0x100 via `0x00D755E0` / `0x00D75660`: retail on, once per slash, speed 0.01 over 3 frames; `blade_states::CutStopParams`, `gates_b86::ColourSet` live, `0x00E04A00` on Raiden not modelled); the Blade Mode pad vibration is the Zangeki enter's `0x00DDA360(0, 1.0, 0.8, 8)` (`0x00BF1210`), now sent to gamepads by `player::player_rumble` (also makes the damage rumble live); lock-on calls of `0x00BD2570` (`zangeki_ctx_fields::root_lock`: target within 45° → TargetManager slot B; state +0x34 writer not found, target manager not live); `+0x178` line list capped at 5 (`StaticArray<cVec4, 5>`, `0x00BB98C0` live); cutter hit callback `0x005EFA10` called from `blade_cut_entered` (first hit gates +0x3E0).
- 2026-10-20 (batch 14, raiden 1): Sai equip / create / spawn (`0x009C7E10` slots 2 / 3 in `mgrr-stage costume.rs`, factory row 0x32030 → `0x00ABDA40` / ctor `0x00AAF280`, `0x00B948D0` → `player/sai_weapon.rs`, live as `Controller::sai` ticking `0x00BEC5A0`; R-00 loads `wp10f0`, so no Sai there); OvercomeBridge state object with its path (`player/overcome_bridge.rs`, init `0x00B81F60`); not found: any requester of state 0x1D (not live). Task 3 (engine-object Raiden rows) not reached.
- 2026-10-20 (batch 14, raiden 2): OvercomeBridge path fixed from the exe: both `0x00A581B0` callers drop its returned parameter, the path parameter is the node time `+0x08` (base execute `0x00D82260`), `0x00A581B0` past the end returns the segment count, `0x00A54A60` is true with no points (also fixed in `BezierPath::at_end`); Raiden multiplier tables `0x00B7EF20` live at start-up from `pl0010_battleParameter` (`BattleParamTable`: getters `0x00D756E0`..`0x00D75860` by id with first-record fallback, scale `0x00B7EE70`; constructor `0x00AC0310` 1.0 defaults). Not wired: the attack multipliers `0x00B8DCC0` / `0x00B8DD50` (need the player manager `0x00C13920` weapon / upgrade records) and the other "Raiden helpers" rows (sound object, sub-weapon models, hit markers: engine objects not in the port).
- 2026-10-20 (batch 14, raiden 3): player manager `0x00C13920` (`PlayerManagerImplement`, `player/player_manager.rs`, `Controller::manager`): set-up `0x00C41040` / `0x009C7E10` words (`+0xE0` main weapon, `+0xE4` slot 2 = the old "manager mode", `+0xE8`, `+0xEC`, skill bits `+0xF0` from items `0x009C4930`), upgrade records `+0x5C` / `+0x70` (`0x00C138E0` / `0x00C13900` → `0x009C47F0` / `0x009C48B0`, save possession block, byte `+1`; none in the `0x00A4AE60` phases), skills / counters / battle points; `0x00B8DCC0` / `0x00B8DD50` as `MultTables::attack_mult(2)`, live in the hit energy `0x00BDA230` (their only exe caller: they scale Blade Mode energy per hit, not attack damage), `MANAGER_MODE` const replaced by the manager. `gfx_sys::current_phase_check` (`0x00A4AE60`) now returns its result. Not ported: DLC set-up `0x00C40B00` / `0x00C40DA0`, save write-back `0x00C13690`; `DAT_01BEA010` not live (0).
- 2026-10-20 (batch 14, cloth): post-control constraints ported from the listings (`motion_post.rs`: 0x00E3AC00 swing/twist, 0x00E3B160 twist, 0x00E3ADE0 twist + clamped slide (÷10), 0x00E3B3F0 / 0x00E3BAB0 two-axis aim on axes / explicit vectors, `run_post_control` dispatch for the 0x00E3C3B0 table incl. 0x00E3B310); `quat_to_euler` modes 1/2/5 sign fixed (0x00DDD1E0 uses DAT_016C4F58 = −2); cloth step 0x00A01350 partial (`cloth_step.rs`: checks, model scale, pose gather, axis lock, pose blend, stretch limit, exe order with host steps; integration / ground clamp / bone write-back / collision + length iterations still open, no live host).
- 2026-10-20 (batch 14, target manager): `TargetManagerImplement` live as `Combat::target_mgr` (`player/target_mgr_wire.rs`): the tail of Raiden's lock-on upkeep `0x00B856E0` (slot C = lock object unless `DAT_018A9EEC`, now `Ray::boss_flag` set by RAY startup / cleared by armless `0x00AF6980`; LT press `0x00B7A490` → A = `0x00C27130` 30° / 5 m, partner `0x00B7D160` → C / B (handles `+0x11A8` / `+0x1198` not kept, so none); no `0x00B7A500` → A, B cleared), the Zangeki root `0x00BD2570` slot B (queued on `ZangekiCtx::tm_root`), entity removal `0x00A806D0` (slot part). Found: no camera / HUD reader of the manager in the exe (only `0x00B856E0` reads A / B; vt+0xC / +0x10 / +0x14 have no caller); `0x0089BFC0` / `0x008D02B0` are DLC Zangeki roots (not in R-00). Root `+0x34` writer still not found.
- 2026-10-20 (batch 14, cloth 2): chain (cloth) step 0x00A01350 ported through the end from the `L:` listing (`cloth_solve.rs`: force frame + integration with data / local winds, "et0502_fall" ground clamp, limited bone rotation pass, collision iterations (triangles / spheres / midpoints) with nested length iterations and deferred accumulation, velocities, bone write-back incl. pin-bone copy, twist fix-up; `StepHost` now only supplies reset / sphere+wind pre-step / ground ray / bones / 0x00A17B00); TSV stays partial (only the argument-3 debug drawing is left); not live: nothing calls chain setup 0x00A039E0 or `UpdateHost::cloth_step` in the game yet.
- 2026-10-20 (batch 14, cloth live): Raiden's cloth runs in the game (`cloth_live.rs`): his parts load their `_0_0_clp/clw` set at spawn (`0x00A92380` → `0x00A04230` / `0x00A039E0`; hair `pl0101` 23 nodes, blade tassel `pl0102` 6 nodes), bone ids map through the part skeleton to world matrices, the `StepHost` / `Bones` host writes the bones back into the skinning pose (`0x00A15310` refresh, `0x00A165B0` / `0x00A17B00` dirty update, `0x00A07820` clear), ground ray over the collision raycast, and `player::pose_parts` steps it after the attach follow through `0x00A9D3E0` (`motion_hook`, dt = Raiden's time scale; `BehaviorAppBase` vt+0x244 = `0x0040DB80`). Not ported: wind driver `0x009FBDD0`, world wind `0x009FFDF0`, `clh` reader `0x009F82E0`; the blade (unskinned) tassel stays still. Ignored install test steps both sets 120 frames without NaNs.
- 2026-10-20 (batch 14, light): the Work `+0x228` block is `m_DirAng[8]` (property table `0x00A2B640`; `+0xC` `m_ShadowMove`, `+0xBE0` `m_ShadowDirIdx`). `mgrr-stage` `light.rs`: `set_work` now matches `0x00A424B0` (fraction cleared, keep-sun copy of `m_ShadowMove` / `m_DirAng` into the new Work via `GadWork::inherit_sun`, counter 1.0 on the immediate path, no `c <= 0` shortcut, shadow index `+0xBF0` moved at blend start, room pass `0x00A1FCC0` as `room_pass` with pool lights carrying the Work No `+0x74`); `step_blend` (`0x00A391A0`) with the event fraction branch and previous = target at the end; `0x00A389E0` field set checked; `m_ShadowMove` sun turn of `0x00A40E10` (`step_sun_move`, globals `DAT_01BE7518` / `7514`); `set_event_blend` (event part of `0x00A45590`, not called yet). Live: shadows follow the blended `+0xBF0` index and the moving sun via `shadow()` / `light_dir`. TSV: `0x00A424B0` / `0x00A389E0` / `0x00A391A0` translated, `0x00A45590` partial with notes. Notes: `docs/re/functions.md` "Batch 14 (light)".
- 2026-10-20 (batch 14, cloth wind): the cloth wind sources move (`cloth_wind_drive.rs`): source driver `0x009FBDD0`, local sources `0x009FF680`, world wind `0x009FFDF0`, wired in the step's pre-part as `0x00A01350` orders them (Raiden's hair `clw` source now blows from the owner); `_clh` hit shapes load (`0x009F82E0` reader) and feed the step's spheres (`0x009FBC50`); the blade `pl0102` is drawn skinned on its own bones with its tassel cloth stepped after the blade follows bone 0x700 (`player::SwordBones`). The global wind work `DAT_01BE8EA0` has no writer in the exe (mode 0 kept).
- 2026-10-20 (batch 14, blade engine 1): 51 partial "Blade engine" rows in 0x00928000..0x0095FFFF moved to translated after re-checking each against the exe: 46 Items rows (cure values are one flat word table with the difficulty added to the word index, `0x0094DB50`/`DCB0`/`DE20`, fixed from a per-difficulty table; `0x00953D50` does nothing unless `0x00DD3290()` and then always empties the list; `0x009484D0` calls vfunc +0x114 on the item's `+0x7B0` object, not `+0x1EC`), `0x0095CAC0`/`0x0095CC20` (`gut_watch::player_energy_empty`: `Pl0000_energyEmpty` on the Raiden-cast player), `0x009295C0`/`0x0092AC10` (`damage_rigid::group_fade_step`: the group fade ends when an alpha goes below 0, resolved from the listing) and `0x0093BDD0`. Still partial: DRInfo per-level Havok bodies, the `0x0092A0A0` effect placement / CORE pack, the radial-push sound table, SeTrack Wwise post, game-control owners, one-entry DamageRigid. None of these are on a live path yet (the item manager, DRInfo owner and gut-reward trait have no live implementor).
- 2026-10-20 (batch 14, blade engine 2): 39 partial "Blade engine" rows in 0x00A15000..0x00AE5000 moved to translated after re-checking each against the exe. New ports: `EmBase::debris_child_init` (0x00ACEB90, debris owner + parent kind words), `datsu_gut::glow_apply` (0x00AC6A70 per-mesh tint + exact "naizou_dai"/"blue_dai" flag pass; `gut_tick` now steps the glow timer +0x880 live), `obj_base_aa::physics_switch` / `physics_post_update` (0x00A8F690, the collision/body pair runs twice; 0x00AA15C0), `spawn_bullet` / `laser_bullet_update` (0x00AD09E0 / 0x00AD1950), `ObjAc::wp_effect_attr_post` (0x00AC59C0). Verified as-is: ModelCutCtrl init / skeleton, BehaviorEmBase update / cleanup / split / hide / show, BulletBase update / cleanup, delete-once copies, dtor wrappers, turn 0x00A984B0, caution init, death drop. 50 left partial (x87 / stack-mangled operands, Bevy-replaced input, untraced pad map writer, gut attach 0x00AE4660).
- 2026-10-20 (batch 14, gekko): Gekko open items from batch 13: SetInfo record offsets from the reader `0x00CA1790` (enemy copy at `+0xAB0`: `+0xAFC` SetRtn, `+0xB08` PathNo, `+0xB24` BezierNo (new `SetInfo::bezier_no`), `+0xB84` InitialRtn, `+0xB8C` InitialPos), placement `0x00B69F50` live in `Gekko::place`; async casts `enemy/em0030/probes.rs` (`0x0090FB00` queue → manager pass after the objects → `0x00907640` next frame): space sweep `0x00B6F9B0` / `0x00B67430` (free flags `+0x1810..+0x1828` now feed the turn think instead of `rush_ok`) and wall check `0x00B6F890` (`+0x183C`) live; frame time `+0x910` from the time-group channel (`TimeScale::channel`, enemies channel 2), update group `+0x604` changes (grab 0x32 → 2, vt+0x15C → 6) queued. Open: PathNo reader default 0 vs port -1, route setup `0x00AA0BA0` / `0x00AA0920`, caution cones, `+0x183C` readers, group queue consumer / Em0030 class id, cast filter / mask (DEVIATION).
- 2026-10-20 (batch 14, raiden 4): 4 partial Raiden rows in 0x00B70000..0x00B9FFFF translated: attack homing `0x00B8CED0` now steers to the aim part's point (`CombatIn::aim`, `0x00C15010`) and skips its second part when the target's motion flag 0x1D is up (enemy `vtable +0x228` = `0x00AC4B90`, `CombatIn::aim_flag_1d`); Raiden's `+0x1380`/`+0x1384` shown to be always 0 (pure `homing_step` + test); mash count `0x00B7A7C0` live in the Gekko wire tug (pressed word + stick push, was any low-16 press); `0x00B81BE0`/`0x00B81DF0` yaw-to-offset ported (`parkour_narrow::yaw_toward_offset`, test). Notes refreshed for `0x00B86B00` (0x5E / sub-weapon actions), `0x00B94ED0` (engine bits from the dump), `0x00B87DF0` (+0xF0 = inverse up frame), `0x00B99330`/`0x00B99680`.
- 2026-10-20 (batch 14, raiden 5): Blade Mode ready / stance rows re-checked against the exe: 7 rows to translated (`0x00BBB430` landing request, `0x00BBC850` air stance `zangeki_bbc::air_stance`, `0x00BD6370` stance unit `zangeki_event_rows::stance_unit` live in `blade_idle` (blend 0.1 s, kind-8 rules, Raiden `+0x40BC` = 1 from `0x00BE3E60`), `0x00BE4C10` / `0x00BE4D00` Ready (unit 0xED / 0x141 by `0x00BD6530` instead of a fixed 237 / 3-frame blend; `Et0006` `+0x8D0` cleared at enter and until frame 12), `0x00BCD2C0` Chance exit (`+0x4058` write-only)); fix: `Et0006` refresh now gated by context `+0x2F4` like `0x00BF1190` / `0x00BF89B0`. Remaining partial rows in 0x00BA0000..0x00C2FFFF are engine/proxy calls, unported motion-blend detail (Hold poses `0x00BD6860`), or events / Intercept / OnParts not reached in R-00 (notes in the TSV, functions.md "Batch 14 raiden 5").
- 2026-10-20 (batch 14, raiden 6): 20 partial Raiden rows in 0x00B70000..0x00B9FFFF translated. Blade Mode enter / leave `0x00B7E090` / `0x00B8A040` / `0x00B8A140`, the host form of `0x00B89E20` (state 0xB reset, work `+0x2F0` hold) and the idle reset `0x00B87BD0` in `controller/blade_in_out.rs` (work block `+0x2F0` added); aerial request `0x00B86B00` fully ported (`controller/air_request.rs`: all sub-weapon kinds, the 0x5E branch, the buffers) and live through `air_attack_choice` with the arguments read from the dump (`light_ok, fresh, strong_ok`: `again` now comes from the second argument instead of the inferred "in 0x5B" test); 0x5E itself stays unstarted (DEVIATION: `0x00B99D60` needs Raiden vt+0x324 / +0x388, unidentified; skill 0x2000 is not owned on a new save); 14 engine-call wrappers (`0x00B804F0`, `0x00B80560`, `0x00B80580`, `0x00B84B90`, tunnelling guard `0x00B84BF0`, `0x00B866C0`/`E0`, `0x00B88400`/`480`/`710`/`960`, `0x00B88C50`/`C90`/`D30`) in `player/raiden_calls.rs`. Left partial with notes: `0x00B87FF0` (stack-mangled sums, bone order 0x12/0x16/0x91/0xD1), `0x00B808D0`, `0x00B87120`/`0x00B87260` (apply targets unnamed), `0x00B87970`, the rest untouched.
- 2026-10-20 (batch 14, raiden 7): Blade Mode in / out made live: `0x00B7E090` (`blade_mode_in`), `0x00B8A040` (`blade_mode_out`), action 0x45's input `0x00B95270` with the newly ported leave check `0x00B89F80` and `0x00B89E20` (typed inputs) run on the Controller through `controller/blade_in_out_live.rs`; `enter_blade` / `exit_blade` split into the work state's `zangeki_enter` / `zangeki_exit` and the homemade resume (`b.air && !grounded`) and LT-release gate (`!cutting`) removed: Blade Mode now holds while the work is busy (`0x00B83E50`), resumes the fall from the work's `+0x3EC` (`0x00BB8000` / `0x00BB6DA0`), and the duel blocks the typed-input entries. Forced leaves (`0x00B92BE0` → `Dead`) end through `0x00B8A040` (*unresolved*). 2 install tests + 1 unit test.
- 2026-10-20 (batch 14, render): render / shader / effect partial + documented rows re-checked against K: dumps; 0 rows to translated (17 notes refreshed). UI prim draw `0x00CCBA80` blend / target / clear / scissor / shader-override table ported (`ui_ctrl::prim_states`) and its colour blend now drives `ui/render.rs` pipelines; mode-9 grid colour fixed (screen colour then fade colour, for every blend); shader-set objects per mode recorded. Motion blur: direction-quad draw gate, quad states and the `0x100` fallback set added to `render/motion_blur.rs`; the GPU passes stay undrawn (output only reaches effect texture 0xFD, unused in R-00). Not found: the writer of the UI screen colour `DAT_01DC2050` (UI manager `0x01DC2010 +0x40`, object-relative), the `.pso` of UI shader sets 1-4; DOF / HDAO stay unreachable on PC (docs/re/shaders.md).
- 2026-10-20 (batch 14, engine): 34 Engine rows 0x00D00000+ to translated (plus helpers 0x00DDB6B0, 0x00DDD1E0): motion node default slots / effect binding stops / root delta (new motion_node_defaults.rs), Euler-by-order converters, Euler lerp, pivot rotation, matrix angles, point-segment (engine_math.rs; camera_steer and motion_basics now use them), HandIk save slots; fixed 0x00DDD1E0 modes 3/4/default atan2 sign (x -2.0) from the x87 listing; 0x00E2D8E0 verified.
- 2026-10-20 (batch 14, raiden 8): the homemade `blade_wanted` gates are gone: idle / walk / run / jump / fall take Blade Mode through `0x00B89E20` (no ground test; the free-run fall 0xD too), the attacks / air attacks / landing / free-run strongs / special inputs through `0x00B89F30` (motion flag 0x17 or 1 or the Chance slow `+0x341C`, after the parry); `0x00B89E20` now reads manager mode 5 with `+0x1400`; `+0x405C` is 0 in the exe, `+0x3450` / `+0x3860` / `+0x40B8` have no port writer.
- 2026-10-20 (batch 14 summary): Blade Mode (cut-stop speed drop replaces the "rumble" reading of 0x00B87120; real pad rumble only in Zangeki enter 0x00BF1210; lock-on root 0x00BD2570; line cap 5; cutter hit 0x005EFA10; Idle / Ready stance units; enter / leave 0x00B7E090 / 0x00B8A040 and the action-input gates 0x00B89F30 / 0x00B89E20 now the live path, homemade gates removed); Raiden (Sai equip / spawn, OvercomeBridge state (no requester in the exe), multiplier tables, player manager 0x00C13920, hit-energy scale 0x00BDA230, attack homing to the aim part, aerial request 0x00B86B00, target manager live); cloth (step 0x00A01350 all stages, live for pl0101 hair and the pl0102 tassel, wind drivers, _clh shapes; five post-control constraints; quat_to_euler sign fixes); light work 0x00A424B0 complete; UI prim draw states; Gekko SetInfo / async casts / time channels; 90 Blade engine and 36 Engine rows; one Rust copy of 0x00D51790. Open: forced Blade Mode leaves after node 0xB DeadStatePl0010; root Zangeki +0x34 writer; Raiden speed object (0x00E04A00) not modelled; 0x5E aerial behaviour (vt +0x324 / +0x388 unknown) and sub-weapon actions; +0x3450 / +0x3860 / +0x40B8 writers not ported; world wind writer DAT_01BE8EA0 not found; UI screen colour DAT_01DC2050 writer; motion blur / DOF passes not drawn (no R-00 consumer / PC path); gut glow tint not rendered; item manager / DamageWork not live. TSV: 5542 translated, 774 partial, 169 documented, 55 ported. 1849 tests.
- 2026-10-20 (batch 15, raiden 1): Raiden's speed object live: `0x00B87120` → `0x00E04A00` / `0x00E049A0` / per-frame `0x00E087F0` on `player/raiden_speed.rs`; the per-cut speed drop (record 0x100, 0.01 for 3 frames) now scales Raiden's rate (`Controller::player_rate`: Blade Mode motion, lean, cut steps, `TimeScale::player`). `+0x3450` found to be `Slow::flag` and wired into `0x00B89E20`. 0x5E callees identified from `Pl0000::vftable` 0x0169C8EC (`+0x314` 0x00AC0C90, `+0x318` 0x00AC0CC0, `+0x324` 0x00B7AD80 = `+0x8A0`, `+0x388` 0x00B87BD0) and `0x00B884C0` documented; 0x5E stays unhosted (velocity / `0x00B94790` not mapped onto the body). Sub-weapon aerial handlers 0x9A..0xB4 listed. `+0x3860` / `+0x40B8` writers found (0x00B7CCC0; 0x00B95140 / 0x00C064C0), not ported.
- 2026-10-20 (batch 15, blade 1): forced Blade Mode leaves resolved: `0x00B92BE0(ctx, node, 100, 1)` makes the *calling node* the work's `DeadStatePl0010` (0xB; init `0x00B90E10` / execute `0x00B90EA0` raise the hold `+0x2F0`), so action 0x45's input `0x00B95270` leaves on the next frame through vtable `+0x388` = `0x00B87BD0` (idle) and `0x00B8A040`: Chance / Intercept (child Dead, root still 0x44) resume as an LT release does, the no-life root leave ends in idle with the machine kept in Dead until `0x00B89E20` resets it (`controller/work_dead.rs`, `blade::Child::Dead`, `Controller::work_dead`; vt+0x388 now ported). Root Zangeki `+0x34`: no writer in the exe (ctor, slots, node links and a store sweep checked; notes in functions.md "Batch 15 (blade)"). 1850 tests.
- 2026-10-20 (batch 15, fx 1): gut glow tint drawn: the exe's mesh colour chain traced (`+0x10` → `0x00A09090` `+0x40` → `0x00A0ACC0` / `0x00A0AD80` draw item → `0x00A16950` → `0x00FC9CE0` → `0x00FB0190` c77); `0x00FB0190` translated (`render/mesh_colour.rs`), each gut's glow draws get their own material copy and `spine_pose` writes the `0x00AC6A70` colour every tick (inferred static tint in `load_gut` removed). Motion blur / DOF: no pack in the install samples effect textures 0xFC / 0xFD and the DOF draws stay unreferenced: no R-00 path draws them (documented, nothing ported). UI screen colour `DAT_01DC2050`: only writer is the manager init `0x00D0D500` (1,1,1,1; `ui_ctrl::MANAGER_COLOURS_INIT`). World wind `DAT_01BE8EA0`: no writer in the image (only the CRT static init `0x014AFA60` touches the block): mode 0, no world wind on PC.
- 2026-10-20 (batch 15, raiden 2): aerial `0x5E` hosted live (`controller/aerial_5e.rs`: `0x00B99D60` on the Controller, input `0x00C096E0` as `RaidenWork::aerial_5e` with its traced chooser config; field map +0x890..+0x898 = air.vel, +0x1024 = homing.y, +0x90 = new body pitch, +0x8A0 = air.landed, +0x27D0 = hit_word from combat); `0x00B94790` found to hold no body motion (all parts already ported); the phase-3 aim addend is the inverse matrix's translation (DEVIATION removed), `0x00DDE510` sign traced; sub-weapon actions 0x9A..0xB4 all gated on custom-weapon kinds 1..5, unreachable in R-00 (kind 0), not ported.
- 2026-10-29 (batch 15, raiden 3): `0x00B87260` (Raiden vt+0x218) found called every frame by `0x00ABB300` and wired live (delayed speed sets + the `+0x730` countdown on `RaidenSpeed`); `0x00B87FF0` listing traced (order 0x12/0x16/0x91/0xD1, w sum, `0x00A12310` vectors) and its flags shown never raised in the exe; `0x00B87970` no-op in R-00 (blade kind 9); `0x00B7CCC0` dead code (new `Dump.java` `m:` word search: no pointer anywhere), so `+0x3860` is 0; Hold poses `0x00BD6860` use the exe air test and the 0.99 node cap; `0x00B808D0` decoded (`+0xFE0` area handle, not ported). 3 rows to translated, 20 notes refreshed. 1857 tests.
- 2026-10-29 (batch 15, gekko): Em0030 partial rows re-checked against the exe: vtable base 0x01678644 and the think / exec dispatchers 0x00B73B40 / 0x00B73E60 mapped (0x00B61920 is the think of 0x50007, 0x00B62140 of 0x80000); live now: not_hidden 0x00B62B50 gates the stagger meter and blow bits 0x800 / 1 in the hit handler, vt+0x15C 0x00B62680 at 0 hp and in the death / explode bodies, the dead-body relay 0x00B64880, the +0x183C readers (walk / wait thinks) and the side reaction 0x00B6F6A0 (steps 0x40004 / 0x40005). +0x17FC found (attack line 0x00B671A0 result). Still partial with exact notes: rows needing the voice object, item holder, cut-control object, partner +0xA84, routes, vt+0x208 / +0x158 / +0x19C callers, and 0x50007 (0x00B71740 plan not live). PathNo default and the group queue consumer stay open.
- 2026-10-29 (batch 15, game work): partial rows 0x00C30000..0x00CFFFFF re-checked against the exe: lock-on best part `0x00C58490` runs the radius `+0x10` pass before the reach `+0x18` pass (port had it reversed, fixed) and its `0x00C4E8F0` on-screen pick is now applied in `targeting.rs Ctx::best`; `0x00C414C0` mapped (caller `0x00C57F00`); UI cursor y uses the margin word `+0x5C` (`0x00CAD560`), `0x00CAD2A0` test-and-set ported; alert nearest starts at 1.0e8 (`0x00C3C970`); set slots / leaf helpers verified; sound tables, alert action-id branches, path walker callers, collectibles wiring left partial with exact notes.
- 2026-10-29 (batch 15, engine): Engine partial rows 0x00D00000+ re-checked: root-motion apply 0x00E30220 fixed from the listing (+0x58 turn matrix, Rx·Ry·Rz·base); Euler slerp 0x00DE21A0 reference end / zero-difference exit fixed (mgrr-anim); 0x00E2D850, 0x00DE4DC0, 0x00DE5B60, 0x00DDB2A0, 0x00DDB430 (DirectInput DEVIATION), 0x00DE21A0, 0x00D7DEA0 (capsule factory), 0x00EB0240 to translated; 0x00DA9660 point request + 0x00DA0690 forward point ported (caller unwired); notes refreshed for 0x00DA8EA0, 0x00DE05B0, 0x00EB5760, 0x00EB5C50, 0x00DC1300, 0x00E278A0, 0x00E28240.
- 2026-10-29 (batch 15 summary): Blade Mode forced leaves go through the work's DeadStatePl0010 node 0xB (`controller/work_dead.rs`: 0x00B92BE0 / 0x00B90E10 / 0x00B90EA0, then 0x00B87BD0 + 0x00B8A040 in action 0x45's input); root Zangeki +0x34 has no writer in the exe (stays 0); Raiden speed object 0x00E04A00 live (per-cut speed drop via 0x00B87120, fade 0x00E087F0, delayed sets 0x00B87260 = vt+0x218 from 0x00ABB300); aerial 0x5E hosted live (`controller/aerial_5e.rs`); sub-weapon aerials 0x9A..0xB4 unreachable in R-00; +0x3450 = Slow::flag, +0x3860 writer 0x00B7CCC0 is dead code; gut glow tint drawn through 0x00A09090 -> 0x00FB0190 (PS c77); motion blur / DOF have no R-00 path; UI screen colour only set by init 0x00D0D500; world wind DAT_01BE8EA0 has no writer; Gekko not_hidden / group 6 / dead-body hits live, +0x183C readers wired; lock-on order 0x00C58490 and screen pick 0x00C4E8F0 fixed; Euler slerp 0x00DE21A0 and root-delta rotation order fixed. Open: +0x40B8 (event return), Hold-pose sound nodes, Gekko rows needing voice / item holder / cut control / partner objects, enemy message queue 0x00C5E350, sound tables, path walker callers, model motion update 0x00E3F050, 0x00DA9820 roll order. TSV: 5580 translated, 738 partial, 169 documented, 55 ported. 1860 tests.
- 2026-10-29 (batch 16, enemies): enemy message queue `0x00C5E350` traced end to end and live (`enemy/msg_queue.rs`, `EnemyMessages`): record layout (delay / duration / count / corps / group / member / filters / area / point, bit set per corps×group), update `0x00C61D10` → `0x00C5E5E0` → dispatch `0x00C59EB0` / `0x00C4F330` / filter `0x00C41910` with area tests `0x00C15BE0` / `0x00C283D0` / `0x00C28410`; senders `0x00A85670` (0.5 s to the corps), `0x00A85780` (message 2 to every corps in a 40 m cylinder, radius caution +0x138) and the trigger `0x00C88350` now go through it; Em0030 `0x00B675F0` is the queue's acceptance for Gekko. Gekko `+0x7B0` found to be a RigidBodyCollision (not a voice object) and `+0xA50` the Em0030Body child flag guarding the kill registration `0x00AC8710` (kind / notify per death path documented; not wired). Open: Gekko message 1 (no Gekko caution manager), partner +0xA84, cut-control +0x370, item holder, path walker callers / PathNo default, `0x00E3F050`.
- 2026-10-29 (batch 16, raiden): `+0x40B8` traced: set by `0x00B95140` only for return action 0xB with the QTE bit (`DAT_01BEA060 & 0x2000000`), and the only `0x00B89C20` callers passing 0xB are event types 0xD / 0xE (`0x00B66210` / `0x00B660AD`, not R-00): stays 0 in R-00, read by `0x00B89E20`, cleared on standing (`0x008E2740`). Found the `+0x10A8` reader: `0x00B95140` sends Raiden to action 0x49 (`0x00BC14E0`, table entry `0x00C055F8`) while it is ≥ 1, and the Zangeki jump / vault Zangeki set it (0x2AA `7502` / 0x52A `6066`), so both events now end in `Act::EventUnit` (gravity off, unit at speed 1.5, idle at its end; `controller/event_unit.rs`) instead of the fall (their `0x00D82510(0xB)` is the work node Dead, not action 0xB). Hold-pose "sound nodes" are `0x00E36AC0` slot speeds (kind 8 reachable via the Zangeki jump; not modelled, documented). `0x00DA9820` / `0x00DA9660` callers are engine / trigger cameras, not Raiden (left for the camera group). Partial-row sweep not reached. 1861 tests.
- 2026-10-29 (batch 16, game work): Gekko kill registration gate live (`0x00B62B20`: kind 4 with hit `+0x90` 0x200, counted only with `+0x90` 0x800; break down (3,0,0) and the cut (3,1,1); `GameWork::kill_as` = `0x00C1B7F0`, class 3 does not refresh the chain); `PathNo` default 0 as the exe (R-00 Gekkos name -1 / SetRtn 0: no route start); path walker call chain traced (`0x00AA0920` walker per Gekko, `0x00A9D2F0` step, `0x00B67D50` → `0x00A8D330` / `0x00AA09C0` → `0x00A8D640`) but not live (no runtime graph / per-enemy walker); trigger EmMsg word (`0x00C80B80` init, block `+0x34`) carried; flag set load `0x00C81FB0` return fixed. TSV: 5586 translated, 732 partial. Open: walker / graph runtime, alert action-id branches (soldier `+0x4B0` mapping unknown), sound tables, collectibles wiring, `0x00B69220` / `0x00B634D0` / `0x80002` registrations.
- 2026-10-29 (batch 16, raiden 2): Intercept / OnParts / Datsu rows re-checked against the exe: `+0x10A8` is 16-bit and both Datsu inits write −1 (`0x00BCD817` / `0x00BCDBA5`, live in `enter_zandatsu`); OnParts part type `+0x38` by bone `+0x408` ported (`zangeki_writers::on_parts_type`): the part QTE's camera return is 25 for every RAY part (port gave 5 for area kind 0xC, fixed); OnParts exit `0x00BD0590` now stops the slow (`0x00B7AA80`); action 0x49 end makes its camera calls `0x00DA8810(0)` / `0x00DB3E80(0, 1)`, its step-1 engine calls identified as the motion player tick; notes refreshed for 0x00BB75F0, 0x00BD0590, 0x00BCFC90 (Intercept never picked in R-00), 0x00BCD390, 0x00BCD870; 0x00BE9590 / 0x00BFF980 / 0x00BCFB70 unchanged.
- 2026-10-29 (batch 16, engine): trigger camera `0x00C775F0` ported whole (`radio::CameraBlock`: pitch / distance / focus with their counts, slot-2 requests in that order); its focus (flag 4 → `0x00DA9660`) is only set by `CameraFocus` (`0x00C887A0`), absent from R-00, and the angle gate needs camera words the follow camera lacks: stays partial. `0x00DA9820` x87-traced: roll order confirmed, output 0 is the negated pitch (fixed in `camera_core::view_angles`; `0x00DE5380` roll order confirmed too). Model motion update `0x00E3F050` ported as `motion_model_update::update` (order, owner gate, root modes; not wired: mgrr-anim has no cModel block). Engine partial rows: `0x00FBA300`, `0x00E30220`, `0x00E36390` / `0x00E36450` → translated; `0x00EB5C50` / `0x00EB5760` notes corrected from the listing (port blends from the previous target, exe from the current blend); `0x00E33A10`, `0x00E38930` notes refreshed. TSV: 5587 translated, 731 partial, 168 documented, 56 ported.
- 2026-10-29 (batch 16, raiden 3): `0x00BE9590` (enemy hit check / parry) read whole and compared line by line; `controller/parry_check.rs` now runs it first in the hit path (before the invincibility, as `0x00C04430` does; `Act::Parry` no longer ignores every hit, only the 30 invincible frames), with the counter `+0xB90` armed by `0x00B8CD60` (`parry_arm`: invincibility cleared, 90 frames, run down in every action by `0x00BF2740`; with Flag1 bit 1 only armed, no stance) and both parry paths (stance in Flag0 bit 11 / outside it in Flag1 bit 1); fixes: plain parry unit 0x3DA / 0x3DB by record level > 5 (was alternating), perfect parry refused for record `0x1000`, guard break `0x100` → 0x3DC with no hit stop / sound / invincibility (`HitResult::GuardBroken`), flag0 bit 7 / `0x2000` / `0x400000` skip, rumble (1, 1, 8), chip damage under `0x00B80980`. Stays partial: sword lock (vt+0x184 = 3), grab 0x4D, air 0xBD..0xC0, `+0x2C14` / `+0x2C1C`, screen slot `0x00DA0F50(1, 15, 1)`, RAY's hint (no sub-phase in the controller); `0x00B8CD60` set back to partial (0xC6 / `+0x27E0` exception, buffer hold in hit stop, 0x20600 angle π missing). Partial-row sweep not reached. TSV 5590 translated / 728 partial after merging main. 1874 tests.
- 2026-10-30 (batch 16 summary): event Zangeki jump / vault now end in action 0x49 through +0x10A8 (`controller/event_unit.rs`; Datsu enters reset it to -1); +0x40B8 only set by event types 0xD/0xE, never in R-00; Hold "sound nodes" are slot speeds (0x00E36AC0), not modelled; enemy message queue 0x00C5E350 live (`enemy/msg_queue.rs`: 0.5 s group alert delay, message 2 cylinder broadcast across corps); Gekko +0x7B0 is a RigidBodyCollision, +0xA50 = body child created; Gekko kill registration gate (+0x90 bits 0x200 / 0x800) and `GameWork::kill_as` 0x00C1B7F0 live; PathNo default 0 (R-00 Gekkos use -1); OnParts part type 0x00BB75F0 fixes the RAY part QTE camera return (25 frames); parry check 0x00BE9590 reordered before invincibility, +0xB90 counter, guard break 0x3DC, level-based parry motion (`controller/parry_check.rs`); trigger camera 0x00C775F0 ported, 0x00DA9820 pitch sign fixed, model motion update 0x00E3F050 ported (not wired). Open: path walker (needs runtime path graphs + path manager), Gekko caution manager / partner +0xA84 / cut control +0x370 / item holder, action 0x49 QTE exit, parry sword lock / grab / air variants / +0x2C14, ~60 Raiden partial rows 0x00B70000..0x00C10000, ~50 engine partial rows, fog blend snapshot 0x00EB5C50. TSV: 5590 translated, 728 partial, 168 documented, 56 ported. 1874 tests.
- 2026-11-01 (batch 17): parry inferred bits resolved from the exe: parried actions count as the stance for their whole length (not 0xBB / 0xBC), the first frame reads the old motion's flags (confirmed), `0x00B8CD60` spends no press (inferred clear removed). Flag 31 exception for 0xC6 + `+0x27E0` live, pi angle against Sam, air skill 0x1000 gate. `+0x2C14` has no writer on Raiden (stays 0). Record `0x400000` is a push (action 0x4D `0x00BE9BE0`), not a grab: read, not ported (hit entry `+0x130` writer untraced). Action 0x49 end plays the QTE out cue. `ZangekiNormal` init `0x00BB7550` read: no enter BGM, port's plain enter BGM removed. Open: 0x4D point, air parry 0xBD..0xC0, `+0x2570` hold, sword lock, fog snapshot `0x00EB5C50`, `0x00EB2490`, wiring `0x00E3F050`, walker / path manager, Gekko caution, partner +0xA84, cut control +0x370, item holder, sound tables, collectibles, the rest of the Raiden partial rows (not swept). 1874 tests.
- 2026-11-01 (batch 17, sweep 1): rush `0x00C09080` / `0x00B986A0`: each loop press adds 0.05 to `+0x924`, applied as motion speed; `+0x2570` held at 2 in a hit stop (`0x00B8CD60`, translated); aerial light wrap to unit 0 fixed (`0x00B99330`); landing's end into the run loop has no blend (`+0x9A4`); `0x00B895D0` rebuilds the up frame (identity upright, nothing to port). `0x00B99680` has no Ghidra function, so its sink's rate factor stays unchecked. Sweep reached the air, rush and run rows; the idle / walk / run inputs were dumped but not compared. 1874 tests.
