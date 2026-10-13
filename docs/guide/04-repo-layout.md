# §4. Repository layout  (moved out of CLAUDE.md)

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
    mgrr-fx/              effect packs (EffectLibrary), the EST simulation (sim.rs + sim/{types,base,step,children,draw,model,helpers,tests}.rs: effect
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
                          ray.rs (+ ray/*.rs: base, tick, attacks, parts, util, tests, ...) Metal Gear RAY (Em0200 + the roof's Em020a), caution.rs the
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
