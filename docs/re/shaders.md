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
| PS | c77 | `prefogcolor_enhance` | (1, 1, 1, 1); per-mesh colour × multiplier where a mesh is tinted (`render::mesh_colour`, `0x00A09090` → `0x00FB0190`) |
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
* `kido` exposure, the screen-space shadow
  pipeline (`ModelShaderShadowCaster*`, `ModelShaderNewShadowReceiver*`).
* `wtr` shaders: depth-faded water fog (`g_WtrFogColor`, `g_Z_sampler`); the visible
  sea surface comes from the effect water shaders.

## Post chain (2026-10-12: glare ported, DOF draw found unreachable)

**Pass order in the frame** (`0x00A3AEC0`): slot 7 the scene passes (`0x00A3A960`,
`0x00A2E730` per-frame constants, the luminance pass `0x00A2F510`, `0x00A205B0`);
slot 0x5E `0x00A20AE0`; slot 0x62 the final composite `0x00A3AB10` → `0x00A20B10` →
`0x00EB84F0`. The final pass is **`FilterShaderGather(Noise)`**, not `filter00` (ported
2026-10-13, `render::filter`; see "Final pass" below).

`0x00A2E730` (per frame) also sets c194 `g_TargetUvParam` = (0.5 / w, 0.5 / h, 0, 0) of
the scene colour target and c193 = (near, far − near, 1 / proj[0][0], 1 / proj[1][1])
for both stages.

### Final pass `0x00A20B10` → `0x00EB84F0` (ported: `render::filter`)

Objects: `0x01EDCE10` = `cFilterShaderGather` (static ctor `0x015F1BF0`), `0x01EDCEA8` =
`cFilterShaderGatherNoise` (`0x015F1F10` → `0x00EC22A0`); set up in `Graphic::Startup`
`0x00A30E20` from `shader2.dat` by `0x00EB6C40` (handles `+0x28` g_WorldViewProjMatrix,
`+0x34` g_Brightness, `+0x58` g_MulColor, `+0x64` g_AddColor, `+0x70` g_Saido, `+0x7C`
g_BloomColor, `+0x40` / `+0x4C` g_Sampler[0..1] (filter 2, 3 with anisotropy; clamp),
`+0x88` ColorTableTexture[0] (word `0x1333101`: point, clamp)) and `0x00EB6E20` (`+0x94`
NoiseTexture, filter 2 / 3, wrap).

`0x00A3AB10` (slot 0x62): colour (1, 1, 1, 1) × the brightness option (`0x009C5300`:
`DAT_01B6EFC0` × 0.2, default 5 from `0x009C7A20` → 1); with `DAT_01B83D18` the pass
gets 1 and the brightness goes into a later copy (`0x00EB76A0`). `0x00A20B10(frame
target, colour)`:
* without `DAT_018D1F70` (written 1 only by the glare `0x00EBDF20`, reset by
  `0x00A2F610`): a plain copy (`0x00EB76A0`), no grading;
* else: unless `DAT_01BEA080 & 0x100000`, the noise offset `0x01BE6710` = (np.x, np.y,
  z + np.z · sin t, w + np.w · sin t), z and w wrapped into −1..1 by steps of 1, with np =
  `m_noiseParam` (`0x01B83D40`) and t = `DAT_01F6C938` (`0x00A28830`: the event time in
  event mode 3, else `DAT_01F6C8E0` = `DAT_01BE85F0`, which `0x00A4B610` adds a speed
  handle's value (`0x01BE9454`, `0x00E049B0`) to each frame); `0x00EB22A0` writes c189 =
  that offset, c190 = `m_noiseCol` (`0x01B83D50`); `0x00EB2340` binds entry 12 of the
  `pre_texture` pack (`0x01EDD5D0`, `0x00EAF700`; none below 12 entries); the object is
  the noise one unless the player (`0x01BEA100` `vtable +0x28(−1)`, `0x00A7C8A0`) is in
  Blade Mode (`vtable +0x32C`), then the plain one.
* `0x00EB84F0(object, frame, G 0x01BE08E0, colour)`: (with `DAT_01EDAB78`) c188 =
  colour, the full-screen matrix (`0x00EADF00`), s0 = the frame, s1 = G, `0x00EB1010` on
  the filter block when `DAT_018D1A20` (c184 = (+0x30.rgb, 2 · hdr · +0x3C), c186 = (+0x60,
  +0x64, +0x68, +0x70), c185 = (+0x50.rgb, 1 / +0x5C), s2 = the LUT `0x01BE0680 + 0x4C ·
  block[+0x20]`, c187 = (1/hdr ×3, 1)), one quad.

Shader maths (both): LUT per channel, saturation by c186, × c184 + c185 · sat(1 − v ·
c185.w), alpha 0, + G · c187, × c188. Noise: × (1 + c190.w · (noise(uv · c189.xy +
c189.zw) · c190 − 1)). `m_noiseParam` / `m_noiseCol` are `<Light>` properties (`0x00A2B640`,
offsets `+0x10` / `+0x20` of the light block; `0x00A36590` copies a whole Work's block
to `0x01B83D30`). R-00 Works: (7, 9.3, 7, 10) / (1, 1, 1, 0.14); Works 40 / 100: strength
0. The noise texture is `pre_texture.wtb` entry 12 (`125dfc87`, 128 × 128 R8G8B8, red /
yellow / black streaks).

Port: `filter_pass` draws it after the glare pass (which copies the frame itself);
`FilterFrame::plain` from `PlayerStatus::blade`, `noise` from `lights::step_noise`
(game frames, world rate). *Inferred*: the Work the light block copies during a blend
(the target from blend value 1), the speed handle's group (the world rate). Not ported:
the pause bit, the `DAT_01B83D18` brightness-in-a-later-copy route (same result), the
no-glare plain copy (the port's filter-off path draws nothing).

### Glare `0x00EBDF20` (`cFilter::vftable[1]`; ported: `render::glare`)

`this` = the filter block `*(cFilter + 0x60)` that `0x00EB50C0` fills from the Work at
`cFilter + 0x25C0` (Work layout: `+0x10` pointNum, `+0x30` saido, `+0x40` color, `+0x50`
bgColor, `+0x60` glareColor, `+0x70` addColor, `+0x8A0` hdr_range, `+0x8A4..` kido_base,
kido_range, kido_min, kido_max, saido_range, kido_spd, `+0x8BC` glareRange, `+0x8C0`
glareRangeAlphaMul, `+0x8C4` / `+0x8C8` not in the GAD, defaults 0 / 1 from `0x00A2A8A0`).
Block: `+0x30` colour.rgb / hdr, `+0x3C` colour.w, `+0x40` glareColor, `+0x50`
addColor-based, `+0x60` saido + exposure term, `+0x70..+0x7C` = Work `+0x8BC..+0x8C8`.
`cFilter + 0x4430` = hdr_range, `+0x4434` = 1 / hdr_range.

Targets (`0x00A21920`): G `0x01BE08E0` 320×176, P `0x01BE0930` 320×176 (`+ 0x50 ·
DAT_018D5E58`; that index is 0 and never written), Q `0x01BE0A20` 80×48, R `0x01BE0A70`
48×32. `0x00EAE060(src, colour, x, y, w, h, mode, g_pow ×4, blend)`: modes 0 Filter01,
1 Filter02, 2 Filter03, 3 Filter05, 4 Filter06, 5 Filter07; blend 0 none, 1 (SRCALPHA,
INVSRCALPHA), 2 (SRCALPHA, ONE). It draws into the region (x, y, w, h) of the current
target (G). `0x00FA17A0(dst, 0, 0, w, h)` copies that region of G into `dst`.

1. Target G. c186 = 1, c187 = (1, 1, 1, 1 − glareColor.a) (unused by Filter05), c185 =
   (0.0015625, 0.0028409, 0.0015625, 0.0015625). `0x00EAE450`: Filter05 of the frame
   into all of G with c184 = (colour.w · 2h, glareRangeAlphaMul, Work`+0x8C4` · 2h,
   Work`+0x8C8`), h = hdr_range.
2. `DAT_01EDDAC4` ≠ 0 would first add the previous P at (1, 1, 1, 0.9): it is 0 and only
   read.
3. `0x00EB0A90(this, src, dst, w, h, mode)` four times: (none → P, 320×176), (P → Q,
   80×48, mode 0, c185 = (0.00625, 0.0104167, 0.0015625, −0.0028409)), (P → R, 48×32,
   mode 1, c185 = (…, 0, 0.0028409)), (P → R, mode 2, c185 = (…, 0.0015625, 0)). With a
   source: Filter05 of it with colour (0, 1, 0, 1) (`0x01EDD5F4`), blend none (modes 0 / 1)
   or add (mode 2); mode 1 returns there. Then: copy → dst, Filter02(dst) with colour
   (1, 1, 1, 2) (`0x01EDD604`), copy, Filter01(dst) with c185 = glareColor.rgb · a (each
   below 0.1 → 0.1), c186 = (1, 1, 1, 0), copy.
4. Composite into G with Filter08 (`0x01EDCB50`, c185.w = output alpha): P × (1, 1, 1),
   alpha 0.4, blend none; Q and R × (0.4, 0.4, 0.4), alpha 1, added (SRCALPHA, ONE).
5. Back buffer target, `DAT_018D1F70` = 1; with `DAT_018D1F74` and the event graphic mode
   (3) two more draws (`0x00EB9070`, `0x00EB8190`; not traced).

`0x00EBBFD0` (the `FilterScrShot*` sibling) has no caller and no vtable.

### DOF draw `0x00EBA2B0` (documented; **not reached** in the PC exe)

No call, jump, vtable entry or pointer anywhere in the image references `0x00EBA2B0`
(byte search, xrefs, instruction text; the catalogue lists no owning vtable); the same
holds for its CoC variant `0x00EBB5E0`. They are the only readers of the DOF result
(`0x01EDC66C..` = `DofState::out`, filter manager `0x01EDC410 + 0x25C`), so the GAD
`<Dof>` blocks have no visible effect on PC. What the code would do:

* Shaders: `HexagonalBlur1/2/3.pso` with `ModelShaderBlur.vso` (objects `0x01F8C568`,
  `0x01F8C5D0`, `0x01F8C620`, init `0x00FBFB50` / `0x00FBFD10` / `0x00FBFE40`),
  `ModelShaderBlurPass5` (`0x01F8BDB8`, `0x00FBEC80`) for the CoC.
* Source `+0x280` of the target set `DAT_01B83C24` = a copy of the scene, or with the
  event time > 2 and `DAT_01B83D3C & 0x400` a 50 % blend with the previous frame.
* CoC: BlurPass5 of the depth (`DAT_01B83C2C`) with c184 = (out[3], out[2], out[0],
  out[1]) into `DAT_01B83BC4`; with `DAT_018D5F08` (1 in the image) the CoC is blurred by
  Filter06 / Filter07 (c185 / c186 = 1).
* Bokeh: c184 = out[4] (g_BokeRate); HexagonalBlur1 (s0 source, s1 CoC) → MRT (`+0x140`,
  `+0x190`); HexagonalBlur2 of `+0x140` → MRT (`+0x1E0`, `+0x230`); HexagonalBlur2 of
  `+0x190` → `+0x140`; HexagonalBlur3 (average of the three) onto the frame with
  (SRCALPHA, INVSRCALPHA) (alpha = 2 · CoC). Each blur: 32 taps along a direction
  (vertical, (−0.9, 0.436) ×2 mirrored) of `g_TargetUvParam` × CoC, taps with CoC 0
  skipped. With one target set, `+0x140` is the CoC target itself (read and written by
  HexagonalBlur1).

### Motion blur / velocity passes (documented 2026-10-13; **no visible output** on PC)

**Pass lists.** `0x00A475D0` (per frame) registers the always-on lists (`0x018A0940..`, 7
entries, e.g. `0x00A3AEC0`) and, when `0x01B83C38 + 0x70` (the 3D scene is drawn), the 16
lists at `0x018A0900..` (`0x00A3AF70`, `0x00A30940`, `0x00A3B010`, `0x00A44C60`, `0x00A30AB0`,
`0x00A472F0`, `0x00A21350`, `0x00A214E0`, **`0x00A30B00`**, `0x00A435A0`, `0x00A21550`,
`0x00A43610`, `0x00A21670`, `0x00A216B0`, `0x00A215E0`, `0x00A30BA0`). The slot `0x00A205B0`
in `0x00A3AEC0` is an empty function.

**Switches** (`0x00A30620`, from `0x00A307E0`): `+0x80` = `+0x70` && (`DAT_01BEA080 &
0x200000` clear || `DAT_01BEA084 & 0x40000000`); `+0x7C` = `DAT_01BEA084 & 0x40000000`.
`0x00A28830` (per frame) always sets `0x200000`, so both follow bit `0x40000000`: the
**Motion Blur option** `DAT_01B6EFB8` (0 = on, the default from `0x009C7A20`; `0x00996FD0` /
`0x009C5330` apply it: 0 → set, 1 → clear), forced off (1) when the device has no ps_3_0
(`0x00F989F0` / `0x00F99160` = `DAT_01F20698`, set by `0x00F9B2B0` from the caps'
PixelShaderVersion ≥ 3.0); `0x00A48940` sets it from the caps at start-up, `0x009A96F0`
clears it. **On a ps_3_0 PC with the default option the velocity list runs.**

**The velocity list `0x00A30B00`** (`+0x80`):
* slot 0x47 phase 0 `0x00A20440`: save the render state into `0x01B83CE8` and reset four states (`0x00F9D720` / `7A0` / `8F0` 0, `0x00F9D6E0` 3; their meaning not traced);
* slot 0x48 (`+0x7C` only) `0x00A2EB50`: c189 (`0xBD`) = last frame's matrix
  (`0x01BE7350`), which then takes this frame's (`DAT_01F6C7A4`, 16 floats); target
  `DAT_01B83C28 + 0xA0` (the third target of the `0x01BE1BA0` set) cleared to
  `0x00808000` (zero velocity = 0.5, 0.5) with depth 1. Objects then draw into it with the
  `ModelShaderVelocityMap*` pairs (`0x00A22620`: objects `0x01F8BE4C` Map, `0x01F8BE74` Scr,
  `0x01F8BE9C` Scr_I, `0x01F8BEC8` Nki, `0x01F8BF08` ScrNki, `0x01F8BF48` ScrNki_I; VS
  `g_OldViewProjection` c36, `g_BlurParam` c184; PS: oC0.xy = (old − new screen position) ·
  c184.xy + 0.5);
* slot 0x49 phase 0 `0x00A2EBE0`: target `DAT_01B83C28 + 0xA0` again;
* slot 0x49 phase 2 `0x00A2EC40`: `ModelShaderDirectionVelocityMap` (`0x01F8BF90`; s0 =
  that velocity map) into target 0 of the `DAT_01B83C24` set: velocity + `g_VecRate.xy`
  (c184, the vector `DAT_01F6C8F0..` when `DAT_01BE8E54` (the player, *inferred*), rotated by −yaw
  `DAT_01F6C930` and −pitch `DAT_01F6C92C`) plus a radial term (uv − 0.5) · c184.z masked
  between `g_maskStart` (c185) and `g_maskEnd` (c186). Then three quads: DownSampling
  (`0x01F68744`, 4 taps) of it into `+0xA0`; BlurPass2 (`0x01F6ACC4`, 8 taps along the
  velocity × 0.016) `+0xA0` → `+0xF0`; BlurPass2 `+0xF0` → `+0x50` (c184 / c185 = 0.5 texel,
  1.5 texels at ¼ size for the last);
* slot 0x4A phase 2 `0x00A2F0C0`: restore the state.

**Nothing visible reads the result.** The colour blur `ModelShaderBlur.pso` (object
`0x01F8BB78`, init `0x00FBDA70`; s13 velocity, s14 colour, 32 taps along (v − 0.5) ·
0.004..0.124, average) is never drawn: its only reference outside start-up / release is
`0x00A208E0` (list `0x00A44C60`), which binds `DAT_01B83C18`'s target to its sampler and
draws nothing. `0x00A2F820` (two DownSampling copies, `+0x50` → `+0xF0`) has no caller;
BlurPass3 / BlurPass4 (`0x01F8BD08` / `0x01F8BD48`) are only built. The other readers of the
`DAT_01B83C24` set are the unreachable DOF draw (`0x00EBA2B0`, `0x00EBB5E0`) and the effect
texture table: `0x009CE4A0` copies its target 0 into `DAT_01EDDB74 + 0x1C`, i.e. effect
texture id **0xFD** (`0x00F20660`: ids 0xFC..0x11F = `DAT_01EDDB74 + (id − 0xFC) · 0x1C`;
0xFC = depth `DAT_01B83C2C`, 0xFE = `DAT_01B83C10`, 0xFF = `DAT_01B83BCC[n]`). No record of
`core/coreeff.dat` or `sta/ra00.dat` uses texture 0xFC..0xFF (`mgrr-tool eff`), so in R-00
the velocity passes cost GPU time and change no pixel. **Not ported.** The radial blurs seen
in R-00 are effect objects (`EspShaderScreenBlur` / `EspShaderBlurMask`, `esp09`, ported in
`mgrr_fx::esp_screen`).

**Checked 2026-10-20 (batch 14)** against the `K:` dumps of `0x00A2EBE0`, `0x00A2EC40`,
`0x00A2F820`, `0x00A208E0`, `0x00A22620` (`0x00A20440` / `0x00A2F0C0` are not Ghidra
functions; their slots are read from `0x00A30B00`). Added to `render/motion_blur.rs`: the
direction quad is drawn (`0x00F9DFB0(5)`) only when `DAT_01BE5550 != 0` or bit `0x40000000`
(its constants are uploaded either way); before it and before the blur quads the states are
`0x00F9D8F0(0)`, colour blend (SRCALPHA, INVSRCALPHA, ADD), `0x00F9D760(0)`, `0x00F9DB30(0)`,
sampler states `DAT_01EDD1D8` / `DAT_01EDD200`, declaration `PTR_018DA4D8`; a target bind
falls back to the set `DAT_01BE1E70` (`0x00A28210`) when `DAT_01BEA084 & 0x100`, `0x00F99190()`
is 0 and the target is null; the last blur pass binds `+0x50` through `0x00A28210`. Still not
drawn on the GPU (output only reaches effect texture 0xFD, unused in R-00), so the rows stay
`partial`.

**Re-checked 2026-10-20 (batch 15):** no effect record in any pack of the install (TEX texture /
mask ids, `mgrr-tool est-survey ... all`) uses 0xFC or 0xFD, and the DOF draws still have no
reference: the PC game never shows the velocity / DOF passes (`docs/re/functions.md` "Batch 15 (fx)").

### UI prim draw states `0x00CCBA80` (2026-10-20)

Ported as `ui::ui_ctrl::prim_states` (the colour blend now drives `ui/render.rs`'s pipelines):
* mask mode `+0x78`: 1..5 use target `DAT_01B83BDC`, 6..10 `DAT_01BE0BB0` (bound when not the
  current one, and not when `+0x11C` = 3 or `+0x110` / `+0x114` = 1; `+0x11C` also picks the
  projection when it changed: `+0x118` set → `DAT_01DC2C40`, 2/3 → `DAT_01F6C7A8`, 1 →
  `DAT_01DC2B80`, else `DAT_01DC2C80`, through `0x00FA1ED0`); 1/6 clear it to `0xFFFFFF`,
  3/8 to `0xFFFFFFFF` (depth 1) and draw nothing; 5/10 pass the target's texture to the
  setup instead of the white texture `0x5864A24F`; 0xB = scissor `DAT_01DC2CF0..CFC`.
* masks 2/7: `0x00F9DA90(0)`, colour and alpha (SRCALPHA, INVSRCALPHA, ADD); masks 4/9: alpha
  (SRCALPHA, ONE, REVSUBTRACT). Otherwise by blend `+0x70`: 0 alpha, 1 (SRCALPHA, ONE, ADD),
  2 (SRCALPHA, ONE, REVSUBTRACT) (both with `0x00F9DB30(0)`), −1 (ONE, ZERO, ADD), 3..6 alpha
  plus the shader override (3 → 1, 4 → 2 unless mode 6/8, 5 → 3, 6 → 4); alpha (ONE, ZERO)
  with ADD when the target is `+0xD4`, else MAX. The port's canvas keeps destination alpha
  (DEVIATION), so only the colour blend reaches wgpu.
* shader sets by mode: `DAT_01DC2060`, `2100`, `22E0`, `21A0`, `2240`, `259C`, `266C`, `273C`,
  `27E8`, `2894`. Modes 1/3/4 bind the `DAT_01B83BD8` target's texture; which `.pso` each
  set holds (beyond 0 base, 5 grid, 7 light) is not traced.
* (Batch 15: the manager init `0x00D0D500` sets the screen colour to (1, 1, 1, 1), fade (1,1,1,1), override / tint (1,1,1,0); no other writer found, `ui_ctrl::SCREEN_COLOUR`.)
* The colour constant's screen colour `DAT_01DC2050..5C` is `+0x40` of the UI manager object
  at `0x01DC2010` (`+0x10` fade, `+0x20` override, `+0x30` tint): no instruction in the image
  writes those addresses directly (365 `MOV ECX, 0x1DC2010` sites; destructor `0x00D29160`
  via `0x015F0560`); the object-relative writer is not found, so the port uses the vertex
  colour (screen colour 1).

**SSAO / HDAO / outlines (for a later group).**
* SSAO: `FilterShaderSSAO` / `SSAO2` / `SSAOGradation` / `SSAOGauss` objects `0x01F8BBE8`,
  `0x01F8BC38`, `0x01F6A044`, `0x01F6A684` (+ `0x01F69A04`, `0x00FBDD00`) are built in
  `0x00A3B200` and never referenced again: **unreachable**. `m_ssaoBlurParam` is only parsed
  (`0x00A2B640`, `0x00A2C410`).
* HDAO: draw `0x00A205F0` (object `0x01F8BCC8`, init `0x00FBE2C0`; s0/s1 = `DAT_01B83C28 +
  0x50` and the depth `DAT_01B83C2C`), registered at slot 0x42 phase 2 by `0x00A21450` only
  when `DAT_01BE5550` ≠ 0 and `0x00FB18D0` passes. `DAT_01BE5550` has no writer in the image
  (BSS, 0): **unreachable**. (The `0x00A2EC40` direction quad is drawn when it or bit `0x40000000` is set.)
* `0x00A2F0D0` (list `0x00A435A0`; `DAT_01BEA084 & 0x80000`): copies `DAT_01B83C28` with
  `0x00EB76A0`, and only in phase `0x340` draws `0x01F8E6AC` (`0x00FD0D20` filter) with
  the depth: not R-00.
* Outlines: `EspShaderOutlineExtraction` / `...Mask` (objects `0x01B7AFC8` / `0x01B7B048`,
  init `0x009E65C0` / `0x009E66B0`), drawn by `0x009E0440` / `0x009E05A0`, which are only
  entries of the effect-shader table at `0x016E3478..` (`+8`, `+0x10`): effect-driven;
  which effect records select them was not traced.

### `0x00A28C40` (event lighting blend)

Called once from `0x00A45590` with `this` = `0x0189F6F0` (a `cObject`, read by
`0x00A3A4C0`, `0x00A42A80`, `0x00FC00F0`): copies the stage block (`0x00A28BD0`, 0x44
bytes) and lerps its 13 floats `+0x10..+0x40` toward the event block's by the graphic
rate; `+0x44` from the event, `+0x9C` = 0. It does **not** blend the filter Work (that is
`0x00EB5C50` / `0x00EB5760` → `0x00EAC200`); the glare inputs blend with the rest of the
filter in `cutscene::blend_filter`.

**Auto exposure** (ported, `render::exposure`, `render::filter::luma_pass`): `0x00A2F510` draws `Filter03` (64-tap average of the
frame centre) into one texel and copies it into a ring of four 8 × 8 textures; `0x00EAE710` reads the previous one,
luma × (1 / hdr_range) (`DAT_018D5DF4` = filter manager `0x018D19C0 + 0x4434`), and adapts `+0x4438` (`DAT_018D5DF8`);
`0x00EB50C0` builds the tone curve (`0x00EB4790`) and the `g_Saido` term from it.
