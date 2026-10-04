# Effects (`crates/mgrr-fx`, `mgrr-render::fx`)

Formats: `docs/formats/eff.md` (packs), `docs/formats/est.md` (emitter tables).

## Engine structure (from the exe)

* Effect resources: `EffectResourceManager` (`0x00F4C130` SetEffectResource, name helpers
  `0x00F49E10`); per-room packs `r%03x`, shared `core`.
* An EST record becomes an `cEsp*` object chosen by `PART+0x00` through factory
  registrations in `0x00ECB5E0` (`[type, factory, size]` rows); e.g. type 0 → the
  multi-particle emitter `espEmt10` (vtable `0x016DF6B4`: init `0x00F2C7A0`, update
  `0x00F25160` → `0x00F1E9A0`), types 5/6/21/34 → `cEspStrip2p` (init `0x00F2E1E0`).
* Type **104** is not drawn: it is an **attribute call**. `FWK[0]` is a `CallId` of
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
* Shaders: `GameData/shadereff.dat` (`espshader*`, `effectwater*`), set up in
  `0x00EC4C90`; blend states not traced.

| Address | What | Rust |
|---|---|---|
| `0x00F1E9A0` | emitter step: spawn timer, interval, count, emission time | `sim::emit` |
| `0x00F119C0` | allocate + init one particle | `sim::spawn` |
| `0x00EDCEA0` | particle init from MOVE (shape, velocity, rotation, size, colour) | `sim::spawn` |
| `0x00F11F80` | per-particle loop (`espEmt10::moveChild_spu`) | `EffectInstance::step` |
| `0x00F0B160` | particle step | `sim::step_particle` |
| `0x00EDB1A0` | age / lifetime | `Particle::alive` |
| `0x00EF8770` | acceleration (delay), drag, move | `step_particle` |
| `0x00EF96E0` | spin + spin drag | `step_particle` |
| `0x00EDB7A0` / `0x00ED4900` | size mode 0 (velocity + damping) / 1 (curve) | `step_particle` |
| `0x00F0AEF0`, `0x00EF9A10` / `0x00ED4600` | fade-in, colour mode 0 (hold + decay) / 1 (curve) | `step_particle` |
| `0x00F1F510`, `0x00EF6B60` | billboard corner / UV buffers (flip flags, near fade) | `fx.wgsl` |
| `0x00F2E1E0` | `cEspStrip2p` init (history length, subdivisions, layers) | `trail.rs` |
| `0x00EAAAB0` | `EspControllerHitStrip` (drives the sword strip from attacks) | viewer (AttackTrack) |

## Simulation (`mgrr-fx`)

* `EffectLibrary`: packs loaded from the install (`core` first); `resolve("core:333")`,
  `add_dat("sta/ra00.dat")`; texture lookup = own pack, then core.
* `EffectInstance::new(lib, pack, id, transform, seed)` → one emitter per PART type 0
  record with an existing texture; `step()` advances exactly 1/60 s (the game scales
  per-frame factors for variable steps; at a fixed step they apply as-is). Particles are
  simulated in effect space and transformed at output.
* `sprites()` → camera-facing quads: size = (w33, w33·w32) metres, rotation = z, pivot
  from TEX, colour (HDR), flipbook frame, optional mask texture.
* `Trail` / `TrailStyle` (two-point strip): 4 + FWK[0] history samples of (base, tip),
  Catmull-Rom subdivided 1 + FWK[1] times, one ribbon per layer; u across the blade,
  v along the trail.

## Rendering (`mgrr-render::fx`)

`FxPass` + `FxDrawList`: instanced sprites (48-byte instances, 6 vertices generated in
`vs_sprite`) and ribbon triangle lists, additive (`One/One`, colour × alpha) or alpha
blend, depth test without write. Drawn in a second render pass after the scene with
read-only depth; the shader samples the scene depth (multisampled with MSAA) for a soft
fade (`near / depth` distances, fade length 0.35 × sprite size). Alpha sprites are
sorted back to front, additive ones grouped by texture. Textures are uploaded per
(frame, mask frame) on first use.

## Sea / water

R-00's sea is effect model `0100` of `sta/ra00.dat`'s `ra00.eff` (material
`wtr00_XbXxX`, plane at y = 7, ±2.2 km). `wtr` materials get `PipelineKind::Water`:
`fs_water` in `model.wgsl` sums five travelling sine waves (deep-water dispersion) for
the normal, mixes a deep colour with the fog/sky colour by Fresnel and adds a sun glint.
DEVIATION: the game uses `effectwater*.pso` with a fluid wave simulation and its own
placement through the effect system; we draw the model at identity.

## Sword trail

`pl/pl000f.dat` → `pl0010.eff` EST 000: core layer (texture core 006 frame 23, white,
alpha 3.2, −0.1 m) + two blue glows (frame 7, (0.5, 1, 2.1), +0.16 / +0.1 m); records
3–4 are the red set. The sword `pl/pl0102.dat` hangs on pl0100 bone `0x700` (blade
along +Z, tip bone at (0, 0.019, 0.938)); the viewer samples base (z 0.16) and tip each
step and switches the trail on during the motion's `AttackTrack` windows on `PartsNo`
1792 (from `pl0010_<motion>_0_seq.bxm`), widened by −0.1 / +0.12 s.

## Viewer

```
mgrr-viewer --effect core:333 --screenshot out.png --anim-time 0.5 [--zoom 5 --effect-every 2.5]
mgrr-viewer --effect pl/pl000f.dat:120 --record out.mp4 --seconds 6
mgrr-viewer --stage pa10 --anim "pl0010_0000:0.8,pl0010_2100:1.77" --anim-dat pl/pl0010.dat \
    --fx "core:333@3,0,8@2@4@0.6"      # pack:id@x,y,z(player-relative)@start@every@scale
    --no-stage-fx --no-sword --trail pl/pl000f.dat:000
```
Stage mode plays every looping (`EMIF` duration 0) billboard EST of the stage's room
packs at identity (their EMMV positions are world space), draws the water models,
attaches the sword and drives the trail.

## Deviations / gaps

* Blend mode: masked sprites (`PART+4` bit `0x08000000`) alpha blended, everything else
  additive — guess; the D3D9 states are not traced.
* Flipbook rate (`TEX+0x1C`) interpretation guessed; spawn shapes 1–6 approximated;
  polar-velocity euler order assumed.
* Only PART type 0 and strips are simulated; models, lines, lights, distortion, sin
  animations, FVWK wiggles, child effects (type 104) are not.
* Particles live in effect space (no world-space trails behind moving emitters).
* One-shot effects whose particles never fade are cleared 3 s after emission ends.
* Which room effects play when (EffectArea, triggers) is not modelled.
* Known gap: lens flares. `pl000f` EST 206 and 333 (RAY fight: the parry against the
  blade, the QTE landing) are red flares, sprites tens of metres wide with a
  horizontal streak, which the game draws as flares (not traced). Ours become
  screen-filling rectangles. `crate::fx::KNOWN_GAPS` skips them unless
  `--fx-known-gaps` is passed. Restore them once the flare drawing is understood.
