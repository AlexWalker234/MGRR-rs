# mgrr-game — the game on Bevy

`crates/mgrr-game` (binary `mgrr`) is the game itself: a [Bevy](https://bevyengine.org)
app that boots the install, shows the title screen and runs R-00 (`pa10`) with
Raiden, effects, sound, music and the HUD. Everything the standalone viewer
(`tools/mgrr-viewer`) does for the stage is reproduced here on Bevy's ECS and
renderer; the viewer stays as a dev tool. New gameplay code goes here.

```text
Boot ──► Title ──(confirm)──► Loading ──► InGame ──(Esc)──► Title
  sound engine, effects        stage, Raiden,   60 Hz FixedUpdate in
  core, UI library             fx, banks, HUD   the original frame order
```

## Running

```powershell
cargo run --release -p mgrr-game                       # window: title -> menu -> pa10
cargo run --release -p mgrr-game -- --stage pa10       # straight into the stage
cargo run --release -p mgrr-game -- --title --stage pa10:road_start
```

Window controls:

| Where | Input |
|---|---|
| Title | any key / pad button = PRESS ANY KEY; Up/Down, W/S, D-pad or left stick = cursor; Left/Right (A/D, D-pad) = YES / NO in questions; Enter/Space/pad A = decide; Esc / Backspace / pad B = cancel (one menu level up); pad Back = quit |
| Stage (play mode) | Raiden with the game's PC / pad bindings (`docs/player.md`): WASD / left stick move (Tab = walk), mouse / right stick camera (middle mouse / R3 = reset), Space / A jump, left / right mouse or X / Y attack, Ctrl / RT (hold) ninja run; `F1` toggles a free fly camera (WASD, Q/E, Shift, drag to look, wheel = speed); Esc / pad Start = pause menu; pad Back = straight to the title (dev) |
| Stage with `--anim` | orbit camera around Raiden: left/right drag or right stick orbits, wheel or triggers zoom; `F1` fly camera |

Without `--anim` Raiden is played (subsystem 11, `docs/player.md`): the
controller and its states from the exe, the stage's Havok collision, the game
camera from `CameraFactor*.bxm`, his life on the HUD. `--input-script file`
drives him from a script (deterministic captures; the devices are ignored),
`--record-input file` writes what was played in the same format. With `--anim`
he plays that motion script on a loop with the orbit camera (single-motion
captures).

Headless captures (no window, deterministic, see "Captures" below):

```powershell
.\target\release\mgrr.exe --stage pa10 --screenshot shot.png --anim-time 4.6 --camera-path "..."
.\target\release\mgrr.exe --title --stage pa10 --record out.mp4 --seconds 15 --press-at 6
.\target\release\mgrr.exe --title --press-at -1 --screenshot title.png --anim-time 6.5
```

The options are the viewer's stage options with the same meaning (`--anim`,
`--anim-dat`, `--fade`, `--camera`, `--camera-path`, `--fx`, `--fx-sound`,
`--no-stage-fx`, `--no-sword`, `--trail`, `--no-player`, `--no-sound`, `--no-music`,
`--sound-banks`, `--music-state-at`, `--enemy-at`, `--hud-at`, `--subtitle-at`,
`--title-seconds`, `--press-at`, `--msaa`, `--width`/`--height`), so a viewer
command line produces the same picture with `mgrr`. Differences: the HUD is always
on (`--hud` is accepted, `--no-hud` hides it), `--confirm-at` sets the title confirm
time (default `--title-seconds` − 0.6 s), `--window-width/--window-height` size the
window, `--standin-shaders` draws with the approximation WESL instead of the game's
translated shaders (and no colour filter), `--no-filter` skips the colour grading,
`--costume N` dresses Raiden in costume table entry `N` instead of the phase's
(`docs/re/player.md`; 14 = the prologue's), `--hud-style white|black` forces the
prologue / later-chapter gauge (default `auto`: by phase). Env: `WGPU_BACKEND=dx12|vulkan`, `MGRR_NO_BC=1` (CPU texture decode),
`MGRR_SOUND_VERBOSE=1` (every posted event / voice, with tick times),
`MGRR_MATERIALS=1` (log every material's shader name, translated pair or stand-in
classification, slots, render state and parameters), `MGRR_DUMP_WGSL=1` (write the
translated shader modules to `re/tmp/wgsl/`), `MGRR_KEEP_WAV=1` (keep a recording's soundtrack), `RUST_LOG`
(replaces the default log filter `warn,mgrr_game=info,wgpu=error,naga=warn`).

## Bevy version

**Bevy 0.20.0-rc.2** (crates.io, 2026-10), default features off, enabled:
`std, async_executor, multi_threaded, bevy_asset, bevy_log, bevy_state, bevy_winit,
bevy_gilrs, bevy_window, bevy_render, bevy_core_pipeline, bevy_pbr, bevy_light,
bevy_camera, bevy_color, bevy_image, bevy_mesh, bevy_shader, bevy_material`.

Why the release candidate: 0.19.1 (latest stable) is on wgpu 29, while our crates
are on wgpu 30. 0.20 uses wgpu 30 and glam 0.33, so one wgpu and one glam are linked
and matrices pass between `mgrr-*` and Bevy unchanged (the workspace glam moved from
0.30 to 0.33; `mgrr-render::camera` uses `glam::camera::*` for the deprecated
`Mat4::look_at_rh` / `perspective_infinite_reverse_rh`). It builds with the
project's `x86_64-pc-windows-gnullvm` toolchain and static CRT without changes.

Bevy 0.20 notes that matter here (see also CLAUDE.md §5 gotchas):

- Built-in shaders are **WESL** (`import bevy_pbr::render::forward_io::VertexOutput;`,
  `@if(DEF) { ... }`, `@group(constants::MATERIAL_BIND_GROUP)` for the material
  group = 3). Shaders added with `Shader::from_wgsl` get no preprocessing at all.
- The render graph is gone: passes are systems in the `Core3d` schedule
  (`Core3dSystems::{Prepass, MainPass, PostProcess}`, ordered `.after(main_opaque_pass_3d)`
  etc.) taking `ViewQuery<..>` and `RenderContext`; non-view work goes into the
  `RenderGraph` schedule (`RenderGraphSystems::Render`, after `camera_driver`).
- `bevy::prelude::*` exports `ContextExt` (and `Result` = `BevyError` result): import
  anyhow's trait as `use anyhow::{Context as ContextExt, Result}` so the explicit
  names shadow the glob.
- `RenderCreation::Automatic(Box<WgpuSettings>)`, `World::insert_non_send`,
  `SystemState::get_mut` returns a `Result`, `BindGroupLayoutDescriptor` +
  `PipelineCache::get_bind_group_layout`, `set_vertex_buffer` takes a wgpu
  `BufferSlice` (`(**buffer).slice(..)`).

## States and the fixed step

| State | What happens |
|---|---|
| `Boot` | `GameVfs` (the install), sound engine (`SoundEngine::from_install`: codebooks, names, streams, `Init.bnk`; cpal device unless capturing), effect library core pack, UI library (MessCommon, fonts). Then `Title` (default, or `--title`) or `Loading` (`--stage` alone). |
| `Title` | `mgrr-ui::TitleScreen`: logo movie, PRESS ANY KEY, menu, `bgm_pstart_pf09` after `bgm_init`, logo / start / cursor / decide sounds. Confirming fades to black over 0.6 s, then `Loading`; EXIT quits. |
| `Loading` | One exclusive system loads everything (DEVIATION: blocking, no NOW LOADING screen): stage rooms + texture banks + lighting, the rooms' effect packs (ambient effects, sea, `--fx`, sword trail), Raiden + sword, stage banks + phase BGM, HUD + subtitles. |
| `InGame` | The stage runs. From the title it fades in from black (0.6 s), then the HUD (0.4 s). The pause menu and the game-over menu (`ui::menus`) stop the world: `Paused` gates the Objects / Motion / Effects / Collision / Camera sets and `GameClock::tick` (game time); `GameClock::total` and the UI / sound sets keep running (captures count `total`). RESTART / RETRY reload `Loading` at the save's checkpoint, TITLE → `Title` (stage entities have `DespawnOnExit(InGame)`). |

The **save** (`save.rs`, `docs/ui.md`): the port's own file
`%APPDATA%\MGRR-rs\save\slot0.sav` (or `MGRR_SAVE_DIR`; captures use a fresh
in-memory save unless that is set) — the clear table, the checkpoint (phase +
sub-phase), chapter, difficulty, Easy Assist, story, costume / blade / wig,
BP, play time. Checkpoints are written at the phase start and when a
sub-phase marked `isRestartPoint YES` begins (`0x00D4F310` / `0x00D5E5E0`,
`save::watch_checkpoints` following the trigger runner's sub-phase), with the
"CHECKPOINT" HUD. The title menu reads its unlocks from it; NEW GAME and
CONTINUE set `--stage` / `--difficulty` before `Loading`.

Scripted menu input for captures: `--menu-at [title/]seconds:action[+action]`
(`up down left right confirm cancel pause any`; stage seconds keep counting
while paused) and `--title-menu` (the title menu driven by `--menu-at
title/..` instead of `--press-at` / `--confirm-at`), e.g.
`mgrr --title --title-menu --record x.mp4 --seconds 20 --menu-at title/5:any
--menu-at title/6.2:confirm --menu-at title/7.2:confirm --menu-at title/9:confirm
--menu-at title/10:confirm --menu-at 3:pause`.

Game logic runs in `FixedUpdate` at exactly **60 Hz** (`Time<Fixed>`), in ordered
`GameSet`s that follow the original frame. The original main loop (`0x00A52510`)
per display frame:

1. timing (`0x00E03970`), render-frame setup (`0x00F98AD0`, `0x00F9A960`, `0x00EAF630`)
   and the device-side work of the previous frame;
2. the game update `0x00A4F560`: two job-system tasks run and are joined
   (`0x00DD75D0` ×2, `0x00DD79A0(2)`), then, when the game window is active,
   **pad input** `0x00A1E8A0` and the **UI object list** `0x00D20CF0`, then
   `0x00A4A4E0` / `0x00DECB90`. The game objects run as tasks of the fiber scheduler
   `0x00DD8DA0` (each object a fiber resumed once per frame); the ray-cast manager
   (`0x00907360` "RAY_CAST_MANAGER_UPDATE" / `0x009074A0` WAIT) and the late object
   managers (`0x00907BB0`) follow;
3. the Windows message pump (`0x00DF9980` → `0x00DF8E40`);
4. `0x00A51080`: render submission, including the view / camera constants
   (`0x00FC1520`);
5. the **sound manager** `0x00E5DA00` (listener, Wwise render);
6. present (`0x00F9AD00`, `0x00F9D650`, `0x00EA0A50`).

`GameSet` (chained, in this order, only in `Title` / `InGame`, only while the
capture gate is open):

| Set | Original | Systems |
|---|---|---|
| `Input` | pad update `0x00A1E8A0` | `input::hand_over` (devices gathered every frame in `PreUpdate`, or the input script, → exactly one pad block per tick; `--record-input`) |
| `Ui` | UI list `0x00D20CF0` | `title::title_tick` (menu, fade out), `ingame::stage_flow` (fade-in, Esc), then `ui::update_hud` (HUD values, life from `PlayerStatus` in play mode, subtitles) |
| `Objects` | object tasks `0x00DD8DA0` | `player::player_tick` (controller: states, motions, root motion, capsule through the collision, SFX, Blade Mode; `docs/player.md`), then `blade::apply_cuts` (slice the objects / pieces the tick's cuts reach) and `blade::step_pieces` (Rapier piece world at the world time scale; `docs/blademode.md`) |
| `Motion` | (inside the object tasks) | `anim::animate` (scripted pose at the tick time, `SeTrack` sounds; play mode: the controller's pose), `player::pose_parts`, `player::attach_sword`, `blade::sword_cuts` (a swing's blade sweep cuts objects) |
| `Effects` | effect tasks | `fx::step_effects` (one 1/60 s step per tick; the trail samples the blade of the previous tick, the viewer's timing) |
| `Collision` | ray casts `0x00907360` | — (the player's queries run inside `player_tick` on `collision::CollisionWorld`) |
| `Camera` | view constants `0x00FC1520` | `camera::scripted_camera` (play mode: the game camera `follow_cam::FollowCam`, blended into the Blade Mode aim; else path / fixed cameras at the tick time), `blade::screen_tone`, `blade::cut_guide` |
| `Sound` | sound manager `0x00E5DA00` | `audio::tick_audio` (listener = camera, player position, BGM director, timed cues, queued events at their sample, offline mix in captures) |
| `Clock` | — | `game::advance_clock` |

`GameClock::tick` counts ticks since the state was entered (`seconds() = tick/60`),
`total` since startup. Rendering-side preparation runs once per rendered frame in
`PostUpdate` after transform propagation (joint matrices, effect draw lists, UI
quads, background, water time); interactive camera movement runs in `Update` on
real time.

## Plugins

| Plugin | File | Role |
|---|---|---|
| `GamePlugin` | `game.rs` | states, `GameSet`, clock, `SimGate` |
| `GameRenderPlugin` | `render/` | `D3dMaterial`, built-in shaders, texture cache, background pass, `RenderStatus` |
| `InputPlugin` | `input.rs` | keyboard + gamepad → menu actions; the player's pad block (key config, XInput layout, input scripts / recording) |
| `CameraPlugin` | `camera.rs`, `follow_cam.rs` | game camera entity: game follow camera (play mode), scripted / orbit / fly control |
| `AnimPlugin` | `anim.rs` | `Animator` (mgrr-anim) → skeleton pose → joint entities |
| `StagePlugin` | `stage.rs` | stage spawn/unload, water time, background gradient |
| `PlayerPlugin` | `player/` | Raiden in the phase's costume (body + hair / visor / sheath / face parts) + blade on bone `0x700` (sheath bone `0x700` while sheathed); the controller (`docs/player.md`) |
| `BladePlugin` | `blade/` | cuttable objects (`DRInfo`), cut queue, slicing (`mgrr-cut`) + piece meshes, Rapier piece physics, time scale, Blade Mode screen tone and cut line (`docs/blademode.md`) |
| `FxPlugin` | `fx/` | mgrr-fx simulation + Bevy effects pass |
| `UiPlugin` | `ui/` | mgrr-ui title / HUD / subtitles + gamma-space UI pass |
| `AudioPlugin` | `audio.rs` | mgrr-audio engine resource, cpal or offline |
| `TitlePlugin` | `title.rs` | title flow |
| `InGamePlugin` | `ingame.rs` | loading + stage flow |
| `CapturePlugin` | `capture.rs` | headless screenshot / recording (captures only) |

## Rendering

Everything is drawn by Bevy's renderer (`bevy_render` / `bevy_core_pipeline` /
`bevy_pbr` material pipeline); `mgrr-render`'s wgpu device is not used. Per frame the
game camera's `Core3d` schedule runs:

1. `background_pass` (ours, before the opaque pass): the stage's sky gradient
   (fullscreen triangle) into the cleared target;
2. Bevy's opaque / alpha-mask (alpha-to-coverage) / transparent passes drawing the
   models with `D3dMaterial`;
3. `fx_pass` (ours, after `main_transparent_pass_3d`): sprites and ribbons into the
   MSAA target, depth read-only and sampled for the soft fade;
4. MSAA resolve, then `filter_pass` (ours, in `PostProcess`): the stage's colour
   grading with the game's `filter00.pso` (`render/filter.rs`, `docs/shaders.md`), then
5. `ui_pass` (ours, after `PostProcess`, before upscaling): UI quads blended in
   gamma space (below).

The camera: 50° vertical FOV, near 0.1 m, Bevy's reversed-Z infinite perspective
(the viewer's), 4x MSAA, `Tonemapping::None`, no deband dither, black clear,
depth texture with `TEXTURE_BINDING` (effects), main texture with `COPY_SRC|COPY_DST`
(UI canvas). The main texture is `Rgba8UnormSrgb` (no HDR): shader output is linear
light encoded on write, exactly like the viewer's target.

### Models

One Bevy `Mesh` per WMB4 draw (`mgrr_render::model::build_draws`: batch-data group 0,
damage meshes hidden): position, normal, tangent (w = bitangent sign), UV0, UV1,
vertex colour, and for skinned batches `JOINT_INDEX` / `JOINT_WEIGHT`. WMB4 front
faces are clockwise; the indices are re-wound to counter-clockwise (`[a, c, b]`) so
Bevy's default `FrontFace::Ccw`, back-face culling and `front_facing` behave like the
viewer's `FrontFace::Cw`. Every draw is a child entity of its instance (stage piece,
object, Raiden, sword) with `Mesh3d` + `MeshMaterial3d<D3dMaterial>`.

Textures (`render/texture.rs`): DDS from WTA/WTP/WTB become `Image`s — BC1/2/3/4/5
uploaded as-is with every mip level present in the file (`*Srgb` for albedo), or the
top level decoded on the CPU when the adapter lacks BC or the size is not a multiple
of 4 (`MGRR_NO_BC=1` forces it). Repeat addressing, trilinear, 16x anisotropy (the
viewer's material sampler). A `TextureCache` keyed by (texture id, sRGB) shares them
between models; a stage model searches its own banks first, then every other bank of
the stage (as `GpuStage::upload`).

Skinning: Raiden's skeleton is posed by `mgrr-anim` exactly as in the viewer (same
sampler, cross-fades, `T·R·S`, euler X→Y→Z), and each tick evaluates the motion script
from scratch at the tick time like the viewer's `skin_at` (per-tick accumulation
drifts by ULPs across loop wraps). The joints are plain entities whose
`GlobalTransform` is written after transform propagation as
`character · bone_world` (no hierarchy), with inverse bind matrices
`translate(−bind_world)` (WMB4 bind poses have no rotation), so Bevy's joint
matrices are the viewer's palette times its object matrix. Bone-set slots are
resolved to skeleton indices; vertices without weights (left in object space by the
viewer) and unused slots (`0xFF`) bind to one extra *object joint* after the bones
whose matrix is the character transform. Weights are quantised to u8 and
renormalised as the viewer's `Unorm8x4` attribute + shader do.

### Raiden's costume (`player.rs`)

`mgrr_stage::costume::Loadout::for_phase` reproduces the game's choice
(`docs/re/player.md`): phase `0xAxx` (R-00, pa10…) is player category 1 →
**costume 14**, the prologue's standard-body Raiden (MGS4 look):

| Part | Object | Bone links (body bone → part bone) |
|---|---|---|
| body | `pl0100` (meshes `face*` / `eye_blow*` hidden: the face part replaces them; `saya_arm` hidden in the prologue) | — |
| hair | `pl0101`, textures from wig `pl10f7` | 4 → 0, 5 → 1 |
| visor | `pl0104` | 5 → 5 |
| sheath | `pl0103` (mesh `connect` hidden) | `0x711` → 0 |
| face | `pl0106` | 3, 4, 5, 6, 0xA, 0x500 → same ids |
| blade | `pl0102` (prologue blade, index 9) | on `0x700` as before |

Later phases use the save's costume (default 0 = `pl1010` Custom Body, blade
0 = `pl1012`, the HF blade). Each part is spawned with its own
joints: linked bones copy the body bone's world matrix, the others are posed by
the part's `<name>_0000.mot` frame 0 (`mgrr_anim::AttachedPart`); an unskinned
part (the sheath) is drawn in the frame of its bone 1 (our reading). Hair
textures are swapped by id (`hair_texture_swaps`). The motions are unchanged
(`pl0010.dat` / the UI milestone script work on every body).

### `D3dMaterial` (the interface for the shader translator)

`render/material.rs`. One Bevy `Material` shaped like a Direct3D 9 draw, so that
subsystem 10 can plug WGSL translated from the game's `ps_3_0` / `vs_3_0` bytecode
into it per material without touching the rest of the renderer:

| Field | Binding (group 3) | D3D9 meaning |
|---|---|---|
| `ps: [Vec4; 256]` | 0, `var<uniform> ps_c: array<vec4<f32>, 256>` | pixel-shader float4 constants `c0..c255` |
| `vs: [Vec4; 256]` | 1, `var<uniform> vs_c: array<vec4<f32>, 256>` | vertex-shader float4 constants `c0..c255` |
| `s0..s15: Option<Handle<Image>>` | texture `2 + 2n`, sampler `3 + 2n` | sampler registers `s0..s15` (texture + its `ImageSampler` state) |
| `fragment: Handle<Shader>` | — | pixel shader (one `@fragment fn fragment(in: VertexOutput, ...)`) |
| `vertex: Option<Handle<Shader>>` | — | vertex shader (`@vertex fn vertex(...) -> VertexOutput`); `None` = Bevy's mesh shader |
| `state: RenderState { cull, alpha }` | — | fixed-function state: `D3DCULL_NONE`/back, opaque / alpha-to-coverage cutout / alpha blend (decides Bevy's phase) |
| `c0, c1: Option<Handle<Image>>` | texture `34`/`36` (cube), sampler `35`/`37` | a translated pixel shader's cube-map samplers, in order |
| `vertex_inputs: u8` | — | translated vertex shader: bit `n` = reads attribute location `n` (`render::d3d::vertex_input`); `specialize` builds the vertex layout from it (0 = Bevy's layout) |

The specialization key (`D3dMaterialKey`: fragment, vertex, cull, vertex inputs) selects the
pipeline, so each translated shader pair gets its own pipeline while materials that
share shaders batch together. Runtime shaders are registered with
`register_runtime_shader(&mut Assets<Shader>, name, source, wesl)`
(`embedded://mgrr_runtime/<name>.wesl|.wgsl`); WESL sources can import Bevy's
`forward_io` / `mesh_functions` / `skinning` and the view bindings. The game's own
register map (material parameters from `c40`, `light_Color` c61, `fog` c67, ...) is
in `docs/re/shaders.md`; a translated shader writes its constants where its CTAB says.

By default every model material is drawn by the game's own vertex / pixel shader pair
translated at load time (`render/d3d.rs`; constants, samplers, vertex encodings and the
gamma-space output are described in `docs/shaders.md`). With `--standin-shaders`, for
`wtr` water and for any pair that fails to translate, materials use the
**approximation shaders**:

- `render/shaders/model_vs.wesl` — the viewer's `vs_main` on Bevy's mesh bindings:
  skinned normals use the blended joint matrix itself (Bevy's mesh shader uses its
  inverse transpose and normalises per vertex; both changed Raiden's shading
  visibly), tangent w flipped for mirroring transforms;
- `render/shaders/model.wesl` (`fs_main` port: albedo s0, tangent-space normal map
  s3, key/fill/hemisphere lighting, specular with the albedo-alpha mask, rim, linear
  fog, alpha-to-coverage sharpening) and `render/shaders/water.wesl` (`fs_water`).

They read the material parameters at `c40..` (as the game stores them) and their own
inputs from a reserved range: `c224..c236` = key dir/colour, fill dir/colour, sky /
ground ambient, fog colour (w = on) and params, background top/bottom, options
(w = time), shading flags (normal map, alpha ref, specular, spec mask), shading 2
(wrap, shininess, unlit, no fog) — constants `material::approx::*`.

### Effects

`fx/`: the `mgrr-fx` simulation (`EffectInstance`s, the sword `Trail`) is a resource
stepped in the `Effects` set, one step per tick. Each frame `build_frame` turns it into
the viewer's draw list (alpha sprites back to front, additive grouped by texture, then
ribbons; textures uploaded on first use, sRGB, clamp) and `fx_pass` draws it with the
viewer's `fx.wgsl` (ported unchanged; the depth texture type is patched for MSAA): one
pipeline per (sprite/ribbon, additive/alpha, format, samples). A missing mask texture
is white (the viewer's rule; using the colour texture as its own mask squared the
alpha and halved the trail). Every texture frame the stage's effects and the trail can
use is uploaded at load (`Effects::preload_textures`, 141 frames on pa10), and the
systems that add or modify assets in `PostUpdate` (effect textures, the logo movie
frame, the water time) run `.before(AssetEventSystems)`: after it, a new or changed
asset reaches the render world one frame late (the trail's first frame was missing).

### UI

`ui/`: `mgrr-ui` builds the title / HUD / subtitle quads (`UiState::build`) with its
textures uploaded as Bevy `Image`s through the `UiTextureSink` trait (the logo movie
frames are replaced in place each frame). D3D9 blends the UI in gamma space on the
back buffer; Bevy's target is sRGB (linear blending). `ui_pass` therefore copies the
post-processed frame's bytes into an `Rgba8Unorm` canvas (a copy between the sRGB and
plain formats keeps the bytes), draws the quads there with the game's blend modes
(alpha, additive, subtract, premultiplied, opaque; destination alpha kept) and copies
the canvas into `ViewTarget::post_process_write().destination` — the same 8-bit maths
as the game and the viewer.

The quads are drawn by the game's own UI pixel shaders, translated at boot
(`ui::render::build_ui_shaders`, mgrr-d3d9 with a WGSL vertex stage appended):
`uibaseshader` (texture modes, mask), `uicustomobjshader` (the `cUIEx0501`
scanline grid `grid_tex_01` from `core/coreui.dtt` tiled per screen pixel,
`g_GridScale` c71 = target size / 8, and the red-channel offset) and
`uicustomobjlightshader` (the same without the grid). The pipeline is
specialised by (blend, program); `ui/ui.wgsl` is the stand-in when translation
fails (`--standin-shaders`). The prologue shows the white gauge, later phases
the black one (`docs/ui.md`).

### Audio

`audio.rs`: `GameAudio` holds `Arc<Mutex<SoundEngine>>` (mgrr-audio: Wwise-compatible
banks, events, containers, attenuation, interactive music, the game's BGM director)
plus the BGM `Music` state and timed cues. DEVIATION: no `bevy_audio`; Wwise
behaviour is ours (`docs/audio.md`). Interactive: the cpal device (a non-send
resource) pulls the mixer on its own thread. Captures: each tick renders exactly 800
frames (48 kHz / 60) into `GameAudio::track`. Game systems post events through
`SoundQueue` with the absolute time they belong to; the Sound set places each at its
sample inside the tick (Raiden's `SeTrack` footsteps / swings / voice, the title's
logo, start and decide sounds, `--fx` explosions). The listener is the game camera,
Raiden's sound object (1) sits at his chest; switches and the `pl_wep1_type` state as
in the viewer.

Details that make the soundtrack sample-identical to the viewer's:

- every state change swaps a **fresh engine** into the device's mutex
  (`GameAudio::reset`): the previous state's banks go away and each state starts
  from the same RNG / switch / container / mixer-clock state; the state then loads
  its banks in the viewer's order (title: `core.dat` + BGM banks; stage:
  `--sound-banks`, then the BGM banks). `mgrr-audio` keeps the first copy of a bank
  loaded twice, so a different order changes which bank's objects win (e.g. the
  footsteps' attenuation curve);
- motion sounds are posted from chained windows `[end of last tick, t + 1/60)`
  (`Animator::sounds_until`), the viewer's cue cursor; per-tick `[t, t + 1/60)`
  windows posted events on a tick boundary twice (4.2 s);
- each tick posts its events in one time-sorted list (motion events first at equal
  times), as the viewer's single cue list;
- scripted cameras give the listener `normalize(target − eye)` directly: the
  forward vector after `Transform`'s quaternion round trip panned some voices
  audibly differently.

## Captures

`--screenshot <png>` and `--record <mp4> --seconds N` run headless and are
deterministic:

- no winit window (`WinitPlugin` disabled, `ScheduleRunnerPlugin::run_loop(0)`), the
  game camera renders into an `Rgba8UnormSrgb` image target;
- `TimeUpdateStrategy::FixedTimesteps(1)`: every `App::update` runs exactly one 60 Hz
  tick, whatever the wall-clock speed;
- `RenderPlugin::synchronous_pipeline_compilation` and the `SimGate`: after each state
  change the simulation is held until at least 6 frames were rendered and the
  pipeline cache had nothing waiting for 3 frames, so no captured frame misses a
  pipeline;
- each simulated frame is copied after the camera's whole schedule (UI included) in
  the `RenderGraph` schedule, tagged with its index, mapped asynchronously and sent
  back to the main world, which writes the frames in order to `ffmpeg` (rawvideo RGBA
  → libx264 crf 18 yuv420p, 60 fps);
- the soundtrack is rendered offline in lockstep (800 samples per frame) and muxed as
  AAC 192k (`-shortest`), as the viewer does (`MGRR_KEEP_WAV=1` keeps the 16-bit WAV
  next to the mp4 for null tests).

Screenshot time: `--anim-time` is rounded to a whole tick (the frame after
`round(t·60)` ticks of the state); the viewer evaluates Raiden and the camera at the
exact time, so only tick-aligned times compare 1:1. A recording covers every frame
of the title and the stage (the loading frames are not part of it), like the viewer's
title prelude. Play-mode captures are deterministic too: the input script is read
per tick (`GameClock::tick`, from the stage start), e.g.
`--stage pa10 --input-script crates/mgrr-game/examples/pa10_player.input --record x.mp4 --seconds 20`.
Milestone commands: CLAUDE.md §8.

## Parity with the viewer

Same command line, 1920x1080, 4x MSAA (PSNR of the PNGs, RGB):

| Frame | PSNR |
|---|---|
| pa10 + Raiden + HUD + subtitle, t = 4.6 s (`progress/2026-10-03_07_ui.png`) | 59.0 dB |
| title, t = 6.5 s (`progress/2026-10-03_07_ui_title.png`) | identical |
| pa10, ticks 87–89, 251–253 (pose switch, trail start), 960x540 | 59–65 dB |

The 15 s title → stage recording (`progress/2026-10-04_08_bevy.mp4` vs
`2026-10-03_07_ui.mp4`): the decoded title frames are identical to the viewer's up to
6.75 s and > 83 dB until the confirm at 7.4 s (x264 look-ahead sees the different
frames that follow), where the game plays the menu's decide animation and sound (the
viewer only faded out); the stage soundtrack is sample-identical to the viewer's
(null test on the PCM). Remaining picture differences are isolated pixels on alpha-to-coverage edges
(palm leaves, fences).

What it took (each was a visible or audible difference first):

| Difference | Cause | Fix |
|---|---|---|
| Raiden's shading, the sword, some planks | Bevy's mesh shader skins normals with the inverse transpose and normalises per vertex | `model_vs.wesl`, the viewer's vertex stage (51.8 → 59 dB) |
| faint sword trail | colour texture bound again as the mask (alpha squared) | white mask |
| trail missing on its first frame | new `Image`s and modified assets reach the render world a frame late | preload effect textures; asset-writing systems `.before(AssetEventSystems)` |
| one-frame pose flip at 1.47 s | per-tick accumulation crossed a loop wrap the absolute evaluation does not | evaluate the script from scratch each tick (`Animator::advance_to`) |
| logo movie frames a tick early | title clock accumulated `1/60` instead of the viewer's `t − (t − 1/60)` | same step as the viewer |
| HUD fade a tick late | fades set after the HUD update | `stage_flow` in the `Ui` set before `update_hud` |
| water a tick ahead | `PostUpdate` read the advanced clock | `GameClock::shown_seconds` |
| stage sounds | see Audio above | |

## Gaps / next

- Shaders: model materials, the light manager, the directional shadow maps and effect models use the game's translated shaders (`docs/re/lights.md`, `docs/re/shadows.md`); glare, exposure,
  the sea, effects and UI shaders are still ours (`docs/shaders.md`). The parity numbers
  above are for `--standin-shaders` (the viewer's look).
- Player (subsystem 11, `docs/player.md`): locomotion, ninja run with low / middle
  vaults, jump / fall / land, light and strong chains, game camera and collision
  are in, and so are Blade Mode (12, `docs/blademode.md`) and R-00's soldiers with
  parry and Zandatsu (13, `docs/enemies.md`, `docs/combat.md`); higher parkour is not.
  The enemy systems run in `GameSet::Objects` after the player: `enemy_tick`, then
  `combat::resolve`, then `blade::apply_cuts`.
- Loading blocks the app for about 3 s (release; 2.2 s of it decoding the stage BGM);
  no loading screen. The title blocks 2.5 s decoding its BGM.
- Movies (`AppState::Movie`, `movie.rs`): `docs/movies.md`; the title logo decodes through `mgrr-movie`.
- Frustum culling is Bevy's per-draw AABB culling (the viewer culls per instance and
  per draw); the sword and Raiden opt out (`NoFrustumCulling`) like the viewer.
