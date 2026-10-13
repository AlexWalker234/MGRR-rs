# Effects (`crates/mgrr-fx`, `crates/mgrr-game/src/fx`)

Formats: `docs/formats/eff.md` (packs), `docs/formats/est.md` (emitter tables).

## Engine structure (from the exe)

* Effect resources: `EffectResourceManager` (`0x00F4C130` SetEffectResource, name helpers
  `0x00F49E10`); per-room packs `r%03x`, shared `core`.
* An EST record becomes an `cEsp*` object chosen by `PART+0x00` through factory
  registrations in `0x00ECB5E0` (`[type, factory, size]` rows); e.g. type 0 → the
  multi-particle emitter `espEmt10` (vtable `0x016DF6B4`: init `0x00F2C7A0`, update
  `0x00F25160` → `0x00F1E9A0`), types 5/6/21/34 → `cEspStrip2p` (init `0x00F2E1E0`).
* Type **104** is not drawn (`EffectHitSystemProxy`, see the table below): it is an
  **attribute call**. `FWK[0]` is a `CallId` of
  `core/coreeff.dat` `EffectAttr.bxm` (read by `0x009DC650`: `EffectAttrCallWork CallId`
  → `AttrAll` (the default for every attribute) and `AttrList` (per attribute) →
  `EffectAttrCallHitCategoryWork Attr` → `EffectAttrHit_All / _Pl / _Em /
  _Scr / _Wp / _Car / _Ba / _ObjId` → `EffectAttrCallData DataName EstId BehaviorKind`):
  the ground's surface attribute picks the effect (e.g. `0x7100` → core 110 on attribute
  0, nothing on 1; `0x7109` → 115, water → 122), repeated by the record's `EMIF`, at its
  `PART` bone (4095 = the effect's origin). Raiden's dust works this way
  (`crates/mgrr-game/src/player/fx.rs`, `docs/player.md` "Effects").
* Block pointer accessor for debug names: `0x00F59ED0` (index → struct name).
* Particle buffer: 0x120 bytes per particle (`0x00F2C7A0` sizes it from EMIF).
* An **effect instance** (`espEmtEst`, update `0x00F201E0`) starts every record of
  its EST whose group (`PART+0x14`) equals the instance's group (0xFF for effects
  the game starts) and whose sub-id (`PART+0xC`) matches, once the instance's age
  crosses the record's start delay (`EMIF+0x08`; `0x00F12490` + `0x00F39810`:
  `prev < delay <= age`).
* A started record is an **emitter** of class `espEmt<EMIF+4>` (factory id
  `0x8000 + n`, `0x00F43B00`): `EMIF` count objects every `interval + 1` frames for
  `duration` frames (`0x00F1E9A0`), at its `EMMV` position.
* Every emitted **object** is an `esp<PART+0>` (factories `0x00ECB5E0` for 0..0x35,
  `0x009F7260` for 60 and 100..170; vtable slot 1 = init, 2 = update). Its motion
  comes from `MOVE` (`0x00EDCEA0` init, `0x00F0B160` step), its flipbook from `TEX`
  (`0x00ED4FF0` setup, `0x00EDFDA0` advance), its type-specific data from `FWK`.
* Shaders: `GameData/shadereff.dat` (`espshader*`: `base` / `mask` / `almask`
  per mask mode, `multimoveparticle*` for GPU bursts, `pointlight3d`, `soft*`,
  `effectwater*`), set up in `0x00EC4C90`.

### PART types (object classes)

Counts over the 60,362 EST/SST records of the effect packs (`mgrr-tool eff-kinds all`).

| Type | Class | Records | What it is | Here |
|---|---|---|---|---|
| 0, 10, 13, 35 | `esp00` … | 24,878 | camera-facing billboards | ✅ |
| 104 | `esp104` | 7,685 | `EffectHitSystemProxy`: a hit / collision proxy (`0x009D86D0` init, update `0x009F3F30` ray-casts and sends a hit); no drawing; its hit runs the `EffectAttr.bxm` attribute call above | Raiden's ground dust (`player/fx.rs`); others not yet |
| 1 | `esp01` (`0x00F207D0`) | 5,605 | spawner: starts a group of its own effect (FWK[0]=0, group FWK[2]), core effect FWK[1] (1) or own-pack effect FWK[1] (2), random id up to FWK[5]; kills itself after firing | ✅ |
| 2 | `esp02` (`0x00F270E0`) | 4,508 | sub-effect / model attachment: byte 0x13 ≠ 0 starts once: group byte 0x14 (FWK[1]=0), core (1) or own (2) effect FWK[2] | ✅ (the model is not drawn) |
| 11, 12 | `esp12` | 2,100 | effect models (`MJSG+0x14` model id) with the model shader jack (`esp_model`) | ✅ effect side; `Effects::models` for the model renderer, fx-pass stand-in |
| 60 | `esp60` | 1,702 | shell pass over the followed character's model (`espmodelshadershellpolygon*`) | ✅ effect side; `Effects::shells` (not drawn yet) |
| 40..43, 45..48 | `esp41` … | 4,938 | GPU multi-particle bursts (`espshadermultimoveparticle*`) | ✅ |
| 20 | `esp20` (`0x00F34640` / `0x00F17840`) | 1,523 | camera shake with near / far falloff (`0x00DB1FC0` triangle shake, `0x00DA39C0` axis shake from the `PSSA` / `RTSA` sines) | ✅ `docs/screen.md` |
| 18 | `esp18` (`0x00F32270` / `0x00F32A90`) | 1,425 | screen-space flare: projects its source (or the sun) to the screen and starts its child effect there | ✅ |
| 9 | `esp09` (`0x00F2F550` / `0x00F14960`) | 1,376 | zoom blur of the frame around the projected object (`espshaderscreenblur`) | ✅ `docs/screen.md` |
| 32 | `esp32` (`0x00F35BC0` / `0x00F2A8A0`) | 585 | bouncing debris: ray-cast against the world, restitution FWK[1] / FWK[2] %, FWK[3] bounces, model particle | ✅ (`esp_debris`) |
| 8 | `esp08` | 451 | point light | ✅ handed to the light manager only (`0x00F00AD0` submits no draw) |
| 25 | `esp25` | 330 | sound: Wwise event id `(FWK s0 · 10000 + s1) · 10000 + s2` | ✅ posted on its own sound object |
| 3, 24, 27, 29, 31, 33, 50 | `cEspStrip` | 1,158 | particles with a trail strip: 27 jittered (lightning), 29 / 50 along a bone chain or two bones, 31 a rope, 33 a bone-space history | ✅ (`esp_trail`) |
| 5, 6, 21, 34 | `cEspStrip2p` | 604 | two-point strips (`0x00F2E1E0`): 6 one history per bone of a chain, 21 a camera-facing trail | ✅ (`esp_strip`); the sword's strip is `trail.rs` |
| 7 | `esp07` (`0x00F2F020` / `0x00F0DD70`) | 80 | ambient volume (dust, haze, rain) wrapped in a box around the camera | ✅ |
| 105 | `esp105` | 11 | sets global effect flag FWK[0] (`0x01B78874`) while alive | ✅ |
| 13 | `esp13` | ~1,000 | tiled / border-faded quad (9-slice, `esp_tile`) | ✅ |
| 19 | `esp19` | 116 | drawn at its projection (attack warnings: mode 1 follows an owner bone) | ✅ |
| 114 | `esp114` | — | global value request by priority (`0x01BE5568`) | ✅ `Effects::global_value` (reader not traced) |
| 26 | `esp26` | — | force field registered in the manager (`0x00ECB4F0`); reader not found | ❌ |
| 100 | `esp100` | — | range light (draw type 0x49 / 0x4A) | ❌ |
| 28 | `esp28` (vtable `0x0165A810`; init `0x00F12B50` + `0x00F352F0`, update `0x00F23880`, draw `0x00F2A550`: positions `0x00EF1C70`, UVs `0x00ED8B40`, colour `0x00EFFA20`) | — | a beam: attached only; start = the spawn position in bone space, the object moves on (MOVE velocity) and a ray (`0x009E0F30`, `EffectHitSystemProxy` layer `0x15`) from the start to it finds the end (+ `FVWK` f4 beyond; held in bone space while hit); `FWK` byte 0x10 = 1 a fixed-length beam (`0x00F195B0`), byte 0x11 = the end from the effect controller's target (`0x00EA9E80`); drawn as a camera-facing band through `4 + s0` points (Hermite, width from size x at the end to y at the start), UVs scrolled by `FVWK` f0 / f1 × 0.001 a frame, tiled by f2 (V) / f3 (U) | ✅ (`esp_beam`; the controller target is not fed: the ray decides) — RAY's lasers (em0200 EST 5) |
| 44 | `esp44` (`0x00F379B0` / `0x00F1C620` / `0x00F37BD0`) | — | local screen blur: the object's quad projected to the screen (`0x00F24BA0`), blurred with draw type 0x66 / 0x6B / 0x6C (`0x00F2BD60`, strength 1 − `FVWK` f2), far / near fade `FVWK` f0 / f1 | ❌ |
| 36 | `esp36` (`0x00F36730` / `0x00F1ADC0` / `0x00F2AFC0`) | — | a type-27 line from the object to a bone (`FWK` s6, `FVWK` f4..f9), mode 0 straight + jitter, mode 1 a walking head; own positions / UVs (`0x00F04AD0` / `0x00EF3F40`) | ❌ |
| 47 | `esp47` (`0x00F380E0` / `0x00F1D0E0`, draw none) | — | a model object whose `FWK` s0 parts scatter (`0x00EF5B10` / `0x00EF5CA0` / `0x00ECA280`); the model draws itself | effect model stand-in |
| 17, 15, … | | ~100 | not translated | ❌ |

### Effect models: the interface to the model renderer

Every step `Effects::models` holds one `mgrr_fx::ModelOut` per live effect
model (types 11 / 12, and the type-32 debris): `pack` (whose model list
holds `ef<id>.wmb`), `draw: ModelDraw` with the world matrix
(`0x00F0F590`), the batch range (`first..=last`, others hidden), `visible`
(alpha ≥ 0.01), `shader` (`Some("Vfx00_SBXXA")`-style name to look up in
`shadersetting.bxm` in place of every batch material; `None` = the model's
own materials), `color` (the materials' `+0x20` colour), `consts` (the
jack's 20 floats), `textures` (kind 1 colour map / 5 normal map / 10 mask
map: effect texture file, frame, `(su, −sv, ou, ov)` UV transform = the
vertex shader's `g_All_Offset`, plus `render.turns` = `g_All_OffsetSp`
quarter turns) and the raw render settings. `Effects::shells` holds the
type-60 packets for the followed character (`ShellDraw`: batches,
thickness, mode 0..5, colour, textures). Until the renderer consumes them,
the fx pass draws type 11 / 12 / 32 models as unlit triangles with the
colour map (`EffectInstance::ribbons`).

Simulated: 38 of the 53 types present (part 2 of the runtime translation added
11, 12, 13 (world), 19, 25, 32, 34, 5, 60, 114 and the exe's own code for 3 /
24; part 3 added 6, 21 and the exe's code for 27 / 29 / 31 / 33 / 50). Before
the accuracy pass: type 0 + strips (40 % of the records).

| Address | What | Rust |
|---|---|---|
| `0x00F12490`, `0x00F39810` | record start delays | `EffectInstance::step` |
| `0x00F1E9A0` | emitter step: spawn timer, interval, count, emission time | `sim::emit` |
| `0x00EDCEA0`, `0x00F119C0` | object init from MOVE (shape, velocity, rotation, size, colour) | `sim::spawn` |
| `0x00F0B160`, `0x00EF8770`, `0x00EF96E0` | object step (acceleration, drag, spin) | `sim::step_particle` |
| `0x00EDB7A0` / `0x00ED4900` | size mode 0 (velocity + damping) / 1 (curve) | `step_particle` |
| `0x00F0AEF0`, `0x00EF9A10` / `0x00ED4600` | fade-in, colour mode 0 / 1 | `step_particle` |
| `0x00ED4FF0` / `0x00EDFDA0` | flipbook setup / advance (die, loop, hold) | `spawn`, `step_particle` |
| `0x00EFCBB0` | bone selection (caller's `PartsNo`, EMIF+0x10 frees the object) | `EffectInstance::frame_of` |
| `0x00EDBF30` / `0x00EDC040` | camera near / far fades | `sim::camera_fade` |
| `0x00F416F0` | pitch fade (PART+8 `0x800`) | `sprites` |
| `0x00F2D7B0`, `0x00F2DC30`, `0x00F32270` | spawner inits (`esp01`, `esp02`, `esp18`) | `sim::spawn_request` |
| `0x00F32A90`, `0x00EA0000`, `0x009CDEB0` | flare: project source / sun, edge band, distance fade | `sim::flare_anchor` |
| `0x009D4800` | global effect flag test (spawner condition 1..5 → bit 2..6) | `spawn_request` |
| `0x00F0DD70` | ambient box (wrap around camera centre, edge fade, alpha clamp) | `ambient_*` |
| `0x016DFCF0` | blend table (`TEX+0x25`) | `sim::Blend`, `render::blend_state` |
| `0x00F46F60` | draw colour (HDR boost of MOVE `0x10000`, pre-multiplied blends) | `Look::color` |
| `0x00F5B4E0` | mask shader choice (base / mask / almask) | `MaskMode` |
| `0x00D818E0`, `0x00D814C0`, `0x00D80C30` | room effect areas, `.sst` map, area test | `mgrr_fx::stage` |
| `0x00F2E1E0` | `cEspStrip2p` init (history length, subdivisions, layers) | `trail.rs` |
| `0x00EAAAB0` | `EspControllerHitStrip` (sword strip from attacks) | game `fx` (AttackTrack) |

## Simulation (`mgrr-fx`)

* `EffectLibrary`: packs (`core` first); `resolve("core:333")`, `add_dat`; texture
  lookup = own pack, then core.
* `EffectInstance::new / with_group / from_def`: one emitter per started record;
  `step(lib, dt, view)` advances one game frame scaled by `dt` (the world time
  scale; rates × dt, per-frame multipliers ^dt). Spawners start **child instances**
  (own group, core or own-pack effect) at the object's world position.
* Global effect flags: `EffectInstance::own_flags` (live type-105 objects) is OR-ed
  over all live effects each tick and handed to every instance (`flags`); spawners
  with condition 1..5 (`esp01` FWK byte 0x13, `esp02` FWK[6]) need bit `c + 1`.
  Core 006 (the parry clash) has four colour variants gated this way; without the
  gate all four played (RAY's giant red / white swirls).
* Attachment: `attach` (root + bone matrices of the character, refreshed by the
  owner every tick for `ControlType` 1 / 9), `bone` (the track's `PartsNo`
  overriding top-level records), bone -1 = root, -2 = world, -3 = screen space
  (positions / sizes in 100 px units of 1280×720), -4..-13 = **draw layers** 0..9
  (`0x009CC5A0`: layer = −4 − bone). Objects in a layer mark it used
  (`0x00F2D650` → `0x01EDDB60`, PART+8 bit 22 → `0x01EDDB4C`, bit 7 → `0x01EDDB38`);
  `0x00A3AF70` registers render slots 9..18 for used layers whose callback
  (`0x00A2F470`) selects camera set 0 (bit 22) or 2 (`0x00FBA040`) and one of two
  viewport descriptors (bit 7). We draw them with the main camera around the camera
  (*inferred*: R-00's haze); their order against the scene is not traced.
* `release()`: the motion that started an `EffectTrack` effect changed or was
  restarted: forever-emitters stop, endless objects go (*inferred*; see "Owner
  stops" for what the exe does). There is no safety clear: objects without
  lifetime / fade / flipbook end live until an owner stop, as in the exe (an
  instance whose emitters stopped 10 s ago but still has objects is reported at
  debug level).

### Owner stops (the effect controller)

Every model has an effect controller (`+0x79C`); the objects it started are
linked in its list `+0x98` and carry the request's EST id (`+0x78`, request
`+0x110`) and pack (`+0x74`). Its methods (all on the list):

| Address | What | Rust |
|---|---|---|
| `0x00EAA5B0` (model `0x00A8C9B0` / `0x00A8CA50`) | stop by id: `0x00EDBE30(delay, fade)` on every live object | `Effects::stop_id` |
| `0x00EAA6E0` (model `0x00A8CA80`; enemies' member controllers, e.g. RAY `+0x3010` / `+0x1BC0`, soldiers `+0x1170`, Gekko `+0x13D0`) | stop all but movement flag 0x8000 | `Effects::stop_all` |
| `0x00EAA750` | stop every object (movement flag 0x8000 too) | `Effects::stop_every` |
| `0x009D4750` (`cEspControler` virtual `+8`) | flag ≠ 0 → `0x00EAA750`, else `0x00EAA6E0` | `Effects::controller_stop` |
| `0x009E85D0` (bullet controllers) | every live object but PART type 0x65 and movement flag 0x8000: `0x00EDBE30(0, fade)` | `Effects::end_owner` (`EffectInstance::stop_objects_except`) |
| `0x00EAA610` / `0x00EAA670` | stop by pack tag (`+0x74`) / by pack and id tag (`+0x78`) | `Effects::stop_pack` / `stop_pack_id` |
| `0x00EAA4B0` / `0x00EAA500` / `0x00EAA550` | kill (gone at once) by id tag / pack tag / both | `Effects::kill_id` / `kill_pack` / `kill_pack_id` |
| `0x00EAA8C0` | kill all; with argument 0 objects with PART flag `+0x38` 0x400000 stay unless the controller kind is 6 | `Effects::kill_all` (`kill_owner` = argument 1) |
| `0x009D4730` (`cEspControler` destructor path) | `0x00EAA8C0(0)` then detach | `Effects::controller_destroy` |

These five have no direct callers (reached through the controller's vtable); no
fx-range code sets the object flag 0x400000, so `keep_on_kill` is always false today.
| `0x00EAA840` | the controller dies: its objects are **detached** (`+0x84` = 0, `+0x3B8` = 0), not stopped | `Effects::detach_owner` |
| `0x00F430B0` | the **manager's** stop (not per owner): every live object whose EST id `+0x78` matches (0x80000000 = every id) and pack `+0x74` matches (0 = any); fade 0 → 0.01; movement flag 0x8000 kept unless the last arg | `Effects::stop_global` |
| `0x00DFFCD0` (delay, id) / `0x00DFFD60` (fade, delay, id) | script stops: `0x00F430B0` with any pack, flag 0x8000 kept; `0x00DFFCD0` passes fade 0 (→ 0.01); the manager pointer comes from the getter `0x009CF0E0` | `Effects::script_stop` / `script_stop_fade` |
| `0x00A8C9F0` (model) | stop by record: pack word −1 → `0x00DFFD60` (whole manager), else `0x00EAA5B0` on the model's controller | `Effects::stop_record` |

Controller parameters (not ported, no consumer in the rewrite): `0x00EAA7B0`
stores five values (`+0x10` a mode, `+0x14..+0x20` floats) and copies them into
every live object (`0x00ED4CA0`: object flag 0x40000, `+0x384` mode, `+0x388..+0x394`).
Two per-vertex model classes (`0x00F107C0`, `0x00F28780`; class not identified)
read them: mode 2 caps a vertex count at `(int)+0x388`. Callers are character
code (`0x00ACD0D0`, `0x00601670`, …: mode 1 and four floats from the character's
`+0xC10..+0xC1C`). The controller flags `+0x68` (cleared by `0x009D4780` /
`0x00EA9EB0`): bit 8 multiplies those classes' colour by `+0x30..+0x3C`, bit 4
adds a direction `+0x50..+0x58`, bit 7 makes the vec4s `+0xB0` / `+0xC0` valid;
who sets bits 4 / 8 was not found. Flag 0x10 with `+0x5C..+0x64` is a per-axis **size
scale**: `0x00EFB5E0` and the drawn size `0x00EFBD40` multiply each object's size by it
(unless object flag 0x4000000 / 0x40000000); its only setter found is `Et0006`'s
`0x005CA330` (Raiden's Blade Mode effect object, `docs/re/functions.md`). Ported
(2026-10-13): `Effects::set_controller_size` per owner key, handed to each instance
(`EffectInstance::size_scale`) and object (`Esp::ctl_size`) and applied in
`Esp::draw_size` after the instance scale; `0x00EFB5E0` (the same scale in the
type of `0x00F1F510`) is not.

Starting (`0x00F41B10`): nothing while manager flag 2 (or 8) is set or for pack
0xFFE; the EST is resolved by `0x00F4B6D0` (number / 1000: 0 `.est`, 1 `.sst`;
`EffectPack::effect`, no `.est` → `.sst` fallback any more); a 0 seed becomes a
random 16-bit one. Gates as modelled (`fx::controller`, `Effects::start_request`
/ `start_open` / `start_counted`): manager flag 2 (`+0x1E78`, set by the freeze
`0x00F42450`, cleared by `0x00F42520`; neither has a direct caller) or pack 0xFFE
→ nothing; otherwise the EST is resolved, the start counter `+0x1F20` goes up,
and flag 8 (manager closing, `0x00F43B80`) then still refuses.

The request record (`0x00EC7DB0` fills it, defaults `0x00E00990`; the argument
mapping read from the pushes of `0x00E002F0` into `0x00F41B10`), Rust
`EffectRequest`:

| Field | Setter | Default | Goes to |
|---|---|---|---|
| `+0x84` id tag | `0x00DFFAD0` | 0x80000000 | object `+0x78` (the stops / kills by id match it) |
| `+0x88` pack tag | | | object `+0x74` |
| `+0x94` **controller** (not a colour) | `0x00DFFB20` / `0x00DFFB30` | 0 (unlinked) | `0x00F41B10` arg 2 → object `+0x84`, linked by `0x00EAA260` |
| `+0x98` group | | 0xFF | |
| `+0x9C` seed | | 0 (→ random) | |
| `+0xA4` value | `0x00DFFBA0` | 0 | arg 17 → the object's request copy `+0x88`; no reader found (`Live::value`) |
| `+0xA8` scale | | 1.0 | |
| `+0xE0` offset / `+0xF0` bone | `0x00DFFBD0` / `0x00DFFBC0` | 0 / 0xFFFF | |

The model start `0x004039A0` (`EffectRequest::for_model`) sets the id tag to the
EST id and the controller to the model's (`0x00A8C890(n)` = `+0x79C + n·0xB0`);
the "start on this model" helpers (`0x00E02240` style) leave the tag at
0x80000000. **.sst ids**: an `.sst` is requested as id 1000+N (`0x00F4B6D0`: id /
1000 = 1), and with `0x004039A0` the tag is that requested id, so stopping an
`.sst` by id uses 1000+N (`controller::SST_ID_BASE`).

The model also keeps a motion-bound list (`+0x7A0`, entries of 0x1C bytes):
a start whose request carries an animation-map handle (`+0x144` ≠ −1) is
added by `0x00A8C8B0` / `0x00A8C930` / `0x00A963E0`, and `0x00AA36F0` stops it
(`0x00A8C9F0` → `0x00EAA5B0`, fade 0 = gone at once) when that motion ends or
stops playing. Which starts set the handle (the `EffectTrack` path,
`ControlType`) is not traced; `release_motion` stands in for it.

Raiden's states (`player::controller`, `FxStop` → `Effects::stop_id` on
`OWNER_PLAYER_STATE`): `IdleStatePl0010_enter` stops the gear-up EST 8 with
fade 0.2, `RunStatePl0010_enter` with 0.5, `ZangekiStatePl0010_exit` the slash
EST 0x5F with fade 10 (an unnamed state `0x00BAAF90` stops 8 too, `0x00BCB5B0`
8 and 9 at once; OvercomeBridge is not in the rewrite, so not wired;
`0x008DCE10`, the other script stop, belongs to the `bh0063` phase-script class,
not R-00). The enemies' class code (`Em0010_*`, `Em0030_*`, `Em0200_*`) never
stops by id: it starts effects through its vtable `+0x358(id, controller)` and
calls `0x00EAA6E0(fade)` on member controllers. Wired (2026-10-12): each member
controller is its own owner key (`controller::controller_of(entity, offset)`);
`TickOut::ctl_fx` starts on a controller, `ctl_stops` stops one.

| Class | Controller | Starts | Stops (fade) |
|---|---|---|---|
| soldier | `+0xFD0` gun | EST 1 of the weapon pack at the burst start (`0x00B46D20`) and RPG fire (`0x00B477B0`), via `0x00B46C90` | each shot, the action request `0x00B39F00`, can-shoot failure `0x00B30D00`, item release `0x00B30B70` / `0x00B2E2D0` (10) |
| soldier | `+0x10C0` death | EST 2 (`0x00B345B0`), 0xE4 (`0x00B32620`) | vanish (10) |
| soldier | `+0x1170` | EST 0x20 (not started) | death / vanish (9) |
| soldier | `+0x15D0` stun | the stun effect | `0x00B4A2E0`, `0x00B42D20`, `0x00B42E90`, `0x00B29E20`, `0x00B30B70` (1) |
| soldier | `+0xE90` hit | (hit reactions, not started) | vanish (1) |
| soldier | none | EST 3 at the vanish (`0x00B346D0`), 0x1CC (`0x00B2F940`) | |
| Gekko | `+0x1270` | death EST 1 (`0x00B6CFB0` / `0x00B6DA70`; stops `+0x11C0` first) | explosion |
| Gekko | `+0x1690` / `+0x15E0` / `+0x1740` | armour breaks 400 / 0x191, 0x192, 0x193..0x195 (`0x00B67A90`) | explosion `0x00B67710` stops `0x11C0` / `0x1270` / `0x1320` / `0x1740` (1), then EST 2 unlinked |
| RAY | `+0x16F0` | eye effect 2 | `0x00AFA5D0` (30) |
| RAY | `+0x3010` | stomp EST `0xCE` on locator `0xF00` (`0x00AFB740`, motion-bound `0x00A8C930`) | stomp start / step 4 / parried (10); `0x00AED150` / `0x00AED090` at the start of most actions (10) |
| RAY | `+0x1BC0` | EST 3 on the cut part's bone (`0x00AFB7A0`: `0x110`..`0x113`; roof `0x00554D40`: `0x110` / `0x111`) | QTE starts `0x00B00770` / `0x00558D60` (1) |
| RAY's laser bullet | bullet `+0x1130` (key `controller_of(RAY, 0x1540)`) | the bullet's shot EST (`0x00ACFE20` / `0x00AC59F0`: BulletId 20 → em0200 EST 5) | `0x00AD0A90`: virtual `+8` (30, 0, 0) = stop all but 0x8000 |

RAY's laser (bullet state `0x37`, `0x00AD09E0` → `0x00ACAF30`; its update
`0x00AD1950` → `0x00ACC6E0`) is drawn only by its EST 5 (the `esp28` beams; the
old cylinder stand-in is gone) on the bullet's controller; `0x00ACC6E0` reads the
beam ends from that controller (`0x00EA9EC0` / `0x00EA9F00`: `+0xB0` / `+0xC0`,
valid with flag `+0x68` 0x80). `0x009E85D0(0x65, 1.0)` is **not** on the laser's
path: it ends the effects of the straight bullets at contact (states 0 / 8 / 0x1D /
0x1E / 0x3E `0x00AD0B70`, 0xC `0x00AD1AD0`, 0x1C `0x00AD15E0`, 0x3D `0x00ACD0D0`;
also `0x00601670`, `0x00601810`, `0x00ACD7E0`), whose shot ESTs the rewrite does
not start (its rounds are tracers), so `end_owner` has no caller yet.
The bullet's own model controller `+0xDB0` (`0x00ACC2F0`: stop 1.0 + detach) and
the bullet's 30-frame fade are not modelled (no bullet object).

Destruction (`Effects::destroy_character`, `0x00EAA9B0` per controller: the
classes' destructors `0x00AABCC0` soldier, `0x00AAE1E0` / `0x00AAE660` RAY,
`0x00AB5900` / `0x00ABA4A0` Gekko, the model's `0x00A8C7B0`) runs when an enemy
is removed (`TickOut::remove`) and at `EnemyClearByNumber`. Note: `0x009D4730` is
`cEspControler`'s virtual `+4` (kill 0 + detach), not its destructor; the
destructor `0x00EAA9B0` does the same on a live controller (`+0x9C` =
0xABCDABCD, `+0x90` set).

Not wired: RAY `+0x1590` (stopped with 60 by `0x00AED150` / `0x00AED090` and the
head laser; its start not traced), the part hold's EST 3 trigger (`+0x21B0`, set in
`0x00AFC7E0` from a hit record's `+0x94`, meaning not traced) and the roof's
`+0x2260` setter, `+0x1B10` / `+0xDD0` stops (10), the dispatcher's inline cases
calling `0x00AED150`.
* `sprites()` / `ribbons()` / `lights()` / `take_sounds()` produce the draw lists.

## Rendering (`crates/mgrr-game/src/fx/render.rs`, `fx.wgsl`)

* A `Core3d` post-process node **before the filter pass**, in **gamma space** like
  the game: the sRGB frame is copied into an `Rgba8Unorm` canvas, sprites and
  ribbons are blended there with the blend table's states, the result is copied
  back. Effect textures are uploaded as raw UNORM (no sRGB decode).
* Depth: tested in the shader against the scene depth (sample 0 of the depth
  target); soft particles (`PART+8 0x200000`, range `TEX+0x54`) fade by the depth
  difference.
* Sorting: world sprites back to front, then tracers and ribbons, then
  screen-space sprites (flares) on top. Batches split by blend, texture and mask.
* Flares: drawn at their anchor pixel; hidden when the scene depth at the source
  pixel is nearer than the source (occlusion).
* Lights (`esp08`): DEVIATION — a camera-facing quad of the light's radius whose
  pixels add `colour × falloff` where the scene surface (depth) lies inside the
  sphere, like `espshaderpointlight3d`; the engine's light manager does not get
  the light.

## Room effects (R-00)

`mgrr_fx::stage::RoomEffects` reads `r<room>_EffectArea.bxm` (spheres and prisms
with `AreaNo`) and `r<room>Sst.bxm` (`AreaNo` → `SstNo`). Every tick
(`Effects::update_areas`) the `.sst` tables of all areas containing the camera (or
the player for `CommonFlag` bit 31) play, as world-space instances owned by
`OWNER_SST | id` that live until their area turns off (then they stop and drop
their endless objects).

Phase scripts force areas on or off (`0x00D81E90(room, area, on)`, released by
`0x00D81F30`; a forced area skips the volume test). R-00 has two areas with the
same plaza volume: 10 (`.sst` 24, light dust) and 20 (`.sst` 21, thick dust and
sun flares). `pa15.cpp` (`0x00D66830`) keeps 20 on only between the sub-phases
`start` and `waterway_start` inclusive, by the phase's sub-phase order (`0x00D4F0B0`,
`phase_order::SubPhaseTable`; RAY's battle comes after the waterway, so its air is
clear), turns 8 on at `btl_ray02_2_start`, and `0x00D514F0` turns 10 and 8 off.
`fx::forced_areas` / `pa15_entry_areas` reproduce this at load and on every sub-phase
change (`pa15_room_areas`); other phases keep 20 off (*inferred*). R-00's fires, smoke columns, embers,
sparks, steam and sun flares come from SSTs 3, 8, 10–12 and 21–24 (their spawners
start groups of the same table and core effects). Looping top-level room ESTs are
also started at load.

## Sea / water

R-00's sea is effect model `0100` of `sta/ra00.dat`'s `ra00.eff` (material
`wtr00_XbXxX`, plane at y = 7, ±2.2 km). `wtr` materials get `PipelineKind::Water`:
`fs_water` in `model.wgsl` sums five travelling sine waves (deep-water dispersion) for
the normal, mixes a deep colour with the fog/sky colour by Fresnel and adds a sun glint.
DEVIATION: the stand-in water pipeline draws the model, but only while a room effect
draws it (`render::fx_models` shows the `stage::spawn_water` entity at the effect's
matrix; `011.sst` for the sea, `004.sst` for the waterway): pa50's train, whose areas
start no sea effect, had a white sheet beside the track while the sea was always on.

What the exe does (second-PC investigation, 2026-10-06; not yet acted on):

* The `wtr` material shaders are fog only. `Wtr00_XBXXX` (the sea's `wtr00_XbXxX`) is
  `vs_vavt1wo` + `ModelShaderWtr00_XXXXX.pso`: the scene's Z map (`g_Z_sampler`, s13,
  `g_CameraParam` c193, `g_TargetUvParam` c194) against the pixel's depth gives
  `g_WtrFogColor` (c46) by `g_WtrFogParam` (c45); no waves, no reflection.
* The water surfaces are effect models placed by room effects. `ra00`'s
  `004.sst` (area 4: the waterway, x 155..331, z −22..15) has three type-11 records
  and `011.sst` (area 11) one; the effect-model path draws `ef0100` (the sea),
  `ef0102` / `ef0112` / `ef0219` with `Vfx10_XBAMX` / `Vfx10_XBCAX` (the names the
  port's `ShaderKey` gives their `MJDT`). At `pa15:waterway_start` both run.
* `shadersetting.bxm` has neither `Vfx10_XBCAX` nor `Vfx10_XBAMX` (it has
  `Vfx10_XBCMX`), so the key → name mapping for these records (`0x00FAE800`, the
  table `0x018DAFB0`) needs checking before the effect-model path can draw them.
* With `spawn_water` switched off, the waterway shows its bed: the effect-model
  draws of these records add nothing visible. Switching the stand-in off is
  therefore blocked on the point above.
* The fluid simulation is separate: `esp51DrawWork` / `esp52DrawWork` (PART types 51
  / 52, vtable `0x016DF3AC`, draw `0x00EDAC40`) with `EffectShaderWaterFluidWaveSimulate`
  (`g_Sampler0` / `g_Sampler1`, `g_Rate`; object `0x01EECBF8`),
  `EffectShaderWaterFluidNormalMap` (`0x01EECC68`), `effectwaterwave`,
  `effectwaterdraw`, `effectwaterparallax`. R-00's packs use no type 51 / 52.

## Sword trail

`pl/pl000f.dat` → `pl0010.eff` EST 000: core layer (texture core 006 frame 23, white,
alpha 3.2, −0.1 m) + two blue glows (frame 7, (0.5, 1, 2.1), +0.16 / +0.1 m); records
3–4 are the red set. The sword `pl/pl0102.dat` hangs on pl0100 bone `0x700` (blade
along +Z, tip bone at (0, 0.019, 0.938)); the game samples base (z 0.16) and tip each
step and switches the trail on during the motion's `AttackTrack` windows on `PartsNo`
1792 (from `pl0010_<motion>_0_seq.bxm`), widened by −0.1 / +0.12 s.

## Tools and debugging

```
mgrr-tool eff-kinds all | core,sta/ra00.dat      # PART type counts per pack / EST
mgrr --stage pa10 --fx "core:6@0,1.5,4@0.5@2@1"  # pack:id@x,y,z(player-relative)@start@every@scale
MGRR_FX_LOG=1          # live effects (pack:id(objects)) once a second, room effect starts
MGRR_FX_SKIP_KINDS=7   # leave PART types out (isolate a look)
MGRR_FX_SKIP_SST=24    # do not start these room .sst ids; MGRR_FX_ONLY=24:1,24:2 runs only those records of EST/SST 24
```

## RAY fight haze fix (2026-10-13, r00-fix)

Two causes of the washed-out beige image: (1) `esp07` objects were spawned on the emitter point; `0x00F2F020`
scatters each one to a random point of the box (`mgrr-fx` `helpers.rs` `ambient_scatter`), so the 10-17 m sprites
no longer stack into a wall. (2) The effect colour table `0x018D7130` (entry `(flags >> 5) & 1`, stepped each
frame by `0x00F45840` with the previous frame's `hdr_range` in entry 0) was missing; `fx/mod.rs` `ColorTable`
now scales every sprite / multi draw (the multi draw types are *inferred* to use it the same way).

## R-00 haze audit (2026-10-12, owner: "too much smoke at the start")

Captured `--stage pa10` at 2 / 4 / 5 / 8 s: the street is clear until the plaza's area 10
starts `ra00` `024.sst` (~2.8 s), then a brown haze builds up. Bisected with
`MGRR_FX_SKIP_SST` / `MGRR_FX_ONLY`: only record 0 of `024.sst` makes it (PART 7, the
`esp07` ambient volume: 40 sprites of ~10-17 m, colour (0.67, 0.6, 0.53), alpha 0.8, core
smoke texture 1 frame 12, near fade 3 + 3 m, `EspShaderBase`); the dust motes and the
smoke columns of the same table add no haze. Checked against `0x00F2F020` (init: random
position in the box, size from FWK) and `0x00F0DD70` (update: wrap into the box, the
alpha fade `(R - d) / (R - (1 - FWK[3]/100) R)` clamped to 0..1) and `0x00EDBF30` /
`0x00EDC040` (camera fades): the port's numbers, count, alpha and fades match. No
difference to the exe was found, so nothing was reduced. Open points that could still
matter: the flag-driven switch of area 10 (`0x00A70E20`, bits 9 / 10 of the flag set at
`0x01B7B7C0`; their setters are not found) and the port's soft-edge DEVIATION for this
record (it only lowers alpha).

Second pass (2026-10-12, `r00-perf`), checked against the exe:

* Box (`0x00F2F020` / `0x00F0DD70`, x87 read from the listing): `+0x484` = R = FWK[1],
  `+0x488` = H = R + R * FWK[2] / 100, `+0x48C` = 1 - FWK[3] / 100; an object starts at a random
  point of x, z in [-R, R], y in [-H, H]. Each update re-wraps `centre + short((p - centre) * 32767 / R)
  * R / 32767` per axis (the CRT helper `0x00FDBC60` is the float-to-short conversion, so the
  box wraps with period 2R, 2H): the port's `wrap` is the same box. Alpha: full inside
  (1 - FWK[3] / 100) * R, linear to 0 at R, clamped to [0, 1]: matches `ambient_alpha`.
* Blend: `TEX+0x25` = 0 runs `0x00F45B30` (table `0x016DFCF0`): blend on, src 5 (SRCALPHA),
  dst 6 (INVSRCALPHA), op 1 (ADD): the port's `blend_state(0)`.
* Soft edge: the exe turns soft-particle shading on only with object flag `+0x3C` bit
  `0x00200000` (`select_draw_type`); record 0's PART+8 is `0x00401400`, so the exe draws the
  haze hard-edged. The port's soft-edge DEVIATION (alpha x depth fade over half the sprite size)
  only lowers alpha, so the exe's haze is, if anything, slightly denser at geometry. Kept as is.
* Box centre (third pass, `r00-ray2`, x87 listing of `0x00F0DD70`): eye = camera `+0x1B0`
  (`0x00E9FE70`), target = `+0x1C0` (`0x00E9FEB0`; the global camera `0x01BEB8C0`), read every
  update. Yaw `atan2(dx, dz)` and pitch `-atan2(dy, horizontal)` become `RotY * RotX` (skipped
  when 0) and `(0, 0, FWK[0])` is rotated by it, so centre = eye + FWK[0] * the full unit look
  direction + FVWK[0..2] (+0x460..). The port now does that (it used the horizontal direction).
* Area-10 switch `0x00A70E20` (setters found): `0x01B7B7C0` is the **keyboard** state object
  (`0x00DDB010` fills it from the key array `0x01DD06F8` through the table `0x018CD838`;
  `0x00DDA500` derives the edge sets; `+0x18` = pressed this frame). Bit index = ASCII-like code:
  bit 10 is Enter (DIK `0x1C`), bit 9 is Tab (`0x0F`). So a key press, not a story flag:
  Enter turns area 10 on, Tab off (`0x00D81E90(area, 10, 1 / 0)`); nothing in R-00's start sets
  them, which is why no byte search found a writer. Nothing to port for the start; the
  haze stays (area 10 starts `024.sst` when the player enters its plaza, ~2.8 s). No retail
  reference image of the plaza was available to compare the amount.

## Deviations / gaps

* Effect models (11 / 12 / 32) are drawn by a stand-in in the fx pass (unlit,
  colour map × draw colour × vertex colour, the record's blend; alpha blending
  drawn additive) until the model renderer draws `Effects::models` with the
  `Vfx*` shaders; shells (60) are not drawn (`Effects::shells`). Not run: 26 /
  36 / 44 / 100 and others; 47 draws as a plain effect model
  (`docs/re/functions.md`). Camera
  shake (20) and the zoom blur (9): `docs/screen.md`.
* Screen-space records placed by bone -3 take width × height (100 px units), a size
  velocity in pixels, and screen-space type 13 repeats its texture per pixel
  (*inferred*: `docs/screen.md`); world-space type 13 is translated (`esp_tile`).
* The objects' parent motion (`+0x3B0`, the instance follow vector) is not added
  to strip / trail histories. Objects without lifetime or fade end only by an
  owner stop (see "Owner stops"); wired: Raiden's states, room areas, cutscenes,
  the menus / screen overlays, RAY's flights; not: the motion-bound list's exact
  starts, the enemies' member controllers.
* Type 21's view direction (`0x00E9FE70` → `0x00E9FEB0`) is taken as the camera's
  forward; type 27's jitter random is the object's generator (`0x00DDE300`'s
  `this` not seen); type 50's UV mode-1 constants (`0x018D6B6C` / `0x018D6B70`)
  are taken as type 3's.
* The type-19 occlusion query and type-25's owner-visibility gate are not run.
* `esp02`'s model attachment, `esp18`'s facing-angle limits, the flare occlusion
  helpers are not reproduced; the sun direction is the stage's key light.
* Ambient haze (`esp07`) fades softly into the scene over half its size (no soft
  flag in the data; hard intersections drew lines across the screen).
* Draw layers (bones -4..-13) drawn around the camera in the main pass (their own
  render slots / camera sets not reproduced). Effect-area switches: only R-00's
  known ones (`fx::forced_areas`); the keyboard Enter / Tab switch of area 10 (`0x00A70E20`) is not.
* The multi-burst shader constants of 40 / 42 / 43 / 46 / 48 come from MOVE,
  not the untraced CPU setup.
* Type 114's value (`0x01BE5568`) is only ever written in `.text` (`0x009F3F27`,
  phase scripts `0x00D4753C` / `0x00D4B23C`); no direct read exists — its
  reader goes through a pointer (the block next to the event clock
  `0x01BE5540`?), not found.

## Fault fixes (2026-10-06, second PC)

* **Shimmer mask** (`esp_render::push_draw`): a record without a mask texture binds its
  colour texture in the mask slot (`0x00F26B40`: `+0x1C` = `+0x18`), so the shimmer
  family's alpha is the distortion map's own alpha. We bound white: every shimmer quad
  refracted at full alpha over its whole rectangle — the giant mirrored wedges on slashes
  and the full-screen warps of the parry slow (core EST 0 / 2 record 1). `g_Rate` of the
  shimmer family checked against `0x00F45E40`: (−0.1, 0.1) × `TEX+0x28`, then −0.5 twice
  (0 with `+0x38` 0x100); the pixel shader offsets by (map.xy + g_Rate.zw) × g_Rate.xy.
* **Lights draw nothing**: `esp08` (`0x00F00AD0`) only hands its light to the light
  manager; the old glow sprite (an `espshaderpointlight3d` stand-in) at colour ×9 turned
  whatever stood near the light solid white (Sam and the floor after his finish event).
* **Released effects end their owner-ended objects**: a `lifetime 0` record with a colour
  animation (pl000f 368's light in event `cf00`) outlived its motion forever; `release`
  now stops those too (*inferred*, like the endless ones).
* Retail reference (owner's copy, R-00 street): light attacks show no visible arc; a hit
  / parry shows a large curved refracting arc and radial zoom-blur streaks — as the port
  now draws them.
