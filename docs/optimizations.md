# Optimizations done in MGRR-rs (reusable list)

Every item below is something that landed in the repo, with the measured effect and where
it lives. Two kinds: **runtime** (frame time) and **workflow** (agent tokens / build time).

## 1. Rendering (Bevy / wgpu)

| # | What | Effect (measured) | Where |
|---|------|-------------------|-------|
| 1 | **Frustum-cull shadow-caster and Z-map twins.** Every draw had copies for the shadow cascades and the Z-map pass, all marked `NoFrustumCulling`, so each went through every view. They now cull like their colour draw. | RAY fight 41 → 21 ms a frame, pixel-identical | `render::cull_draw` (progress log 2026-10-12) |
| 2 | **Frustum-cull skinned meshes by posed joint boxes** instead of `NoFrustumCulling`: per-joint bind-pose bounds (`generate_skinned_mesh_bounds`), `DynamicSkinnedMeshBounds` refreshed every frame (joint sync ordered before `CalculateBounds`), plus a 10 % + 0.25 m margin. | `NoFrustumCulling` draws 935 → 3; render world 27.5 → 26.1 ms | `render::enlarge_skin_bounds`, `render::cull_draw` (commit fbbe9a8) |
| 3 | **Deduplicate identical materials** (and their shadow / Z-map twins) into one asset, so draws batch and the engine builds far fewer batch sets and per-view bind groups. | distinct materials RAY 2497 → 919, pa10 1377 → 521; render schedule RAY 23.8 → 15.0 ms, pa10 17.7 → 11.0 ms | `render::material::add_deduplicated` (`MGRR_NO_MATERIAL_DEDUP=1` turns it off) |
| 4 | **Deduplicate identical meshes** (same vertex / index data). | mesh+material pairs pa10 2606 → 1824; frame time within noise (RAY was already GPU-bound) | `render::model::add_mesh_deduplicated` (`MGRR_NO_MESH_DEDUP=1`) |
| 5 | **Instanced stage rendering**: per-instance world + normal matrices in one storage buffer, `first_instance` packs `object index << 16 \| palette base + 1`, per-instance cull flag. | one draw per batch instead of one per placed object | `docs/render.md`, commit 9eedd2e |
| 6 | **GPU skinning** with a bone-palette storage buffer (bind group 2) instead of CPU skinning. | skinning cost off the CPU | commit 7483d8e, `docs/render.md` |
| 7 | **Reversed-Z depth with an infinite far plane** (`Depth32Float`, compare `Greater`, clear 0). | precision for 8 km sky domes without z-fighting | `docs/render.md` |
| 8 | **Batch-data group 0 only** (alternate geometry groups drawn only when a mesh has no group-0 batch). | no doubled body geometry | `docs/render.md` |
| 9 | **Effects in one instanced pass** (sprites + ribbons). | few draws for particles | `fx.rs` / `fx.wgsl` |
| 10 | **Fog / room mist off by default** (owner request; also removes 40 full-screen ambient sprites in R-00). | less overdraw | commit fdc10f2 (`MGRR_EXE_FOG=1` restores) |

Lessons that carry over:
- Measure first. Bevy's `--features bevy/trace_chrome` + `RUST_LOG=info` gives a Chrome
  trace; the cost was all in the render world (`write_binned_instance_buffers`,
  `prepare_preprocess_bind_groups`), not game code (game systems were under 1.5 ms).
- `NoFrustumCulling` is expensive with many views (5 here: main + shadow cascades + Z-map):
  each flagged entity is processed once per view.
- Unique material handles break batching; hash and share identical materials.
- Every change was checked by pixel-diffing headless captures before / after
  (`PIL.ImageChops`, bbox None), so no visual change slipped in.

## 2. Measurement tools built

| Tool | Use |
|------|-----|
| `MGRR_RENDER_DIAG=1` | logs per-pass CPU / GPU times, Mesh3d counts (total / seen / NoFrustumCulling), distinct meshes / materials |
| `tools/playtest/trace_top.py` | streams a 2-3 GB Chrome trace and prints the top spans per frame |
| `tools/playtest/playtest.sh` + `.input` scripts | same input replay before / after; frame p50 / p99 / % over 33 ms |
| `slow frame: N ms` log (over 150 ms) | finds hitches (only stage-start frames remain: surface + first uploads) |
| `--screenshot` headless captures | pixel-identical regression checks |
| `MGRR_FX_SKIP_SST`, `MGRR_MUTE=1` | bisect effects; keep sound engine running without speakers |

## 3. Agent / token workflow (Claude Code)

| # | What | Why |
|---|------|-----|
| 1 | Auto-compact at 450K context (`autoCompactWindow` + `CLAUDE_CODE_AUTO_COMPACT_WINDOW`; was 150K until 2026-10-15), fresh session per batch; hand off through files (TSV, notes, progress log) | cache reads ≈ calls × context size |
| 2 | Helpers get `model` passed explicitly (Opus since 2026-10-15, `CLAUDE_CODE_SUBAGENT_MODEL=opus`; earlier Sonnet) | the default-model env var alone did not apply |
| 3 | One function group per helper, 60-80 tool calls, then commit and end; at most 2 at once | long helpers re-send their whole context every call |
| 4 | Tool dumps (Ghidra) go to files, read with `grep -n` / `sed -n` ranges | never paste whole dumps into context |
| 5 | Big source files split into module directories (`controller/`, `ray/`, `em0010/`, `sim/`); files over ~60 KB never read whole | smaller reads |
| 6 | Batch queries / edits into one call; short output (`check.sh`, `\| tail`, `--quiet`) | fewer turns, less output |
| 7 | Usage audit `tools/usage/report.py --days N`: tokens per day / model / session / tool and the biggest tool results | shows where to trim |
| 8 | Parallel agents in separate git worktrees, each with its own Ghidra project copy | no lock contention or clobbered files (commit 1e25891) |
| 9 | Scripted RE loop (`q.sh`, `gd.py`, `tsv.py`, `check.sh`) | fewer hand-typed calls |

Sources: `docs/playtest.md` (perf passes 1-4), `docs/guide/10-progress-log.md`,
`docs/render.md`, `CLAUDE.md` §11, `tools/usage/README.md`.
