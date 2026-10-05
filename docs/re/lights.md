# The light manager (rendering R-00)

What the engine's light manager does and where the Rust lives. Function rows
with status are in `docs/re/functions.md` ("Rendering 1:1").

## Data

* The manager is the global at `0x01B83D20`. It keeps the current GAD Work at
  `+0x10`, a pool of 0x400 lights of 0xB0 bytes at `+0x20E0` (room lights,
  effect lights) and the frame's active list at `+0x2E0E0`.
* An object's category is its model's byte `+0x44D` (`0x009FD700` from the
  object id: player 0, enemy 1, object 2, stage 3, effect 4, UI 5; a `wp`
  model uploaded as the player's is a player weapon). The fog index comes
  from `0x009F8B80` (pl 12, em 13, UI 14, else 0; room pieces from their
  `.scr` entry).
* A draw's light descriptor (model `+0x374`) holds the ambient, directional,
  specular and cube slot indices. The apply-scale column is the category,
  or 4 / 5 when the material's `ShaderSign.dat` record says so
  (`ShaderSign::scale4` / `scale5`, `0x00FAE630`).

## Per game frame (`0x00A4B080`)

1. Graphic areas (`_gaa.bxm`) pick the Work of the area the player stands in
   (`0x00D900C0` primitive test). A Work change starts a blend; the default
   is 60 frames, or the area's `Filter` blend.
2. The manager blends the Work values (`LightState`, `0x00A36590`).
3. `0x00A40E10` derives the frame values: premultiplied colours, directions
   from polar / azimuth angles with the poles nudged off, and room lights
   within their effective distance of the eye, faded over the last 20 %.
4. Effect lights (effect type 8, `0x00A382A0`) join the pool for one frame,
   with their colour × `hdr_range`.
5. For each lit object, `0x00A2DEE0` ranks the pool lights against its
   bounding sphere into its point-light slots (`point_light1/2`, muzzle, and
   the event shaders' three).

## Per draw

`0x00FB0040` builds the constant block. `0x00FAC7D0` / `0x00FAF2F0` write
the light colour and `lightpos`, `0x00FAF0B0` writes the ambient (light-map
shaders take `m_LightMapShadowPow` and write `1 − pow` into c40),
`0x00FAF990` writes the fog from the fog table (`0x00EB50C0`: the Work's 14
FogParams × `hdr_range`, plus two entries without fog), and `0x00FC9CE0`
uploads the material block from c40.

On Bevy (`mgrr-game/src/render/lights.rs`) the frame values, the fog table
and every object's ranked slots go into one storage buffer bound to every
`D3dMaterial`. The translated shaders' light / fog registers read it when the
material's mode register says so, indexing the object by the draw's
`MeshTag`. Scenes without a manager (the radio face) keep values baked at
upload. `MGRR_STATIC_LIGHTS=1` forces the baked values for comparison.

## Inferred

* The fog / filter Work blend is linear (`0x00EB0240`, `0x00EB5C50`).
* The effect side hands over position, colour and radius only. Apply flag
  0x1F, group 0, priority 0 and scales 1 are fixed.
