# Directional shadow maps (rendering R-00)

The shadow manager is at `0x0189F6F0`. It starts with a `cShadowParam` copy
of the Work's `<Shadow>` block (`0x00A28BD0`):

| Offset | Field |
|---|---|
| `+0x0C` | `m_resolutionMode` |
| `+0x10` | `m_shadowCamOffset` |
| `+0x14` | `m_splitPoint[4]` (`0x00A33CF0` doubles split 1 when it is below split 0) |
| `+0x24` | `m_margin[4]` |
| `+0x34` | `m_pixelOffset[4]` |
| `+0x44` | `m_nkiBase` |

The other fields:

| Offset | Field |
|---|---|
| `+0x60` | light eye |
| `+0x8C` | far (the largest depth over the cascade boxes) |
| `+0x98` | tracked near |
| `+0xF8..` | grown box sizes |
| `+0x120 + 0x40·k` | cascade view-projection |
| `+0xD80 + 0x40·k` | cascade view |

## Fit (`0x00A45A50`, `0x00A3C710`)

Directional mode applies when no spot / point light casts. The steps:

1. The light eye sits `m_shadowCamOffset` metres from the camera, along the
   shadow light (`m_ShadowDirIdx`). It looks at the camera (`0x00DE01A0`,
   right-handed, up +Y).
2. The camera frustum is cut at near, split 0, split 1 and split 2, ending at
   split 1 in play (two cascades are drawn) or split 3 during in-engine
   events (four).
3. Each cascade's light-space box holds the frustum slice corners. Its sides
   only grow while the camera's near plane holds; a change of more than 0.05
   resets them.
4. The box becomes a D3DX right-handed off-centre ortho (`0x00DDCBB0`) over
   z ∈ [0, depth].

Not ported: the texel snapping (flag `0x01B83D3C & 0x100` clear) and the
pool path (spot / point lights with a perspective projection).

## Passes (`0x00A43440`)

Per cascade k, in order:

1. **Caster** (`0x00A42BA0`, `0x00A3C4F0`).
   * Target: the 1024² map (`0x01BE1C90`; 1536² with config flag 0x40), cleared
     to colour 0 and depth 1.
   * Shaders: `ModelShaderShadowCaster{,Nki}.vso` (skinned) or
     `…Scr{,Nki}.vso`, with `ModelShaderShadowCasterScr{,Nki}.pso`. The material
     is chosen by `0x00A085E0` from its `ShaderSign.dat` record
     (`casts_shadow`, `nuki`).
   * Output: `1 − |z_light| / far`.
   * Registers: VS c28 / c32 = the cascade matrices, VS c184 = 1 / far. PS c184 =
     `+0xE84[k]` / far, or 1 when that is 0 (always 0 in directional mode).
2. **Z map**. The `ModelShaderZMap*` twins write the linear view depth
   `(d − near) / (far − near)` of the screen. The PS rebuilds d from `g_Proj`,
   which also holds for Bevy's reversed-Z infinite projection.
3. **Receiver** (`0x00A2FD70`, `0x00A3A4C0`, `0x00A33BB0`, `0x00A42ED0`): a
   full-screen `ModelShaderNewShadowReceiver` pass into the screen-size mask
   (`0x01BE1CE0`).
   * It rebuilds each pixel's world position from the Z map and tests it
     against cascade k with four taps `pixelOffset · 0.5 / W` apart.
   * It writes (zmap, zmap, lit, 1); lit = 1 − 0.25 per occluded tap.
   * States: stencil NOTEQUAL 1, pass INCR, so each pixel goes to the first
     cascade that covers it. Cascades after the first blend MIN into blue /
     alpha only.
   * Registers: c184 = (1 / far, 0, 1, 0); c185 = (0, margin[k] × (k = 0 ? 0.1 :
     0.25), pixelOffset[k], 0); c189 = (0.5 / W, W / 1536, W, W); c193 =
     `g_CameraParam`.

The colour pass reads `shadow = saturate(mask.z + g_ShadowUse)` at the pixel's
screen position. `g_TargetUvParam` = (0.5 / W, 0.5 / H).

The bias is several metres with the stages' margins (1.2 .. 7, normalised
by a far of ~120). In play the cascades therefore only darken under large
structures, and the light maps carry the rest. With a tiny diagnostic bias
the cascade shadows land on the baked shadows, which checks the fit,
matrices and lookup.

## On Bevy (`mgrr-game/src/render/shadow.rs`)

* **Cameras.** One camera per cascade draws the caster twins (render layer 2)
  into `R32Float` maps with a custom D3D ortho projection. A Z-map camera draws
  the Z-map twins (layer 3) into an `R32Float` screen image.
* **Receiver.** It runs in the game camera's `Core3d` main pass before the
  opaque pass. It has its own `Depth24PlusStencil8` buffer and the exe's
  stencil and blend states.
* **Per-frame values.** 1 / far, `nkiBase`, `g_CameraParam` and
  `g_TargetUvParam` sit at the end of the light buffer (`layout::SHADOW`).
* **Debug.** `MGRR_SHOW_SHADOW_MASK=1` shows the mask; `MGRR_SHADOW_LOG=1` logs
  the fit.

## Inferred / not ported

* The mask clear value (1); the shadow blur (`0x00A42C80`).
* `g_ShadowUse` per draw comes from the draw block's `+0x364` in
  `0x00A16950`, whose writer is not traced: 0 for every managed draw.
* `ShadowCast_Tex_sampler` (s10) is white.
* The receiver variants (`…Receiver2/3/Far`) and the config path that selects
  them.
