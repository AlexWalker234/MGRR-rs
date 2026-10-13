# The game's shaders on Bevy (subsystem 10)

MGR:R draws everything with compiled Direct3D 9 shaders shipped in the install
(`GameData/shader.dat`, `shader2.dat`, `shadereff.dat`: DATs of `vs_3_0` `.vso` and
`ps_3_0` `.pso` bytecode). The rewrite translates them to WGSL **at load time, from the
user's install**; no translated source is stored in the repository (set
`MGRR_DUMP_WGSL=1` to write the generated modules to `re/tmp/wgsl/` for debugging).

```text
shader*.dat ──mgrr-d3d9──► Shader (tokens, CTAB) ──wgsl::translate──► WESL module
shadersetting.bxm: material shader name → (vso, pso)           │  (vertex + fragment)
WMB material: parameters → c40.., texture slots → samplers      ▼
GAD Work 0: lights, ambient, fog → constants      D3dMaterial (c0..c255, s0..s15, cubes)
Bevy view / mesh / skin bindings → matrices, bone palette (GPU side, per draw)
```

Reverse-engineering notes (register map, engine functions, data files):
`docs/re/shaders.md`.

## `mgrr-d3d9` (pure Rust, no I/O)

| Module | What |
|---|---|
| `bytecode` | token stream parser: version token, comments, every SM2/SM3 opcode the install uses (and the rest of the SM3 set), `dcl` semantics / sampler types, `def`/`defi`/`defb`, relative addressing (`a0`, `aL`), predicates, swizzles, write masks, source modifiers (neg, abs, bias, bx2, comp, x2, dz/dw, not), result modifiers (`_sat`, `_pp`, `_centroid`), controls (comparison of `ifc`/`breakc`/`setp`, `texldp`/`texldb`). Uses the SM2+ length field as a cross-check. |
| `ctab` | the `CTAB` comment: constant names, register set/index/count, class, type, default values |
| `disasm` | `fxc /dumpbin`-style text (`mgrr-tool shader <name>`) |
| `wgsl` | the translator (below), `translate_standalone` for validation |

Coverage: **1,835 / 1,835** members of the three DATs parse and translate to WGSL that
naga validates (`cargo test -p mgrr-d3d9 --test translate -- --ignored --nocapture`;
`--test survey` prints the opcode / register / declaration histogram). Opcodes in the
install: arithmetic (add mul mad dp3 dp4 dp2add rcp rsq exp log pow frc min max slt sge
abs nrm sincos lrp cmp mov mova), texld / texldp / texldl / texkill, dsx / dsy, rep /
ifc / else / breakc, defi; relative addressing only through `a0` in vertex shaders
(bone palettes); `vPos` in 3 pixel shaders; vertex texture fetch in 6 vertex shaders.

### Translation

A vertex + pixel shader pair becomes one module with `@vertex fn vertex` and
`@fragment fn fragment` sharing a `Varyings` struct. D3D9 links the stages by semantic,
so each semantic gets a fixed location: `texcoord n` → `n`, `color n` → `10 + n`,
`fog` → 12, others from 13 (at most 16). The struct is the union of the vertex shader's
outputs and the pixel shader's inputs; outputs the vertex shader never writes are 0.

Every register is a `vec4<f32>` local (`r#`, `o#`, `oC#`), `a0` a `vec4<i32>`. Each
instruction is one statement: the operation is evaluated as a vec4 expression and the
write mask assigns components (`{ let t = …; r0.x = t.x; r0.z = t.z; }`); `_sat` wraps
the expression in `saturate`. `def` constants become module `const`s and win over the
application's registers, including for relative reads.

Host interface (`StageBindings`): the uniform array expression for `c0..c255`,
per-register **overrides** (WGSL expressions for values the engine provides — the game
crate reads matrices from Bevy's view and mesh bindings here), relative-addressing
**ranges** answered by host functions (the bone palette), sampler bindings, and
prologue statements. `PairOptions` adds the vertex attribute locations per
`dcl_<usage><index>`, the instance index, colour targets, the half-pixel offset, an
optional alpha test and a colour transform on `oC0`.

### D3D9 semantics reproduced

| D3D9 | WGSL |
|---|---|
| `rcp`, `rsq` of 0 = +∞ | FLT_MAX (so `0 · rcp(0) = 0` as D3D9 drivers give; `d3d_rcp` / `d3d_rsq`) |
| `rsq`, `log`, `pow` use `|x|`; `log(0)` = −∞ | `d3d_rsq`, `d3d_log` (−FLT_MAX), `d3d_pow` (`pow(0, y)` = 0, `pow(0, 0)` = 1) |
| `nrm` scales all 4 components by `rsq(dot3)` | `d3d_nrm` |
| `sincos` writes (cos, sin) to x / y | `vec4(cos, sin, 0, 0)` under the mask |
| `cmp` = `src0 >= 0 ? src1 : src2`, `cnd` `> 0.5` | `select` |
| `lrp` = `src0·(src1−src2)+src2`, `dp2add`, `lit`, `dst`, `crs`, `sgn`, `m4x4`/`m4x3`/`m3x4`/`m3x3`/`m3x2` | spelled out per the reference rasterizer |
| `mova` rounds half away from zero | `floor(|x| + 0.5) · sign(x)` |
| relative constant reads outside `c0..c255` read 0 | per-stage `*_crel(i)` accessor |
| `texkill` discards if any component < 0 | `if (any(v < 0)) { discard; }` |
| `texldp` / `texldb` / `texldl` / `texldd` | divide by w / `textureSampleBias(w)` / `textureSampleLevel(w)` / `textureSampleGrad` |
| sampler source swizzle | swizzle of the sample |
| `vPos` = pixel's integer coordinate (D3D9 centres are on integers) | `position.xy − 0.5` |
| `vFace` = ±1 | `select(-1, 1, front_facing)` |
| pixel centres on integers (whole image shifted ½ pixel) | `half_pixel`: output position += (1/w, −1/h)·w |
| clip-space z 0..1, y up | identical in wgpu |
| alpha test (`D3DRS_ALPHATESTENABLE`, ref, func) | optional epilogue `if (!(oC0.a <op> ref)) { discard; }` |
| `_pp`, `_centroid` | full precision; `@interpolate(perspective, centroid)` |

## Integration in `mgrr-game` (`render/d3d.rs`)

* `D3dShaders` (resource, loaded at boot unless `--standin-shaders`): every member of the
  three DATs by lower-case name (names stored twice keep their first copy), and
  `shadersetting.bxm` resolved to (vso, pso) per material shader name (757 entries).
* `for_material(shader_name)` translates a pair once and registers it as a runtime WESL
  shader (`embedded://mgrr_runtime/<vso>__<pso>.wesl`). The prelude imports Bevy's
  `mesh_view_bindings::view`, `mesh_bindings::mesh`, `mesh_functions`, `skinning` and
  declares the material bindings.
* **GPU-side constants** (overrides by CTAB name, per draw / per frame):
  `g_View`/`view`, `g_Proj`/`proj`, `g_ViewProjection`…, `g_ViewInverseMatrix`/
  `viewInverseMatrix`, `g_WorldMatrix`, `g_WorldView`, `g_WorldViewProj` as rows of
  Bevy's matrices (`mgrr_row(m, r)` = register `c<base+r>`: the engine uploads
  transposed row-vector matrices, `0x00F9E7B0`), `lightpos` / `g_eyeLightDir` = the
  key light direction (world, reserved register c240) rotated into view space,
  `g_WorldArray` (relative) = Bevy joint matrices.
* **CPU-side constants** (`fill_constants`): CTAB defaults, WMB material parameters
  from c40, then the stage lighting by name (`light_Color`, `ambient_rate_rate`, `fog`,
  `fogParam`, enhance colours, shadow switches, point / muzzle lights off).
* **Vertex input**: the game's vertex declarations (`0x00F905E0..0x00F908E0`):
  position FLOAT3 → location 0, normal FLOAT3 (own stream) → 1, texcoord0/1 FLOAT16_2 →
  2/3, tangent UBYTE4N → 4 (`D3D_Tangent`, the raw WMB bytes), colour UBYTE4N → 5
  (`D3D_Color`, file byte order), blend indices UBYTE4 → 6 (Bevy `JOINT_INDEX` when
  skinned, else `D3D_BlendIndices`), blend weights UBYTE4N → 7 (raw, not
  renormalised). `D3dMaterial::vertex_inputs` (a location bit mask in the pipeline
  key) makes `specialize` build the vertex layout.
* **Samplers** by name → WMB texture slot (`slot_for_sampler`, from correlating sampler
  names with material slot lists install-wide): Color_1 0, Color_2 1, normalmap 2,
  cubemap 4, A_Occ (the baked light map) and tripleMask 7, specularmap / incidence 8,
  Spec_Pow (LUT) 9. Textures not in the object's WTA come from `core.dtt`'s
  `pre_texture.wtb` (env cubes, LUTs, white defaults; slot 1's shared texture is a
  UV-checker placeholder, never sampled). Cube samplers bind to `D3dMaterial::c0/c1`.
  `Shadow_Tex_sampler` gets the screen-space shadow mask on stages, white elsewhere.
* **Shadow passes** (`render/shadow.rs`, `docs/re/shadows.md`): the same
  translator builds the `ModelShaderShadowCaster*` (D3D depth, cascade matrices
  from the view) and `ModelShaderZMap*` twins of each material (`Pass::Caster`,
  `Pass::ZMap`, chosen by `ShaderSign.dat` as `0x00A085E0` does) and the
  `ModelShaderNewShadowReceiver` pair for the full-screen receiver pass.
* **Effect models** (`render/fx_models.rs`): `Vfx*` settings in place of the
  effect model's materials (colour c40, jack constants c41..).
* **Gamma space**: the game samples textures raw and writes without sRGB conversion
  (`D3DRS_SRGBWRITEENABLE` 0, `0x00F9D720`; `D3DSAMP_SRGBTEXTURE` = bit 31 of the
  per-texture sampler word, `0x00F9C750`). Translated materials bind UNORM textures and
  the fragment stage ends with `mgrr_gamma_out` (sRGB→linear), so the bytes in Bevy's
  `Rgba8UnormSrgb` target are the game's gamma values.
* **Render state** (DEVIATION: `ShaderSign.dat` is read for the light / shadow
  switches, `mgrr_formats::shadersign`, but its blend / alpha-test bits are not
  traced): pixel shaders with
  `texkill` → alpha-to-coverage cutout, double-sided; `gla` → alpha blend; else opaque,
  back-face culled.
* **Post pass** (`render/filter.rs`): `filter00.pso` translated at boot, driven by the
  GAD `<Filter>`: tone curve LUT (s1), saturation `g_Saido`, colour `g_MatrialColor`,
  `g_AddColor` gradient; the frame is copied to an `Rgba8Unorm` texture (bytes kept),
  filtered into a canvas and copied back (8-bit gamma maths as on the game's back
  buffer). `--no-filter` turns it off.

* **Glare** (`render/glare.rs`, `0x00EBDF20`): `filter05` bright pass of the frame
  into a 320×176 target, `filter02` / `filter01` blurs into 320×176, 80×48 and 48×32,
  `filter08` composite, all translated from the install; the result is added to the
  filtered frame × 1 / hdr_range (the `FilterShaderGather` term; DEVIATION: a pass of
  ours after `filter00`, see the module). `--no-glare` turns it off;
  `MGRR_GLARE_DEBUG=1` shows the glare target, `=2` the frame's alpha. The bright pass
  reads the frame's alpha as the glare mask, so opaque materials now get the exe's
  enhance w = 0 (`0x00FB0190`, `d3d::opaque_enhance_alpha`; cutouts keep 1).

`--standin-shaders` keeps the previous approximation WESL (`render/shaders/*.wesl`) for
A/B comparisons; `MGRR_MATERIALS=1` logs each material's pair, slots and state.

## Not reproduced yet (see CLAUDE.md §9)

* Shadow blur, the spot / point shadow path, `ShadowCast_Tex_sampler` (white).
* Auto exposure is ported (`render/exposure.rs`, `render/filter.rs` `luma_pass`):
  `filter03.pso` translated, the texel read back asynchronously (one or two frames
  late; the exe reads the previous frame's) and adaptation once per rendered frame
  with a new texel (the exe: per 60 Hz frame); the source sampler is point-filtered
  (*inferred*). The tone curve is the exe's (`mgrr_stage::tone`, `0x00EB4790`),
  rebuilt per frame from the Work and the adapted luminance; a cutscene filter fading
  in (two curves blended by `cutscene::blend_filter`) keeps its blended LUT.
* DOF: the GAD `<Dof>` keyframe block, its blend and keyframe choice are ported
  (`render/dof.rs`, `0x00EB0240`, `0x00EB0300`, `0x00EAB260..0x00EAB5E0`, `0x00EB0210`).
  The draw (`0x00EBA2B0`, `HexagonalBlur1/2/3`) and its CoC variant `0x00EBB5E0` are
  documented (`docs/re/shaders.md`) but **nothing in the PC exe calls them** (no xref,
  vtable or pointer), so the retail game shows no DOF; not ported on purpose.
* The filter Work lerp is the exe's (`FilterParams::lerp`, `0x00EAC200`: points rounded
  to bytes, then the curve).
* SSAO/HDAO, light
  volumes, the G-buffer / deferred paths (`gbuffer*`, `DeferredDirLight`), velocity /
  motion blur, outlines.
* The sea (effect water shaders in `shadereff.dat`) and effects (`espshader*`)
  still use their own WGSL passes. The UI pass draws with the translated
  `uibaseshader` / `uicustomobjshader` / `uicustomobjlightshader` pixel shaders
  and a WGSL vertex stage of ours (`mgrr-game/src/ui/render.rs`, `docs/game.md`).
* Point lights (GAD `m_RoomLightWork`), muzzle flashes, hemisphere colours (zero by
  default in the engine: `0x00FC85F0`), per-category scales assumed
  (player 0, stage 3, effects 4), fog parameter choice per object (0 = general,
  2 = common room's sky / far scenery — inferred).
