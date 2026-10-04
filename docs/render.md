# Renderer (`crates/mgrr-render`) and viewer (`tools/mgrr-viewer`)

**DEVIATION** (CLAUDE.md §9): the original renders with Direct3D 9 and the compiled
shaders in `GameData/shader.dat` (see `docs/re/shaders.md`). This crate (the standalone
viewer's renderer) uses **wgpu 30** (DX12 or Vulkan; wgpu picks the high-performance
adapter, on the dev PC the RTX 3060 Ti via Vulkan; `WGPU_BACKEND=dx12` forces DX12) and
hand-written WGSL that approximates the look. The game crate draws with the game's own
shaders translated at load time instead (`docs/shaders.md`).

## Pipeline overview

```
ObjectFiles::load (mgrr-vfs)      xx.dat + xx.dtt from the VFS
  └─ ObjectFiles::model           Wmb (WMB4) + TextureSet (WTA/WTP)
GpuModel::upload (model.rs)
  ├─ per vertex group: GpuVertex buffer + u16 index buffer
  ├─ per material: classify(shader_name) → pipeline + shading params,
  │     uniform + albedo (slot 0) + normal map (slot 2) + sampler bind group
  └─ draws: one per batch-data entry (mesh → batch → material)
Renderer::render (lib.rs), one forward pass, 4x MSAA by default:
  background gradient (fullscreen triangle) → Opaque → Cutout → Blend draws
capture_frame: render to Rgba8UnormSrgb, copy to a mapped buffer → RGBA8
```

Bind groups: group 0 = frame uniform (view-projection, camera, key/fill light,
hemispherical ambient, debug options); group 1 = material (uniform, albedo, normal
map, sampler — linear, repeat, 16x anisotropic); group 2 = the model's bone
palette (storage buffer of skinning matrices); group 3 = instance transforms.
Depth: `Depth32Float`, reversed-Z (`Greater`).

Scenes (stages, `docs/stages.md`): `Renderer::render_scene(view, lighting,
&[Instance { model, transform, cull }])`. Per-instance world + normal matrices go
into a storage buffer (bind group 3); each draw's `first_instance` packs
`object index << 16 | (palette base + 1)`. Instances with `cull` are tested against
the frustum (side + near planes) by model AABB, then per draw. Depth is
**reversed-Z with an infinite far plane** (clear 0) for the 8 km sky domes.
`Lighting` carries key/fill/hemisphere, linear fog and the background gradient;
`Lighting::camera_rig` is the model-viewer rig. `TextureLibrary` shares GPU
textures between models (`GpuModel::upload_shared`). Cutout pipelines use
alpha-to-coverage when MSAA is on; stage `siv`/`sis` materials whose albedo has
WTA alpha flags are cutouts.

Draw order inside a pipeline follows the WMB mesh order. `draw_indexed` uses the
batch's `index_start`/`index_count` and `base_vertex = vertex_start` (WMB4 indices
are batch-relative).

### Coordinate system and winding

Checked on pl0100 (`cargo test -p mgrr-render --test orientation -- --ignored`):

* Data is **right-handed, Y up, metres**; characters face **+Z**, their left arm is
  at **+X** (`cut-L-arm` centre x = +0.66; Raiden loses his left arm). Rendered with
  `look_at_rh` / `perspective_rh` and no mirroring.
* Front faces are **clockwise**: `cross(b-a, c-a)` opposes the vertex normals for
  25,171 of 25,229 triangles. Opaque pipeline: `FrontFace::Cw`, cull back.
* Tangents point along +dP/du and `cross(N, T) * w` along +dP/dv for ~97% of
  triangles; normal maps are used without a green flip (checked visually: raised
  edges catch the key light from above; `--flip-green` exists for comparison).

### Vertex layout mapping

The WMB4 vertex is decoded on the CPU (`mgrr_formats::wmb::Vertex`) and expanded to
one 60-byte GPU vertex:

| WMB4 attribute | file encoding | GPU (`GpuVertex`) | location |
|---|---|---|---|
| position | 3 × f32 | `Float32x3` | 0 |
| normal | u32 11:11:10 signed | `Float32x3` | 1 |
| tangent | 4 × u8, (v−127)/127, w = bitangent sign | `Float32x4` | 2 |
| UV | 2 × f16 | `Float32x2` | 3 |
| UV2 | 2 × f16 (extra buffer if skinned) | `Float32x2` | 4 |
| colour | 4 × u8 (extra buffer if skinned) | `Unorm8x4` | 5 |
| bone indices | 4 × u8 (into the batch's bone set) | `Uint8x4` | 6 |
| bone weights | 4 × u8 | `Unorm8x4` | 7 |

Skinning (bone palette per bone set, `first_instance` trick, bind group 2):
`docs/anim.md`.

Indices stay u16 (one index buffer per vertex group).

### Textures

* DXT1/3/5 (BC1/2/3) and BC4/5 are uploaded **as-is with all mip levels** when the
  adapter has `TEXTURE_COMPRESSION_BC` and the top level is a multiple of 4; small
  mips are copied with their physical (block-rounded) size.
* Otherwise the top mip is decoded on the CPU (`Dds::decode_rgba8`) to RGBA8.
  `MGRR_NO_BC=1` forces this path (tested: identical image on DX12).
* Albedo (slot 0) uses an `*Srgb` format, the normal map (slot 2) a linear one.
* Missing textures (flag-0x63 shared refs, cube maps): albedo → white 1×1, normal →
  flat (128,128,255).
* Albedo alpha is **not** opacity on characters: pl0100's body DXT5 alpha is a
  specular mask; it is used as one for `e`-flag materials.

### Mesh / group visibility (default "undamaged" state)

* Batch-data **group 0 only**: pl0100's group 3 holds alternate body geometry (the
  exposed cyborg skull and dark limbs) that pokes through the skin if drawn. Groups
  1–3 are drawn only for meshes with no group-0 batches. `--hide-groups` /
  `--all-meshes` in the viewer for experiments.
* Meshes named `*_dam1` / `*_dam2` (unless also `dam0`), `danmen*` (cut
  cross-sections) and `*blood*` are hidden.

## Shader mapping table

`mgrr_render::material::classify(shader_name)`. Flag letters are explained in
`docs/re/shaders.md`. Counts are materials over all 1,241 WMB4 files (318 distinct
shader names; produced by `cargo test -p mgrr-render --test shader_survey --
--ignored --nocapture`).

| Family | Materials | What the original shader has | Our pipeline | Our shading |
|---|---|---|---|---|
| `siv` | 2,198 | stage, no point lights | Opaque | Lambert key/fill + hemi ambient |
| `ois` | 1,403 | standard object | Opaque | + normal map unless flag0=`s`; spec if flag3 `e`/`t` |
| `css` | 595 | cut cross-sections (`sectionParam`) | Opaque | as `ois` (hidden on characters by name) |
| `cnm` | 309 | no light constants | Opaque | **unlit** (albedo only) |
| `sis` | 190 | stage | Opaque | as `ois` |
| `har` | 169 | hair, anisotropic spec | **Cutout** (alpha < 0.5 discarded, double-sided) | wrap 0.3, spec 0.2 |
| `skn` | 106 | skin, half-Lambert, triple mask | Opaque | wrap 0.35, low spec |
| `eye` | 71 | cube reflection, eye light | Opaque | wrap 0.2, sharp spec |
| `gla` | 28 | glass | **Blend** (alpha blend, no depth write) | as `ois` |
| `its` | 18 | items, second colour map | Opaque | as `ois` |
| `his` | 15 | unknown | Opaque | as `ois` |
| `max` | 5 | maps to `gbuffer_*.pso` | Opaque | as `ois` |
| `wtr` | (effect models) | water (`effectwater*.pso`) | **Water** (opaque, double-sided) | procedural waves + Fresnel + glint (`fs_water`, `docs/fx.md`) |
| `clt` | 2 | unknown | Opaque | as `ois` |

Specular: for materials whose shader has `specularParam` (flag3 `e`/`t`, plus the
family overrides), parameters[4] (c41.x) scales the specular term (×0.3, clamped)
and parameters[6] (c41.z) is the Blinn-Phong exponent.

**Unknown / unhandled:** no family is unknown any more (all 318 names resolve to a
shader in `shader.dat`), but these are approximations or not implemented:
flag letters `w` (pos 0), `f`/`v` (pos 2), `d`/`o`/`u`/`v`/`f` (pos 3), `v`/`b`
(pos 4); the `ev` shader variants; texture slots 1, 3, 4 (cube), 7 (triple mask),
8, 9, 0xA; vertex colour; `css`/`his`/`clt` semantics.

## Viewer

```
cargo run --release -p mgrr-viewer -- [vfs path]          # window, default pl/pl0100.dat
    left drag = orbit, wheel = zoom, 1/2/3 = lit/albedo/normals, G = flip normal green, Esc
cargo run --release -p mgrr-viewer -- pl/pl0100.dat --screenshot out.png      # headless 1920x1080
cargo run --release -p mgrr-viewer -- pl/pl0100.dat --record out.mp4 --seconds 10
options: --yaw/--pitch (deg; default 35/8 = front 3/4), --zoom, --focus 0..1,
         --width/--height, --msaa 1|4, --view lit|albedo|normals, --flip-green,
         --all-meshes, --hide-materials a,b, --hide-groups a,b
```

The camera frames the bounding box of the visible vertices (all eight corners fit
in 95% of the view). `--record` renders one 360° revolution at 60 fps with a fixed
distance (the max over all yaws) into `re/tmp/record_<pid>/frame_%05d.png`, runs
`ffmpeg -y -framerate 60 -i frame_%05d.png -c:v libx264 -pix_fmt yuv420p -crf 18`,
then deletes the frames. Run it from the repo root (frames go to `./re/`).

## Known gaps vs the real game

* Skinning is linear blend in the vertex shader; helper/twist bones are not
  driven (see `docs/anim.md`).
* Lighting is a generic key/fill/hemisphere rig that follows the camera, not the
  game's stage lights, shadow maps (s10/s11), fog, `ambient_rate` (c40), cube-map
  reflections, half-Lambert/anisotropic terms, or the triple mask.
* No post-processing (the original has bloom/blur/filters, `filter*.pso`).
* Effects: a second pass (`fx.rs`/`fx.wgsl`) with instanced sprites + ribbons and a
  soft depth fade; see `docs/fx.md`. `RenderOptions::time` drives the water.
* Alpha test is guessed per family (only hair); the real switch is a render state we
  have not located. Blood decals and damage meshes are hidden rather than driven by
  game state.
* Shared textures (flag 0x63 refs: env cube, slot 9 lookup) are not loaded.
* Raiden's hair renders dark brown (it comes from the face texture), whereas the
  game shows it much lighter/silver under its lighting; the yellow shoulder and
  blue chest plates (`gurd` mesh) are in the textures as-is.
