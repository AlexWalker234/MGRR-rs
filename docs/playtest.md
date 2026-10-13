# Playtests

Every build gets played before it is published:

```text
source ../env.sh; cargo build --release -p mgrr-game -j 8
tools/playtest/playtest.sh [label] [scenario-filter]     # → re/playtest/<label>/summary.md
```

`tools/playtest/playtest.sh` runs 20 headless scenarios (R-00 start and road, the
Revengeance and Hard sets, RAY's fight and roof, Sam's two fights and the duel, NEW
GAME from the title) with the example input scripts, a "stand still" script and seeded
random play (`tools/playtest/fuzz.py SEED SECONDS`: moves, ninja runs, attack strings,
strong attacks, jumps, parries, Blade Mode, lock-on, camera), then three windowed runs at
1600x900 for the real frame rate (`--exit-after`). Each run writes:

* `<name>.txt`, the report of `--playtest` (`crates/mgrr-game/src/playtest.rs`): hits
  taken, lowest / last life, deaths, the longest stretch out of control, enemies down,
  the CPU time of each 60 Hz tick (p50 / p99 / max, ticks over 16.7 ms), the frame times
  (meaningful in the windowed runs), and flagged events:
  * `BIG_HIT`: more than 40 % of the life bar in one tick;
  * `INSTANT_KILL`: a death from above half life within 2 s;
  * `STUN_LOCK`: three hits within one stretch of reactions / grabs, or more than 6 s of
    hit reactions in a row;
  * `raiden_fell` / `ENEMY_FELL`: 40 m below the start, or a position that is not finite;
  * `ENEMY_STUCK`: a living, active enemy within 25 m with the same action and place for
    20 s;
* `<name>.log`: the game's log; the summary groups its warnings (missing files, motions,
  effect textures, untranslated shaders, unimplemented enemy classes) and panics;
* `<name>.mp4` (480x270) and `<name>_sheet.png`, one frame per 3 s, for a look.

Scripted inputs are deterministic per build; any change to combat moves the hits, so
the example scripts' parries can miss in later builds (their deaths then are not bugs).

## Findings

### 2026-10-06 (main after Sam's grabs)

Fixed:

* Enemy blows barely made Raiden react: the port used the `AttackTrack` `Power` as the
  hit level (soldiers 0–2, Sam 0), so only every tenth hit flinched him. The exe's class
  builders set the level and flag words per attack (`docs/combat.md` "Damage",
  `enemy/hits.rs`).
* Soldiers, Gekkos and Sam dealt their Normal damage on every difficulty (only RAY used
  the difficulty columns, `0x00AC8520`).
* RAY's laser hit every 20 ticks while Raiden stood in it (300 a hit on Normal: dead in
  0.33 s from full life); a shot now hits once (`0x00A8F040`'s last-8 attack ids).
* A dead Raiden still took hits (the death reaction replayed).
* A Revengeance Gekko of pa10 corps 10 fell through the world (no collision under its
  set position); enemies with no floor at all now keep their height.
* The effect models' reflection cube maps (B8G8R8A8) were not loaded (grey), and an
  A4R4G4B4 effect texture of the core pack could not be decoded.
* A Gekko animation unit whose `other` is the Gekko itself looked for `Pl0030_*`.
* Frame rate: RAY's fight ran at ~24 fps windowed (41 ms a frame, the same at any
  window size; R-00 ~47 fps). A Chrome trace (`--features bevy/trace_chrome`,
  `RUST_LOG=info`) showed the render world in Bevy's per-view instance buffers and
  preprocessing: every draw's shadow-caster and Z-map twins had `NoFrustumCulling`, so
  each went through every view. They are culled now like their draw (21 ms; the frames
  are pixel-identical). `MGRR_RENDER_DIAG=1` logs the per-pass CPU / GPU times. `MGRR_MUTE=1`
  keeps the sound engine running without the speakers (the harness sets it).

Seen, not fixed yet:

* Enemy classes not implemented: `em0220` (pa10 corps 1 on Revengeance), `em031b` and
  `em020b` (pa15).
* Effect draw types `0x13` (`espshaderpsmask_sp`) and `0x2B`
  (`espshadermonobrightnessalmasktexblendsoftpt`) are not translated (sampler `s13`).
* In the duel (`pa50:btl_sam_2_end`) Sam waits in `0x10001` while Raiden keeps away:
  the exe does the same after the duel's first 700 frames (`0x004215F0`), so the
  `ENEMY_STUCK` there is expected.
* On Revengeance a soldier's combo blow takes all 500 hit points (its `GOD` column). The
  exe scales the damage by Raiden's vtable +0x3B4 (`0x00B7F4E0`: rows of 5 floats at
  `+0x1C9C` by `DAT_01BEA024` and by `DAT_01BEA010 & 3`, `0x00B94640`) before applying
  it; where those rows are filled was not found, so the port applies none.

### 2026-10-12 (perf pass, `r00-perf`)

Measured on a busy PC (other agents building), windowed 1600x900, release:

* `perf_pa10` (fuzz 11): frame p50 19.0 ms (17.6 ms in an earlier quieter run), p99 59 ms
  (29 ms), 4.6 % of frames over 33 ms; tick p50 0.25 ms, p99 1.8 ms; main thread p50 2.6 ms.
* `perf_ray`: frame p50 30.9 ms (~32 fps), p99 42.6 ms; tick p50 1.4 ms.
* Chrome trace of RAY (`CARGO_TARGET_DIR=target-trace cargo build --release -p mgrr-game
  --features bevy/trace_chrome`, `RUST_LOG=info`; 2 GB per 40 s, so aggregate it with a
  streaming script): 36 ms a frame, all in the render world (Render schedule 35.4 ms):
  `render_system` 14.4 ms (of it `submit_pending_command_buffers` 8.9 ms, the GPU wait),
  `write_binned_instance_buffers<Opaque3d>` 9.2 ms, `prepare_preprocess_bind_groups` 7.7 ms.
  Game systems are small (`step_effects` 0.5, `player_tick` 0.15, `enemy_tick` 0.14,
  `prepare_fx` 1.0 ms). `MGRR_RENDER_DIAG=1` now also logs the Mesh3d counts: RAY has 4 000
  meshes, 1 200 seen by a view, 935 of them `NoFrustumCulling` (skinned draws and their
  shadow / Z-map twins, drawn by all five views); pa10 3 400 / 800 / 1 449.
* pa10 hitches: the one 739 ms stall is `menus_tick` the first time a menu opens (death
  screen); fixed ticks stay below 1 ms of game code, the 12-27 ms frames are render-world
  spikes. `--exit-after` counts the game clock, so a run that ends in the death screen
  never exits (kill it by PID).
* Not optimised yet: skinned draws could be culled by a per-draw bounding box instead of
  `NoFrustumCulling`, which would cut the instance writing (output must stay identical).
