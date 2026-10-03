# Original D3D9 shaders (`GameData/shader*.dat`)

Loose DAT containers next to the CPKs (not inside them). List with
`cargo run -p mgrr-tool -- dat GameData/shader.dat` (the `dat` command falls back to
loose files under the install root, read-only).

| File | Members | Contents |
|---|---|---|
| `shader.dat` | 1,317 (1,009 `.pso`, 308 `.vso`; 1,268 distinct names, 49 names stored twice) | model, gbuffer, shadow, velocity/blur, filter and post-process shaders |
| `shader2.dat` | 84 | UI shaders (`uibaseshader`, `uigaussshader`, ...) |
| `shadereff.dat` | 434 | effect/particle shaders (`espshader*`) |

Members are raw D3D9 shader bytecode: `.pso` = pixel shader, `.vso` = vertex shader.
The one checked by hand starts with version token `0xFFFF0300` (ps_3_0), followed by
a `CTAB` comment block (constant table) and the "Microsoft (R) HLSL Shader Compiler
9.29.952.3111" creator string. Constant names below come from parsing that table
(names and register numbers only; no disassembly is stored in the repo).

## Name groups in shader.dat

| Prefix | Count | Notes |
|---|---|---|
| `modelshader<fam><nn>_<flags>.pso` | 514 | forward model pixel shaders, one per material shader name |
| `modelshader<fam><nn>ev_<flags>.pso` | 150 | `ev` variants (likely event/cutscene lighting) |
| `vs_*.vso` | 151 | model vertex shaders, named by vertex features (e.g. `vs_vst1w`, `vs_vasc2wd`) |
| `gbuffer*.pso/.vso` | 193 | G-buffer / accumulation passes (`gbuffer_<flags>`, `gbufferacc_*`, `gbufferskin`, ...) |
| `modelshader{shadow,zmap,velocity,silhouette,outline,blur}*` | ~70 | shadow maps, depth, motion blur, outlines |
| `filter*`, `hexagonalblur*`, `filtershaderkuwahara*` | ~40 | post-processing |

## Material shader name → pixel shader

A WMB4 material's `shader_name` (11 chars, e.g. `ois00_xbxeX`) maps to
`modelshader` + family + variant + `_` + flags, lower-cased, with the **second flag
letter replaced by `x`**:

```
ois00_xbxeX  -> modelshaderois00_xxxex.pso
skn21_xbXxX  -> modelshaderskn21_xxxxx.pso
har00_sbXtX  -> modelshaderhar00_sxxtx.pso
eye00_sbXxv  -> modelshadereye00_sxxxv.pso
max04_sxxdX  -> gbuffer_sxxdx.pso            (max* only; guess)
```

The second letter (`b`) never appears in pixel shader names; the `gbuffer_*.vso`
names do carry it (`gbuffer_xbxxx.vso`), so it selects the vertex shader (tangent
output for normal mapping). Verified over the install: **318 distinct shader names in
1,241 WMB4 files, all 318 resolve** to a member of `shader.dat`
(`cargo test -p mgrr-render --test shader_survey -- --ignored --nocapture`).
Implemented in `mgrr_render::material::ShaderName::d3d9_pixel_shader`.

## Flag letters (from diffing constant tables of sibling variants)

| Position | Letter | Effect on the pixel shader |
|---|---|---|
| 0 | `x` | has `normalmap_sampler` (s3 in `ois`, s2 in `skn`) and `tile` |
| 0 | `s` | **no** normal map sampler, no `tile` |
| 0 | `w` | rare (12 names); not diffed yet |
| 1 | `b`/`x` | vertex-shader only (see above) |
| 2 | `c` | `cubemap_sampler` (s2) + `CubeParam` + `viewInverseMatrix` (cube reflection) |
| 2 | `m` | `tripleMask_sampler` (s1) |
| 2 | `w` | cube map + triple mask |
| 2 | `f`, `v` | rare; not diffed yet |
| 3 | `e` | adds `specularParam` (specular on) |
| 3 | `t` | `specularParam` + `Spec_Pow_sampler` (specular-power map); **not** alpha test |
| 3 | `s` | (`its`) `Color_2_sampler` |
| 3 | `d`, `o`, `u`, `v`, `f` | rare; not diffed yet |
| 4 | `v`, `b` | unknown |

Family differences seen in the tables: `skn` adds `hll_rate` (half-Lambert rate),
`Incidence_param`, `tripleMask_sampler`; `har` adds `aniso_diff_rate`, `aniso_shine`,
`specularmap_sampler`, `Spec_Pow_sampler`; `eye` adds `eyeLightDir`, cube map;
`css` adds `sectionParam` (cut cross-sections); `cnm` has no light constants at all
(unlit); `ois02` uses `ShadowCast_Tex_sampler` (s10) instead of `Shadow_Tex_sampler`
(s11); `siv`/`sis` drop point and muzzle lights.

## Constant registers shared by the model pixel shaders

| Register | Name | Source |
|---|---|---|
| c12..c14 | `viewInverseMatrix` | engine (cube-map variants) |
| c40 | `ambient_rate` | **material parameters[0..4]** |
| c41 | `specularParam` | material parameters[4..8] (x intensity, z exponent — inferred from values) |
| c42 | `CubeParam` / family-specific | material parameters[8..12] |
| c43.. | `tile`, `hll_rate`, ... | following material parameters (`tile` = UV tiling, pl0100: 1,1) |
| c61 | `light_Color` | engine |
| c62 | `lightpos` | engine |
| c63/c64 | `point_light1` / `point_lightpos1` | engine |
| c67 | `fog` | engine |
| c69/c70 | `muzzle_light` / `muzzle_lightpos` | engine (gun flashes) |
| c71 | `ambient_rate_rate` | engine |
| c76 | `g_All_Offset` | engine |
| c77 | `prefogcolor_enhance` | engine |
| c180 | `g_ShadowUse` | engine |
| c182 | `g_ShadowFarInvPs` | engine (`ois02`) |
| c194 | `g_TargetUvParam` | engine |
| s0 | `Color_1_sampler` | WMB texture slot 0 (albedo) |
| s11 | `Shadow_Tex_sampler` | engine shadow map |

The material parameter block is therefore the pixel-shader constant block starting at
**c40**, in float4 order (pl0100 material 0: c40 = (0.5, 0.5, 0.5, -1),
c41 = (0.6, 0, 50, 1), c42 = 0, c43 = (1, 1, -1, -1)).

WMB texture slots are *not* sampler registers (WMB slot 2 = normal map is s3 in
`ois`, s2 in `skn`); the engine maps slot semantics to registers per shader.
Known slot semantics: 0 albedo, 2 normal map, 7 triple mask (`skn21`'s slot 7 is the
red mask texture). Slots 4 and 9 always reference shared textures (flags 0x63) —
likely the environment cube map and an engine lookup texture.

## Open questions

* Where alpha testing / blending is decided (a D3D9 render state, not in the shader;
  maybe material +0x10, texture flags, or object BXM parameters).
* Meaning of flag letters marked "not diffed", and of the `ev` variants.
* Which `vs_*.vso` each material uses (letters look like feature codes: `s` skinned?,
  `t` tangent, `c` colour, `1`/`2` UV count, `w`, `d`, `p`, `o`).
* Function in the exe that loads `shader.dat` and builds the name (search the string
  `modelshader` in Ghidra).
