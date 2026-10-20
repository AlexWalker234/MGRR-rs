# Blade Mode — cutting things

Code:

* `crates/mgrr-cut` (new crate, pure): plane slicing of triangle meshes into closed,
  capped pieces (`slice`, `cap.rs`), WMB4 batches → cut meshes and the `css` cut-surface
  atlas (`wmb.rs`);
* `crates/mgrr-formats/src/battle_param.rs`: `<obj>_battleParameter.bin`;
* `crates/mgrr-game/src/player/blade.rs`: Raiden's Blade Mode (the exe's
  `Zangeki*StatePl0010` states), driven from `player/controller.rs` (`Act::Blade`);
* `crates/mgrr-game/src/blade/`: `slow.rs` (the player's slow motion), `objects.rs`
  (what is cuttable), `pieces.rs` (slicing + piece meshes), `physics.rs` (Rapier piece
  world), `mod.rs` (`BladePlugin`: cut queue, time scale, screen tone, cut line, sword
  cuts).

Everything marked *(exe)* was read from `METAL GEAR RISING REVENGEANCE.exe` (Ghidra
names given by this work, saved in `re/ghidra`) or from the game's data; *(inferred)*
values are guesses fitted to footage and listed again under "Deviations".

```text
FixedUpdate 60 Hz
  Objects: player_tick ─ controller (Blade Mode states, slow, energy, cut commands)
                       └► CutQueue, TimeScale
           apply_cuts  ─ slice every uncut object / piece a cut reaches → pieces
           step_pieces ─ Rapier step at the world rate, piece transforms
  Motion:  attach_sword → sword_cuts (a swing's blade sweep → CutQueue, next tick)
  Camera:  follow camera blended into the SlashAim view, screen tone, cut line
```

## Controls *(exe)*

Blade Mode is the **held** binding `BLADE_MODE` (pad LT, PC Shift; `docs/player.md`).
Inside it:

| Input | Cut |
|---|---|
| light attack (X / LMB) | `ZangekiYoko`: next angle of the horizontal list (from Ready and chained from a slash); from the stance (Idle / Hold) a `ZangekiCut` along the held angle (`0x00BBAD20`) |
| strong attack (Y / RMB) | `ZangekiTate`: next angle of the vertical list (same rule) |
| right stick / mouse stroke | `ZangekiCut` along a recognised stroke or flick (below) |
| right stick / mouse held out | `ZangekiHold`: the blade held at the stick's angle |
| left stick / WASD | the aim (`0x00BD5F40`): Raiden's yaw and the cut plane's pitch |
| interact (B / F) | Zandatsu with an exposed spine in reach (`docs/combat.md`) |
| release the binding | exit (after a running slash has cut) |

### The pass of 2026-10-06 *(exe; notes in `re/notes/blade_hfsm.md`)*

* **The sticks** (`Pl0000` pad block): the aim stick is `+0x3BD4 / +0x3BD8` (the left
  stick), the cut stick `+0x3BDC / +0x3BE0` (the right stick / mouse); control types 1 / 3
  (`DAT_01B77E30`) swap them. `0x00BBC9F0` returns the cut stick along its direction with
  `|x| + |y|` capped at 1000.
* **Aim** (`ZangekiNormal` → `0x00BD5F40`): yaw −= x · 2.4e-5, pitch += y · 2.4e-5 radians
  a frame (camera sensitivity 5), the pitch within −40°..35°, skipped while L3 is held
  (`ZangekiMove`); Raiden faces the aim yaw every frame (`0x00BD2570`). The aim camera
  does not pitch yet.
* **Free cuts** come from a 20-sample history of the cut stick (`+0x170`, pushed every
  frame by `0x00BD61B0`): a **stroke** (`0x00BBB5E0`: two samples more than 1200 apart
  within 7 samples, every sample between within 200 of their line; while fewer than two
  stroke cuts were made (`+0x3F4`), a stroke whose samples all lie beyond 950 is refused;
  the first cut's line is moved through the screen centre) or a **flick** released
  (`0x00BBBC20`: from beyond 750, back within 50 of the centre for three samples within
  5 samples; the line runs from there to the start's opposite).
* **Hold** (`ZangekiHold` 0x36, `0x00BE2560` / `0x00BB5FA0`): the cut stick beyond 200
  (`0x00BD6DD0`); the amount `+0x78` eases toward its target (`0x00BB5FA0`: target
  clamp((m + 1)/2, 0.5, 1), 0 under 0.1; rate target², 0.4 when 0; step rate²). Outside an
  event QTE (`+0xF0` = 0, pass of 2026-10-12) the pose takes the angle
  `|180 − atan2(x, y − 1)|` of the **previous** frame's stick (`+0x60` / `+0x68`), and the
  held angle `+0x3F8` (degrees 0..360) is not eased: with fewer than two stroke cuts
  (`+0x3F4`) it jumps to the pose's angle when they differ by more than battle parameter
  `0x101` f0 (`+0x40B4`, 2°); an amount above 0.1 clears the stroke / cut counters
  (`+0x564` / `+0x570`). Only the event-QTE branch eases `+0x3F8` by rate² (taken for
  event `0x24`, *inferred*); the pose (`0x00BD6860`) is `8032` (`0x527`) at frame = angle over the stance up to
  half the stick, then blended toward `8030` (`0xEF`, also frame = angle) by
  `2·amount − 1`. Each cut sets `+0x3F8` to its line's angle − 90°.
* **Rate of cuts**: a slash's next action waits for frame 11 (`+0x38`) and, when the cut
  entered a target (`EntryCutTarget` slot → `DAT_01D61AC4`), 5 more frames (`+0x8C`).
* **Requests** carry priorities (`0x00D82510`: a request replaces the pending one when its
  priority is not lower): chained Yoko / Tate 80, chained free cut 60, cuts 50, hold /
  idle / move 25, forbid 100.
* **Move** (`ZangekiMove` 0x40, `0x00BB6E70` / `0x00BE4030`): from Idle (priority 25) or
  Hold (50) with L3 held, no lock-on and the aim stick's `|x + y|` above 100
  (`0x00BD6CA0`); back to Idle without L3 or below 100. Each frame Raiden steps
  `(forward · −y + local +X · −x) · 6e-5 · (1 + near)` metres (`near = clamp(1 −
  (|stick|/1000 − 0.2) · 1.25, 0, 1)`), the held angle follows the cut stick
  (`atan2(x, −y)`), and two ring blend nodes (`0x00E2F750`, `ring_blend_weights`) play at
  one frame with rate `1.2 − 0.5 · near`: "ZangekiMoveCircle" (`8200`..`820A`, the whole
  body, by `1 − |cut stick|` and the held angle) and "ZangekiMove" (`8300`..`8325`, hips
  and legs, by the direction `atan2(x, −y)`, the row = cut stick x / 1000). Directions in
  (−81°, −54°) / (99°, 126°) snap to −81° / 99° (the exe's comparison always picks those)
  and stay latched while the node's frame is in (2, 31]. *Inferred*: the leg node laid
  over the circle by its weight sum (`1 − near`); the second entry test (`0x00BBB570` /
  context `+0x188`) taken as passing. Free cuts and the button cut work as in Idle.
* **Forbid** (0x35): requested at priority 100 by Idle / Hold / the slashes while the
  context's `+0x56C` is set (cleared at Zangeki enter); the state is the base node. In
  R-00 only `ZangekiOnParts`' end sets it (`0x00BFFF20`).
* **Child at entry** (`0x00BF1210`): the slow mode first — a running slow with its chance
  flag (`+0x3450`) → chance (`+0x528` + `+0x52C`); a running slow without it (the perfect
  parry's 45 frames) or Ripper Mode → strong (`+0x528` + `+0x530`); else energy
  (`0x0085C0E0` = 1) → normal (`+0x528`); the prologue or no energy → none. Then, unless
  Raiden's kind is 0xC / 0xE / 0x12 / 0x13 / 4 / 8, a search for cuttable targets in range
  (`0x00C58E90`) or a lock-on target gives **Intercept** (0x3E, not ported); otherwise a slow
  timer above 0 (`0x00416DB0`) or any slow mode (`+0x528`) gives **Chance** (0x30); kind 0xC
  `OnParts` (0x42), kind 8 `EventQte` (0x34); else **Normal** (0x41). So Blade Mode with
  energy, or right after a perfect parry (in the prologue too), is `ZangekiChance`; the
  prologue's Blade Mode without the meter, or Blade Mode with the energy gone, is
  `ZangekiNormal`.
* **ZangekiChance** (enter `0x00BCD270`, execute `0x00BF89B0`, exit `0x00BCD2C0`): starts the
  Blade Mode slow at once (`0x00BBC0E0`: 180 frames, ease 0.1; the rates by the mode:
  `+0x4060` normal, `+0x4068` strong, `+0x4070` chance) and keeps its start value
  (`0x00BBC2A0` → `+0x524`); every frame the timer is put back to it while it runs
  (`0x00BBC310`), so the slow lasts as long as Blade Mode. Blade Mode is left, forced
  (`0x00B92BE0` at 100), when the energy is gone (`0x00BDA020` = 0, not in the prologue) or the
  timer is out. The exit clears the timer and Raiden's kind. Not ported: the `Et0006`
  effect placement (`0x00BBB050`, below), the marks on nearby `0xF0086` / `0xF0087` / `0xF0089`
  objects (`0x00BBC000`), the aim's −65° limit against `0x2070A`.
* **ZangekiNormal** (`0x00BB7550` / `0x00BF1190` / `0x00BCFEC0`): the aim only — no slow, no
  drain (`0x00BF24F0` is not called), no forced exit; Blade Mode lasts while LT is held.
* The chance slow (`0x00B89DB0`: 140 frames at `+0x40A0`, flag 1) is called by Raiden's own
  actions (behaviours in his action table `0x00C054D4`) — RAY's left-arm window
  (`0x00548800`) and `0x00B31B10` / `0x00B66210` / `0x00B66640` (paired event actions with a
  target; their action ids not identified) — not by the enemies.
* `DAT_01BEA094` bit `0x800` (the Strong mode without the slow, `0x00BBC0E0`; Zangeki's exit
  `0x00BD2F70`): only tested, no writer found in the exe's code (Ripper-Mode related), so
  taken as clear.
* **`Et0006`** (corrected 2026-10-12; earlier notes called it Chance's camera and took its
  class `0x01B35260` for `Et000d`, whose class `0x01B352A0` is a sibling, not a subclass):
  Raiden's Blade Mode effect object (`"zangekiEffect…"`, object `0x40006`, made by
  `0x00BF1BA0`, held in Raiden's `+0x4BC`). Every frame of Chance (`0x00BF89B0`) and of the
  event executes (`0x00BD7600`, e.g. the Zangeki jump's `0x00BF9C40`) `0x00BBB050` gives it
  the camera's frame, an offset 1.35 m up and the cut angle + 90° / aim pitch, and keeps it
  on for 10 frames; its update (`0x005CA350`) then starts one EST by its mode (0: `0xF0`, or
  `0xF9` in some phases; 1: `0xF1` — the mode `0x00BBB050` sets unless the normal slow;
  2: `0xEF`; 3: `0x5F` on the camera manager's object) and follows the placement; ten frames
  without a refresh stop it. `0x005CA330` scales its effects' size (2 at the Zangeki jump's
  set-up `0x00BCF000`, 0.65 at its enter `0x00BCDBC0`, 1 at its end `0x00BF9C40` and at
  Intercept's exit), not a camera time. **Ported** (2026-10-13, `player::et0006`,
  wired in `player_tick` / `player::fx::et0006_ops`): the pack is **core** — `0x005CA350`
  starts modes 0..2 through `0x00A8C930` with pack argument 0, which the manager names
  `CORE` (`0x00F4A7A0`; `0x00E00260` maps `0x7C0000` to 0), so the ESTs are core 240 /
  249 / 241 / 239; mode 3 is EST `0x5F` of the player's own pack on the player. The
  effects are parented to `Et0006` (request `0x004039A0` + `0x00E020F0(+0x4F0)`, no
  offset, scale `+0x8DC` = 1). Placement (step 2): P = the frame's position + (1.35 +
  `+0x8E4`) × the player's up (no player object: x / z + the offset, y = the offset's y);
  Q1 = rotation about the frame's x by pitch `+0x8C0` + `+0x8F0`; the look point P + 3 ×
  Q1·z; the up Q1·y rolled about the look direction by `+0x8C8`; the pose is the look-at
  `0x00DB6410` (z = look, x = up × z, y = z × x), also copied to `DAT_01D618E0`
  (`DAT_01D61920` = 10). The refresh `0x00BBB050` gives the frame = Raiden's world
  matrix, pitch = the aim pitch `+0x374`, roll = wrap(rad(`+0x3F8` + 90)), on, countdown
  10, mode 1 without a slow mode. Modes: init 1; the Zangeki enter `0x00BE5120` (first
  entry, slow mode) 0; `0x005CA1A0(2)` (the slashes' calls) is refused. Stop: countdown
  0 or off → step 3 → `0x00EAA6E0(1, 0)` the next update (the same update in phase
  0xD00, `0x00D467A0`). After a stroke (context `+0x568`) the refresh's offset is
  (`DAT_01D618B4`, `DAT_01D618B8`, 0): every slash set-up `0x00BB9F50` (the enters of Yoko /
  Tate / Cut) writes the clipped line's middle x / y × 1/900 there, and `ZangekiCut`'s exit
  leaves them; while `ZangekiCut` runs (`DAT_01D618D4`) with `+0x568`, P moves along the
  up by 1.35 + `+0x8E4` − y − x (both of `0x005CA350`'s vectors are the player's up)
  (2026-10-13, `blade::setup_offset`, `Et0006::slash_offset`). Not ported: the `0xF9` choice by the costume word
  `DAT_01BEA024` (not modelled; R-00's phase 0xA00 gives `0xF0`), the effects' time scale
  (world rate taken). Details: `docs/re/functions.md` (`0x00BB4C70` section).
* Chance's marks (`0x00BBC000`: objects `0xF0086` / `0xF0087` / `0xF0089` within `+0x574`
  woken by `0x00C5BC40(obj, 1)`) find nothing in R-00: no `ba0086` / `ba0087` / `ba0089`
  is placed in any `sta` room (checked with `mgrr-tool room` over ra00..ra45), so it is
  not ported. Intercept
  needs parts with flag 0x10, which no R-00 class registers (`enemy::lockon`); unreachable.
* `DeadStatePl0010` (`0x00B90E10` / `0x00B90EA0`): cuts off in the Zangeki context; Zangeki's
  execute leaves Blade Mode when the life is out (`+0x870` < 1, not in an event QTE) — ported
  as that exit; the death reaction `0xDA` comes from the damage handler.
* **Entry with LT** (`0x00B7A500`): LT held; inside a QTE area (`+0xF4C` / `+0xF58`) only
  after 15 frames held (`+0xF5C` > 14), so the area's own LT press comes first. The port's
  areas: RAY's part QTEs (`Controller::qte_area`, set by the boss module).
* **Intercept targets** come from the enemies' lock-on parts lists (`cLockonPartsList`,
  vtable `0x0166416C`; 0x70-byte `cLockOnParts`: flags `+0x08` (bit 0 active, bit 4
  Blade Mode target), bone `+0x04` and offset `+0x20` (`0x00C15010`), radius `+0x10`);
  `0x00C58E90` keeps the parts within radius + range that are on screen or within the
  yaw cone, nearest first. The Intercept state (`0x00BFF980`) pitches the aim at the
  first one (`0x00B8BB40`), keeps its position (`+0x580`) and sets `Et0006`'s effect
  scale by its distance (`0x005CA330`). The lists' feeding is not ported (the port has
  no lock-on parts yet), so neither is Intercept.
* Not R-00: **HugeCut / HugeHold** (Ripper Mode).
* **Aerial Blade Mode** *(exe, `docs/re/functions.md`)*: entered from the action jump /
  fall; `ZangekiReady`'s enter (`0x00BB8000`) marks it (`+0x188`) and zeroes the vertical
  velocity; Raiden falls with `Pl0000`'s integrator at his time rate; the stance is `0x13E`;
  touching down with no cut running starts `ZangekiLanding` (0x3F: `0x13F`, then the stance).
* **EventQte** (0x34; enter `0x00BCDBC0`, execute `0x00C05F10`, exit `0x00BCE980`,
  the event's set-up `0x00BE2090`): an event action calls `0x00B89C20` (return action
  `+0x3DF4` / step `+0x3DF8`, event `+0x3DF0`, target handle, `+0x3E00`), which sets
  action 0x46; its handler (`0x00B896F0`) sets the kind `+0x40C8` = 8 and asks for
  `Zangeki`, whose entry picks 0x34 for kind 8. The enter copies the event to the
  context `+0x330`, sets the context's flags by event (`+0xD8`..`+0xF0`), starts the
  Blade Mode slow for most events (`0x00BBC0E0` with ease 0.3) and asks for
  `ZangekiIdle` when `+0xDC` is set (`0x00B93090`), else Ready / Hold / Normal by the
  event. Each frame the event's own function runs (36 events; R-00 uses `0x24`, RAY's
  left arm: `0x00BFDBD0`, Blade Mode until the target `Et000d` sets `+0x87C`, then the
  slow off and `0xB` at priority 100). LT does not end it (`0x00BD2570` skips its exit
  for kind 8). `Blade::event`, `Controller::start_event_blade` / `end_event_blade`;
  the window that starts it is in `docs/bosses.md` (the left-arm QTE).
* R-00's event QTEs (checked 2026-10-12): 8 (the free-run Zangeki jump on `Et000d`,
  `zangeki_jump.rs`), 9 (the vault's Zangeki on `Et000d` `6062`, `zangeki_vault.rs`, see
  `docs/player.md` "Event QTEs 9 and 0x16"; the same aim on `Et000d`'s moving bone 0), 0x16
  (not R-00), 0x24 (RAY's left arm).
  0x24's execute `0x00BFDBD0` per frame (2026-10-13, `controller/event_arm.rs`): the aim
  `0x00BCF3E0(1, 1, 30, 30)` (`player::event_aim`, x87 traced): `+0x60` / `+0x64` −= the
  aim stick's x / y × 2e-5 (× the camera sensitivity factors `0x00DA7570` / `0x00DA7500`,
  1 at 5), `+0x64` within ± the context's `+0x108`, `+0x60` within ± `+0x104` (30° each,
  from `0x00B89C20`), 0 → 1e-4; then **Raiden** is placed from the target's bone 0 —
  `Et000d`, put at Raiden's position and yaw by `0x00B7DBE0`, its `9051` keeps bone 0 at
  its origin: he swings by `+0x64` about the bone's side axis on a 1.5 m radius around a
  point 1.5 m above the start, his up toward that point, his facing the bone's forward
  turned by `+0x60` about his up (`vtable +0x6C` / `+0x88`). Also `vtable +0x220(2.0)`
  (2 frames of invincibility), the aim pitch 0 (`0x00B8BB40(0)`); the drain, the
  Zandatsu check `0x00BE6620(…, 100)` and the 5 m reach (`0x005EDC60(5.0)` on `+0x38C` /
  `+0x390`) were already Blade Mode's. On the end Raiden takes `Et000d`'s rotation (0,
  yaw, 0) at his position (`vtable +0x7C`), the camera blend 0 / shake off
  (`0x00DA8810(0)`, `0x00DB3E80`), `Et0006 +0x8D0` = 0 and the R3 reset (`0x00DA0D70`);
  `Et0006` follows him every frame (`0x00BBB050`, Blade Mode's). The
  "camera" calls of the end and the set-up are the **character proxy's**: on
  (`0x008E6D00`), layer 6 (`0x008E5C50(6)`), `+0x1C0` = 1 (`0x008E0B70(1)`); the set-up
  `0x00BB4A90` clears it (`0x008E3C10`), sub-layer 0x1F, `+0x1C0` = 0 — the port's
  `pinned`. Not ported: `0x00E36AC0(0, 0)`, `_DAT_01BEA9A0`, the context's `+0x378`
  / `+0x500` / `+0x32C`, and the set-up's prologue prompt globals (`0x009C4BF0` < 3:
  `DAT_01D61384` = 0x10). **Intercept** (0x3E) is unreachable in R-00 (no flag-0x10
  lock-on parts).
* Not yet: Intercept, EventQte's other events, the
  slots' other events, the spine aim along the cut pitch (`0x00BBC8F0`; not effect objects, see `docs/re/camera_raiden.md` §1).

Blade Mode can be entered from idle / walk / run on the ground and from an attack's
cancel window.

## The exe's states *(exe)*

`StateMachineFactoryPl0010_create` (`0x00B91CC0`) builds ids `0x30..0x46` for Blade
Mode (vtable slot 2 = enter, 4 = execute, 8 = exit):

| Id | State | Here |
|---|---|---|
| 0x44 | `Zangeki` — enter `0x00BF1210`, execute `0x00BD2570`, exit `0x00BD2F70` | `Act::Blade`, `Blade::enter`, `exit_blade` |
| 0x43 | `ZangekiReady` (`0x00BE4C10` / `0x00BE4D00`): motion map 237 (`8010`) | `Phase::Ready` |
| 0x3D | `ZangekiIdle` (`0x00BE3E60` / `0x00BE3F10`): stance loop map 235 (`8009`) | `Phase::Idle` |
| 0x46 | `ZangekiYoko` (`0x00BE5C40` / `0x00BE6000`) | `Phase::Slash` (light) |
| 0x45 | `ZangekiTate` (`0x00BE5280` / `0x00BE5640`) | `Phase::Slash` (strong) |
| 0x31 | `ZangekiCut` (`0x00BE1500` / `0x00BE18E0`) | `Phase::Slash` (stick) |
| 0x40 | `ZangekiMove` (`0x00BB6E70` / `0x00BE4030`) | `Phase::Move` |
| 0x36 | `ZangekiHold` (`0x00BE2410` / `0x00BE2560`) | `Phase::Hold` |
| 0x41 | `ZangekiNormal` (`0x00BB7550` / `0x00BF1190`): the aim | `Blade::aim` |
| 0x34 | `ZangekiEventQte` (`0x00BCDBC0` / `0x00C05F10` / `0x00BCE980`): event `0x24` | `Blade::event` |
| 0x30, 0x32, 0x33, 0x35, 0x37–0x3C, 0x3E, 0x3F, 0x41, 0x42 | Chance, DatsuJump / DatsuShort (Zandatsu), Forbid, HugeCut* / HugeHold, Intercept, Landing, Normal, OnParts | subsystem 13+ |

`StateMachineContextPl0010_ctor` (`0x00BF1BA0`) creates the Blade Mode effect object
(`zangekiEffectDiskDummy`, the blade-plane disc).

## Time slow *(exe)*

The player owns one slow (`Pl0000 + 0x341C..0x3458`, `blade/slow.rs`):

| Field | Meaning |
|---|---|
| `+0x341C` | frames left |
| `+0x3420` / `+0x3424` | target world / player rate |
| `+0x3428` / `+0x342C` | current world / player rate |
| `+0x3430` | ease per frame |
| `+0x3450` | "chance" flag (Blade Mode entered during it slows harder) |
| `+0x3434` / `+0x3438` | active / slow-in sound played |

* `Pl0000_startSlow` `0x00B85350` (frames, player, world, flag, ease): replaces the
  running slow only if longer; the current rates jump to the previous targets.
* `Pl0000_updateSlow` `0x00BC27A0` per frame: timer down; current += (target −
  current) · ease; sets the time groups through `TimeManager_setGroupScale`
  `0x00E03A70` (group 0 = world rate, group 1 = player / world, group 2 = its
  inverse; an object's scale `Object_timeScale` `0x00E049B0`); plays
  `core_se_btl_slow_in` / `core_se_btl_slow_out` when the slow starts / stops; with the
  timer out the rates snap back to 1 (ease 0.1).
* `Pl0000_endSlow` `0x00B7AA80` stops it at once (Blade Mode exit).

**How the groups reach objects** *(exe, traced 2026-10-12)*: `TimeManager` (`DAT_01DD9160`)
refreshes its four channels each frame (`0x00E087F0`): channel `n`'s result is
`scale[n]` × the previous channel's running product × a spare factor, so the products are
cumulative: channel 0 = world rate `w`, channel 1 = `w · (p/w)` = the player's `p`, channel 2 =
`p · (w/p)` = `w` again, channel 3 (the default and the global speed) = `w`. Every speed
object (`0x00E03BD0`) = its factors × its channel's result, and each model / effect owner
holds one through a time group id (`0x00A4B150` binds the global handles: `DAT_01BE939C` and
`DAT_01BE9458` channel 0, `DAT_01BE9448` channel 1, `DAT_01BE944C` channel 2,
`DAT_01BE9450` / `DAT_01BE9454` channel 3; enemies and `BehaviorEmBase` use 2, bullets and
`BehaviorAppBase` 3, Raiden 1). So the world rate for everything but Raiden and `p` for his own
objects — what `TimeScale { world, player }` carries. Readers of the channel-0 result
(`0x00E03A90(0)`, ~45 callers: item drops, timers `0x005E2FE0` / `0x0085A0C0`, draw
updates) all take `w`. The camera: `0x00DAAEB0` / `0x00DC52A0` do ease two fields by `pow(0.1, w)` (`0x00FDC1F0` with the double 0.1 at `0x0163E130`), but **both are dead code** (traced 2026-10-12: no call, jump or pointer to either anywhere in the image), so the live
camera has no speed-dependent smoothing and the port's frame-based `follow_cam` matches it
(`docs/re/camera_raiden.md` 2d). The only live camera read of `w` is the override-slot
countdown `0x00DA9260`.

Blade Mode's use of it:

1. **Entry** (`0x00BF1210`) picks the mode from the running slow and
   `Pl0000_bladeEnergyState` `0x0085C0E0` (0 = prologue — the flag bit 31 of
   `0x01BEA090` — or no energy, 1 = energy, 2 = Ripper Mode): a running chance slow →
   *chance* (`+0x52C`); Ripper Mode or a running ordinary slow → *strong* (`+0x530`);
   energy → *normal* (`+0x528`); else **no slow** (real-time cuts).
2. **Ready** (`0x00BE4D00`): at motion frame `0xFE`.f0 (2) a short slow at `0xFD`
   (0.3) until frame `0xFE`.f1 (12), then the Blade Mode slow
   `Zangeki_startBladeModeSlow` `0x00BBC0E0`: 180 frames, ease 0.1, rates
   `0xFB` (player) / `0xFC` (world) of the mode's column: normal 0.8 / 0.4, strong and
   chance 0.8 / 0.04.
3. **Cuts do not re-arm it** (corrected 2026-10-12): the slashes' execute (`0x00BE6000`
   / `0x00BE5640` / `0x00BE18E0`) re-arm a slow only at slash frame 60, once, after the
   slash hit something (`SlashFirstHitSlot` → `+0x3E0`), when a slow runs with a world
   target below 0.1 (strong / chance): `0x00BBC0E0` for 5 × its time left, ease 0.3. The
   other re-arms (180 frames once `0x00BBBEF0`'s Zandatsu slow `+0x5CC` ran out) follow the
   Zandatsu branch (kinds 2 / 0xE / 8 with `DAT_01BEA090 & 0x80000800` clear: never in the
   prologue). `ZangekiChance` holds the timer anyway (`0x00BBC310`). Ready's exit
   (`0x00BD2460`) starts the 180-frame slow (ease 0.1) when it is left before frame 12.

Here `TimeScale { world, player }` carries the rates: Raiden's motion steps at the
player rate, the piece world at the world rate. Effects, enemies and the rest of the
world do not slow yet.

## Energy *(exe)*

* Fuel cells at `+0x3820` (current `+4`, max `+0xC`, disabled `+0x14` per cell):
  first cell `0xF0` = 400 (the energy bar), others `0xEF` = 280
  (`Pl0000_initFuelCells` `0x00BE8060`); `Pl0000_consumeEnergy` `0x00BC3000` takes from
  the **last** cell first; `Pl0000_energyTotal` `0x00BDA020`,
  `Pl0000_energyEmpty` `0x00BDA140`.
* Drain (`Zangeki_drainEnergy` `0x00BF24F0`, called from the Zangeki states' execute):
  `0xDC` per frame — 3.85 on Normal (2.8875 / 4.235 / 5.775 / 6.93 on the other
  difficulties, `Pl0000_battleParamFloat` `0x00B7EDD0`) × the drain factor
  `0x00BC4C20` (`Pl0000` slot 236): the weapon upgrade's column f3 (record `0x10E` + upgrade
  for the HF blade: 1 / 0.9 / 0.8 / 0.7 / 0.5 / 0.3), × `0x18D` (`+0x3410`, 0.24 on Normal,
  0.14 / 0.34 / 0.44 / 0.54) **while cell 0 is not full**, × the costume record (`0x179`..)
  and the mode record (`0x188`..), all read by `0x00B7EF20` (5-float records, columns ×
  `0x00B7EE70`). So the extra cells drain at 3.85 a frame and the last bar at 0.924.
  Not in the prologue, not in Ripper Mode. `0x00BC3000` also restarts the regen delay
  `+0x383C` = `0xE0` and sets `+0x3838` = 600; the regen (`0x00BE8330`, every second
  `0xE1` while cell 0 is not full) adds 0 with the retail data. Port: `player::energy`.
* Energy from hits: Raiden's hit callback `0x00BDA310` → `0x00BDA230(5)` when the result
  word has bit 0 and none of `0xC0202`, the record's `+0x8C` has no `0x10100000`, Raiden
  allows it (`0x00B7CDB0`: not in Blade Mode, no slow, not Ripper Mode) and the victim's
  (the handle at the record's `+0x120`) `vtable +0x23C` returns 1 (`0x004ED8F0`, inherited
  by every R-00 class: `Em0010`, `Em0020`, `Em0030`, `Em0200`, `Em020a`). RAY's take-hit
  (`0x00AFC7E0`; the roof's `0x0054F6A0`) relays each blow past its gates with the word 1
  (`vtable +0x198` = `0x00A8CDE0` → `+0x1A4`), so RAY gives energy like the soldiers; ×
  `0x00B8DCC0` / `0x00B8DD50` (1 without upgrades), then `0x00BDA1B0`: × `0xDB` (2.8 on
  Normal) × `0x18E` (2.2) while cell 0 is not full, not in Blade Mode → 30.8 a blow on the
  main bar, 14 into the cells.
* Empty → the slow ends and Blade Mode stays real-time.
* The regen / gauge state tick `0x00BE8330` runs every frame (`+0x910` frames,
  `controller/tick.rs`); the gauge state has no consumer in the port.
* The **prologue** has its own single gauge (`+0x3830` / `+0x3834` = 500) that
  Blade Mode doesn't drain, and its HUD (`cEnergyGaugeWhiteRaiden`, `docs/ui.md`) has no
  energy meter.

`--blade-rules auto|prologue|cells` (auto = prologue rules in player category 1, i.e.
R-00) and `--fuel-cells N` choose the rules; the HUD style is separate (`--hud-style`).
The capture uses `cells` on pa10 so the slow can be seen: **the real prologue has no
Blade Mode slow** (except during chance slows).

## Slash deflect window *(exe)*

Each slash enter (`ZangekiTate` `0x00BE5280`, `ZangekiYoko` `0x00BE5C40`, `ZangekiCut`
`0x00BE1500`) sets `+0x2C04` = 10 frames; `0x00BC44D0` (slot 245, pre-update) opens the
window (`+0x2C08`, Raiden's hit-volume set 3 on) while it is above 0 and closes it below 0,
and answers every attack record set 3 gathers (kinds other than 0, 1, 2, `0x1B0`, `0x147`)
with `0x2000` (deflected). Port: `player::controller::cut_deflect`; the rifle rounds
(`enemy::gun`) are deflected while it is open when they touch set 3: Raiden's
"MISSILE_" defence capsule on bone 0, 1.9 m long, radius 0.9 (`0x00C02660`,
`attack_collision::MISSILE_DEFENSE`). Not ported: the melee attackers' answers to `0x2000`.

## Cuts *(exe)*

* **Angle lists** (filled at `0x00BF1210`, `+0x318` / `+0x31C`, cycled per press):
  horizontal (Yoko) 90, −67.5, 67.5, −90, 81, −112.5, 78.75, −85.5, 119.25, −101.25,
  51.75, −108, 103.5, −96.75°; vertical (Tate) 158, 5.4, −153.4, −9, 154.55, −13.5,
  −141.9, 14.2, 153.4, −4.5, −153.4, 1°.
* The indices (`+0x308` Yoko, `+0x310` Tate) start over unless the cut follows the same
  kind directly (`+0x30C` / `+0x314` = 1 from the slash's exit `0x00BB88D0` / `0x00BB8640`,
  counted down by `0x00BD2570` the next frame) or past 100.
* `Zangeki_angleToScreenLine` `0x00B92AF0` (Yoko): the line (±1000, 0) rotated by angle +
  90°, its direction from bit 0 of the **Tate** index `+0x310` (an exe quirk: Yoko cuts in
  a row keep one direction). Tate's `0x00B92A30`: (0, 1000) → (0, −1000) rotated by the
  angle, always. The stance's button cut `0x00BBAD20`: (0, −1000) → (0, 1000) rotated by
  `+0x3F8`.
* Chains *(exe, 2026-10-12)*: Yoko / Tate keep presses (`+0x4C` / `+0x48`) until the gate
  (frame 11 and the hit wait) opens, then ask Yoko and Tate at 80 (Tate, asked last, wins)
  and a free cut at 50; their motion's end asks Idle at 25 (slot 5 `0x00BB8850` /
  `0x00BB85C0`). `ZangekiCut` decides once inside its window (frames 5..30, or all along
  after a stroke `+0x568`): stroke, flick, strong, light; at the gate stroke / flick at 60,
  buttons at 80, else this frame's free cut / presses at 50; the hold from frame 35 (or
  `Flag0` bit 0 with fewer than two strokes) with the stick off centre at all; its end
  asks Idle at **100** (`0x00BB2B40`). Yoko's `EntryCutTarget` code clears its frame-45 flag
  instead of its gate, so Yoko has no 5-frame hit wait (kept). Ready's slot 5
  (`0x00BB8110`) asks Idle at 25 at its motion's end; without a slow, `Flag0` bit 0 lets
  the hold in before frame 12.
* The Zandatsu branch of the slashes (`0x00BE6000` / `0x00BE5640` / `0x00BE18E0`): with
  Raiden's kind `+0x40C8` 2 / 0xE / 8, `DAT_01BEA090 & 0x80000800` clear and a datsu
  target made (`+0x3E4`, `DatsuTargetCreateSlot`) or a Kogekko ball (`+0x3E8`), at slash
  frame 12 the datsu-in (`0x0085C270`: `DAT_01DC08BC` = 1, `core_se_btl_char_datsu_in`,
  `+0x3E4` = 0, context `+0x2F4` = 1) and the Zandatsu slow (`0x00BBBEF0`: 60 frames at
  0.01, 50 / 0.025 with its flag, ease 0.3, `+0x5CC`). Not reached in R-00 (checked
  2026-10-12): bit 31 is the prologue flag, and the datsu registration `0x00C5ABE0` refuses
  every target in the prologue anyway; no Kogekko. Not ported.
* Not ported (not reached in R-00 or not traced): `Et0006`'s mode / on flag
  (`0x005CA1A0(2)`, `+0x8D0`), the per-hit call `vtable +0x214` (`+0x408C..+0x4098`), the
  `+0x300` input-idle flag, `+0x40BC`, `+0x500`.
* `0x00B8C400` (Ready / Idle / Hold executes, once per Blade Mode entry: `+0xBFC` is set
  by the entry `0x00B7E090`): for each of the classes `0xD0800` / `0xD0801` / `0xD0802`
  (`sd0800`..`sd0802`), the nearest one within 5 m whose direction from Raiden has a dot
  ≥ 0.3 with his forward sends the enemy manager (`0x00C209F0`) `vtable +0x14(0xB)`. No
  `sd` object is placed in any R-00 room (`mgrr-tool room` over ra00..ra45) and the ids
  appear nowhere else in the code: not reached in R-00, not ported.
* The plane effect `0x00BD5700` (effect `0x5F` with bit 1, `0x60` with bit 2: Raiden's
  root + 1.35 m up + 3 m ahead, turned by the line angle + π about Z, the camera angles
  `DAT_01BEA3B0..B8` and π about Y) is called by the slashes only when the context's
  `+0x520` is set; its only writer with a non-zero value is the forced Blade Mode set-up
  `0x00BDA7A0`, whose caller `0x00BE8F00` has no reference in the exe (Zangeki's exit
  clears it and stops effect `0x5F`). Not reached in R-00, not ported.
* The cutter's matrix (`0x00BBC390`, every frame of Yoko / Tate / Cut): see "The cutter
  and the debris" below; the cut is made in this frame (`blade::cutter_frame`): no shift
  by the line's middle (the set-up's and the plane effect's frame has it).
* `0x00BBC7F0` (exit hook of Chance / Normal / EventQte / OnParts): clears the Zandatsu
  flag `DAT_01DC08BC` (set by `0x0085C270` with the prompt) unless the next state is
  Datsu 0x32 / 0x33; its one reader is the UI (`0x00D2DD30`, not traced). The port's 奪
  display follows the Zandatsu act (`ui::combat`).
* `0x00BE4030` (`ZangekiMove`'s tail): writes the guide plane `DAT_01D618E0` (Raiden's
  rotation × aim pitch × roll angle + 90°, raised by the plane height) with life
  `DAT_01D61920` = 10 (`blade::move_plane`). The cut-object handler `0x008C3C70` cuts
  from it while the life is above 0, else from the camera.
* `0x00B89F80` (leave check, input 0x45): forced leaves and holds that R-00's free play
  never reaches, then `!0x00B7A500` (Blade Mode no longer wanted); the port leaves on
  `blade_wanted` going false.
* `0x00BBC960` (the Datsu states' exits `0x00BCD390` / `0x00BCD870`): Raiden's rotation
  set to (0, yaw, 0) (`Controller::level_rotation` at the Zandatsu's end).
* `Zangeki_playSlashMotion` `0x00BD3AF0` (ported, `blade::slash_motion`): the line's
  ends are pushed 100× out and clipped to a 1000 circle; the angle is `acos` of the half
  line against +x (negative running up the screen) + 90°. The blend set `0x00BB9B10`
  ("GroundSlash" / "AirSlash", ten units on a ring blend node) is set up at that angle.
  With the clipped middle within 100 of the centre the set plays alone at weight 0.99;
  else the sector motion (±30° windows, the screen half picks the variant, map ids
  `0xF2..0x107`; in the air `0xFC..0x107` → `0x126..0x131`) plays at weight
  distance / 900 (at most 1) and the set at the rest; an angle in no window plays the set
  alone. The ground flag is the caller's (`0x00BE5C40`: context `+0xE4`, `0x00BBC850`,
  `0x00BBB570`, `+0x188`): ground with `+0xE4` (only events 6 / 12 / 18 / 29 set it in
  `0x00BCDBC0`), else unless `0x00BBC850` (kind `+0x40C8` 9 / 0xC / 0xD / 0xF, handle
  `+0x404`, not standing, or `+0xE0`, which of R-00's events only 0x16 sets); the
  `+0x188` test is moot. The `+0x404` handle is taken as the Zangeki jump's `Et000d`
  (*inferred*). Root motion (2026-10-13, `motion::slash_root`): the blend nodes'
  `0x00E2ED00` / `0x00E2EB40` average their children's root results by weight
  (normalised by the sum), so the slash's root is (w_sector·d_sector + Σ wᵢ·dᵢ) / Σ w;
  Kind `+0x40C8` = 0x13 halves the slash nodes' speed (`0x00A96030(…, 0.5)`), but 0x13
  (a RAY QTE area's kind, given by `0x00B7E090`) does not last to a slash on the traced
  paths: Zangeki's enter `0x00BF1210` gives it OnParts (with a handle) or Normal, whose
  enters set the kind to 0xF (`0x00BB75F0`) / 1 (`0x00BB7550`); not ported.
  `0x00E25500(1/30)` fades out Raiden's `Animation::HandIk` post-control (`+0x3BF0`,
  ctor `0x00E2CD70`; faded in at once by `ZangekiMove`'s enter `0x00BB6E70`, out at once by
  the Zangeki exit `0x00BD2F70`); ported 2026-10-13 (`player::hand_ik`, section "Hand
  IK" below). The ground
  flag now takes OnParts' kind 0xF (`0x00BBC850`): a boss part's slashes use the air set
  (`Blade::on_parts`, 2026-10-13); `0x00BBC850`'s other users (the idle / ready units) do
  not yet.
* Timing: the cut happens at slash frame 5 (`+0x70`), the next cut may start from
  frame 11 (`+0x38`) and 5 frames after a cut that entered a target (`+0x8C`); presses
  in between are kept (`+0x48` / `+0x4C`, `ZangekiCut` `+0x54`).
* Sword swings outside Blade Mode cut too: the prologue's attacks carry the cut flag
  (`Pl0000_buildAttackHit` `0x00BE6E90`: battle parameter bit 0 → hit flag 0x10000).

The **cut plane**: the plane of `0x00BD43F0` (below), its cutter's request radius 3 m
(Zangeki enter `0x00BF1210`) or 5 m in the event QTE (`0x00BFDBD0`). A sword
swing cuts with the plane its blade sweeps between two ticks (one cut per swing).

## Camera *(exe data)*

`CameraFactorGranular.bxm` `SlashAim*`: eye (−1.11, 1.45, −2.14), target (0, 1.26,
2.5) in Raiden's frame, fovy 28°, eased in over `SlashInterTime` 40 frames
(`follow_cam::aim_view`, smoothstep: the `SlashInterAccRate` curve is not used).
Raiden turns to the camera's yaw on entry; the right stick aims instead of turning the
camera.

## Look and sound

* SFX *(exe)*: `core_se_btl_zangeki_in` / `_out` on entry / exit, the slow's
  `core_se_btl_slow_in` / `_out`; music `bgm_Zangeki_Enter` / `bgm_Zangeki_Exit`
  (posted as Wwise states, `0x00B92D70`) switch the stage BGM's Blade Mode layer;
  the slash motions' own `SeTrack` swishes / voice.
* Cut objects: the `DRInfo` level-0 `SeId` (e.g. `core_se_brk_tree_m` for palms),
  except `_exp_` explosions (cars blow up from damage, not cuts); one blade hit sound
  per cut by material (*inferred*: `core_se_hit_wood_solid` / `_metal_hollow` /
  `_metal_pipe` / `_metal_solid`; the game picks it from the collision surface).
* Screen: the tone belongs to the **slow**, not to Blade Mode *(exe)*:
  `Pl0000_updateSlow` (`0x00BC27A0`) starts its screen effect when a slow begins (with
  `core_se_btl_slow_in`). So the prologue's Blade Mode (costume 14, no slow,
  `0x0085C0E0` → 0) keeps the stage's colours, while the Custom Body's (world at 0.4)
  is toned; the parry and Zandatsu slows tone the screen in both. No per-costume Blade
  Mode layout or effect exists (the Blade Mode enter effect, EST 0 or 2 by
  `FUN_00BD9220`, depends on the slow mode; the prologue UI variants are only item /
  radar / enemy target / weapon info). The port's own blue `filter00` tone
  (*inferred*) was removed 2026-10-13 (owner report; no exe source): the look is the
  core 000 / 002 effect only. A thin glowing line along the cut through the aim point
  stands in for the exe's blade-plane disc effect. So Blade Mode **with energy** (fuel-cell
  rules, energy left: `0x0085C0E0` → 1) is slowed and plays the slow's sounds;
  **without energy** (an empty bar, or the prologue, which has no energy system) it runs
  in real time with the stage's colours. Neither shows the 斬 kanji (`hud0001`): only a
  chance slow does (`docs/combat.md` "Battle HUD").

## What can be cut *(exe data)*

* **`<id>_DRInfo.bxm`** inside the object's DAT (read at `0x0092B4E0` /
  `0x00928E90`): `DamageRigidList/DamageRigid/Lv0..Lv4`, each level with `Hp`,
  `ColList/Col@name` (collision bodies), `MeshList/Mesh@name` (meshes shown),
  `EffId`, `SeId` and a `Command` (`DamageRigid_readLevelCommand` `0x0092AEB0`:
  `RECONST`, `DELAL`, `RTIME`, `CUTOFF`, `BULLET`, `DEL…`). An object with one is
  breakable / cuttable. The uncut model = `Lv0`'s meshes; later levels' meshes are the
  destroyed variants (the burnt car `bm0080_2`, the palm stump `miki_02`) and are
  hidden. R-00 pa10: 40 of the 45 placed objects, 11 models — the cars
  `bm0080` / `bm0084` / `bm0085` (with `css` materials), the palms `bm00b3` / `bm00ba` /
  `bm00bb` (`CUTOFF`), and `ba0050`, `bm0020`, `bm0053`, `bm0061`, `bm0065` (`DEL`).
* **What is cuttable** is the exe's cut-control rule, not the `DRInfo`: every stage
  object's init (`0x00AA94C0`) first calls `0x009FD240`, which gives the object a
  `ModelCutCtrl` (`+0x370`) when its model has cut data — the WMB4 section at header
  `+0x6C` (`0x00A0F9D0` sets the model data's `+0xD8`) — and a radius (the largest
  half extent of the WMB box, `+0x1C`, × the matrix's largest axis, `0x00A13390`) of
  at least 0.1 (*not traced*: the exe tests the radius only while the model's `+0xCC`
  count is positive; the port always does); `+0x4A0` bit 3 makes it uncuttable (no
  writer for stage objects found). The cut control's **boxes** (`0x00A1A1F0`) are the
  cut section's box table (+0x38, 0x58-byte records: centre, three axis rows, half
  extents at `+0x30`) grouped by the bone table (+0x40, 12 bytes: bone, first box,
  count): `mgrr_cut::wmb::CutData`. R-00 pa10: 43 of the 45 placed objects (cars, palms,
  pipes, `ba0050` / `ba0053`, `bm00b0`, `bm00c3`; the last three have no `DRInfo`); one
  box per object except `bm0053` / `bm00bb` (3) and `bm0065` / `bm00c3` (2).
* **`<id>_param.bxm`** (`ObjCustomData_read` `0x00A12B20`, the stage object's init
  `0x00AA94C0`; a flag is set when its node exists): `Carry`, `CutZanMode` (`+0x8AC`:
  the cut receiver `0x00A8F780` takes only requests with the force word `+0xEC` — Blade
  Mode's cutter forces, sword swings do not, *inferred*), `NeedlessApplyRigidBody`,
  `InstallationKeyframed`, `InstallationFixed`, `ZanTargetDisp` with `ZanTargetRad`
  (10) / `ZanTargetEnableRange` (3.0) / `ZanTargetHomingRange` (1.0) (a Zandatsu
  target marker on the object), `EnemyNoBreak` (`+0x9F8`: written, never read in
  0x00400000..0x01000000): `blade::objects::ObjParam`. R-00's objects use none of
  the cut flags.
* **`DRInfo` damage** (`0x0092B680` hit, `0x0092BCD0` update, commands `0x0092AEB0`):
  a hit locks the entry for 20 frames; damage carries over the levels; a level at 0
  plays its `EffId` (an EST of the object's pack) and `SeId`, keeps the max `EffKt` as
  the effect timer, runs the next level's commands and enters it when it has meshes or
  bodies, else the entry ends. Commands: `MDEL` (all levels off), `DEL` + 2 hex
  (frames, then hidden; deleted once the effect timer ran out), `DELAL` + hex seconds
  (fade), `TIME` + hex (seconds) / `RTIME` + hex (random frames) to the next level,
  `CUTOFF` (shadow off). R-00: the cars break at 5 (explosion, then `DEL00` is not
  reached: level 1 has no meshes), the pipes / signs at 1–2 then `DEL`, the palms at 1–5
  then `CUTOFF`. Port: `blade::objects::DamageWork`, fed through `blade::ObjectHits`
  (no R-00 source pushes there yet: the sword's hits on stage bodies and explosions are
  not wired). Not ported: the entry flags, the levels' collision bodies, `CommandList`,
  `RECONST` / `HITDYNA`.
* **Cut-surface material**: 596 WMB materials use `css00_*` / `css01_*` shaders —
  always the model's **last** material and drawn by no mesh. Its albedo is an atlas of
  three orthographic cross-section views of the object (a large side view on top, the
  front view bottom left, the top view bottom right); the css shader's constants
  (from c40: colour, a heat-glow `sectionParam` block) make the orange glowing edge.
  `mgrr-tool materials css` lists them.
* **`pl0010_battleParameter.bin`** (`mgrr_formats::battle_param`): `u32` count, then
  76-byte records: id, 6 × i32, f0..f3, u32, 4 × per-difficulty f0, 3 × u32. Read
  through `Pl0000 + 0x754` (`Pl0000_startup` `0x00C02660`).
* **`.sop`** (on enemies, e.g. `em0010.sop`): not decoded — likely enemies' cut
  parts / Zandatsu data (subsystem 13).

The engine's own cutter *(exe; core ported 2026-10-12 into `mgrr-cut`)*:
`MeshCut_createCutMeshData` `0x00977DD0`, `MeshCut_cutModel` `0x00978340`,
`ModelCutCtrl_execute` `0x00A1A540`, `ModelCutCtrl_createCutObjects` `0x00A1BAF0` (cut
parts handed to Havok), `ModelCutCtrl_callCutFaceEffect` `0x00A1C5B0`; a 30 MB `CUT WORK`
heap (`Mem_createWorkHeaps` `0x00A1E6F0`); `DebrisExplodeParameter_read` `0x00943B10`.
The cut job (`0x00A1CD90`) runs 22 stages over jobs of four kinds (`0x00A1AB40`): cut
parts (0x80-byte records, collision), cut clusters (0x98-byte records, render), per-box
caps and the render cap meshes.

Render-cut set-up (traced 2026-10-19, `mgrr_cut::render_cut`): `0x00A1B2B0` folds each
box state into its cut group (`0x00971FC0`: unset takes the box's, a different one makes
2), abandons the cut when no group is in state 2, then sets up each cap mesh
(`0x00981360`: one 0xB0 record per view set when its group is in state 2) and each
cluster (`0x00980A70`: state from its cap mesh's render cut; in state 2 every index less
the vertex start must lie in the vertex run, as for parts in `0x009740F0`), then sends
entity signal 0xE (0) and 0x11 (1/12) and `0x00E5CA80(obj, 9.0)`. Failures notify the
cutter when request `+0xE4` is set and the class is 0x2xxxx but not 0x20180. Workers of
`0x00A1AB40`: kind 0 `0x00A1A8E0` (8 part stages), kind 1 `0x00A1A980` (8 cluster
stages), kind 3 `0x00A1AAA0` (7 cap-mesh stages), kind 4 `0x00973F30` (box fit
`0x00A0E000` of each new piece: axes from `0x00A05210` / `0x00A055D0`, not traced).
`0x00A1BAF0` spawns `CutParts` (owner `+0x360`) then `CutModel`; parts need a model id
and an unblocked request. `0x009FD240` sets the object's `+0x364` 0x400000 unless
`+0x4A0` bit 3 (the creation descriptor's word, `0x00A005F0`; only reader of bit 3).

## Slicing (`mgrr-cut`, follows the exe's MeshCut)

`slice(mesh, plane, opts) -> SliceResult { above, below, loops, cap_triangles,
cut_faces, caps_dropped }`:

1. **Sides** (`0x00970120` / `0x0097A740`): d = n·p − D; d > 0 is above, d ≤ 0 below;
   only |d| > 1e-5 decides whether a triangle is cut.
2. **Split** (`0x009702E0` / `0x0097A8D0`, `0x0096F200` / `0x0096F360`, `0x0097DF20`):
   every split triangle makes its own points (records of corner a, corner b, t; the
   two triangles of an edge do not share one): t = (D − n·Pa)/(n·(Pb − Pa)) for the
   walked edge a → b, 0 when the denominator is under 1e-5, clamped to [0, 1]; the
   corners are walked, the split point goes to both side polygons, a 3-gon stays one
   triangle and a 4-gon becomes (0,1,2),(0,2,3). Attributes are lerped (`0x0097DD90`:
   packed normal / tangent renormalised, UVs, colour rounded per byte); the skin
   (element 0x30, `0x0097AED0`): a's weights × (1 − t), b's × t merged by bone, the
   four largest (none under 1/255) normalised and written smallest first, each byte
   truncated from w × 255, the largest taking the rest of 255. No sliver filter.
3. **Cap loops** (`0x0097EAA0`, `0x0097E930`, `0x0097EC70`): segments of length² ≤
   1e-10 are dropped; each end links to the nearest free end of a later segment (no
   distance limit; a failed link = no caps); at most 16 loops per cap group, loops of
   ≤ 2 points dropped, repeated points skipped. The points are in the cutter's frame
   (`0x0097DF20` transforms them by the cutter's `+0x40`, the inverse of the plane
   matrix `0x00D8B880` keeps): x = the matrix's X row, z its Z row
   (`CutCommand::frame`; R-00's command uses the line angle + π, so the exe's X is
   −swing).
4. **Holes** (`0x0097C180`, `0x0097C4A0` / `0x0097C2F0`, `0x00D8D890`): per loop the
   plane-frame bounds, the winding flag and the half extent; two loops whose bounds
   overlap pair as outer (larger half) + hole when every hole point passes the odd
   crossing test against a segment to 2·outer max; one hole per outer loop.
5. **Ring + ear clipping** (`0x00979E80`, `0x0097EDC0`, `0x0097F600` = `0x00972A10`,
   `0x0097F0B0`, `0x0097F2A0`, `0x0097F3E0`, `0x0097F590`): a hole is bridged at the
   closest point pair (duplicated bridge points); clipping starts at the node farthest
   from 2·max, an ear needs negative area and no other point inside (1e-5 barycentric
   margin), ears with a ≤ 1e-10 edge are removed without a triangle, degenerate corners
   (|area| < 1e-5) are removed after a full turn, and the third turn ends it. The exe's
   caps can leave T-junctions, so the pieces are not always closed.
6. **Cap groups** (`0x00A1B2B0`, `0x00980A70`, `0x00981860`, `0x00981360`,
   `0x009814C0`): the cut data's clusters (table 3, `0x00A0ED40`, 0x3C-byte records:
   centre / half extents, cap mesh `+0x18`, WMB batch `+0x1C`, bone set `+0x20`,
   material `+0x22` (the batch's, as in the WMB batch data), a byte `+0x24`, an array
   offset `+0x28`, vertex start / count `+0x2C` / `+0x30`, index start / count `+0x34`
   / `+0x38`, relative to the batch) are cut one by one; each cap mesh (table 4: WMB
   mesh index `+0`, cut group `+4`, view set `+8`, cluster lists) caps each of its lists
   as one group: the clusters' segments together, the 16-loop limit per group, the cap
   mesh's view set; a cap mesh whose set is out of range keeps no views and its groups
   get no caps (the R-00 car's windows).
   **Cut groups** (table 0, header `+0x00` / `+0x04`, 8-byte records: name offset, two
   `u16` no cut function reads; `0x00A0E8D0`): the cut control keeps per group an enable
   flag (1 at load, `0x00A1AF00`; switched by name by `0x00A1BD80`, called from entity
   code) and a state per cut. Each cut box (WMB box `+0x3C` = its group, `0x00974AA0`)
   points at both. `0x00A1C430` sets every group to 3; `0x00974900` gives a box of a
   disabled group state 3, a box whose bone is not found −1, else its test state 0 / 1
   / 2 (after the cut, `0x00971ED0` / `0x00973EE0` / `0x00973C90`, the fold of its parts'
   states); `0x00971FC0` (start of `0x00A1B2B0`) turns a group to 2 for any box state
   other than 3 and −1. With no group in state 2 the render cut is abandoned
   (`0x00A1B2B0`); otherwise each cap mesh's cut (`0x00981360`) and each cluster's record
   (`0x00980A70`) take the state of the cap mesh's group and only state 2 gets cut work
   (`0x009814C0`, the job dispatchers `0x00A1A890` / `0x00A1A840`). Ported
   (`CutData::group_states`, `box_state`, `fold_groups`, `cap_groups_with`,
   `CapGroups::cluster_uncut` / `none_cut`): flags all 1, bones taken as found.
   **Box states after the cut** (`0x00971ED0`, `0x00973EE0`, `0x00973C90`): the box test
   also flags whether the plane crosses the box (box `+0x24`, before the reach and face
   tests); every crossed box gets state 2 and its parts' work, then the fold of its parts'
   states: from 3, parts in 3 skipped, the first other state taken, a different one → 2,
   a part without vertex data → −1. A part's state (`0x00971360` → `0x00970600` →
   `0x00970120`, `wmb::part_state`) is 0 / 1 / 2 by its vertices farther than 1e-5 above /
   below, 3 when none is. So a box whose parts all lie within 1e-5 of the plane ends in 3
   and its group stays 3 (`0x00971FC0`); with no other group in 2 the render cut is
   abandoned. The parts (`wmb::CutPart`): section `+0x30` / `+0x34`, 0x30-byte records
   (centre, half, part buffer = its box `+0x18`, `+0x1C`, vertex start / count `+0x20` /
   `+0x24`, index start / count `+0x28` / `+0x2C`, `0x00A0F440`); the part buffers:
   section `+0x28` / `+0x2C`, 16-byte records (vertex data offset, index data offset, two
   counts, `0x00A0F390`), 16-byte positions; a box's run is WMB box `+0x50` / `+0x54`
   (`0x009740F0`). On the R-00 props each box has one part. The game does not yet run
   the per-cut fold (its cutter gate stays `in_cutter_boxes`).
   **Uncut clusters** (`0x00980C50`'s other branch, kept whole): the piece build (step
   10) puts each in its cap mesh's piece of side 3, its own model: `SliceResult::whole`
   (`CapGroups::uncut_models`). R-00's props have one group `CG_DEFAULT` holding every
   box, so every cluster is cut.
7. **Cap look** (`0x0097F830`, `0x0097C5A0`, `0x0097CAD0`, `0x0097C8E0`): the cap's normal
   is Σ e2×e1; the cut-surface view with the largest |n_view·n| is picked (within 0.017:
   the plane nearest the cap's bounds centre); UV = ((q·U)·su, (q·V)·sv) with q the
   point projected on the view plane minus its origin; the cap tangent is U with w =
   sign((n×U)·V); the material is the view's (0xFF = the model's `css`). The views are
   WMB cut-data table 2 (`0x00A0EC70`, 0x40-byte records) chosen through table 4's cap
   meshes (`0x00A0F210`); without views the atlas box projection stays (*inferred*).
   Cap vertices (`0x0097CB90` → `0x0097A000`): the view UV in both UV sets (elements
   0x100 and 0x200), colour 0xFFFFFFFF, the split point's skin, the side's normal.
8. **Per-box caps** (job kind 2 of `0x00A1AB40`, `0x00A1AA20`: `0x00974790` /
   `0x009722C0` / `0x00972150` link, `0x009732F0` / `0x009723C0` one loop from the first
   segment, `0x00970C80` bounds and winding, `0x00973370` ≥ 3 points, `0x009734F0` /
   `0x00972BF0` reversed when the winding flag is set and ear-clipped, `0x00970E30`
   Σ |det| / 6, `0x00971120` into the two pieces' collision meshes, (c, b, a) on the
   first): the cut parts' (collision) caps, `mgrr_cut::cap::box_cap`. Not used by the
   game: its pieces' collision is a convex hull. The segments: a box owns a run of the
   0x80 cut parts (WMB box `+0x50` first part, `+0x54` count; runtime box data
   `+0x40` / `+0x44`). Part job 0 (`0x00971360` → `0x00970600`) takes the part's vertex
   sides (`0x00970120`) and, when cut, its split records (`0x009702E0`, two per split
   triangle, counted at part `+0x5C`); `0x00973C90` (stage 1) sums its parts' counts and
   gives each part a slice of two shared 16-byte point buffers, in part order (part
   `+0x54` / `+0x58`); part job 1 (`0x00971440` → `0x009707E0`) lerps the split points
   into them (the second set transformed by the cutter matrix, with bounds); `0x00974640`
   hands the box's buffer to the link step, which reads segment i as points 2i, 2i + 1
   (`0x009722C0`).
9. Cut faces (`0x00977C00`): one per cap, at the centre of its bounds, normal ×−1 on the
   below side.
10. **Piece build** (`0x00A1A540` → `0x00974F40`, `0x009773C0`, `0x009764D0`): each
   cluster record gets two 0x20-byte entries (cut control `+0x28`, `0x00974F40`): state 2
   → sides 0 and 1, state 0 / 1 / 3 → one entry of that side, else none. Per cap mesh
   (`0x009773C0`, by its state): 0 / 1 / 3 → one piece of that side, 2 → pieces of
   sides 0 and 1 (`0x009772A0`: piece `+0x34` cap mesh, `+0x38` side, `+0x40` cut flag,
   bounds max `+0` / min `+0x10` = the union of its clusters'). The piece takes per
   cap-mesh list a 0x18-byte header (`0x00976060`); each listed cluster's entry of the
   piece's side is pushed to the front of the header's chain (so the chain runs in
   reverse list order) by `0x00980430`: a cut record's side sub-meshes (`0x0097E810`,
   count += the side's 0xB0 records) or the whole uncut cluster (`0x0097BAF0`, count
   += 1); both add the cluster's material to the piece and flag the joints whose
   `+0x28` array entry is > 0 in the slot. Then the list's caps (`0x0097D4A0` →
   `0x0097CDD0`): the header keeps the list's cap array, and each cap with a view
   (`+0x8C` ≠ −1) adds the view's material and one cluster. Pieces gather in slots per
   cut group and side (side 3 in the side-0 slot, `0x00974E50`); every slot with pieces
   is a model (`0x009764D0` / `0x009753E0`, slot order), joined with a slot of the
   group's parent (`CutGroup::link[0]`, `0x00976410` → `0x00976320` / `0x00975270`):
   with both groups enabled, the parent's slot of the same side whose pieces' bounds
   overlap (`0x009751A0`, `0x00D8D820`, inclusive); with one disabled, by the sides'
   split and the joint `link[1]` flagged in the parent's slots (`0x00975200`, not
   ported). So with flags 1 a side-3 slot never joins a cut group's pieces. Ported for
   the uncut clusters (`uncut_models`); the cut groups' models are not: the port joins
   every group's side 0 into `above` and side 1 into `below` (one group in R-00). A
   cluster in no cap-mesh list is in no piece in the exe; the port keeps it (*inferred*).

Meshes without cluster tags (enemies, test meshes) are one group without the limit,
drawn with the first cap mesh's views or the box atlas (*inferred*).

**Re-cut caps.** The exe gives each piece model new cut data (`0x00977DD0`, the entries
whose model `+0xC` matches, in cluster order): per cut cluster record and side,
`0x0097E150` → `0x0097BD80` turns each 0xB0 sub-mesh of that side (the cluster's part
on that side, not a cap) into a new cluster copying the record's own cluster (bone set,
material `+0x2A`, bytes `+0x2C` / `+0x2D`, the array via `0x00975790`) with the
sub-mesh's vertex / index ranges; an uncut cluster is copied whole (`0x009796D0` →
`0x009768F0` / `0x00975960`). The caps (`0x00976640` → `0x0097A2B0`, per list header,
per cap with a view) become new clusters copying no source cluster: the piece's cap mesh
and side, the view's material (`+0x3C`), the cap mesh's `+6` as bone set, the cap's
vertex / index counts, no array. Each new cap-mesh list (`0x00976C70` → `0x00975AE0`)
holds the chain's clusters (reverse list order) and then the list's caps, so a cap is
re-cut in the same cap group as the clusters it closes. The port keeps the original cut
data and tags cap triangles with a cluster of their own list (the first whose group is
that list), so they re-cut in that cap group with its cap mesh, cut group and view set.
`0x00975790` (inside `0x009768F0`) only sets the new batch record's array: none → a
zeroed one of the model's joint count, flag `+0x1A` clear → shared, else copied; then
it adds the entries to the model's per-joint totals.

**Cluster fields.** `+0x22` is the batch's material (equal to the WMB batch data's on
the R-00 props): the piece's batch records take it (`0x00975960` / `0x009768F0`, record
`+8`) and `0x0097BAF0` / `0x0097E810` add it to the piece mesh's material list
(`0x00A19D10`). `+0x24` goes to the piece batch record's byte `+0xD` (runtime `+0x2D`;
`+0x2C` is 0); the cut does not read it. `+0x28` is a `u32` array (0 on the props)
copied to the piece's clusters (`0x00975870` / `0x00975790`) whose entries > 0 flag
that joint in the piece's slot (`0x0097BAF0` / `0x0097E810`); a disabled child group's
pieces join the parent piece holding its joint `link[1]` (`0x00975200`). What a joint
is in the model is *not traced*. The cap mesh `+0`: the WMB mesh index
(the batch data's mesh); `0x00A06F70` returns the model's 0x50-byte mesh record (model
data `+0x64` / `+0x68`), kept at the cap-mesh cut `+4` (no reader found); out of range
fails the cut control's set-up (`0x00981860` → `0x00A1A330`).

Tests: cube halves (volumes), re-cuts, planes through vertices, an annulus with its hole,
the exe split, view pick / UV, the 16-loop limit, skin merge, cap groups, the cut-group
gate, the per-box cap, and (ignored, needs the install) the R-00 car `bm0080` (75 clusters; 19 groups cut,
1 without views, 23 loops, 349 cap triangles), the props' cut groups and the palm's
`DRInfo`.

## Pieces and physics

* A first cut of a placed object hides its entity, disables its collision instance
  (`CollisionWorld::disable_instance`, so Raiden walks through the gap) and removes
  its fixed Rapier collider; the two halves become `Piece` entities (one Bevy mesh per
  surface with the object's `D3dMaterial`s — the cut faces drawn by the translated
  `css` shader). Pieces can be cut again (smaller than 8 cm: no).
* Rapier 0.36 (**DEVIATION** from Havok 2010.2): the stage collision's HKX triangles as
  fixed trimeshes (one per placed object), a convex hull per piece, gravity 9.8
  (*inferred*), Raiden as a kinematic capsule (1.8 / 0.35 m) that pushes pieces; stepped
  at `world rate / 60`.

### Hand IK *(exe, traced and ported 2026-10-13, `player::hand_ik`)*

Raiden carries two `Animation::HandIk` post-controls (vtable `0x016CD2D0`, 0xE4 bytes,
constructor `0x00E2CD70`). His init `0x00C02660` registers `+0x3BF0` on the model
(`0x00E35AB0` → `0x00E33EB0`, which calls the init slot `0x00E25520` with the part list)
for parts `0xB` / `0xC` / `0xD` (`+0x3CE0..+0x3CE8`: left upper arm, forearm, hand),
target bone `0x730` (`0x00E25400(0x00A12210(0x730))`; in `pl0100` a child of the right
hand, bone 9, beside the sword's `0x700`), then fades it out at once. `+0x3CF0` gets
parts 7 / 8 / 9 (right arm) and no target bone, and the solve needs one (`+0x80`), so it
never acts. Init `0x00E25520`: the three bone pointers, `+0x54` / `+0x58` the upper-arm /
forearm lengths at that moment, `+0x60` / `+0x70` the forearm's and hand's offsets
(`0x00A06E70`), `+0xC` = 1.

* **Fader** `+0xD0..+0xDC` (state, weight, elapsed, length). Fade in `0x00E25450(len)`:
  `len` ≤ 0 → state 3, weight 1; else state 2 over `len`, unless a fade-in running ends
  sooner. Fade out `0x00E25500` → `0x00E230E0(len)`: 0 → state 6, weight 0; else state 5,
  likewise; nothing when already out. The update slot `0x00E2CDC0(dt)` steps 2
  (`0x00E22F60`: w += dt·(1 − w)/(time left)) and 5 (`0x00E22FD0`: w −= dt·w/(time
  left)). The lengths the callers pass are frames × 1/60, so `dt` is taken as seconds
  (*inferred*: player rate / 60; the walker that passes it was not found).
* **Solve** `0x00E32520` (slot 5, from the post-motion walk `0x00E304B0` over the model's
  `+0x32C` list; returns at weight 0; first saves the bones' local angles `+0x90`, which
  slot 3 `0x00E25720` restores the next frame). With U / M / H the arm's joints and T the
  target bone's matrix: the hand's turn `H⁻¹·T`; the elbow guide `Q = M + 0.5·(T − H)`
  (`_DAT_01646BC0`); `t = |T − U|`, `q = |Q − U|`, axis `n = |t × q|`; the shoulder angle
  `acos((D² + L1² − L2²)/(2·L1·D))` clamped to ±1 (`D = |T − U|`); the upper arm's turn =
  the arc (`0x00DE1080`) from its direction to `q`, then about `n` by that angle −
  `acos(t·q)`; the elbow where that full turn puts it; the forearm's turn = the arc from
  its old direction (old rotation × hand offset) onto `T − elbow`. Each turn is
  `D3DXQuaternionSlerp(1, turn, weight)`; the upper arm and forearm turn in world space
  about their joints, the hand gets `H·slerp`; positions follow the chain; the local
  angles are rebuilt from the matrices (`0x00E30580`, then `0x00DDB590`). At weight 1 the
  left hand sits on `0x730` with its rotation.
* **R-00 users.** In: `ZangekiMove` enter `0x00BB6E70` (0, at once); `ZangekiHold`
  (`0x00BE2410` sets `+0x84` = 5 when the previous state is `ZangekiCut` / `Tate` / `Yoko`
  (0x31 / 0x45 / 0x46), else 0, `+0x88` = 0, `+0x8C` = 20; its execute `0x00BE2560`
  subtracts the motion's frame step from `+0x84` and, once below 0 with `+0x88` clear,
  fades in over `+0x8C`/60 = 1/3 s and sets `+0x88`). Out: the slash enters'
  `0x00BD3AF0` (1/30), the Zangeki exit `0x00BD2F70` (0), the Datsu inits `0x00BCD390` /
  `0x00BCD870` (0), `ZangekiOnParts`' end `0x00BFFF20` (1.0; not wired: that end is not
  ported), the event-QTE executes `0x00BFC0C0` / `0x00BFD0E0` / `0x00BFD4B0` (types
  0x11 / 0x17 / 0x18, 0; not wired: R-00's use of those types is not established), and
  the init. Other characters' callers (`0x0043D…`, `0x0087…`–`0x008D…`) are not R-00's.
* Port: `hand_ik::solve` in model space after the spine lean (*inferred* order: the
  model's post-control list order was not traced), each frame from
  `Controller::hand_ik_pose`. Not reproduced: the flag `+0xA2 |= 0x10` on the upper arm.
* Not resolved (task 4): `0x00A95FB0(v)` writes `v` to the Animation object's
  `+0xE4` / `+0xE8` / `+0xEC` (slash enter `0x00BD3AF0`, `ZangekiMove` execute
  `0x00BE4030`: 0; Zangeki exit: 1), but no reader of those fields was found in the
  Animation code (`0x00E20000..0x00E48000`) or by `FMUL` in `0x00A00000..0x00B00000`;
  not ported. The slash set-up's `DAT_01D61850` block (`0x00BB9F50` at `0x00BBA957..`):
  `+0x00` = 1, `+0x10` the plane matrix (`DAT_01D61860`), `+0x50` / `+0x54` two floats
  from the set-up's locals, `+0x58` = 3 when the kind is 8 with context `+0x330` = 1
  (else 0), `+0x5C` = 1, `+0x60` = −1, `+0x64` / `+0x68` the offsets already ported;
  `+0x50..+0x60` have no direct readers (the block is read through its base by
  `0x005E24B0`, `0x0060C6B0` and others, not traced); not ported.

### The cutter and the debris *(exe)*

* **The cutter is an object**, `Pl001c` (`pl/pl001c.dat`, vtable `0x0166713C`): the
  slashes' enter (Yoko `0x00BE5C40`, likewise Tate / Cut) calls `0x00BB9F50`, which builds
  the cut's plane matrix (Raiden's frame, pitch `+0x3B0` + `+0x374` about X, the line's
  angle about Z, `+0x3A4` + 1.35 m up — the frame `0x00BD43F0`'s effect also uses), keeps
  it in `DAT_01D61860`, and hands it to the blade (`0x00B93000` → `0x005EE330`: matrix at
  `+0x880` turned 90° about the normal, the line angle at `+0x8D8`, `+0x8C4` the cut mode,
  `+0x984` = 1). Every frame after, the slash's execute rebuilds the matrix
  (`0x00BBC390` → `0x005EE3D0`): Raiden's current root, pitch `+0x374` + `+0x3B0`, the
  stored angle `+0x8D8` about Z, origin 1.35 + `+0x3A4` m up, **without** the set-up's
  shift by the line's middle / 900; the cutter is the blade at `+0x38C` unless its
  `0x00A8CBE0(0)` is set and `+0x390`'s is not. `+0x3A4` / `+0x3B0` are 1.0 / −5° only
  in event set-up `0x1D` (`0x00BB4D80`), else 0. The cut request reads `+0x880` at the
  sweep's touch, so the port cuts in this frame (`blade::cutter_frame`; the exe's roll
  is the angle, the port's angle + π: same plane, normal reversed, kept). `Pl001c`
  (actions `0x005EFB40`; action 1 `0x005EE4D0`) stands at that matrix and plays `0000`:
  its bone `0xFFE` turns half a turn about the normal in 20 frames, and the motion's
  `AttackTrack` shape 3 (No 52, `Size` 10 × 0.5 × 0.3 at (0, 0, 0.5), 0.067–0.267 s)
  hits whatever it touches; `0x005EFBF0` writes each hit entity's cut request (`+0x94` =
  1, the plane matrix, 3.0, 30°, the mode). Port: the request's reach tested per cut box
  (below, "The cutter's reach"). DEVIATION (*inferred*): the sweep's own touch test is
  not reproduced — every box in reach gets the request.

### The cutter's reach *(exe, traced 2026-10-07; ported 2026-10-07)*

The `AttackTrack` sweep only decides **which objects get a cut request**; whether an
object is cut, and where, is decided by the request's own reach:

1. **The request** (`Pl001c` update `0x005EFBF0`, vtable +0x128, for each collision its
   shape-3 volume touches; written into the touched object's request record):
   * `+0x94` = 1; `+0xA0..+0xDF` the plane matrix (the cutter's cut matrix `+0x880`
     turned about Y); its translation row (`+0xD0`) is the cutter's **origin**;
   * `+0xE0` **radius** = the cutter's reach `+0x980` (3.0 by default, `DAT_0164544C`);
     when Raiden is in the `0x00B88550` case with `+0x3B9C` = 0 the radius is 0 and
     `+0xEC` = 0;
   * `+0xE4` **angle** = 30° (`DAT_0163D3A4`, 0.5236 rad);
   * `+0xE8` the cutter's mode `+0x8C4`; `+0xEC` force flag (1); `+0xF0` the mode word
     base `+0x760` + the track's `PartsNo` group (capped at 3).
   * The reach `+0x980` is set through `0x005EDC60` (only values ≥ 3; the sweep motion's
     rate becomes reach / 3) on the two cutter objects Raiden keeps at `+0x38C` /
     `+0x390`: 3.0 by `0x00BF1210` (Zangeki enter) and `0x00BB6B30`; 5.0 by
     `0x00BF90C0`, `0x00BF9C40`, `0x00BFDF60`, `0x00BFE2D0`, `0x00BFDBD0` (event `0x24`);
     5.0 then 0.9 × a distance by `0x00BCFC90`; the event QTE's `+0x10C` by `0x00C05F10`
     (`ZangekiEventQte`); an argument by `0x00B8C350` / `0x00B83EA0`. The two objects
     are taken to be `Pl001c` because `Pl001c`'s update reads the same `+0x980`
     (*inferred*: their class is not checked).
2. **The cutter** (`0x00A8E5D0` → `0x00D8C550` → `0x00D8B880`): origin = the matrix's
   translation; the cut plane passes through the origin spanned by the matrix's X and Z
   rows (normal = its Y row, `+0xB0`); radius `+0xD0` = max(r, 0); angle `+0xD4` =
   clamp(a, 0, 2π); the matrix and its inverse at `+0x00` / `+0x40`.
3. **The test per cut box** (`ModelCutCtrl` request `0x00A1C430` → `0x00974900` →
   `0x00973B50`; the gate `0x00A1B020` first): the box as an OBB (its bone's frame,
   half extents scaled, `0x00973570`):
   * it must straddle the plane (`0x00D91DC0`: |distance of the centre| < the
     projected half extents), else state 0;
   * the squared distance from the origin to the OBB must be ≤ r² (`0x00D908F0` /
     `0x00D91D90`);
   * and the point of one of its six faces nearest the origin (`0x00973720`, clamped to
     the face), taken into the cutter's frame, must be within r (`0x00973A70`);
   * all three → state 2 (cut); straddling but out of reach → state 1. The object is cut
     when any box is in state 2; otherwise the request fails (`0x00A1A050`, vfunc +0x1C8).
4. **The angle is not read.** No reader of the cutter's `+0xD4` (nor of the job copy's
   `+0xE4`) exists in the cut chain: `MeshCut` (`0x00970000`–`0x00980000`), the cutter
   library (`0x00D8B000`–`0x00D9A000`) or `ModelCutCtrl` (`0x00A1A000`–`0x00A1E000`)
   (searched for every `+0xD4` / `+0xE4` operand; the `+0xE4` reads there are the
   request's int "attacker is the player" word). So the reach is a **sphere of radius r
   around the origin, cut by the plane: a disc of radius r**, not a 30° sector.
5. Other requests: the full request `0x00A8E640` passes radius 6.2832 (2π) and angle
   300 (clamped to 2π); the fallback `0x00A8E680` moves the origin to a given bone and
   opens the angle to 2π when no box would be reached (`0x00A1B0B0`).

Note that the three conditions make the reach a **sphere** of radius r around the
origin that must touch the box, plus the plane crossing the box: a box crossed by the
plane far away can still be cut when it reaches into the sphere elsewhere.

Port (`mgrr_cut::cutter`: `Obb::from_box` = `0x00973570`, `Cutter::box_state` =
`0x00973B50` with `crosses` / `touches` / `face_in_reach`; `CutCommand::cutter` /
`in_cutter_boxes`): stage objects are tested with their cut boxes in the world (bone
boxes at the bone's bind position), pieces with their bounds as one box, enemies with
their capsule bounds as one box (`crate::combat`). The radius is the command's `reach`
(`pieces::CUTTER_REACH` 3.0 / `CUTTER_REACH_WIDE` 5.0, set by `player::blade`). Sword swings keep their swept plane (`sword_cuts`,
  `SwordCuts`; their own reach from the blade's length). `player::blade::REACH` (4.5 m, inferred) is gone:
  `cut_command_line` takes the state's radius (3 m; 5 m with `Blade::event`). The other 5 m states
  (`0x00BF90C0`, `0x00BF9C40`, `0x00BFDF60`, `0x00BFE2D0`) and `ZangekiIntercept`'s 0.9 × distance
  (`0x00BCFC90`) are not ported states.
* **The cut** runs as a staged job (`0x00A1CD90`, queued through `0x00D8B3A0` /
  `0x00A1AB40`): `ModelCutCtrl_execute` `0x00A1A540` → `MeshCut_cutModel` `0x00978340`,
  then `0x00A1C910` creates one `CutModel` object (`0x42000`, `0x00A1BAF0`) per piece and
  calls the cut-face effects (`0x00A1C790` → `ModelCutCtrl_callCutFaceEffect`
  `0x00A1C5B0`: one attribute request per cut face at its point along its normal, **call
  id 0x100** (see "The cut faces' effects" below)).
* **Debris** (`BehaviorDebrisBase` `0x0164393C` / `BehaviorDebrisObject` `0x01643F5C`):
  * body (`0x00923FF0` over the `hkpRigidBodyCinfo` defaults `0x0118F7B0`): a convex hull
    (radius 0.01) per part, mass = the parts' masses, at least 0.05, inertia from the
    shape, friction 0.5, restitution 0, linear damping 0, angular damping 0.05. Port:
    those values; the mass from a density of 400 (*inferred*: the parts' masses for a cut
    model not traced; the push below does not depend on it).
  * push (`0x005E1870`, once, when it becomes a free body): an impulse −mass × (n.x,
    0.2 n.y, n.z), `n` = the mean of its cut faces' normals (`0x005D95E0`) — 1 m/s away
    from the cut sideways, 0.2 m/s along y. Port: `pieces::cut_push` (the phantom test
    that skips it while the piece touches something not ported). The inferred 0.9 /
    0.6 m/s separation and the spin are gone for objects (enemies' pieces,
    `crate::combat`, keep them).
  * life (`0x005DDA00`): its clock (`+0x884`, the world rate) to 10 s (`0x005D9DB0`: 10 /
    15 / 30 by `DAT_01B6EFD4`, *inferred* 0; 3 for a few ids), the last 2 s fading
    (alpha 1 − (age − (life − 2)) × 0.5), collisions off at alpha ≤ 0.8 (*inferred*
    meaning of flags 1 / 2), removed at the end. Port: as the exe, but not drawn fading
    (DEVIATION); the stumps that stay standing (*inferred*, below) never expire.
  * at most 400 (`StaticArray<DebrisHandleList::_DebrisHandleNode,400>`); the heap
    checks (0x100000 / 786432 bytes free) not modelled.
  The fade is drawn: a fading piece gets its own copies of its materials, blended,
  with the alpha in `prefogcolor_enhance.w` (c77): `0x00FB0190` writes the mesh colour
  × multiplier there (w forced to 0 only for opaque draws at alpha 1) and the model
  shaders output `oC0.w = c77.w` (`siv*`, `css*`).
* **The cut faces' effects** (`0x00A1C790` -> `0x00A1C5B0`; traced 2026-10-12): each piece's cut
  faces (0x70-byte records: point `+0`, normal `+0x10`, a value `+0x60`, an attribute byte
  `+0x64`, bone `+0x68`) go to the attribute request `0x009F26B0` with the record reset by
  `0x009DBCF0` and then **the call id (`+0x2C`) set to `0x100`**, the object's id and the face's
  attribute / value. (The earlier reading "call 0" was the reset's default: call 0, the blade-on-body
  spray core 15 with `FrameCallBan` 8, is not what a cut face asks for.) `EffectAttr.bxm` call 256:
  `AttrAll` `_Em` is kind 2 (no effect, `Radius` 0.4), so `EM0142`, the Gekko and RAY make
  nothing; `EM0010` / `EM0310` core 70 (`Radius` 0.09), `EM0070` / `EM0071` core 75, `WP0200` / `WP0201`
  core 72, `_All` (placed objects) core 71; `AttrList` attributes 19 / 12 / 3 nothing, 11 core 70 / 75,
  13 core 72 / 73. The request is refused when the entry's `Radius` is above the face value
  (`+0x40`) (`0x009F26B0`). Port: `blade::cut_face_effects`, `AttrTable::entry` (`attr` None =
  `AttrAll`), one request per cut face (`mgrr_cut::CutFace`) and piece. DEVIATION (*inferred*): the face's
  attribute and value are not traced (the entry's `Radius` test passes), +Y along the normal.
  *Before* the fix the port spawned core 15 (call 0) for each of ~20 faces x 2 pieces per cut: about
  250 live `core 099` + 220 `core 015` instances for 1.6 s.
* **`FrameCallBan`** (`EffectAttr.bxm` calls 0 / 32768: 8, 10: 120, 6400: 3, 29185 / 33281: 20, 29186 /
  33282: 10): `0x009DC650` reads it into the call's entry (`+0x14`), its timer (`+0x18`) starts at 0;
  every effect update (`0x009F2540` -> `0x009D1CA0`) adds the time manager's frame delta
  (`DAT_01DD9160 +0x7C`: the real elapsed frames, **not** the slow) to each timer with a ban; a request
  (`0x009E5FD0`, before it looks for the effect) is refused while the timer is below the ban, else resets
  it. Port: `fx::call_ban::CallBan`, `Effects::attr_call_allowed` / `attr_effect`; the hit spray (call 0)
  uses it. The frame delta is taken as 1 per fixed step (*inferred*: the writers of `+0x7C` in
  `0x00E03970` not read).
* **The debris explosion** (`0x005D9490`) is an attribute request with **call id 0x400** (not call 0;
  not core 131): call 1024 gives `EM0010` its own pack's EST 7, `EM0030` / `EM0070` / `EM0060` / `EM0220`
  core 129, `_All` (e.g. `EM0142`) nothing. Port: `debris::EXPLOSION_CALL`, `Effects::attr_effect`.
* Port only *(inferred)*: a tall object (height > 1.5 × width) keeps the half holding
  its base fixed (a palm stump stays, the crown falls); pieces under 8 cm are not cut
  again; fading pieces are not cut.

### Cut or blow *(exe, traced 2026-10-12; `blade::cut_gate`)*

The cutter's record is Raiden's attack record for its `AttackTrack` No 0x34 (`Pl001c`
vtable +0x130 `0x005EE420` forwards to `0x00BE6E90`) plus the cut request. The victim's
intake offers it to its cut entry; a refused request is an ordinary blow with that
record (the same damage handler as sword hits).

* **Soldiers** (`0x00B35B80`): sever when Raiden is in Blade Mode with a slow mode
  (context `+0x528`: normal with energy, strong in Ripper Mode or during a running slow
  such as the perfect parry's 45 frames, chance) or the record has `+0x8C` 0x600 /
  `+0x90` 0x40000 / 0x20000, and the plane reaches the body. The soldier's cut control
  is never freely cuttable (`+0x370 +0xC` = 1 from the init `0x00B53390`) and its forced
  fallback (`+0x810`) is never set. In R-00 (prologue: energy state 0, no Ripper Mode,
  the cutter's No 0x34 carries none of the flags) a Blade Mode cut severs a soldier only
  when Blade Mode was entered during a running slow, i.e. after a perfect parry;
  otherwise it is a blow (`0x00B53330` → `Em0010_onHit`). Once severed, the cut kind
  decides death or limb loss (`em0010::cuts`).
  *Parry and bystanders (traced 2026-10-15, batch 8):* nothing in the exe ties the
  post-parry cut to the parried soldier. The slow allowance is global; the reach chain
  `0x00AC8CD0` → `0x00A9F890` → `0x00A1B020` returns "allowed" for every request whose
  cutter is the player once its general checks pass (no per-target filter, only
  non-player requests check the control's owner `+0xD4` against the request `+0xF0`);
  `0x00A1A480` is plane-against-boxes geometry only; the parry input `0x00B8E2B0` keeps
  no target. So every soldier the plane reaches during the parry slow is severed. The
  only per-soldier refusal is the facing test on `+0xDDC` 0x8000 (not ported, its writer
  is not traced yet).
* **Gekko** (`0x00B6C7B0`): sever only with a piece of armour off (`+0xE6C` 0x380000)
  and a running slow (`0x00A8E520`: `+0x341C` > 0) or the sever flags; else a blow
  (`0x00B6BE30`).
* Flag writers (`0x00BE6E90`): `+0x8C` 0x200 on every record in Ripper Mode, 0x400 for
  attack numbers 0x8E / 0xB2 / 0xB6 / 0xBA / 0xBE / 0xE6; `+0x90` 0x40000 / 0x20000 for
  weapon mode 6 strong blows; 0x20000 with `DAT_01BEA010 % 4` = 3 in Blade Mode with a
  slow. `0x0086BC60` (another builder) adds 0x40000 with item 9.
* Port: the blow's hit part on the Gekko is the leg the plane crossed (*inferred*,
  like `em0030::hit_part`); the cutter's sweep is still the reach proxy.

### The debris manager *(exe; `blade::debris`)*

The 12 owner slots (`DebrisHandleList`, 0xB0 bytes) of a cut enemy's pieces
(`0x00942E00` / `0x00941A90`; stage objects' pieces are not registered, `0x00A964F0`
adds only enemy-body sources). The slot's parameters are its class's
`DebrisExplodeParameter` unit (`core.dat` `debrisExplodeParameter.bxm`, 22 units read
by `0x00944030` / `0x00943B10`: `waitFrame`, `addFrame`, `slowZangeki`,
`waitZangeki`, `searchRange`, `selfExplode`, `weightThreshold`,
`selfExplodeInterval`, `selfExplodeAddInterval`); a class has one only when it is in
the list at `0x018865B8` (`Em0030`, `Em0033`, `Em0035`, `Em0060`, `Em0070`, `Em0071`,
`Em0100`, `Em0180`..`Em0182`, `Em0190`, `Em0220`, `Bm0226`, `em0120`, `bm0301`,
`bm030e`, `bm030f`, `bm00ed`, `bm0171`, `bm00ee`, `bm00e6`, `bm00e7`; `0x00943DC0`),
its unit the one with its index (`0x00943E80` → `0x00944300`). **R-00's soldiers
(`Em0010`) have none.**

* **Blade Mode's end** (`0x009408B0`, Zangeki execute `0x00BD2570`): a slot without
  parameters or without `selfExplode` explodes all its pieces at once (`0x005D9490`);
  otherwise each piece gets an order number and a delay `selfExplodeInterval` + rand ×
  `selfExplodeAddInterval`; one of at most `weightThreshold` mass gets a 5 s life
  (`0x005D84F0`: it fades its last 2 s), a heavier one is queued to explode.
* **Each frame** (`0x00943400`): with parameters, the slot's wait (`waitFrame`, +
  `addFrame` per later piece, capped) counts down (1 a frame; in Blade Mode at the world
  rate and held while `waitZangeki`), then the pieces are queued as above (`0x0093F4B0`;
  *inferred* link: its call is in a block Ghidra drops from `0x00941F50`); the queued
  piece with the lowest order counts its delay down and explodes at 0 (`0x009423C0`,
  explosion `0x0093EFC0`); with `selfExplode`, unqueued heavy pieces farther than
  `searchRange` from the slot's centre (`0x009422F0`) join the queue (`0x0093EB30`).
  Without parameters (`0x0093ED00`): outside Blade Mode the pieces are deleted after 60
  frames (the exe also wants the enemy's own handle in the slot, *inferred* present).
* The explosion (`0x005D9490`) is an attribute request, call 0x400 (above), then the class's notice
  `0x00C206D0` vfunc +8, hidden; neither posts a sound, and the call-0x400 effects (core EST 129,
  em0100 EST 11, bm0301 EST 1) carry no esp25 sound part, so a piece explodes silently (the old
  per-piece `em0010_se_dmg_spark_explosion` stacked one sound per piece in one frame). The Rapier
  masses (density 400) are *inferred*. A piece of a
  piece keeps its owner. The cut stage objects' own explosions (`CutModel::explosion`,
  `blade::Explosions`) stay *inferred* (unit 0's timing).

* **Request fields** (`blade::debris_budget`, 2026-10-19): `0x0093DB80` clear request
  `+0x898` (dropped once `DAT_01DC555C` + `DAT_01DC5564` < 1), `0x0093DC20(n)` purge
  (`+0x89C` = 1, `+0x8A0` = max n; refused with `DAT_01BEA060 & 0x2000000`; the
  tick `0x0093DA10` calls `0x00C1C650()` vtable `+0x28` `+0x8A0` times a frame,
  *unresolved*), `0x0093DC50` low limits (`DAT_01DC5560` / `5568` = 0x80 for 5
  frames, then 100). `0x00943660` = the request with `DAT_01BEA090 & 0x100000`, the
  tick, the 12 slots, `0x00942D90`, `0x009418F0`. Slot scans: `0x009432A0` (live
  handles of an owner), `0x00941570` / `0x00941600` (`+0xBFC` / `+0xC00` on the
  owner-class `0x01BE9C78` entries). `0x005DDE10`: a `0x30330` piece older than 1/6 s
  re-aims its explosion to age + 0.1 × rand (`blade::debris::early_explode_at`).
  Wired in `blade::debris_object::debris_object_tick` (after `debris_tick`), with the
  soldier pieces' floor catch `0x005DCDE0` ("debrisFall": one 30 m ray down against
  the stage, then below floor + 0.2 the piece is put on the floor and its vertical
  speed × −linear damping = 0). `0x00941A90` also restarts the age of the slot's
  pieces (no fade, no set life) whenever a handle is added (`DebrisManager::add_handle`).
* **RAY's armour debris** (`boss::spawn_debris`): the exe attaches it with
  `0x00ACF8B0` → `0x00ACA990` (`obj_base_ac2::PartsModel::attach`); the port has no
  `Ac2Engine` for the ECS, so the piece is baked at the bone instead (open).

### Hold / Ready execute details *(exe, 2026-10-19; `player::blade_hold`)*

* **Hold `0x00BE2560`, event QTE (`+0xF0`) with the cut stick centred**
  (|stick| / 1000 < 0.1): Raiden's kind 0xF → stick (1000, −1000), the pose still
  from the previous stick; kind 0xC → (0, −1000) turned by `+0x341C` /
  `DAT_01D61AB0` × 145°; else by `+0x330`: 3 / 0x1C 90°, 4 the sweep
  45° → −45° over `+0x324` 0..150 (`+0x328` > 0), 0xB / 0xD / 0x10 / 0x1B −90°,
  0xE / 0x11 / 0x14 45°, 0xA / 0x15 −45°, 0x16 −30°, 0x12 0°, else the rounded
  motion frame (`0x00A959F0`) in degrees; the vector (0, −1000) is turned about Z
  (row vector). The amount reads it, `+0x60` keeps it. `+0x330` = 0xF mirrors the
  stick. The tail publishes the guide plane (`DAT_01D618E0`, life 10) as Move does.
  `+0x4C` / `+0x50`: `+0x50` is 0 from the enter, so the counters clear at once.
* **Ready `0x00BE4D00`**: `+0x34` = LT pressed; `+0x44` once the motion passes 12
  (`+0x2F8` = 0; with the slow mode Raiden `+0x40BC` = 1); LT not held → `+0x84`
  += the world rate, at 5 the context `+0x300` = 0 (held → 0). Dead: the hit-stop
  ease `+0x4C` / `+0x50` (`+0x50` only zeroed); write-only `+0x8C` / `+0x90`.

### The slash states' context fields *(exe, 2026-10-19; `player::blade_states`)*

* **Shared slash-enter tail** (Cut `0x00BE1500`, Tate `0x00BE5280`, Yoko
  `0x00BE5C40`), after the motion `0x00BD3AF0`: context `+0x5C4` = 0; the
  Intercept list `0x00C58E90` into `+0x5B8` (half angle π/4, extra reach 100
  for Cut, 10 for Tate / Yoko); the set-up `0x00BB9F50`; the cut sound
  `0x00B92F30(ctx, 0)`; Cut only: the list `+0x178` loses its head
  (`0x00BB9840`); `+0x2F8` = 1; four new listener slots registered with
  events 0x13 / 0x14 / 0x1D / 0x12 (`SlashFirstHit`, `DatsuTargetCreate`,
  `SlashKogekkoBall`, `EntryCutTarget`); `+0x3F8` = `+0x3C0` (rad) × 180/π − 90;
  Raiden's `+0x2C04` = 10 (the deflect window); the slash's own counters
  cleared (Cut `+0x208..+0x210`, Tate / Yoko `+0xB0..+0xB8`); Tate / Yoko
  copy a null handle twice (`0x00A7C7F0` → `0x00A7C960`); Cut sets
  `DAT_01D618D4` = 1. Cut with an empty `+0x178` leaves at once (request 0x3D,
  priority 100). The line index wrap (`+0x308` / `+0x310` past 100 or not
  chained) is `Blade::next_yoko` / `next_tate`.
* **Ready enter** `0x00BE4C10`: context `+0x2F8` = `+0x300` = 1; with a held
  target (`0x00A81330`) of class `DAT_01B35260`, its `+0x8D0` cleared.
* **Slash executes** (Yoko `0x00BE6000`, Tate `0x00BE5640`, Cut
  `0x00BE18E0`): `0x005CA1A0(2)` on a held target from frame 10 with `+0x528`
  is a no-op (mode 2 refused). Rumble: on `DAT_01D61AC4` one is due; sent via
  Raiden's vtable `+0x214` when `[0x1023]` is set and fewer than `[0x1024]`
  were sent. Zandatsu window: Raiden's kind `+0x40C8` 2 / 0xE / 8, no
  `DAT_01BEA090 & 0x80000800`, context `+0x3E4` or `+0x3E8` → armed; from slash
  frame 12 `0x0085C270` (context `+0x3E4` = 0, `+0x2F4` = 1), then
  `0x00BBBEF0(ctx, 0)` and the late re-arm (Raiden's work `[0x176]` = 10 until
  context `+0x5CC` < 0, then `0x00BBC0E0(0.3 / Cut 0.1, 180, 1, 0.1)`). Frame 60
  with the first hit: the deep slow (no Zandatsu) or `0x00B8BD70` (Zandatsu
  and `+0x3C8`). `+0x2F4` clears once Raiden's `+0x343C` < 0. Yoko / Tate take
  chained buttons only with context `+0x500` = 0 and clear `+0x2F8` at the gate.
* **`0x00BB9F50` globals**: `DAT_01D61850` = 1, the plane frame into
  `DAT_01D61860`, `A0` = context `+0x18C`, `A4` = `+0x3C0`, `A8` = the power
  (Raiden's vtable `+0x270`; 3 for kind 4; 0 without `+0x528`; 3 for kind 8
  with `+0x330` = 1), `AC` = 1, `B0` = −1; the plane's origin moves by the
  offsets when a 200 m ray (`0x00B83FB0`) hits.
* **`0x00B8C400`** (Idle / Hold / Ready after Cut 0x31 / Tate 0x45 / Yoko
  0x46, with Raiden's `+0xBFC`, cleared after): objects 0xD0800..0xD0802
  (`0x00A7F7B0`) within 5 m that Raiden faces (dot ≥ 0.3) send 0xB through
  `0x00C209F0`'s vtable `+0x14`.
* **Exit `0x00BD2F70`**: context lists `+0x170..+0x17C`, `+0x318`, `+0x31C`
  emptied and freed; `+0xD0` / `+0x520` / `+0x528..+0x530` / `+0x5D8` = 0,
  `+0x408` = −1, `+0x5CC` = −1; Raiden `+0x10F4` = 1, `[0x4A4..6]`,
  `[0x4AA..C]`, `+0xBB8`, `+0x40BC` = 0, `+0xBBC` = 2, the two quaternions at
  `+0x3E30` / `+0x3E50` identity; `bgm_Ripper_Exit3` unless (no
  `DAT_01BEA090 & 0x20`, phase high byte 10 / 0xE or outside 4..7 with
  `DAT_01B75898` = 0, no `DAT_01BEA094 & 0x800`), and only with
  `0x00BC3230(0)` = 0.

* **The work is the context** (traced 2026-10-19, `player::zangeki_tick`):
  Raiden's `+0x7D0` "Blade Mode work" is this context, so the work's
  indices are context offsets: `[0xF2]` = `+0x3C8` (parked hit stop,
  `0x00B8BCD0` / `0x00B8BD70`, the saved slow registers at `+0x3CC..`),
  `[0xF8..0xFA]` = `+0x3E0` / `+0x3E4` / `+0x3E8`, `[0x176]` = `+0x5D8`,
  `[0xDD]` = `+0x374` (aim pitch). The writers of 1: the slash states'
  listener slots (vtable `+0x18`): `SlashFirstHitSlot` (event 0x13, sent by
  the cutter's first 0x100 hit `0x005EFA10`) → `+0x3E0` (`0x00B913D0` /
  `0x00B91AD0`, also `0x00B8BDF0`); `DatsuTargetCreateSlot` (0x14) → `+0x3E4`
  (`0x00B91420` / `0x00B91B20` = `0x00B8BE20`); `SlashKogekkoBallSlot`
  (0x1D) → `+0x3E8` and the vector `+0x510` (`0x00B8BE50`);
  `EntryCutTargetSlot` (0x12) → `DAT_01D61AC4` = 1 (`0x00B82D40`). Each of
  the first three also calls `0x00C13920()`'s vtable `+0x28(0)`. The slashes
  move `+0x3E0` into their frame-60 flag (`+0x88` / Cut `+0x1DC`).
* **`0x0085C270`** (Zandatsu start): `DAT_01DC08BC` = 1, `DAT_01DC08C0` = 0,
  `core_se_btl_char_datsu_in`. **`0x00BBBEF0(ctx, fast)`**: park the hit stop,
  `+0x341C` = 1, `0x00B85350(60, 0.01, world, 0, 1, 0.3)` (50 / 0.025 with
  `fast`), world = context `+0x5D0` (0.3, `DAT_0163BAF8`, from the set-up
  `0x00BF1BA0`) unless `+0xE0`, `+0x188` or `+0x330` = 0x13 (then the player
  rate); `+0x3428` / `+0x342C` = 0; `+0x5CC` = the frames.
* **Root execute `0x00BD2570`** counters: `+0x5CC` −1 per frame while > 0
  (−1 once out), `+0x304` = 0, `+0x5D8` −1 (≥ 0), `+0x30C` / `+0x314` −1
  while set, `+0x504` with timer `+0x508`, `DAT_01BEA090 &= ~0x40`, Raiden's
  `+0x40C4` −= dt. With `+0x2F4` = 0 and Raiden's kind not 4 / 8 / 9 / 0xC /
  0xD / 0xE / 0xF his height is set to `+0x378` (vtable `+0x84` / `+0x88`).
* **Free cut `+0x500` = 0 branch** (`0x00BE18E0`): inside the stick window,
  once `+0x54` is decided with the Zandatsu opened (`+0x7C`): `+0x7C` /
  `+0x80` = 0, `0x00B8BD70`, `0x00B7AB80(0, 1)`,
  `0x00BBC0E0(0.1, 180, 1, 0.1)`. Its frame-60 also restores the parked
  hit stop when `0x00C1C880()+0xC` = 0 (not ported).
* **Setters**: `+0x500` = 1 only in the event QTE execute `0x00BFCA80`
  (event `+0x334` set); `+0x330` by the event enter `0x00BCDBC0` (event
  `+0x3DF0` for 1 and 3..0x24, 0x25 else, 0x26 when the action is not 0x46)
  and 0x26 by its exit `0x00BCE980`; `+0x18C`: no writer found (only the
  context copy `0x00A3E950`); Raiden `+0xBFC` = 1 at Blade Mode entry
  (`0x00B7E090`) and the first Zandatsu gut (`0x00C5F540`, `0x00AE11F0`);
  Raiden `+0x40C8` = 2 in `ZangekiChance`'s init `0x00BCD120` (0 at its exit
  `0x00BCD2C0`), no immediate 0xE writer; vtable `+0x270` = `Pl0000`
  `0x00AC0D60` → `+0x392C`, set to 3 by `0x00BB9F50` itself. Rumble:
  `[0x1023]` / `[0x1024]` (`+0x408C` / `+0x4090`) come from Raiden's set-up
  `0x00C02660` (an object's vtable `+0x24` / `+0x2C` with 0x100, source not
  traced); the call is vtable `+0x214` with `+0x4094` / `+0x4098` / `+0x409C`.
* **Cutter**: `0x00B93000` → `0x005EE330`: cut matrix (`+0x880`, turned π/2
  about Y), reach `+0x8C0` (100), power `+0x8C4`, offsets `+0x8C8` /
  `+0x8CC`, angle `+0x8D8`, `+0x8DC` / `+0x8D0` / `+0x8D4` = 0, `+0x8E0` = 1,
  `+0x984` = 1 (the pitch argument is unused). `0x00B92F30`'s units
  `0x005EE210..0x005EE300` copy `+0x880` to the world matrix and start
  action 1..6.
* **Exit callees**: `0x0085DEF0` on `DAT_01D61850` resets the guide plane
  (`DAT_01D618E0` identity, `DAT_01D61920` = 0); `0x00A83990` on Raiden
  `+0x2EE0` / `+0x2FC0` / `+0x30A0` releases the three spine-aim controllers;
  `0x00C2DDC0` on `DAT_01D616D0` clears its `+0x128`; `0x00D89E60(0x22)` and
  `(0x15)` notify the event registry; `0x00B8A1D0` resets the context's block
  `+0x408..+0x49C`; the context's `+0x190` object gets vtable `+8(10, 0, 0)`.
  The port drops `Blade` (guide plane, spine) and resets the block; the
  manager, registry and `+0x190` calls have no port.

## Zandatsu and enemies

Enemies read the same `CutQueue` commands (plane, origin, reach, swing). Subsystem 13
slices CPU-skinned soldiers, exposes the spine and runs the Zandatsu: interact in Blade
Mode sets `TickOut::zandatsu` and, with a spine in reach (`CombatIn::zandatsu`),
enters `Act::Zandatsu`. See `docs/combat.md`.

## Captures

```powershell
# 20 s from the input script: palm cut in Blade Mode (button + stick cuts, camera turn),
# run to the car, Blade Mode cuts, light attacks through the pieces; white prologue gauge,
# fuel-cell rules so the slow shows
$in="crates\mgrr-game\examples\pa10_blade.input"
.\target\release\mgrr.exe --stage pa10 --input-script $in --blade-rules cells --fuel-cells 8 --record progress\2026-10-04_12_blademode.mp4 --seconds 20
# 2x2 PNG from the mp4 at 3.4 / 11.3 / 13.5 / 16.5 s (ffmpeg xstack)
# energy drain on the later-chapter HUD: --hud-style black --fuel-cells 5, 7.5-14.5 s,
# labelled with drawtext -> progress\2026-10-04_12_blademode_hud_black.mp4
cargo run --release -p mgrr-game --example player_sim -- crates/mgrr-game/examples/pa10_blade.input 15
  # prints each cut (tick, plane normal, slow world / player, energy)
```

## Event QTE context and the `+0x500` handshake (`player/event_qte_state.rs`)

* Enter `0x00BCDBC0`: clears the flag block `+0xD8..+0xF0` and `+0x334`,
  Raiden's kind `+0x40C8` = 8, `+0x330` from his event `+0x3DF0` (1, 3..0x24
  kept, else 0x25; 0x26 when his action is not 0x46). Per event: flags
  (`enter_flags`), the slow (`enter_slow`: none / hold `0x00BBC2A0` / Blade
  Mode slow `0x00BBC0E0(0.3, 180, 1)` / fixed `0x00B85350` for 9 and 0x12,
  0x1E..0x20), `DAT_01BEA060 |= 0x400`, the execute state's `+0x1E0` = 1.
  Child (unless `+0xD8`): 4 / 5 → 0x3D, 0x1D → 0x3C, `+0xF0` (not 3 / 10) →
  0x36, else `+0xDC` (`0x00B93090`) → 0x3D, 0x43 without.
* Execute `0x00C05F10`: Raiden's `+0x3E24..+0x3E5C` reset, `+0x500` = 1 when
  the state's target has `+0x878` (`PlayerNullCamera`'s timed flag: its
  mode 2 `0x00B80AC0`, reached from its update `0x00BA86D0` by `+0x618` = 2,
  starts the motion and sets `+0x878` when its life `+0x870` is not
  negative; the life then drops by the frame time and the object ends,
  `0x00A8CAF0`, once below 0), the handler by `+0x330` (`exec_handler`), then the blade length
  `+0x10C` to the cutter's `+0x38C` / `+0x390`. Every handler sets
  `DAT_01BEA9A0` = 1 while it runs; its end path sets `+0x500` = 0,
  `DAT_01BEA9A0` = 0, `+0x32C` = 1 and asks 0xB. `0x00BFCA80` (event 0x14)
  holds `+0x500` = 1 while `+0x334` is set and asks the burst
  `0x00B85350(10, 0.05, 0.05, 0, 0, 0.3)` once. `+0x334`'s writer
  `0x00B89DF0` is called only by `MonQteObj`'s hit check `0x00538A90`
  (vtable `0x0167E7D4` slot `+0x48`, through `0x0053B050`): the hit record
  of the highest priority deals damage (kinds 0 / 1 / 2 / 0x1B0 / 0x147
  skipped; flag 0x101 when it cuts), a cut of `ba00d8` sets `+0x334`, and a
  hit with info flag 0x10000 breaks the object (not `ba5010` / `em01b7`,
  `+0x4E4` = 1) and sets `+0x334` too. No R-00 user of `MonQteObj` was
  found and event 0x14 is not reached in R-00, so the handshake does not
  happen there (`zangeki_writers::mon_qte_hit`, `null_camera_mode2`).
* `+0x2FC` (`zangeki_writers`): `ZangekiOnParts` enter `0x00BB75F0` sets it
  (kind 0xF, `DAT_01BEA060 |= 0x400`, a rate-1 slow stopped at once);
  `ZangekiIntercept` init `0x00BCFB70` (kind 0x14, SP BGM, child 0x43,
  timer 300), its execute's no-target timer `0x00BFF980` and its exit
  `0x00BB6B30` clear it. `+0x304`: the root execute `0x00BD2570` counts it
  down and then writes 0 every frame; no positive writer was read.
* Fixed enter slows (`zangeki_writers::apply_enter_slow`): event 9
  `0x00B85350(180, +0x4068, +0x406C, 1, 0, 0.1)`; 0x12 / 0x1E..0x20 timer
  1, `0x00B85350(180, +0x4070, +0x40A0, 1, 0, 0.1)`, current world rate 0.
* `ZangekiHold` exit `0x00BB5E40` (`hold_exit_plan`): slot `+0x3C` fade 10
  (kind 8: only event 0xC, via `0x00808650(10)`), `+0x40` at once, `+0x44`
  fade 10.
* Exit `0x00BCE980`: flag block cleared but `+0xE8` = 1, `+0xF4..+0x100` = 0,
  kind 0, `+0x330` = 0x26, `+0x500` = 0, `DAT_01BEA060 &= ~0x408`.
* `Zangeki` enter `0x00BF1210`: modes `+0x528/52C/530` from the running slow /
  `[0xD14]` / `0x0085C0E0`; child by kind (`zangeki_enter_child`): Chance 0x30,
  EventQte 0x34, 0x42 (lock-on), Intercept 0x3E (query hit, reach `+0x574` ×
  36), else Normal 0x41.
* Gates: Ready enter `0x00BB8000` (Idle for kind 4 / 0x11 unless 0x25, or
  event 3), move `0x00BD6CA0` (not kinds 8 / 9 / 0xF), landing `0x00BBB430`
  (`+0x2F4..+0x300` clear, `+0x304` < 1, `+0x5D8` ≤ 0, kind not 8 / 0xF,
  `+0x3C4`); Ready's exit `0x00BD2460` clears `+0x2F8` / `+0x300`.
* `ZangekiChance`: execute `0x00BF89B0` pitch limits 35 / −40 (−65 with an
  object 0x2070A), the `+0x30` timer (20 on Raiden `+0xCFC` bit 0x20, minus
  `+0x910`); exit `0x00BCD2C0` slow timer / kind / `+0x4058` = 0, velocity
  cleared when entered in the air.

## Deviations and inferred values

| Item | Exe | Here |
|---|---|---|
| Physics | Havok 2010.2 `hkpWorld`, cut parts from `ModelCutCtrl` | Rapier 0.36, convex hulls, HKX triangles as trimeshes |
| Mesh cutter | `MeshCut_*` on a 30 MB work heap, caps per cluster group (16 loops each), clusters cut only while their cut group is in state 2 | `mgrr-cut` follows the exe's split / loops / groups / ear clipping and the cut-group gate (enable flags all 1, bones found), the parts' fold and the uncut clusters' own model (`SliceResult::whole`, ridden on the above piece in the game); every group's sides merge into two pieces (the exe: a model per linked slot); the game does not run the per-cut box fold; piece limit 96, min size 8 cm *(inferred)* |
| Cut plane | `0x00BD43F0` at the slash's cut frame (and on `+0x3E0`): the screen line pushed out and clipped to a 10000 circle, its angle `acos` against +x (negative running up), origin Raiden's root + 1.35 m along his up axis, rotation roll (angle + π) · pitch `+0x374` (±84°, `0x00B8BB40`) · Raiden's, sent as the plane *effect* (kind 5) scaled 2.0 (`0x00DFFB90`); the cutter that slices was not located | `blade::plane_frame`: the same plane (the frame's XZ plane) is the cut plane; the aim pitch stays 0 (its stick `0x00BD5F40` not ported); reach 4.5 m *(inferred)* |
| Cut face UVs | cut-surface views per cap mesh (`0x0097C5A0` / `0x0097CAD0`) | the same per group; untagged meshes: the first cap mesh's views, box atlas *(inferred)* when the cut data has no views |
| Separation / anchoring | the push `0x005E1870`; anchoring not traced | objects: the exe's push; enemies' pieces 0.9 m/s + 0.6 m/s swing; tall objects keep their base *(inferred)* |
| Cutter reach | the request's sphere (3 / 5 m) per cut box, after the `Pl001c` sweep touched the body | the sphere per cut box for every box (the sweep's touch test not reproduced) |
| Screen effect | core EST 000 / 002 on Zangeki enter (`0x00BD9220`), blade-plane disc (`et0006` dummy, `zangekiEffectDiskDummy`) not traced | core 000 / 002 drawn (`docs/screen.md`; no extra tone since 2026-10-13), glowing cut line *(inferred)* |
| Time scale | per-group scales for every object, effect and sound | Raiden's motion and the piece world only |
| Free cut | `ZangekiCut` stick handling not traced | flick ≥ 600 cuts along the flick, re-armed under 200 *(inferred)* |
| Hit sound | collision surface material (`SeCollision*.bin`) | by the object's break sound *(inferred)* |
| Camera ease | `SlashInterAccRate` curve | smoothstep over 40 frames |
| Entry yaw | not traced | Raiden turns to the camera's yaw |

**Slot words and iterators** *(`blade::debris_slots`)*: besides the handle list each
slot keeps owner-keyed words: `+0x64` mode (`0x0093DB90` read; `0x00940590` /
`0x00940A60` / `0x00940B10` write it on all 12 slots), `+0x58` ended (`0x00940450`
sets it and releases the slot, `0x0093E3A0` reads), `+0x6C` (`0x0093E3F0`), `+0x70`
(`0x0093E2B0` set, `0x0093E330` / `0x0093E370` read, `0x0093F1B0` clears) and `+0x74`
a timer (`0x0093DBD0`). The release (`0x0093E740`) deletes a debris piece, or gives
it 5 s of life when the slot's lock word is set and the piece is not held.
The "apply to every handle" loops (`0x0093F1B0` life, `0x0093F7A0` / `0x00941450`
matrix, `0x009406A0` virtual call, `0x00940B10` explode) iterate the handle list
under the slot's critical section; the port has no threads, so only the decisions
are kept.

## Missing (follow-up, CLAUDE.md §7 row 12b)

Zandatsu and enemy cutting (subsystem 13), `ZangekiMove` / `Hold` / `Chance` /
`HugeCut` / `Intercept` states, Ripper Mode, the blade-plane effect and ZanDisp,
slow-motion for effects / sounds / the rest of the world, exact cut planes from the
slash motions, the cut-face records' attribute / value, the `DRInfo` hit sources and
entry flags, the `Pl001c` sweep's touch test, `.sop`, energy pickups / refill
(Zandatsu), the heap limits of the exe.

Debris objects *(exe, 2026-10-13, `blade/debris_objects.rs`)*: the decisions are
ported as pure helpers (life limit and fade, removal score, launch impulses, centre
of the parts, add-to-world, set-life). Still missing as callees: `0x005DF3A0` (the
start test of `0x005E1730`), `0x005D9DB0` (the default life limit of `0x005DE320`),
`0x009FD240`, the `0x0093DB90` / `0x0093DBD0` type tests (`0x005DC340`), the motion
frame queries of `0x005D83B0` / `0x005D8ED0`, the model-matrix copies of
`0x005D97E0` / `0x005DBB10`, and the Bullet nudge of `0x005E1870` (thunk
`0x005E2C20`).

DRInfo work *(exe, 2026-10-19, `blade/damage_rigid.rs`)*: every `Lv<n>` command word is
matched as a substring in the exe order (`RECONST`, `MDEL`, `DELAL`, `DEL`, `COM`, `RTIME`,
`TIME`, `CUTOFF`, else `BULLET` / `PL` / `EM`); `DEL` takes 2 hex digits of **seconds**
(× 60) and only in a 5-character word; `RTIME` is `0x00DDE300(0, n)` frames; `DELAL`
clears the owner's `+0x364` 0x100000 (not the shadow); `CUTOFF` sets the cut control's
word 0 and clears `+0x364` 0x400000 (the pair `0x009FD240` sets up). The hit lock counts
down inside `0x0092B680` instead of reading hits; a `TIME` set by the next level's commands
stops the damage carry; `COMnn` runs the root `CommandList` group nn (`ALF` fade rate,
`RECONST`, `HITDYNA`, `DYNA`, `GR`). Level changes show / hide each level's `MeshList`
draws; the per-level Havok bodies stay events (one static collision per object).

Piece-model setup *(exe, read 2026-10-13, not ported)*: `0x00980430` picks the
piece builder: it returns mode 0 or 1 through `0x0097E810` (by field `+0x38`) when
`+0x94` is set, mode 2 through `0x0097BAF0` (ported) when `+0x90` is set, otherwise
-1. `0x00A1AB40` dispatches modes 0-4 to `0x00A1A8E0` / `0x00A1A980` /
`0x00A1AA20` / `0x00A1AAA0` / `0x00973F30`. `0x0097E810` walks the parts (stride
0xB0), marks their used bones, sums vertex / index counts and unions the part
AABBs. `0x0097CDD0` does the counts per cluster (stride 0x110). Only mode 2 is
ported; the part-based modes 0/1 and the AABB union are missing.

Raiden pass, still unported (see `player/controller/blade_work.rs` for the
ported decisions): `0x00B89800`, `0x00B8C2B0`, `0x00B8C170` (engine-only
bodies), `0x00B8C600` / `0x00B8C630` (two virtual calls), `0x00B8AF00` (stick
yaw, needs the camera matrix builder), `0x00B8A620`, `0x00B8A1D0`,
`0x00B7E090`. The ported helpers are not yet wired into the controller; the
inferred `foot_lead` in `controller/base.rs` should move to `foot_phase`.

- Debris manager callers (partial): `0x0093DB80` (+0x898), `0x0093DC20` (+0x89C/+0x8A0
  unless flag bit 25 of `DAT_01BEA060`), `0x0093DC50` (+0x8A4 = 5.0, UI globals
  `DAT_01DC5560/68` = 0x80), `0x0093E110` / `0x00ACDEA0` (RTTI casts), `0x00941570` /
  `0x00941600` / `0x00ACEB90` (Raiden-side words +0xBFC/+0xC00/+0xC04 copied from
  the cut entity) and `0x009432A0` (collect entities into a caller array) touch
  entity classes (`BehaviorDebris` fields, Raiden's cut state) that the port does
  not model yet; the slot words in `debris_slots` have no readers wired in `debris.rs`.

### Root-execute fields and the Zangeki children (batch 13-3)

* `0x00BD2570`: `+0x3F4` = (`+0x564` < 2); `+0x30C` / `+0x314` (1 from Yoko's /
  Tate's exits `0x00BB88D0` / `0x00BB8640`, 0 at the enter `0x00BF1210`) −1
  while set; `+0x504` with timer `+0x508` (1 / 30 from the root enter
  `0x00BE5120`); Raiden's `+0x40C4` −= world dt (`0x00A93060`). `+0x378` is
  the aim **yaw** (vtable `+0x84` / `+0x88` are the rotation get / set), taken
  by Raiden unless `+0x2F4` or his kind is 4 / 8 / 9 / 0xC..0xF
  (`player/zangeki_ctx_fields.rs`).
* `0x00BF1BA0`: `ZangekiCtx::new` reads `zangeki_context::context_defaults`.
* Children: `Blade::pick_child` (Intercept 0x3E with its writers; never picked
  in R-00). `ZangekiOnParts` enter `0x00BB75F0` sets `+0x2FC`, its exit
  `0x00BD0590` clears it (RAY part QTE start / end).
* Jump Zandatsu: enter `+0xC0` = floor under the gut, `+0x40..+0x48` = 0 / 40 /
  70 (no reader in the execute); the landing takes the context `+0x360`
  placement first and resets it to (0, 0, 0, 1).
* Event-8 set-up `0x00BCF000`: with motion `"60c0"` (`DAT_016A27E0`) the target
  takes the handed object's x / z and `vtable +0x70` (0, −0.5, 0)
  (`zangeki_jump::setup_place`; not reached in R-00).
