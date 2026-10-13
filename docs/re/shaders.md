# Original D3D9 shaders (`GameData/shader*.dat`) — reverse engineering

Translator and Bevy integration: `docs/shaders.md`. This page records what the exe does
with the shaders: files, tables, the constant registers and who fills them.

Loose DAT containers next to the CPKs (copies also in `data000.cpk`). List with
`cargo run -p mgrr-tool -- dat GameData/shader.dat`; one shader:
`cargo run -p mgrr-tool -- shader modelshaderois00_xxxex.pso [--wgsl]`.

| File | Members | Contents |
|---|---|---|
| `shader.dat` | 1,317 (1,009 `.pso`, 308 `.vso`; 49 names stored twice) | model, gbuffer, shadow, velocity/blur, filter and post-process shaders |
| `shader2.dat` | 84 | UI shaders (`uibaseshader`, `uigaussshader`, ...) |
| `shadereff.dat` | 434 | effect/particle shaders (`espshader*`) |

All 1,835 members are `vs_3_0` / `ps_3_0` (HLSL compiler 9.29.952.3111) with a `CTAB`.

## Startup (`0x00A3B200`, "Graphic::Startup")

1. `shadersetting.bxm` → `0x00FB2B80` "shaderTblCreate": one row per `<Work>` (757):
   `shader_name`, `use_vsoname`, `use_psoname` (+ `_ev`), `shader_vso`, `shader_pso`
   (+ `_ev`), `rain_shader`. A material's shader name (WMB, e.g. `Ois00_XBXEX`) picks
   the row; `use_vsoname` names the vertex shader (`vs_vst1wdh`), `use_psoname` names
   another row whose `shader_pso` is the pixel shader file
   (`ModelShaderOis00_XXXEX.pso`). The row index + 3 is the shader table index.
2. `ShaderSign.dat` → `0x00FB73D0` "createShaderSetting": one 40-byte record per row
   (record k ↔ `<Work>` k). Feature bits drive a register/sampler allocator that
   mirrors the HLSL compiler's layout (`0x00FAD670` samplers, `0x00FADC50` constant
   block sizes / per-light register indices, `0x00FAE0A0`, `0x00FAE630` flags,
   `0x00FAE310` vertex-declaration / vertex-shader tables) and the draw pass / sort
   group (`0x00FAEC90`). Seen: byte 1 bit 0x10 = alpha-tested families (`*01`, texkill
   shaders), 0x08 / 0x04 = translucent (`*02`, `har`, `gla`); byte 0 bit 0x08 = the
   `*2x` families. Not decoded in full — the rewrite binds by CTAB name instead.
3. `shader.dat` → `0x00DE3540` (setData), `graphic.bxm` → `0x00A313F0`
   (`autoVertexShader`: the `vs_*` list), `0x00A31620` (built-in gbuffer / shadow /
   velocity / outline pairs), then filters (`0x00FD0D20`, `0x00EB5EA0..` = `Filter01..`),
   light volumes, deferred lights, z-map, shadow startup (`0x00A223E0`).

The ShaderSetting class vtable is `0x016F2140`; slot 10 (`0x00FC9CE0`) uploads the
per-draw constant block.

## Device wrapper and constant shadow arrays

| Address | What |
|---|---|
| `0x01F206D4` | `IDirect3DDevice9*` |
| `0x01F134D0` | vertex-shader constant shadow `c0..c255` (vec4) |
| `0x01F126D0` | pixel-shader constant shadow |
| `0x00F994A0` / `0x00F99540` | compare a range with the VS / PS shadow (skip redundant sets) |
| `0x00F995E0` / `0x00F99620` | `SetVertexShaderConstantF` / `SetPixelShaderConstantF` (count in floats) |
| `0x00F9E7B0` / `0x00F9E870` | set a 4x4 matrix: `D3DXMatrixTranspose`, then 4 registers (VS / PS) |
| `0x00F9EA50`, `0x00F9EC50` | set through a handle `{kind 0 VS / 1 PS / 2 both, register}` resolved by name from the CTAB (`0x00F9E6D0`) |
| `0x00F9D720` | `SetRenderState(D3DRS_SRGBWRITEENABLE, FALSE)` (the only sRGB write state: the game renders in gamma space) |
| `0x00F997C0` / `0x00F99740` | sampler address U/V/W + `D3DSAMP_SRGBTEXTURE` / mag-min-mip filter |
| `0x00FA01F0` | bind a texture + its packed sampler word (filters bits 0..11, address 12..23, sRGB bit 31) |

Matrices are D3DX row-vector matrices uploaded transposed: register `c<base + i>` is row
`i` of the column-vector matrix (glam `M.row(i)`); shaders do `dp4 out.x, v, c<base>`.

## Vertex declarations (`0x00F905E0..0x00F908E0`)

Static `D3DVERTEXELEMENT9` tables per WMB vertex format: position FLOAT3 (stream 0,
+0), texcoord0 FLOAT16_2 (+12), tangent UBYTE4N (+20), blend indices UBYTE4 (+24),
blend weights UBYTE4N (+28), texcoord1 FLOAT16_2 (stream 1 +4 skinned, stream 0 +28
static; FLOAT3 in a few), colour UBYTE4N (stream 1 +0 skinned / stream 0 +24), normal
FLOAT3 in **stream 2** (the packed 11:11:10 WMB normal is expanded at load), instance
data FLOAT4 texcoord9 (stream 4). No D3DCOLOR swizzle: colours are read in file order.

## View constants (`0x00FBA300`, per frame)

VS and PS `c0..c15` = `g_View` (c0), `g_Proj` (c4), `g_ViewProjection` (c8),
`g_ViewInverseMatrix` (c12, `.w` of c12..c14 = camera position); VS `c36..c39` = an
extra matrix (`+0xEDC`, previous view-projection for velocity). The view matrix is a
**right-handed** look-at (`0x00DE01A0`: z axis = normalize(eye − target), translation
× −1), so view space looks down −z as in Bevy.

## Per-draw constant block (`0x00FC9CE0` → `0x00FB0190`, `0x00FC85F0`)

A CPU block per draw (`param_4`) is copied to the pixel shader in three ranges sized by
the shader setting (`+0x76C`, `+0x770`, `+0x774`):

| Block offset | PS registers | Contents |
|---|---|---|
| +0x000 | c40.. | material parameters (the WMB material's `parameters`, float4 order) |
| +0x100 | c61.. | lights: `light_Color` c61, `lightpos` c62 (view-space direction **towards** the light), `point_light1` c63 / `point_lightpos1` c64 (w = range), c65 → VS `fogParam` c184, `fog` c67, `muzzle_light` c69 / `muzzle_lightpos` c70, `ambient_rate_rate` c71 (layout per shader: index bytes `+0x77C..+0x795`) |
| +0x200 | c76.. | `g_All_Offset` c76 (UV offset, from `+0x330`), `prefogcolor_enhance` c77 (`0x00FB0190`: colour × multiplier; w forced to 0 for ordinary opaque draws) |

`0x00FC85F0` copies the light registers the vertex shader needs (VS c184 fogParam, c188
point light, c189 position, c190 muzzle, c191 position, c187), the hemisphere colours
(VS c195 sky / c199 ground — **zero** unless a special global effect is on), c192,
c203; `0x00FC9CE0` also sets PS c184..c189 (three local lights for `ev` shaders), c190
(5 floats: per-light flags), PS c175, then calls the material (c40), light (c61) and
offset (c76) uploads. Bones: `0x00F91FC0` (VS c40.., 3 registers per bone = rows 0..2
of the bone's world matrix, the draw's bone set), world matrix VS c16 (`g_WorldMatrix`)
and c20 (`g_WorldView`).

### Register map of the model shaders (by CTAB name)

| Stage | Register | Name | Value (rewrite) |
|---|---|---|---|
| VS | c0..c3 | `g_View` | Bevy `view_from_world` rows |
| VS | c4..c7 | `g_Proj` | Bevy `clip_from_view` rows (DEVIATION: reversed-Z infinite) |
| VS | c8..c11 | `g_ViewProjection` | `clip_from_world` rows (screen-space shadow lookup) |
| VS/PS | c12..c14 | `g_ViewInverseMatrix` / `viewInverseMatrix` | `world_from_view` rows |
| VS | c16..c19 | `g_WorldMatrix` | mesh `world_from_local` rows |
| VS | c20..c23 | `g_WorldView` | `view_from_world · world_from_local` rows |
| VS | c28..c35 | `g_ShadowViewProj`, `g_ShadowView` | colour pass: 0; caster pass: the cascade camera's `clip_from_world` / `view_from_world` (`docs/re/shadows.md`) |
| VS | c40..c183 | `g_WorldArray` (48 × float4x3) | Bevy joint matrices (relative reads) |
| VS | c184 | `fogParam` | (1 / (far − near), far): fog factor = saturate((z_view + far) / (far − near)) |
| VS | c188..c191 | point / muzzle light | 0 |
| VS | c195 / c199 | `g_SkyHemisphereColor` / `g_GroundHemisphereColor` | 0 (engine default) |
| PS | c40.. | `ambient_rate`, `specularParam` (x intensity, y Spec_Pow LUT row, z exponent, w spec colour offset), `CubeParam`, `tile`, `hll_rate`, `Incidence_param`, `aniso_*`, ... | WMB material parameters |
| PS | c61 | `light_Color` | the light manager's light colour × apply scale of the draw's column (`docs/re/lights.md`) |
| PS | c62 | `lightpos` | the manager's light direction, rotated to view space |
| PS | c63..c64, c69..c70 | point / muzzle lights | the object's ranked pool lights (`0x00A2DEE0`) |
| PS | c67 | `fog` | the fog table entry of the object (colour × `hdr_range`) |
| PS | c71 | `ambient_rate_rate` | the manager's ambient × apply scale (light-map variant: `m_LightMapShadowPow`) |
| PS | c76 | `g_All_Offset` | 0 |
| PS | c77 | `prefogcolor_enhance` | (1, 1, 1, 1) |
| PS | c180 | `g_ShadowUse` | `saturate(mask.z + g_ShadowUse)`: 0 under the light manager (per-draw source `+0x364` not traced), 1 elsewhere |
| PS | c182 | `g_ShadowFarInvPs` | 0 (`0x00A42A80` sets (margin₀ × 0.1, 1 / far); its readers not wired) |
| PS | c194 | `g_TargetUvParam` | (0.5 / W, 0.5 / H): half a texel of the screen-space mask |
| PS | s0 | `Color_1_sampler` | WMB slot 0 (albedo) |
| PS | s1..s4 | `tripleMask`, `normalmap`, `cubemap`, `Spec_Pow`, ... | by name → slot (below) |
| PS | s10 / s11 | `ShadowCast_Tex_sampler` / `Shadow_Tex_sampler` | s11: the screen-space shadow mask (`render::shadow`); s10: white |

Lighting model of `ois` (e.g. `modelshaderois00_xxxex`): everything in view space;
diffuse = `light_Color · saturate(N·L)` (normal-mapped) × shadow + point/muzzle terms;
ambient = albedo · `ambient_rate` · `ambient_rate_rate` (+ hemisphere · (1 − shadow)),
scaled by `1 + N·L_mapped − N·L_vertex`; Blinn specular `pow(N·H, c41.z) · c41.x ·
albedo.a · saturate(albedo + c41.w)`; output = lerp(fog, colour · c77, fog factor).
Stage `siv` shaders have **no direct light**: colour = albedo · light map (`A_Occ`, slot
7, sampled with UV2) · saturate(`ambient_rate` + shadow · `ambient_rate_rate`) + vertex
point lights. Skin `skn` adds wrap (`hll_rate`) and a view/light-dependent rim
(`Incidence_param`); hair `har` an anisotropic highlight from a LUT (`Spec_Pow_sampler`,
slot 9) times the specular map (slot 8), alpha killed below 0.01. Every family has the
same "grey fix": a texel whose r/b are within 1/64 of g becomes exactly grey.

## Texture slots → samplers

WMB texture slot numbers are semantic; the engine binds them to the sampler registers
the shader's feature bits allocate (`0x00FAD670`). From the slot lists of every material
using each sampler name (`cargo test -p mgrr-d3d9 --test sampler_slots -- --ignored`):

| Sampler | Slot | Notes |
|---|---|---|
| `Color_1_sampler` | 0 | albedo (alpha = spec mask / cutout) |
| `Color_2_sampler` | 1 | `its` second colour map |
| `normalmap_sampler` (`normalmap1`) | 2 | `normalmap2` 3 |
| `cubemap_sampler` | 4 | shared env cube (`3619f83e` etc.) |
| `tripleMask_sampler`, `A_Occ_sampler` | 7 | per-material mask / **baked light map** (shared white `4e9c16f4` when none) |
| `specularmap_sampler`, `incidence_sampler` | 8 | |
| `Spec_Pow_sampler` | 9 | shared spec-power LUT (`0da7bff1`, skin `50e2db38`) |
| `weightmap1_sampler` | 10 | |

Slot 1 of stage materials is `31184d4b`, a UV-checker placeholder in `pre_texture.wtb`
(never sampled by the shaders: the light map is slot 7). Flag-0x63 texture refs live in
`core.dtt` / `pre_texture.wtb` (24 textures: white defaults, LUTs, noise, cube maps).

## GAD lighting (`0x00A40E10` light manager update, `0x00A2B640` property table)

`m_DirAng[i]` = (polar angle from +Y, azimuth) in degrees → direction towards the light
`(sin az · sin el, cos el, cos az · sin el)` (× 0.0174532924; exactly 0 → 0.01°, 180 →
179.9°), transformed by the view matrix; colours (`m_DirCol`, `m_AmbCol`, hemisphere)
premultiplied by their alpha. Per object, apply flags / groups / six `m_scale` values
select and scale the lights (category meaning inferred: 0 player, 3 stage). Struct
offsets: `m_AmbCol` +0xA0, `m_DirAng` +0x228, `m_DirCol` +0x270, `m_DirApplyFlag`
+0x2F0, `m_DirApplyScale` +0x358, `m_SpecApplyScale` +0x478, `m_HemisphereSkyCol`
+0xAE0, ground +0xB60, `m_backLightRate` +0xBE8, `m_LightMapShadowPow` +0xBEC,
`m_RoomLightWork` +0xC00 (32 point lights).

`<Filter>` (`0x00A476E0`): `pointNum` + `pnt` (tone-curve control points, u8 pairs),
`saido`, `color`, `bgColor`, `glareColor`, `addColor`, `hdr_range`, `kido_*`
(auto exposure), `glareRange*`; `<Fog>`: 16 `FogParam` (colour, near, far, `scrColor`,
flag) — which one an object uses is not traced.

## Post-processing shaders

`filter00` = colour grading (LUT s1, saturation c185, colour c184, add colour c186 with a
vertical gradient), `filter05` bright pass, `filter06`/`filter07` horizontal / vertical
5-tap blurs, `filter01`/`filter02` glare blurs with glare colours, `filter08` composite,
`filter09/10` air scattering, `FilterShaderSSAO*`, `hexagonalblur*` (DOF),
`FilterShaderKuwahara*`/`OilPaint`/`Watercolor` (special effects).

## Open questions

* `ShaderSign.dat` record bits → blend / alpha-test / cull / depth states, and the
  decal (`*2x`) behaviour.
* Which `FogParam` an object uses; the apply-category of each object type.
* Glare pass order / sizes / constants, `kido` exposure, the screen-space shadow
  pipeline (`ModelShaderShadowCaster*`, `ModelShaderNewShadowReceiver*`).
* `wtr` shaders: depth-faded water fog (`g_WtrFogColor`, `g_Z_sampler`); the visible
  sea surface comes from the effect water shaders.

## Post chain (located, not ported)

This was read from `0x00EBBFD0`; `0x00EBDF20` is its sibling.

**Read 2026-10-06 (not ported yet; decompiles in `re/glare_*.txt`, `re/gather_decomp.txt`):**

* The game's glare is `0x00EBDF20` (vtable `0x016D44B8` [1]); `0x00EBBFD0` is a
  sibling class's (the `FilterScrShot*` shaders). Render targets (`0x00A21920`):
  `0x01BE08E0` 320×176 (the glare result), `0x01BE0930` / `0x01BE0980` 320×176,
  `0x01BE09D0` 160×80, `0x01BE0A20` 80×48, `0x01BE0A70` 48×32, `0x01BE0AC0` 32×16.
* `0x00FA17A0(rt, x, y, w, h)` copies the **current render target** into `rt`
  (`GetRenderTarget` + `StretchRect`, `0x00FA0F00`); drawing never leaves `0x01BE08E0`.
* `0x00EAE060(src, colour, x, y, w, h, mode, …, blend)` draws `src`'s texture through
  mode 0 `Filter01`, 1 `Filter02`, 2 `Filter03`, 3 `Filter05`, 4 `Filter06`, 5 `Filter07`;
  blend 0 none, 1 (SRCALPHA, INVSRCALPHA), 2 (SRCALPHA, ONE). `0x00EAE450` = `Filter05`
  from the frame.
* Order: target `0x01BE08E0`; c186 = 1, c187 = (1, 1, 1, 1 − alpha), c185 = texel offsets
  (`0x016D45EC..`: 0.0015625 / 0.0028409 = ½ texel of 320×176, …); `Filter05` of the frame
  with g_MatrialColor = (work `+0x3C` × 2·hdr, `+0x74`, `+0x78` × 2·hdr, `+0x7C`); then
  `0x00EB0A90` ×4: (no source) copy → P, `Filter02` P, copy, `Filter01` P, copy; (P → 80×48
  Q, mode 0) `Filter05` of P with c186 = 1 / (glareColor × alpha) ≤ 10, then the blur pair
  into Q; (P → 48×32 R, mode 1) `Filter05` only; (P → R, mode 2) `Filter05` added, then the
  blur pair into R. Composite (`Filter08`, g_plusAlpha c185): P × (1, 1, 1, 0.4) opaque,
  then Q and R added with (0.4, 0.4, 0.4, 1). Sets `DAT_018D1F70` = 1.
* The final pass (`0x00A20B10` → `0x00EB84F0`) is then **`FilterShaderGatherNoise`**
  (`0x01EDCEA8`; `FilterShaderGather` `0x01EDCE10` when Raiden's vtable +0x32C holds), not
  `filter00`: s0 the frame, s1 the glare `0x01BE08E0`, s2 the tone LUT, s3 a noise
  texture; c184 g_MulColor = work `+0x30` rgb, c185 g_AddColor = (`+0x50` rgb, 1 / `+0x5C`),
  c186 g_Saido = (`+0x60..`, `+0x70`), c187 g_BloomColor = (`DAT_018D5DF4` ×3, 1) (`0x00EB1010`),
  c188 g_Brightness = (1, 1, 1, 1) from `0x00A3AB10`, c189 g_NoiseOffset / c190
  g_NoiseColor (`0x00EB22A0`: the wobble `0x01B83D40..` and `0x01B83D50`).

**Pass order in the frame** (`0x00A3AEC0`):

* Slot 7: the scene passes.
* Slot 0x5E: `0x00A20AE0`.
* Slot 0x62: the final composite `0x00A3AB10`. It calls `0x00A20B10`, then `0x00EB84F0`, which draws `filter00` with the colour-shift wobble at `0x01B83D40..`.

**Glare chain in `0x00EBBFD0`, step by step:**

1. Inputs: Work `+0x40..+0x4C` (`glareColor` × alpha) and `+0x3C` / `+0x74`. The `kido` terms come from `0x018D5DF0` (`hdr_range` × 2).
2. Set up the `0x00FCE010` / `0x00FCE080` blocks (not traced).
3. Draw the frame into the 320×176 target `0x01BE0930 + 0x50·k` with `0x00EAE060` (Filter01 / 02 / 03 / 05 / 06 / 07 by mode, blend none / alpha / add).
4. Extract the bright parts: c185 = `glareColor` × alpha, clamped below to 0.1 (`0x00EB0A90`).
5. Blur: 80×48 (`0x01BE0A20`), then twice at 48×32 (`0x01BE0A70`). Each blur's c185 comes from the table at `0x016D45EC..`.
6. Composite: up to four full-screen `0x01EDCB50` draws with the alphas at `0x01EDDA1C..0x01EDDA58`.
7. Then the `FilterScrShot` / `FilterScrShot4` / `FilterScrShot2` draws (`0x00FCDF50` / `0x00FCE0E0` / `0x00FCDFC0` set their constants). These are the screenshot filter, **not** exposure.

**Auto exposure** (ported, `render::exposure`, `render::filter::luma_pass`): `0x00A2F510` draws `Filter03` (64-tap average of the
frame centre) into one texel and copies it into a ring of four 8 × 8 textures; `0x00EAE710` reads the previous one,
luma × (1 / hdr_range) (`DAT_018D5DF4` = filter manager `0x018D19C0 + 0x4434`), and adapts `+0x4438` (`DAT_018D5DF8`);
`0x00EB50C0` builds the tone curve (`0x00EB4790`) and the `g_Saido` term from it.
