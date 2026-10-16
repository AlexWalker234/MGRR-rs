# MGRR-rs — CLAUDE.md

A from-scratch Rust reimplementation of **METAL GEAR RISING: REVENGEANCE** (PC, Steam,
2014 build, `METAL GEAR RISING REVENGEANCE.exe`), in the spirit of the community
decompilation-driven rewrites (the MW2 and Skate 3 Rust rewrites, OpenMW, the N64/GC
decomps): behaviour is reverse-engineered from the retail executable with Ghidra and
re-expressed as idiomatic Rust, while all game content is loaded at runtime from the
player's own Steam install.

This file is loaded into **every** session and every helper agent, so it holds only the
rules and an index (owner, 2026-10-12: cut token use). **Keep it under ~12 KB.** Durable
knowledge goes into the guide files below or `docs/`; never append logs or long
reference material here.

---

## 1. Ground rules (non-negotiable)

1. **No game assets in the repo.** Never commit anything from `GameData/`, extracted
   files, screenshots of game content, or recordings. Assets are read at runtime via
   `mgrr-vfs` from the user's install. `re/` and `progress/` are git-ignored.
2. **No verbatim decompiler output in the repo.** Ghidra pseudo-C is a reference to
   read, not to paste. Write original Rust that reproduces the behaviour. Notes in
   `docs/re/` describe *what* a function does, its address, inputs, outputs and
   constants — not copied code. Ghidra databases stay in `re/ghidra/` (ignored).
3. **Never modify the Steam install.** Read-only access to
   `C:\Program Files (x86)\Steam\steamapps\common\METAL GEAR RISING REVENGEANCE`.
   Work on the copy in `re/bin/mgrr.exe` for analysis.
4. **Fidelity target is 1:1 behaviour.** Same formats, same constants, same update
   order, same frame timing (the game logic runs at 60 Hz), same camera, same feel.
   When the rewrite deviates on purpose (e.g. D3D9 → wgpu), say so in code with a
   `// DEVIATION:` comment and list it in §9.
5. **Parallel agents work in separate git worktrees** (owner, 2026-10-04; before that
   the rule was one agent at a time). The main checkout `C:\Users\manfi\source\MGRR-rs`
   is `main`; each parallel agent gets `C:\Users\manfi\source\MGRR-rs-<topic>` on its
   own branch, with its own `target/` and its own copy of `re/` (the Ghidra project can
   only be opened by one process, so never point two agents at the same `re/ghidra`).
   Stay inside your worktree and your assigned area; before finishing, `git merge main`
   into your branch and resolve conflicts there. The parent merges branches into `main`.
   Build with `cargo build -j 4` so parallel agents share the CPU.
6. **Progress capture after every main merge**: a screenshot and an `.mp4` recording
   go into `progress/` (see §8). The owner watches progress only through that folder.

---

## 2. The original game (what we know)

| Fact | Value |
|---|---|
| Executable | `METAL GEAR RISING REVENGEANCE.exe`, 32-bit x86 PE, MSVC, no DRM wrapper |
| Graphics API | Direct3D 9 |
| Audio | Audiokinetic Wwise (`.bnk`, `.wem`, `GameData/sound/*.wai`, `stream*.cpk`) |
| Video | CRI Sofdec2 `.usm` (`GameData/movie`, `movie_ui`) |
| Containers | CRI `CPK` (`GameData/data000..108.cpk`) holding PlatinumGames `DAT` files |
| Engine | PlatinumGames in-house engine (shared lineage with Bayonetta / Vanquish / NieR:Automata) |
| Logic rate | 60 Hz fixed |
| Steam AppID | 235460 |

### Install layout
```
GameData/
  data000.cpk   base game (core, pl, em, ba, bh, bm, wp, st*, ui, ...)   ~780 MB
  data001.cpk   base game, more stages/effects                           ~1.1 GB
  data002.cpk   Debug/ text tables (sound cue lists etc.)
  data003-006   patches / localisation
  data104-108   DLC (VR missions, Jetstream Sam, Blade Wolf)
  shader.dat, shader2.dat, shadereff.dat   compiled D3D9 shaders (DAT containers)
  movie/*.usm, movie_ui/*.usm              cutscenes / UI movies
  sound/  Init.bnk, *.bin, WwiseInfo*.wai, stream*.cpk, bgm/
```
Mount order: CPKs are mounted in file-name order, later archives override earlier ones.

### Asset naming (object id prefixes)
| Prefix | Meaning | Example |
|---|---|---|
| `pl` | player characters | `pl0010` Raiden logic+anims, `pl0100` Raiden body mesh |
| `em` | enemies | |
| `ba`/`bh`/`bm` | background art / hit / map pieces | |
| `wp` | weapons | |
| `it` | items | |
| `et` | effects | |
| `st1..stf` | stage data | |
| `ph*` | phase (level section) data | |
| `ui` | UI layouts/textures | |
| `core` | core shared data | |

A model object is a pair: `xx.dat` (wmb, wta, mot, bxm, bnk, hkx, ...) and `xx.dtt`
(wtp texture data; sometimes empty).

---

## Guide index (open only the part you need)

The section numbers are kept, so `CLAUDE.md §N` references elsewhere still resolve here.

| § | Topic | File |
|---|---|---|
| 3 | File formats (table of formats, links to `docs/formats/`) | `docs/guide/03-file-formats.md` |
| 4 | Repository layout (crates, modules, where things live) | `docs/guide/04-repo-layout.md` |
| 5 | Toolchain, commands, `mgrr-tool` / viewer / game flags, gotchas | `docs/guide/05-toolchain.md` |
| 6 | RE workflow | below, plus `docs/re/workflow.md` |
| 7 | Subsystem queue, status, per-merge checklist | `docs/guide/07-subsystem-queue.md` |
| 8 | Progress capture commands (screenshots, mp4s) | `docs/guide/08-progress-capture.md` |
| 9 | Deliberate deviations | `docs/guide/09-deviations.md` |
| 10 | Progress log (append newest at the bottom) | `docs/guide/10-progress-log.md` |

Function status: `docs/re/r00_functions.tsv` through `tools/re/tsv.py` (never open the
TSV, `docs/re/functions.md` or `docs/re/r00_level.md` whole: grep for the address).

---

## 6. Reverse-engineering workflow

- Ghidra queries, compact decompiles, the x87 tracer, the TSV updater and the
  merge/build/test script are in `docs/re/workflow.md`. Use `K:` + `tools/re/gd.py`
  dumps; don't pull plain decompiles through the Ghidra MCP server unless the scripts
  can't answer.
- Per function: find it (string xrefs, RTTI names, D3D9 calls), describe it in
  `docs/re/` (address, inputs, outputs, constants, never copied code), port it, tag the
  Rust item with a `/// Original: 0x00A1B2C0 (Name)` doc line, set its TSV status, and test
  against the real install where possible (`#[ignore]` tests, `--include-ignored`).

---

## 11. Token budget (owner, 2026-10-12)

Usage limits are the project's bottleneck. Every agent:

- Cache reads ≈ calls × context size, so both are capped (owner, 2026-10-13: cache
  reads were far too high; helpers reached 250-370K context over 100-380 calls).
  `.claude/settings.json` auto-compacts at 450K and defaults helpers to `opus`
  (owner, 2026-10-15: back to 450K and better models).
  Start a fresh session per batch instead of growing one; hand off through the TSV,
  `docs/re/` notes and the progress log.
- Helpers end after ~60-80 tool calls (report, commit, stop; the next piece gets a
  fresh helper). Batch queries and edits into one call; run at most 2 helpers at once.
- Helper agents: **always pass `model` explicitly** (`opus` by default since
  2026-10-15; `sonnet` only for purely mechanical edits). The
  `CLAUDE_CODE_SUBAGENT_MODEL` default did not apply on 2026-10-12 (helpers ran Opus).
- **One function group per helper** (e.g. RAY's tower, not RAY's whole list): the helper
  ports it, commits, reports and ends while its context is small; the next group gets a
  fresh helper. Every call re-sends the whole context, so long helpers cost the most.
- Ghidra dumps go to files (`re/` or `/c/Users/Alex/...`); read them with `grep -n` /
  `sed -n` ranges after `gd.py`, never `cat` a whole dump into the context.
- Read files by range (`offset`/`limit`, `grep -n` first). `player/controller.rs`,
  `enemy/ray.rs`, `enemy/em0010.rs` and `mgrr-fx/src/sim.rs` are split into module
  directories (`controller/tick.rs`, `ray/execute.rs`, ...: `impl` blocks by topic,
  2026-10-12); files over ~60 KB (`controller/tick.rs`, `boss/mod.rs`, `fx/esp.rs`,
  `follow_cam.rs`, `combat.rs`): never read one whole. New code goes into small modules.
- Keep command output short: `check.sh`, `| tail`, `--quiet`; batch Ghidra queries
  into one `q.sh` call.
- Usage audit: `python tools/usage/report.py --days 1` (see `tools/usage/README.md`).
  Run it at each build and put its top-line numbers in the build post.
