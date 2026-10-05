# Effect runtime: function map

The game's effect runtime (`cSceneEspManager`, the effect instances
`espEmtEst`, the record emitters `espEmt00`..`03` and the objects `esp<NN>`)
and where each function is translated. Status: **T** translated 1:1,
**P** partial (what is missing is listed), **–** not started. Addresses are
in `mgrr.exe` (Steam build). Code: `crates/mgrr-fx/src/esp.rs` (objects,
emitters), `sim.rs` (instances, classes not translated yet, draw output).

Verification: `mgrr-tool fx-sim <pack:id> [frames] [--every n] [--seed s]`
prints every emitter's and object's fields (`+0x118` age, `+0x190` world
position, `+0x150` velocity, `+0x1C0` rotation, `+0x100` drawn size,
`+0x250` colour, `+0x432` frame, `+0x114` generator state, `+0x30` flags)
step by step, to compare with the same fields read from the running game.

## Coverage

| Part | Functions | T | P | – |
|---|---|---|---|---|
| Shared object core (init, step, sine animations, fades, helpers) | 38 | 33 | 5 | 0 |
| Emitters (`espEmt00`..`03`) | 13 | 11 | 2 | 0 |
| Instances (`espEmtEst`, stops) | 9 | 3 | 4 | 2 |
| Draw path (draw work, quad builders, colour, shader constants, sort) | 23 | 9 | 9 | 5 |
| Type-specific slots (88 types × init / update / draw, `re/ca/esp_types.txt`) | 264 | 21 | 17 | 226 |
| **Total** | **361** | **81 (22%)** | **44** | **236** |

R-00 uses PART types (by record count) 0, 104, 1, 2, 12, 45, 41, 20, 9, 5, 18,
8, 47, 60, 32, 13, 19, 31, 44, 29, 3, 36, 21, 24, 100, 25, 114, 6, 17, 48, 15,
43, 28, 103, 40, 7, 33, 11, 26, 39, 101, 105, 109, 135, 34.

## Object layout (`cEsp`, shared by every type)

| Offset | Field (`esp.rs`) | Meaning |
|---|---|---|
| +0x24 | — | the movement block in use (`MOVE`; `EMMV` for emitters) |
| +0x30 | `f30` | state: `0x80000000` dead, `0x4000` moves (`MOVE` 0x20000000), `0x8000` faded in, `0x800` no RGB decay, `0x20` pre-multiplied blend, `0x2000000` instance scale, `0x4000000` emitter, `0x30000` type 0 (set by the emitter) |
| +0x34 | `f34` | `0x1000000` step skipped, `0x4000000` initialised, `0x200000` (`PART+4` 0x1000000), `0x8000000` colour curve restarts at 0, `0x800000` frame-buffer texture 0xFE |
| +0x38 / +0x3C / +0x40 | `f38` / `f3c` / `f40` | `PART+4` / `+8` / `+0x20`; `+0x38` gains `0x80000` / `0x40000` (random U / V flip), `0x400` (bones −4..−13), `0x200000` (no texture file) |
| +0x4C / +0x4E | `kind` / `bone` | PART type; bone (−2 free, −3 screen) |
| +0x50 | `attached` | the bone's matrix (positions are bone-local while set) |
| +0x100 | `draw_size` | drawn size (`0x00EFBD40`) |
| +0x10C | `bone_scale` | mean axis length of the bone matrix |
| +0x110 | `dt` | this step: world time scale × `TEX+0` |
| +0x114 | `rng` | LCG `s·0x19660D + 0x3C6EF35F` |
| +0x118 / +0x11C / +0x120 | `age` / `prev` / `life` | frames; lifetime `PART+2` (emitters: `EMIF+0xA` + 1) |
| +0x124 / +0x128 | `vis` / `vis2` | camera fades (`0x00EFED20`) |
| +0x140 | `wind` | world acceleration `MOVE` w85..87 (flag 0x40000) |
| +0x150 / +0x160 | `vel` / `acc` | `MOVE` w7..9 ± w10..12 (polar with 0x20000) / w14..16 |
| +0x170 / +0x180 / +0x190 | `pssa_off` / `pos` / `wpos` | sine offset, position, drawn world position |
| +0x1B0 / +0x1C0 / +0x1D0 | `rot` / `wrot` / `spin` | radians (`MOVE` w17..19 ± w20..22, w23..25 ± w26..28) |
| +0x1F0..+0x1FC | `size` | x = w33 ± w35, y = w32 ± w34, z = w92 ± w93, scale = w88 ± w89 |
| +0x200 | `m200` | orientation (the emitter's rotation for oriented quads) |
| +0x240 / +0x250 | `col_base` / `col` | `MOVE` w50..53 ± w54..57 |
| +0x260 | `size_v` | size mode 0: velocity (w36/w37/w43/w40 + rand · w45/w46/w47 · w42), damped by w38/w39/w44/w41; mode 1: curve clock, base x, base y |
| +0x270 / +0x274 | `col_k` / `col_dur` | mode 0: alpha factor w62 − rand · w63; mode 1: curve clock / duration |
| +0x278 / +0x2D0 / +0x328 | `szsa` / `pssa` / `rtsa` | sine animations (blocks 4 / 5 / 6; emitters 10 / 11 / 12) |
| +0x380 | `user` | `MOVE` w90 (callback mask) |
| +0x400 | `detach_at` | `PART+0x10`: frame the object lets go of its bone |
| +0x428 / +0x42C | `draw_type` / `soft` | draw type (shader); soft range `TEX+0x54` |
| +0x431..+0x442 | `frame_*` | flipbook: last, current, count, clock, speed, blend frame |
| +0x440 | `blend` | `TEX+0x25` |

Emitters add: +0x460 frame, +0x4A0 previous frame, +0x4E0 start frame,
+0x520 done bits, +0x524 timer (starts at −100), +0x52C object seed, +0x534
emitted time, +0x53C objects emitted, +0x550..+0x558 class parameters.

## Shared object core

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2D190` | base init (type 0 slot 1) | P | the `PART+4` 0x4000 root re-anchor, the manager's draw-layer flags (`0x009CDD70`, `0x009CDE30`, `0x009CE400`) |
| `0x00EFCBB0` | bone resolution | P | bone remap table (`+0xD8`), `PART+4` 0x8000 / 0x2000 / 0x4000 cases; the caller resolves bones |
| `0x00EDE4F0` | movement init | T | |
| `0x00EDCEA0` | movement init (pointer form, multi particles) | – | used by `0x00F119C0` |
| `0x00EDC5C0` | into a frame | T | |
| `0x00F26850` | texture init | P | texture lookups are the caller's |
| `0x00ED4FF0` | flipbook init | T | |
| `0x00F5E080` | draw type selection | P | soft range only; the selector table `0x016E1C18` not yet |
| `0x00EFD190` / `0x00EDFC20` / `0x00EDB3C0` | step context | P | event time rate (`0x00F41080`), instance follow vector (`+0x88`) |
| `0x00F12A40` | type 0 update | T | |
| `0x00F0B530` | object step | T | callbacks (`0x00F0B110`), flash timer (`+0x3F8`), parent velocity (`+0x84` flag 0x40) |
| `0x00EDB270` | age / lifetime / stop countdown | T | `Esp::advance`, `Esp::stop_countdown` |
| `0x00EDFDA0` | flipbook | T | |
| `0x00F0AFE0` | fade-in, colour mode | T | |
| `0x00EF9D70` | colour mode 0 | T | |
| `0x00EDB410` | colour mode 1 | T | |
| `0x00EDFFC0` | soft range fade | T | |
| `0x00EF8ED0` | velocity | T | |
| `0x00EF9850` | spin | T | |
| `0x00EFA160` | size | T | |
| `0x00EDBA60` | size mode 0 | T | |
| `0x00ED4A90` | size mode 1 | T | |
| `0x00F3C060` / `0x00F3C120` | sine channel init | T | |
| `0x00F3C2A0` / `0x00F3C4C0` / `0x00F3C1B0` | sine animation init | T | |
| `0x00F3FD00` | sine channel step | T | |
| `0x00EFB130` | drawn position / rotation | T | |
| `0x00EFBD40` | drawn size | T | parent instance scale (`+0x84` flag 0x10) |
| `0x00EFED20` | visibility | T | stop fade `+0x9C / +0x90` included; manager pitch fade (`PART+8` 0x800) in `sim.rs` |
| `0x00EDBF30` | near fade | T | |
| `0x00EDC040` | far fade | T | traced from the listing (the decompiler loses the stack) |
| `0x00DDE300` / `0x00DDE2A0` | random float / int | T | |
| `0x00DDC1D0` | euler matrix | T | modes 3 and default |
| `0x00DDCAA0` | matrix lerp | T | |
| `0x00DDD140` | scaling matrix | T | |
| `0x00FDC1F0` / `0x00FDEE60` / `0x00FDED30` / `0x00FDEF70` | pow / sin / cos / sqrt | T | |

## Emitters

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F09BA0` | init (class 0) | P | `PART+4` 0x2000 root frame |
| `0x00F0A320` / `0x00F0A410` / `0x00F0A4E0` | class 1 / 2 / 3 init | T | |
| `0x00F25140` → `0x00F1DAD0` | update | P | object budget (`0x00F41620`), camera cone / distance gates (`PART+8` 0x800000 / 4, `EMIF+0x12`), child links (`+0x530`); a stopped emitter stops what it emits (`Emitter::adopt`) |
| `0x00F0A1E0` | age / end / stop countdown | T | the child-link condition (`+0x530`, `+0x520` 2) taken as no links |
| `0x00EF6850` / `0x00EF6870` / `0x00EDAD00` | class 0 / 1 / 2 placement | T | |
| `0x00EDADA0` / `0x00EDACF0` | class 3 rotation / no-op | T | |

## Instances

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F201E0` | update | P | event time, follow vector |
| `0x00F12490` | record start | P | seed advance translated; owner / phase checks, the `0x00F3BE60` delay term |
| `0x00F39810` | start delay test | T | |
| `0x00F43B00` / `0x00F42180` | object creation | P | pools not modelled |
| `0x00EF79A0` | instance age / lifetime / stop countdown | T | same as `0x00EDB270` |
| `0x00EDBE30` | stop (delay, fade; `MOVE` bytes 0x152 / 0x153 override) | T | `Esp::stop`; `+0x6C` 0x20 guard taken from the caller |
| `0x00F430B0` / `0x00EAA5B0` / `0x009E8560` | owner stops (manager list, by owner / id) | P | `EffectInstance::fade_out`; which game objects stop which effects is not traced (`sim.rs` keeps its 10 s cleanup of endless objects) |
| `0x00F0AE40` | start frame choice (`+0x440` / `+0x480`) | – | |
| `0x00F0ACF0` → `0x00EF7AA0` | instance init: lifetime `+0x120` = max over records of `EMIF` u16 +8, + 2, + the caller's extra (`+0x4D8`) | – | open: what ends objects of lifetime 0 that never fade (core 131 record 6, a full-screen flash, call `0x7204` with no owner) once their instance has died; no kill found in `0x00F201E0`, `0x00F128E0`, `0x00F422C0`; `sim.rs` keeps its 10 s cleanup |

## Draw path

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2D650` | type 0 draw | P | draw work fill in `sim.rs` |
| `0x00F26B40` | texture / mask / blend frame | P | blend frame (`+0x442`) not drawn |
| `0x00F204B0` / `0x00F20370` | draw build / quad dispatch | P | |
| `0x00F0CCE0` | camera-facing quad | T | quad vertex order of the draw (`(−1..0)²` assumed) to verify |
| `0x00F0D230` | oriented quad | P | |
| `0x00EFD280` | screen-space quad | P | `Esp::screen`; anchorless screen records draw with the game's shaders over the pixel ortho `0x00A28070` / `0x009D5E00`; the screen taken as 1280×720, `TEX+8` not applied |
| `0x00F0B6F0` / `0x00F0BF60` | `PART+4` 0x20 / `PART+8` 1 quads | – | |
| `0x00EFE330` / `0x00EFE790` | `PART+8` 0x100000 extras | – | |
| `0x00F49500` → `0x00F46F60` | draw colour | T | flash colour (`+0x3DC`, `+0x3F8`), parent colour |
| `0x00F49230` | per draw type constants | P | quad types (`Esp::draw_work`); multi-particle (0x4F..0x5F), projection, light 0x2D/0x49+ not |
| `0x00F45D60` | draw flags | – | |
| `0x00EDC9E0` | sort bucket / key | – | |
| `0x00F5E080` + selectors `0x016E1C18` (`0x00F5B4E0`..`0x00F5C0B0`) | draw type selection | T | `Esp::select_draw_type` |
| draw functions of `0x016E30A8` (`0x00F6D130`..`0x00F78CD0`) | samplers / constants per draw type | P | `esp::DRAW_BINDINGS` (80 types); the game's shaders run translated (`mgrr-game` `fx/esp_render.rs`); render states: blend, depth test, address modes; filters / colour write bits not |
| `0x00EC4C90` | shader objects (names, constant handles) | T | `esp::DRAW_SHADERS` |
| `0x00F458A0` | render states of a draw (blend, z func / enable / write, colour write) | P | blend, z enable; z func / write, colour write not |
| table `0x016DFCF0` | blend states | P | `sim::Blend` |

## Type-specific slots

`re/ca/esp_types.txt` maps every type to its vtable (slot 1 init, 2 update,
4 draw). Types whose update is `0x00F12A40` (0, 18, 39, 51, 52, 117, 118)
step exactly as translated; every other type currently runs the shared core
(`0x00F2D190` + `0x00F12A40`) with the older per-class code in `sim.rs` on
top: spawners 1 / 2 / 18, trails 3 / 24 / 27 / 29 / 31 / 33 / 50, strips
5 / 6 / 21 / 34 (`trail.rs`), models 12 / 47 / 60, bursts 40..48, light 8,
ambient 7, projected 19, sound 25, flag 105 — each **P**. All other types
(9, 20, 104, 114, ...) are not run.

Attribute calls (type 104, `EffectHitSystemProxy`; `crates/mgrr-fx/src/esp_attr.rs`,
the surface test and `EffectAttr.bxm` lookup in `mgrr-game` `Effects::run_attr_call`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x009D86D0` | type 104 init | T | `AttrProxy::init` |
| `0x009F6AA0` | type 104 update | T | `AttrProxy::fire` |
| `0x009CFE70` | type 104 draw (none) | T | |
| `0x009F3F30` | surface call (ray, orientation modes 0..4) | P | mode 4 *inferred* (garbled decompile); collision mask 0x15 / hit categories not modelled |
| `0x009F4BA0` | call where the object is | P | the drawn-frame branch takes the oriented quad's matrix; orientation modes not applied there |
| `0x009F26B0` → `0x009E5FD0` / `0x009E5D90` | attribute lookup, effect matrix | P | attribute = the body's `M###`; repeat limit, stage remap `0x01B7A938`, follow flag not applied |

Camera shake (type 20; `crates/mgrr-fx/src/esp_shake.rs`, applied by
`mgrr-game` `camera::scripted_camera`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F34640` / `0x00F17840` / `0x00ED8630` | type 20 init / update / draw (none) | T | `ShakeProxy`; the pause test `0x009D58F0` and the manager's shake switch `+0x1ED4` taken as off |
| `0x00DB1FC0` / `0x00DA39C0` | set jitter / axis shake (slot 0) | T | `CameraShake::set` |
| `0x00DA3EF0` → `0x00DA3B30` | shake update | T | frame time `0x01BE942C` taken as 1 frame |
| `0x00DA3F20` → `0x00DA3CA0` | shake offset (camera-yaw frame) | T | |
| `0x00DB1E20` / `0x00DB53C0` | strongest slot → eye / target offset | P | one slot; the rotation offset not applied |

Effect lights (type 8; `crates/mgrr-fx/src/esp_light.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2F2D0` / `0x00F14900` / `0x00ED7E10` | type 8 init / update / draw (none) | T | `LightProxy`; the enable test `0x009D5B00` (global condition bits) not applied |
| `0x00F00AD0` | the light handed to the scene | P | `LightProxy::light` (visibility, camera-ward offset, colour, radii); the stage light scale `0x018D5DF0` (runtime) taken as 1; the scene's light slots (`0x00EC70E0`) and the models' `point_light1/2` constants are not fed yet: the lights still draw as glow sprites (`sim.rs`) |

Lens flare (type 18; `crates/mgrr-fx/src/esp_flare.rs`, drawn by `EffectInstance::flare_sprites`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F32270` | type 18 init | T | `FlareProxy::init`; the element list built at draw time from the EST records |
| `0x00F12A40` | type 18 update | T | the plain step |
| `0x00F32A90` | type 18 draw: fades, element chain | P | `FlareProxy::draw`; the occlusion query (`0x00EC9D50` / `0x00ECA1E0`) stands as the stand-in shader's depth test at the source; the sun's extra visibility (`0x00E04780`) and the camera roll not applied |
| `0x00F29530` | element draw | P | screen quad of draw type 1 per element |
| `0x00EF13F0` | texture-in-use test | – | |

Screen overlay / radial screen blur (type 9; `crates/mgrr-fx/src/esp_screen.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2F550` / `0x00F14960` / `0x00F2F790` | type 9 init / update / draw | T | `ScreenProxy`; the pause test `0x009D58F0` taken as off; the screen 1280×720 |
| `0x00F27F10` | custom screen quad draw | P | the quad through `Esp::screen`; the draw-work allocators `0x018D6B50` not traced; blurs draw before the other effects (our frame copy is the scene before the effects) |
| `0x00F49230` 0x66 / 0x6B / 0x6C | blur constants | T | `Esp::draw_work` |

GPU multi-particles (`crates/mgrr-fx/src/esp_multi.rs`; the game's own
shaders draw the shared meshes in `mgrr-game` `fx/render.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F372B0` / `0x00F37C90` | type 41 / 45 init | T | `Multi::init` |
| `0x00F1BE10` / `0x00F1C960` | type 41 / 45 update | T | `Multi::step` |
| `0x00F47730` / `0x00F48000` / `0x00F48C80` / `0x00F48FC0` | multi draw work (constants `+0x90..+0x130`) | P | `Multi::draw_work`; FWK / FVWK reads around `0x00F48000` unclear in the decompile |
| meshes 12 / 13 / 15 (`0x018D74E0`, seed 0xDEEDBEEF) | shared point / quad / strip meshes | T | `MultiMesh`; mesh 14 (0x5D) not built |
| `0x00F70DC0` | draw type 0x52 (point sprites, mesh 12) | T | drawn as instanced strips (`PairOptions::point_sprite`; the shader's D3D clip z sizes them, `d3d_depth`); 0x4F / 0x53 draw nothing (`0x00F5C0D0`) |

Types 40, 42, 43, 46, 48 still run the older burst code.
