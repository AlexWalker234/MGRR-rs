# §5. Toolchain and commands  (moved out of CLAUDE.md)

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
  # LMB with the stick toward a coming attack = parry, press E (pad RB) = toggle lock-on (camera + marker; C / LB = sub-weapon),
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
