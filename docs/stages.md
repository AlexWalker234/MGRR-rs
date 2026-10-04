# Stages (`crates/mgrr-stage`)

## How a stage is assembled

| Piece | Where | What |
|---|---|---|
| Stage folder | `st1`..`st7`, `sta`..`stf` | room DATs `r<c><nn>.dat` + `.dtt`; `c` = stage char |
| Common room | `st<c>/r<c>00.dat/.dtt` | sky dome + far scenery `.scr`, `r<c>00_00.gad` lighting/fog/filters, `.gil` SH probe, effects (`.eff`/`.eft`), sound banks, `battleresult.bxm`; `.dtt`: `r<c>00cmn.wtb` (shared textures), `r<c>00scr.wtb`, `.ctx` |
| Room | `st<c>/r<c><nn>.dat` | `.scr` map pieces (`docs/formats/scr.md`), `.ly2` object layout (`docs/formats/ly2.md`), `_col.hkx` collision, `colLink.bxm`, `ShaderArea.bxm`, `.pos`, `.opd`, `.lyt`; `.dtt`: `r<c><nn>scr.wtb` |
| Phase | `ph<c>/p<c><nn>.dat` | `p…_sub.bxm` sub-phases (`RoomNo` = rooms to load, `PlayerPos` = x y z yaw°, camera yaw, restart flag), `_pos.bxm` trigger positions, `_EnemySet.bxm`, `_EnemyWay*.bxm`, `.trg`, `_path.bin`, `.evn`, motions for scripted scenes |
| Objects | `bm/`, `ba/`, `bh/` | ordinary object DATs (`.wmb` + `.wta`, `.wtp` in `.dtt`) placed by `.ly2` |

Stage ↔ mission (from phase contents): `sta`/`pa*` = R-00 (Africa city, "Guard
Duty"; `pa10` starts in `ra01`+`ra03`), `st1`/`ph1` = R-01 (Abkhazia, `p118` beach),
`st2` sewers, `st3` Denver, … `pf00` names a non-existent room `r002` (debug).

Loading (`mgrr_stage::resolve` + `Stage::load`):

1. `resolve(vfs, "pa10[:subphase]")` reads `pa10_sub.bxm`, picks the named or first
   sub-phase → rooms + player start (falls back to the first non-zero `PlayerPos`).
   Room lists also work: `ra01,ra03`. The common room `r<c>00` is always added first.
2. Each room's `.dtt` WTBs become texture banks; the common room's banks are
   searched after the room's own, then every other bank of the stage (objects
   borrow textures from siblings: `bm00bb`'s palm textures are in `bm00ba.wta`).
3. Every `.scr` model → one instance with `T · Rz · Ry · Rx · S`.
4. Every `.ly2` group with prefix `bm`/`ba`/`bh` → object DAT loaded once, one
   instance per entry (same transform convention, angles from the 20-bit encoding).
5. Lighting from the first `.gad` found (common room).

`GpuStage::upload` uploads all models through one shared `TextureLibrary`, and
`render_instances()` hands frustum-culled `Instance`s to
`Renderer::render_scene`.

R-00 `pa10`: 3 rooms, 47 map pieces, 45 object instances (63 models), 318k
triangles, 172 textures, albedo slots resolved 386/386, ~0.4 s load, ~10 ms per
1080p frame headless. Smoke-tested phases p118, p128, p210, p310, p410, p510, p610,
p710, pc10, pd10, pe01 (all load; albedo resolution ≥ 98%).

## Lighting (first approximation) — DEVIATION

`.gad` (XML\0 binary XML) has several `<Work>` blocks (`No` 0, 1, 2, …; how the game
picks one per area is not traced — probably `ShaderArea.bxm` / `_gaa.bxm`). Each:
`Filter` (tone/grading), `Fog` (16 `FogParam`), `light` (8 directional lights with
`m_DirAng` = elevation azimuth°, `m_DirCol` rgb+intensity, apply flags/groups/scales,
`m_AmbCol`, hemisphere colours, light-map shadow power), `Dof`, `Shadow`,
`AirScattering`.

The game crate's translated shaders read the whole Work through `mgrr_stage::gad`
(lights, ambient, hemisphere, apply scales, 16 fog params, the filter); there the first
angle is the **polar angle from +Y** (`0x00A40E10`, `docs/re/shaders.md`). The stand-in
below (viewer, `--standin-shaders`) still reads it as an elevation.

We use Work 0: key = light 0 (direction from elevation/azimuth, azimuth 0 = +Z
towards +X — a guess; colour × intensity), fill = light 1 × 0.35 when applied,
hemisphere ambient = `m_AmbCol[0]` × (0.45 sky, 0.25 ground) because the game's
light maps are not loaded, linear fog from `FogParam[0]` (colour treated as sRGB,
max 85%, unlit `cnm` materials like the sky dome are not fogged), background =
fog colour. No shadows, light maps (`m_LightMapShadowPow`, flag-0x63 slots 1/7/8/9),
SH probes (`.gil`), env cubes or air scattering.

## Viewer

```
mgrr-viewer --stage pa10                       # window: fly camera
    WASD move, Q/E down/up, Shift ×4, wheel = speed, drag (L/R) = look,
    1/2/3 lit/albedo/normals, Space pause anim, P print camera, Esc
mgrr-viewer --stage pa10 --screenshot out.png [--camera ex,ey,ez,tx,ty,tz | --camera-path "0:…"]
mgrr-viewer --stage pa10 --record out.mp4 --seconds 15 [--camera-path "t:ex,ey,ez:tx,ty,tz;…"]
    --stage pa10:road_start  (sub-phase), --stage ra01,ra03 (rooms), --no-player
```
Raiden (`pl0100` + default idle `pl0010_0000` from `pl0010`) stands at the player
start. Camera-path coordinates are relative to the player start, rotated so +Z is
his facing (yaw 0 = facing +Z); keys are Catmull-Rom interpolated with smoothstep
timing. The default path is tuned for `pa10`.

## Known gaps

* Water/sea: found in the common room's effect pack (`ra00.eff` model 0100, `wtr`
  material) and drawn with an animated approximation (`docs/fx.md`). Room effects
  (EST with EMMV world positions) play in `--stage` mode.
* No collision (`.hkx`), so the player start is used as-is (p118 starts mid-air).
* SCR `params` (LOD/draw distance?) ignored; `lowmodel` LOD pieces are drawn as placed.
* Breakable/object state (`bh`, `_dam` meshes, batch groups 1–3) uses the model
  viewer's default visibility rules; one palm crown in R-00 shows no trunk below it.
* `.pos`, `.opd`, `.lyt`, `ShaderArea.bxm`, `_gaa.bxm`, LY2 extra table: not used.
* Stage cutouts: `siv`/`sis` materials whose albedo WTA flags have alpha bits are
  alpha-tested (alpha-to-coverage with MSAA); the real render-state switch is unknown.
