# Enemies: R-00's cyborg soldiers and the Gekko

Code:

* `crates/mgrr-game/src/enemy/set.rs`: `<phase>_EnemySet.bxm` (placements) and the
  sub-phase's `EnemyRequest`;
* `enemy/assets.rs`: what an enemy loads (class, body, hit bodies, weapons, motions,
  battle parameters per difficulty);
* `enemy/em0010.rs`: `Soldier`, the `Em0010` action machine (perception, movement,
  blade attacks, rifle bursts, rockets, hit reactions, knock-down, limbs, death);
* `enemy/em0030.rs`: `Gekko`, the `Em0030` action machine (walk, kicks, stomp, combo,
  jump slam, stagger, leg cuts, legless states, death with the core explosion);
  `enemy/em0030/exec_states.rs` holds the smaller bodies it falls through to (waits
  `0x10001` / `0x10002` / `0x10008`, steps `0x40004..0x40006`, the turn `0x40001`, the
  parried `0x30003` / `0x30004`, `0x50006`, the crawl `0x5000B`, the leg-stuck family
  `0x70000..0x70006` with the `+0xDE8` timer, the legless drop `0xB0004`). Requests run the
  side test `0x00B62770` (`rules::side_test`): bit 31 of the leg state and the motion mirror
  `+0xE50`, used by the two-part attacks, `0x30002`, the crawl and the legless bodies;
* `enemy/brain.rs`: the `Brain` component over both classes;
* `enemy/gun.rs`: bullets and rockets in flight (tracers, deflection, explosions);
* `enemy/mod.rs`: `EnemyPlugin` (spawning, `--spawn`, waves, the per-tick
  `enemy_tick`, weapon posing, mesh visibility, the BGM director's view of the
  enemies), `SpineModel`, `EnemyPacks`;
* `enemy/cut.rs`: an enemy skinned on the CPU at its pose and sliced (Blade Mode), the
  Zandatsu spine;
* the fight itself (attack volumes, damage, hit effects, hit-stop, parry, lock-on,
  cuts, Zandatsu, the battle HUD) is `crates/mgrr-game/src/combat.rs` and
  `ui/combat.rs`, described in `docs/combat.md`.

*(exe)* marks what was read from `METAL GEAR RISING REVENGEANCE.exe` (Ghidra names from
this work, saved in `re/ghidra`) or from the game's data. *(inferred)* marks guesses,
which are listed again under "Deviations".

```text
FixedUpdate 60 Hz, GameSet::Objects
  player_tick   Raiden (controller: guard / parry / damage / Blade Mode / Zandatsu acts)
  enemy_tick    every enemy (Brain): sight -> action handler -> motion + root motion ->
                capsule, separation, pose, sounds, EffectTrack effects, shots from the
                muzzle; group alert; AttackCooldown; EnemyPresence (BGM director)
  gun::fly      bullets / rockets: Raiden (deflect / damage), the stage, explosions
  waves         next corps when the current one is down (--waves)
  combat::resolve   attack volumes both ways, hit effects, hit-stop, parry, target,
                    Blade Mode cuts (bodies, limbs, legs), spines
  blade::apply_cuts ...
GameSet::Motion: pose_weapons (in the hand / on the hip / on the back), mesh_visibility,
                 spine_pose, debris_explode
```

`--spawn em0142:1@-6,30@180` adds an enemy (object, `SetType`, metres right / ahead of
the stage start, yaw relative to the start, default facing Raiden); `--difficulty
easy|normal|hard|very_hard|revengeance` selects the groups and battle parameters.

## Where the enemies come from *(exe)*

The phase DAT `ph<n>/<phase>.dat` has `<phase>_EnemySet.bxm`, which is read at phase load
by `0x00C2A370`, with one `SetInfo` read by `0x00CA1790`:

```text
NewEmSetRoot
  Corps x32                    a squad (<Setting Name ...>)
    CorpsRoot/MemberList
      GroupList GROUP_00..15   <Setting Difficulty=bits Flag GenerateType ...>
        diffInfo/EnemyList/SetInfo   one enemy
```

`SetInfo` fields: `Id` (object id, `0x20142` = `em0142`), `Trans`, `Rotation` (yaw, in
radians), `SetType` (weapons), `Type`, `SetFlag`, `SetRtn` (the start routine), `Hp`
(-1 means the battle parameters' value), `ReflexView*` / `ScoutView*` (the sight cones:
yaw half-angle in degrees, pitch in degrees, distance in metres). Group `Difficulty`
is a bit mask of the difficulties the group appears on *(inferred from the data: pa10
uses 7, 24 and 31)*.
The sub-phase's `EnemyRequest` (`pa10_sub.bxm`) names the corps a sub-phase starts
with. For pa10 `start` that is corps 0, the opening event: three `em0142` blade soldiers
(`SetRtn` 6, `SetType` 0, `SetFlag 0x4228C1`) behind the crane. We spawn the soldier
family (`0x20010 / 0x20140 / 0x20142 / 0x20144`) and the Gekko (`0x20030..0x20035`), and
log the others (`em0220`, ...) as not implemented.

`--enemies 0,3` (or `none`) replaces the request. Enemies spawn in play mode, or
whenever `--enemies` is given. With `--waves` the listed corps come one after the other:
corps *n + 1* appears when every member of corps *n* is down (*inferred*: the game's
triggers, below, start them).

pa10's corps on Normal *(data)*: 0 three blade soldiers (the opening); 1 a blade soldier
and two rifle soldiers (`SetType` 1, `SetRtn` 11) at the far end of the road; 2–5 one
blade soldier each on the raised walkway (`SetRtn` 7, y ≈ 14.9); 6–7 two more there; the
rest are empty on Normal. The Gekko (`SetType` 1, `SetFlag 208`) is in corps 10 and 21,
in groups with `Difficulty` 24: **Very Hard and Revengeance only** *(exe)*: the set loader
`0x00CA6270` keeps a group when `Difficulty & (1 << difficulty)` (0 Easy .. 4
Revengeance), and the `diffInfo` entry nearest the difficulty for the parameters.
Retail R-00's phases are pa10, pa15, pa50 and pa70 (the ones with BGM and `ckmsg`); none
places a Gekko below Very Hard (test `r00_gekkos_only_on_very_hard_and_up`). pa20 / 30 /
40 / 60 / 80 / 90 are old `EmSetRoot` prototypes; the only caller of
`prologGekkoAppearEvent` (registered in `prologTrainEvent.cpp`, `0x00D64A10`, handler
`0x00D5CC50`) is `pa40.trg`, an unused prototype. So a default run (Normal) has no Gekko;
`--difficulty very_hard` brings pa10's, and `--spawn em0030@..` stays a dev-only extra.

**Triggers** (for subsystem 15): `pa10.trg` names the sub-phases' battle steps
(`btl_01_start`, ...) and the hint messages; the corps are started from there and from
the phase scripts, which are not read yet.

## What a soldier loads *(exe)*

| Object | Holds |
|---|---|
| `em0142` (body; `em0010`, `em0140`, `em0144` are variants) | WMB, textures, `em0142_col.hkx` (a convex hull per bone: the hit bodies), `CutInfo.bxm`, `.sop` |
| `em0012` (the `Em0010` class, loaded first) | `Em0010_*.mot` + seqs, `Em0010_animationMap.bxm` (603 units), `Em0010_battleParameter.bin`, `em0012.bnk`, `em0010.eff` |
| `em014f` | extra motions (paired and small-blade sets) |
| `eme012_us` | English voice bank (`em0010_vo_line_*`) |
| `wp0030` / `wp0040` / `wp1003` | HF machete / rifle / RPG (weapon type 1 / 2 / 3) |
| `et0501` | the Zandatsu spine (`naizou_*` vertebrae, `blue_*` glow; created by `Pl0000_createDatsuTarget` `0x00B88B90`) |

`enemy_dump` (example) prints a body's DAT members, hit bodies and `CutInfo` boxes:
`cargo run --release -p mgrr-game --example enemy_dump -- em/em0142.dat`.

## Startup: `Em0010_startup` `0x00B53390` *(exe)*

* **Capsule**: `CharacterControl_create(this, 1.9, 0.5, ..)`. Gravity is the world's
  ×5 (`0x008EBCD0`) ×0.5 (`+0xF4 *= 0.5`; *inferred* that this field is the gravity factor).
* **Hit points**: battle parameters `0x37` + random up to `0x38` (or `0x33` / `0x34`
  with `SetFlag 0x2000`), int column 4. That is 55 + 0..10 on Normal, so R-00's three have
  65 / 61 / 57.
* **Weapons by `SetType`** (`+0x13DC` / `+0x13E0`): 1 → rifle, 2 → RPG, 3 → blade + rifle,
  4 → blade + RPG, 6/10/14 → rifle + blade, 7/16 → RPG + blade, 8 → none,
  15 → blade + 4, 17 → 6, 18 → 6 + rifle, 19 → rifle + 6, other → blade (R-00's
  `SetType` 0).
* **Attack interval** `+0x18E4`: battle parameter `0xB1` (float), +2 s with
  `SetFlag 0x40`.
* **Start routine** (`SetRtn`, tail of `Em0010_startup`; `enemy/em0010/entry.rs`): the soldier
  starts sheathed (`+0xFA4`). R-00 uses 0 (stands sheathed, draws on finding the target), 3
  (`pa15` `em0140`: jump down `0x100002`, units `0x2D6` / `0x2D7` / `0x2D8`, blade drawn, ends in
  the run `0x13`), 6 (the opening: blade drawn `0x00B3A190`, the walk `0x100003`: it turns to
  the target from the first frame, its think `0x00B410E0` attacks within 5 m in sight, steps
  away when hit, strafes after 60 frames out of sight and `SetWait` under 4 m), 7 (the pa10
  walkway: drop from above `0x100004`, units `0x4BD` -> `0x4BE` until landed -> `0x4BF`, lands
  with the blade on the back and draws on finding the target) and 11 (rifle in hand, wait).
  The drops set `+0xDD4` 0x4000 (no caution change meanwhile: the soldier cannot notice
  mid-air), the post becomes the landing spot, the ground contact (`vt+0x314` / `0x318`) is on
  only while motion flag 12 is up in `0x4BD` (animation height drives the body otherwise).
  Not ported: routines 1, 4, 5, 8, 10, the patrol an `InitialRtn` 4 ends the drops in.
* Body meshes: `hand_mac` (the hands gripping the machete) is shown only when the blade
  is drawn, and `hand_gun` only when it is not. `hand_mac2`, `saya_Double`, `rifle_ATT`
  and the `*_DEC` cut decals stay hidden.

## The action machine *(exe)*

The exe keeps the action at `+0x618` and its step at `+0x61C`
(`Em0010_requestAction` `0x00B39F00` → `Behavior::setState` `0x00A8CAF0`). A request
replaces the action, so the last request in a frame wins. The dispatcher
`Em0010_updateMain` (`0x00B5F290`) runs the handler. Handlers play an animation-map
unit (`Behavior_requestAnimationByMap` `0x00AA4080`: id, blend, speed) on step 0, then
watch the motion's end or its `FlagsTrack` bits. When a handler is done it calls
`Em0010_setWait` (`0x00B45C60`), which goes back to the combat wait `0xE` (blade) or the
no-weapon wait `0xB`. The full table of ids, handlers and motions is in
`enemy/em0010.rs`; in short:

| Actions | What |
|---|---|
| `0x100003`, `4`, `0xB`, `0xE` | walk (start), notice, waits |
| `0x10..0x12`, `0x13`, `0x14`, `0x16..0x18`, `0x19..0x1B` | strafe, run at the target, run to a point, turns, steps away |
| `0x10000`, `0x10001`, `0x10002`, `0x10004`, `0x10005` | slash `2100`, slash `2101`, jump-in slash `2102` (speed √d²·0.25, clamped 0.2–1.2), three-hit combo `2110`, turning slash `2105` |
| `0xA0000`, `0xA0001`, `0xA0002`, `0xA0004` | light hit (by side, random of two or three), heavy hit (157-frame `5114` etc.), knocked back by a parry (`5010`), knocked down + get up |
| `0xA0005`, `0xA0006`, `0xA0008` | the stun (`0x00B3D760`): down `0x1A7` (`5143`) and lying `0x1A8` (`5144`) for param `0x47` × 60 frames (10 s); hit while lying: `0x1E3` / `0x1E4` at random then lying again. Zandatsu-able (`+0x68C`), cannot die (`Em0010_onHit`); entered on hit flag `0x800000`, here from Raiden's perfect parry *(inferred)* |
| `0xB0000` | death `41a0..41a2` (232..342 frames), `em0010_se_dmg_spark_death` at the blow; the body vanishes (`Em0010_vanish` `0x00B346D0`: `em0010_se_dmg_vanish` / `spark_explosion`, effect 3, item drop, hidden by `0x00B2AA90`) when the first of two clocks runs out: the death's step 2 (motion end + 0..60 frames) or the dying timer `+0x15BC` set by the killing blow (`0x00B3B5C0` → `0x00B345B0`: 240 + 0..120 frames, counted by `0x00B3BAF0`, then `0xB0002`). So 4..6 s after the kill at the latest; the exe deletes the hidden body 180 frames later (the port removes it at once) |

**Combat brain** `Em0010_thinkBlade` (`0x00B54DB0`), run in the combat wait. If the
soldier may attack (`Em0010_canAttack` `0x00B52800`: its own cooldown `+0x1088` is over,
it is in battle, and no other soldier holds the attack; always when within 1.5 m) and the
target is within 5 m, it requests the jump slash. That is overridden by the combo under
3.5 m and the slash under 2 m; behind it within 2.5 m, slash 2 / turning slash. Else:
strafe within 6 m when the wait timer ran out, step away under 2 m, run when farther than
6 m and within 30° (or 10 m and 45°), step away when being attacked (1 in 3), turn when
facing away by more than 45°. After a step (`0x00B56940` / `0x00B56DB0`) there is a 1-in-4
attack within 5 m and 30°. After a strafe (`0x00B42FD0`) there is a 1-in-4 jump slash. One
attack runs at a time across the soldiers: each attack arms the shared cooldown
(`EnemyManager_armAttackCooldown` `0x00C27260`, the soldier's interval × 60 frames), and
`EnemyManager_attackCooldownOver` (`0x00C15850`) tests it.

**Perception**: the engine's caution manager (`+0xC10`, state `+0xC4C`: 0 normal,
2 notice, 4 battle) calls the soldier's notice (`Em0010_onNotice` `0x00B48ED0`) and
found (`Em0010_onFound` `0x00B48F90`) callbacks. Notice (action 4, `0x00B42230`): a
turn-look `0x28..0x2B` by the side the target is on, plus one of two voice lines
(`em0010_vo_line_nortice1` / `..._action_nortice`). Found: battle, `SetWait`,
`em0010_vo_line_found_1st`. The sight cones are R-00's `SetInfo` values (`ReflexView`
60° / ±15° / 15 m, `ScoutView` 60° / ±20° / 25 m).

**The caution manager** *(exe, `enemy/caution.rs`)*: `cEnemyCautionStateManager`
(vtable `0x0163F71C`, the enemy's sub-object at `+0xC10`; update `0x00A89560`). Levels
(`+0x3C`) 1 normal, 2 notice, 3 alert, 4 battle, each with a row of the soldiers' table
(`DAT_018A7C18`; `DAT_018A7B88` for set flag `0x20`) as `0x00A82B40` installs it:
`[id, a, b, reflex yaw, pitch, dist, scout yaw, pitch, dist]` with the yaw limits and
distances squared — the exe compares the plain yaw with the squared limit (60° → 62.8°).
Rows: 1 `(-60, 1, 60°, 10°, 15 m, 60°, 15°, 25 m)`, 2 `(180, 180, …same)`, 3 `(900, 30,
180°, 90°, 50 m ×2)`, 4 `(900, −60, …)`; the soldier's `SetInfo` cones replace those of
levels 1 and 2 (*inferred*). Each frame the target's body (feet to 2.1 m, `0x00A85AA0`)
is tested from the eye: |yaw| below the limit, distance², the pitch window ± the row's
pitch overlapping the body, line of sight (`0x00A853D0`). Seen for more than 20 frames
the manager turns **suspicious** (`+0x134` bit 25; 20 unseen frames clear it). While
suspicious the meter `+0x100` fills 1 a frame plus `b · 0.2 · closeness` (1 at the
reflex distance, 0 at the scout one); the **reflex** cone goes to battle at once
(`0x00A88080`), a meter past `b` goes one level up (`0x00A87FF0`): about 20 frames of
sight → notice (level 2, the turn-look), 180 more → alert (3), 30 more → battle — sooner
when close, at once inside the reflex cone. Entering 2 calls `Em0010_onNotice`, 3
`0x00B320B0` (flags), 4 `Em0010_onFound`. A hit always alerts. *(inferred)*: the eye
(1.6 m above the feet at the body's yaw; the exe uses its head bone), the line of sight
(one ray to the body's middle).

**Group messages** *(exe)*: entering level 2 (`0x00A87430`) or 4 (`0x00A87550`) from the
soldier's own perception sends message 1 / 2 (`0x00A85670`, `0x00A85780`; queued by
`0x00C5E350`) to the members of its corps (`+0xB9C`), with the target's last position.
The receiver's handler (`0x00B403F0`) turns 1 into a notice at that point (level 2 only
from below, `0x00A883F0` ? `0x00A88180`: the look of `Em0010_onNotice`) and 2 into
battle; a received message is not passed on. *(inferred)*: delivery on the next tick
(the queue's dispatch was not traced). **Sight sharing** (`0x00A88C40`): a soldier
whose `SetFlag` has 0x8000 goes to battle when a corps member in battle (*inferred* for
the member's flag `+0xDD8` 0x200000) stands in either of its cones (feet to 1.7 m, line
of sight); one sharing a frame. **The search-point stack** (`+0x10`, `0x00A82D70` /
`0x00A87BA0` / `0x00A88620`): (level, frames) entries, the timer runs down and pops;
the search's end (`0x00B40AF0`) pushes (4, 600) + (2, 600) or (3, 600) + (2, 600) —
translated (`caution::SearchStack`) but not fed. The entries are search kinds 2..5, not
caution levels: the run to the point (`0x00B3FF10`, `enemy/search.rs`) aims at the stack
top's point (2 / 5: the last known point `+0x5C0`, or the target's own position for kind 3)
and on arrival (within 0.5 m, 2.5 m for kind 3, or facing it within 90° under 1 m) pops;
the new top 3 runs the step `+0x34C`, 4 sets caution row 4 (`0x00A88B50(4, 0)`, a set, not a
drop), runs `+0x34C` and plays unit 0x23. **No drop of the caution level is in these
functions** (searched: pop `0x00A87BA0`, push `0x00A82D70`, tick `0x00A88620`, the
per-level steps `0x00A87800..0x00A878F0` only call the soldier's `+0x2B4..+0x2C0`), so levels
still do not drop back. The `SetInfo` views go over the table rows of levels 1 and 2 when
their distance is above 0 (`0x00B2EC00`). **Hearing** (`0x00C46EF0`, `search::noise_count`):
each noise source other than the listener's own (entry `+0x10` pos, `+0x20` velocity,
`+0x30` radius) counts when its one-frame sweep (*inferred* factor 1.0, the argument was
dropped by the decompiler) meets a sphere of radius entry + 10 m round the soldier
(`0x00D92360`; a source with no motion never counts). Any count raises the level by one
(`0x00A87FF0`) both when unsuspicious and when suspicious, after the reflex-battle check
(`CautionManager::noise`, fed false: **no code calls the noise adders** `0x00C601E0` / `0x00C60180` (no xrefs; list `0x01D61B20`, `enemy/noise.rs`), so no step, run, attack, blast or cut posts noise in the exe; no byte-level scan for function pointers was done). The
search end (`0x00B40AF0`, phase 3) closes with action 0x13 / 0x20005; the pushes and units
are in `search::push_end` / `end_units`; its runtime (look units, timers) is unbuilt.

**Alert director** (2026-10-12; `enemy/alert.rs`, `0x00C49270`; found after the search functions
showed no drop). The global `cEnemyCautionManager` (`0x01D64250`, update called from `0x00A54490`)
is what lowers the soldiers: states 1 and 3 count a meter (99.99) down at `1 / divisor + 0.01`
per frame (divisor by distance band of the nearest soldier and stage 0..2); at zero state 3
returns to 1 and sends every soldier the entry `0x00A885D0`, state 1 raises its request flag; a
set request (with the hold bit `DAT_01BEA060 & 0x2000000` clear) sends `0x00A88600` and goes idle.
State 2 waits for a quiet period, then state 3 (`0x00A88530`). Built as a state machine with the
player / soldier queries as inputs. Not ported: the soldier-side effect of the entries
(`0x00A87EA0`), the helper queries. **Parameters of Raiden, settled (2026-10-12)**: zero. The
object is static and zero at load; `0x00C20290` is the only writer of `+0x24 / +0x28 / +0x34..+0x60`
(the ctor `0x00C609A0` zeroes them, no absolute reference to those addresses, the class's own
functions store only the state `+0x2C / +0x30`), and it is called only from `0x00AC2180`, the init of
`PlBaseDLC` (`Pl1400` / `Pl1500`; ids 0x11400 / 0x11500). Raiden is `Pl0000`. So rate = `1 / 0 + 0.01`
= infinity, quiet time 0, stage time 0, edges 0: when the last soldier in battle loses sight (20
frames unseen), state 2 -> 3 sends `0x00A88530` (level 4 -> 3), next frame 3 -> 1 sends `0x00A885D0`
(-> 2), next frame 1 -> 0 sends `0x00A88600` (-> 1): everyone calm in three frames, unless a soldier
refuses (`0x00B321D0` via `0x00A87A80`, below; the command is sent once and missed). Applied by `Soldier::director_command` (`em0010/director.rs`), 2026-10-12 second pass:
**gate `0x00B321D0`** (`may_change`): refuses a dying soldier unless its hold kind `+0xDC8` is `0x1E`
(*inferred* from `+0xA48` / `+0xCC` being set while it exists), a guard bit (motion flag 5 or 6, set per
frame by `0x00B5F290`) unless `+0x1740` = 1, the actions `0x100005` (follow a path, not a slash: the
earlier note was wrong) and `0xB000A`, vanishing `+0x1B24`, motion flag `0x1E`, `SetType` 8
(`+0x19B8`), a search entry of level 2 on top; with the global event bit `0x2000000` only `SetFlag`
0x8000 soldiers outside `0xB0008` / `0xA0020` (the port has no source for that bit: clear). Not
modelled because nothing sets them: `+0xDD4` 0x4000 (drop-in actions), 0x800, `+0xDD8` 0x200000.
**Callbacks** by the level dropped to (owner vtable `+0x2AC` / `+0x2A8` / `+0x2A4`): 3 only the calm
flags; 2 (`0x00B491F0`) legless -> `0xB000A`, `SetFlag` 0x8000 -> `0xC0007`, else `0x21`; 1
(`0x00B490E0`) legless -> `0xB000A`, outside action 8: weapon drawn (`+0xFA4` = 0) -> sheathe `0x20`,
else walk `7` to the post. The level-1 drop also clears the head mark (`+0x824` = 0, `+0x828` = 120;
the HUD reads it in `0x00CD4720`, not ported, and the raise-side writers `0x00A87430` / `0x00A87550`
are not either). Actions ported in `em0010/post.rs`: draw `0x1F` / `0x23`, `0x20` (blade cue 100
frames), `0x21` (-> `0x22` toward the target's position), `0x22`, `7` (post = set position, heading =
set rotation *inferred*), `0xB000A` (`knockback.rs`; the callbacks count the retreat first, `0x00AC48E0`), `0xC0007` -> `0xC0008`
(to the point the soldier stood at when it found the target, *inferred*). `+0xFA4` = sheathed:
`SetWait` stays in the plain wait, `found` (`0x00B48F90`) draws with `0x1F`. Not ported: shield /
armoured / kind-6 units, navigation (straight line), the route walk `0xC0005`, the request queue of
`0x00B39F00` (a request during a reload waits). **`0x00A884F0` /
`0x00A88BE0` are not live**: `0x00C3CCB0` sends `0x00A884F0(0)` to the soldiers only with its argument
set, and all its callers (the director's own update, `0x00A87550`, other classes) pass 0;
`0x00A88BE0` is sent only by `0x00C3CDF0` with arguments (1, 1), whose sole caller `0x00A87430` passes
(0, 1); the first-blood radio `0x00B32100` (vtable `+0x2B4` / `+0x2B8`, from the per-level steps
`0x00A87800` / `0x00A87850` in `0x00A89560`) sends `0x00A884F0(1)` for itself only with `+0xD44` bit
0x800000, which no instruction in the image sets, so it is not wired. Not checked: the retail process's memory.

**Hits** (`Em0010_onHit` `0x00B4DDD0`, `Soldier::on_hit`): Raiden's blows arrive as his
hit records (`crate::raiden_hits`: kind, damage by difficulty, level, the `+0x8C` / `+0x90`
bits). Kinds 0 / 1 / 2 / 0x1B0 / 0x147 are ignored. In the guard stance (`0x110001..3`)
a blow below level 6 (any level at rank 2) is blocked: the soldier faces Raiden and plays
the block `0x110002` up to the limit (`+0x1740` < 1 at rank 2, else 2), then the counter
`0x110003` (unit `0x483`, flag 10 → the counter slash `0x10003`). The rank `+0x1B60`
comes from the difficulty (Hard 1, Very Hard / Revengeance 2, `0x00B50E00`). Otherwise a
guard roll (kinds 0x4A..0x4C, 0x10 / 0x30 / 0x32..0x35 by rank) takes no damage and
guards; the damage lands, `+0x90` bit 0x1000 kills outright, death at 0 (a Zandatsu-able
soldier keeps reeling). The reaction is the last request of: the light hits (`0xA0000`,
every second `0xA000A`; not under motion flag 0x10 or guard flags 5 / 6), kinds 0x42 /
0x63 / 0x44 → `0xA000A`, 0x3B → `0xA0017`, 0x3E → `0xA0018`, 0x46 / `+0x90` 0x8000000 →
the launch `0xA0012`, 0x34 / 0x40 → `0xA000F`, `+0x90` 0x2000000 → knock-down `0xA0004`,
0x800000 → `0xA0005`, 0x1000000 → thrown `0xA000C`, kinds 0x4B / 0x4C → lifted `0xA0014`
(or the guard), `+0x8C` 0x800 → down and up `0xA0015`, `+0x90` 0x80000000 / 0x40000000 /
0x20000000 / 0x80000 → `0xA0017` / `0xA0018` / blown away `0xA0019` / heavy `0xA0001`.
The light hits' thinks (`0x00B3CA20` / `0x00B3DD80`) try the guard chance `0x00B3AF80`
(faced, every 4..9th time on Normal: parameters `0x69` + rand(`0x6A`)), and the step-away
think guards 1 in 4. The stagger meter `+0x174C` is counted but never read. Each of
Raiden's blows gives the soldier the record's hit stop (`+0x10` frames at rate 0.01,
`Behavior` vt +0x214 through +0x21C) and 2 invincible frames (vt +0x220 = the timer
`+0x8D8`, not a gravity factor); a block's hit stop is parameter `0x56` (10), its push
(0, 0, −0.2) m a frame decays by 0.7 a frame (`+0x15A0`, `0x00B60310`). A Zandatsu-able
soldier at 0 hit points gets the death spark and a vanish 240..360 frames later
(`0x00B345B0` / `0x00B346D0`); its reactions hold their last step until then.

**Limbless soldiers (2026-10-12, ported: `em0010/limbless.rs`).** `Em0010_setWait` goes to
the legless actions when `+0x1744` is 1 (cut kinds 4 / 5 / 8 / 9 / 0xF, `0x00B4C530`; kind 0xE
a second time is the light hit `0x60007`) and to the armless ones when it is 2 (kinds 6 / 7);
`0x00B5F130` then runs only `0x00B51FC0` / `0x00B52090` as thinks. Legless: wait `0x60000`
(`0x366`; 60-frame hold), crawl `0x60001` (`0x367`, beyond 2 m once the hold is over), blade
`0x60002` (`0x368`, within 3 m / 45 deg, cooldown 30), aim `0x60003` (`0x36A`) → rifle wait
`0x60004` (`0x36B`) → fire `0x60006` (50 frames, 15 rounds 6 frames apart, arm layer `0x36C`;
within 10 m / 30 deg, 45 deg for kinds 8 / 9) or step back `0x60005` (`0x36D`) beyond 11 m /
31 deg; lying turns `0x60009` / `0x6000A` (`0x374` / `0x375`) beyond +-30 deg (50 deg for
kinds 8 / 9), ended within 10 deg; light hit `0x60007` (`0x36F` / `0x370`), death `0x60008`
(`0x372`, effect `0xE4`). Leg kinds 8 / 9 use the `0x49x` units. Armless: wait `0x50000`
(`0x37B`), crawl `0x50001` (`0x37D`), blade `0x50002` (`0x37F`), aim `0x50003` (`0x381`), rifle
wait / fire `0x50004` / `0x50006` ("HAIZURI ASS" blends over `0x386` / `0x382` / `0x385`), step
back `0x50005` (900), unarmed strike `0x50007` (`0x389`, within 2 m when no weapon is usable;
the cut kind 7 side mirrors the units and, as `+0x1748` bit 1, disables the weapon).

Legless knock-backs, give-up (2026-10-12, `em0010/knockback.rs`): the hit
handler's legless block (`0x00B4DDD0`) asks for `0x6000B` (knock-down `+0x90` 0x2000000;
`0x00B49AA0`: faces Raiden, `0x4D3` → `0x4C4` until landed → `0x4C5`, leg kinds 8 / 9
`0x4CF` / `0x4D0` / `0x4D1`; Zandatsu-able through the fall), `0x6000C` (`+0x90` 0x800000;
`0x00B49D70`: `0x4A7` up at parameter `0x48`, 8 invincible frames, `0x4A8` → landing),
`0x6000E` (`+0x90` 0x1000000; `0x00B4A050`), `0x6000D` (Zandatsu-able; `0x1E3` / `0x1E4`,
speed parameter `0x4C`, -0.3 after a thrown blow) → `0x6000F` (`0x00B4A160`) → `0x60010`
(`0x4A9`, then the attack timer and `0x00B3B400`: a dying soldier holds, else `0xA001D`,
`0xA0011` only if not legless); the stun `0x60012` (`+0x8C` 0x20000 or 5 hits of kind
`0x54` within 180 frames; `0x1C3` / `0x1C4` + effect 200 / 201 for 300 frames → wait; from
step 6 `0x1C2` → get up); `0x60011` (`0x4AB`, `0x00B32700`) has no requester found. The four
waiting / crawling thinks of both limbless modes start with the give-up test `0x00B34F30`
(timer `+0xBD0` counts while off screen or unseen, limit parameter `0x9F` x 60 frames; also
beyond parameter `0xA0` metres; not while Raiden is busy) → `0xB000A` (`0x00B2F940`: 10
invincible frames, effect `0x1CC`, mesh alpha -0.01 a frame for 150 frames, then removed).
Mesh alpha (`render/fade.rs`): the exe keeps one alpha per mesh record (`+0x1C` of each 0x70-byte
mesh; set for all by `0x00AC8FD0`, read from the first by `0x00AC8F80`, set with the linked
objects' by `0x00B2EDC0`); `0x00FB0190` copies it to the pixel constant c77 `.w`
(`prefogcolor_enhance`), the shaders output it and a draw below 1 is blended. We give the
fading object blended copies of its draws' materials (weapons too) and write c77 `.w`
(`Brain::mesh_alpha`; shared with the debris fade `0x005DDA00`). Users: the give-up
(`0xB000A`, also `0x00B50E00`'s timer when `+0x1B24` is set), the Gekko's death step 3
(`0x00B6CFB0`, 1/90 a frame; the Rust mapping from its `fade` counter is *inferred*), the late
death `0xB0004` (`0x00B3F9E0`, 1/90 a frame then drop `0x20010` and remove; `0xB0004` has no
requester in the port). Shadow casters of a fading soldier keep full alpha. Hang time
(`em0010/hang.rs`): the launches arm `+0xA20` / `+0xA24` (parameter `0x47` for `0x6000C`,
`0x4B` for `0x6000D` / `0x6000E`, `0x52` for `0xA0012`); `0x00AC41B0` starts the counter `+0xA28`
when the rise ends and, while it is >= 0, the fall's gravity factor is 0.05 instead of 1.1
(damping 0.99 ^ dt either way; rising 0.9). We only apply the 0.05 / 1.1 ratio to our
gravity (DEVIATION: the exe's own 0.01 m / frame^2 step is not what our bodies integrate).
The HUD call `0x00AC48E0` is the game work's slot `+0x4C` (`0x00C1B780`, interlocked
increment of `+0x84`, summed into `DAT_01B76168` by `0x00C2C390`, no reader found): bumped
once when the give-up is asked (`GameWork::retreat`; its meaning is *inferred*). `0x00B3B110`
(`cuts.rs::datsu_follow`): only with the last cut kind 0x10, by the piece kind `+0xDCC`: body
kinds kill + `0xB0002`, legs legless at motion flag 5 / `0xA001D` at flag 6, arms get up
`0xA0010` / `0xA0011`, 0xE legless, 0xF `0xA001D`; ported and tested but not called, as
`combat` applies a Zandatsu cut's piece kind at once. Busy (`0x00AC82F0`) is *inferred* to be Raiden in Blade Mode; scripted-event
global bits count as clear. The armoured variants (`+0x4B0` 0x20170: `0x576` / `0x577`,
`0x1001A`, handler `0x00B4F530`) are not R-00's soldiers (family `0x20010 / 0x20140 /
0x20142 / 0x20144`), so they stay unported. *Inferred*: a looping unit ends after one
round; the mirror bit is the left arm. Note: the exe's lying turns have no re-request, a soldier cut facing away
(more than 90 deg off) stays in `0x60009` after the animation (as in the exe's thinks).

The Gekko's blows (`0x00B6BE30`, `Gekko::on_hit`): hit stop and invincibility as the
soldier's, the flinch layer `0x9A` / `0x9B`, the leg counter (parameter `0x15`, by damage)
→ leg flinch `0x60000`, the stun meter by damage (parameter `0x25` within `0x26` frames)
→ `0x60004`, the heavy hit `0x60001` only for kind 0x56 at level 10, kinds 0x4B / 0x4C
while flinching → `0x60003`. The record's hit part `+0x128` is taken from the touched hit
body's bone (*inferred*: right-leg chain `0x050..` → 1, left `0x030..` → 2, else 0) and
picks the leg flinch's units (1 → `0xA0`/`0xA1`, 2 → `0xA2`/`0xA3`, 0 → `0x9E`/`0x9F`) and
the armour part `0x00B67A90` breaks under parameter `0x16` hit points (0 the body and both
legs; `_EFD01` / `_EFD03` / `_EFD02` overlays, effects 400 / 0x191 / 0x192 and
0x193..0x195); kind 0x92 breaks all, `+0x8C` bit 2 all without effects. `+0x8C` 0x20000 →
`0x60002` (legless `0x60006`), `+0x90` 0x4000 → `0x70007` → the explosion `0x80003`.

Sam (`0x00434F00` with Raiden's records, `Sam::on_hit`): skipped while invincible or under
motion flag 9; the record's hit stop and 2 invincible frames; the knock-back `0x4000E` only
for `+0x90` 0x2000000; `+0x90` 0x8000 / kinds 0x55 / 0x57 are counted and end there. His
handlers' invincibility (vt +0x220): the step `0x1000A` (10 on its first frame, then 2),
the grabs (2 a frame), the wall leap (2 a frame until its landing unit `0x79`), the dash (10
when its units `0xD` and `0xE` start). His counter throw `0x30019` (`0x004222A0`): above Easy,
outside `0x30029` and his `0x4000x` reactions, Raiden's kinds 0x4A..0x4D make him throw
Raiden (Raiden's `0xED` `0x00417E00`: `Pl0010_92e0` from `em0020.dat` on Sam by its root,
then the get-up `0xCD`; Sam's `em0020_92e0`, attack `0x2A`'s damage on flag 56, then the
battle wait). Not reachable in R-00: the finish grab `0x200004` (hit points under `+0x12B8`,
which R-00 sets to 0), the counter `0x10000F` (needs `+0x1370` and the `0x80008` dodges),
the walkway leap `0x10007` (no requester found in the exe's code or data).

**Finish grab, struggle, walkway leap (2026-10-12, ported).** `0x00425630` (`0x200004`: unit
`0x10D`, no blend → `0x200005`), `0x0041A2D0` (`0x200005`: unit `0x10E`; past frame 99 the
struggle at frame 100 `+0x920`, unless held (`+0x1394`) one frame back each frame, `+0x924`
counts frames) and its think `0x00425760` (motion end → `0x200006`; `+0x924` ≥ 2000 or `+0x920`
≤ 0 → `0x200007`) are in `em0020/finish_grab.rs`; the request in `0x00434F00` (hit points
below `+0x12B8`, not Zandatsu-able, a cutting record: `+0x94`, or `+0x8C` 0x40000000, or
`+0x92` bit 0; kinds 0x5F / 0x94 never, 0x7E..0x81 always; Raiden told `0x21` → his `0xF5`).
Still unreachable in R-00: `0x0041EC40` sets `+0x12B8` = 0 and hit points 3000 there.
**Finish grab, rest (2026-10-12, ported, unit-tested only).** The think `0x00425760` in full
(step 2 with Raiden): every frame it asks the X-mash prompt (`0x00CBC8F0(0x1000)`); Raiden's
`+0xCFC` bit 0x40 (*inferred*: this frame's light-attack press) shows EST `0x88` at his bone
(not drawn), adds 10 to `+0x920` and sets the hold `+0x1394`; then the motion's end →
`0x200006`, `+0x924` ≥ 2000 or `+0x920` ≤ 0 → `0x200007` (`Struggle`, `finish_grab.rs`).
Every handler of the four (`0x00425630`, `0x0041A2D0`, `0x00432D20`, `0x00433120`) ends by
placing Raiden: locator bone `0x0F00` of Sam's motion (`0x00A8CE90`; e.g. `a680`: (0.17, 0,
1.11), yaw −π, kept by `mgrr_anim::Motion::sample_locator`) → Sam's place + the bone turned by
Sam's yaw, yaw = Sam's + the bone's (`Sam::finish_placement`). Outcomes (`finish_outcome.rs`,
one step machine): `0x200006` (`0x00432D20`: flag 56 each frame hurts Sam by 0x32 through
`0x0042C560` = round(0x32 × parameter 0x63), at least 1, held at 1 hit point) and `0x200007`
(`0x00433120`: flag 56 hurts Raiden by attack parameter `0x2F`) play units `0x115` → `0x116`
(`0x110` → `0x111`), `0x11A` (sword re-linked to his root; past frame 109 to bone `0x701`),
`0x11B`, then the sword music `0x0041B200` and the battle wait `0x20000`. Raiden's `0xF5`
(`0x0041A530`, message `0x21`, table entry → stub `0x00C0534C`; `player/controller/
sam_struggle.rs`): units `0x1A4` → `0x1A5` (`Pl0010_a680` / `a681`; in step 3 his motion time
is Sam's); its pre-think `0x0041A4D0` takes step 3 to 4 when Sam's action is `0x200006`
(`0x1AC` → `0x1AD` → `0x1B1` → `0x1B2`, `a690` / `a691` / `a69e` / `a69f`) and to 0xC for
`0x200007` (`0x1A7` → `0x1A8` → `0x1B1` → `0x1B2`, `a698` / `a699`); at the end the ground
back (`vtable +0x388(0)`). Wiring: `enemy/sam_finish.rs` (prompt through
`Combat::struggle_prompt`). Not built: the sword re-links, the damaged-body part flag, the
sword music, `+0x1370`, Raiden's camera / HUD / weapon calls and the global bit 1
(`0x004168F0`), the layer flags of his motion calls, the effect; the death at the end of
a lost struggle is *inferred* (the usual get-up). The walkway
leap `0x00431D40` is in `em0020/walkway.rs` (units `0xD` → `0xE` → `0xF` with the arc
`0x00422440` (3.0 / 0.5) to (0, 7, −38.6) yaw 0 before the finish, else the origin; each
frame the point `+0x894` metres past `t` (`0x00A581B0`, its result discarded) and
`t += rate / 15`; airborne `+0x894` −= 9.8 / (rate × 60) × 3 with its sign flipped when
negative, so it alternates between that value and 0; landing `0x10` → `0x20000`). Still no
requester of `0x10007` in the exe. The engine's Bezier path is `enemy/bezier_path.rs`:
`0x00A56C00` cubic, `0x00A572F0` derivative, `0x00A57720` segment length (Simpson over
`n = trunc(|span / 0.1| + 1) + 1` samples at `i × step`; the parity check after `_ftol2`
compares a remainder with 7, so it always adds one: 12 samples over 11 steps for a full
segment, 32/33 of a straight segment's length), `0x00A57A00` (parameter at a length: chords
of `(1 − u0) / (n − 1)`, linear inside the chord that reaches it, −1 past the end),
`0x00A5E090` (segments of three points, lengths with step 0.1), `0x00A581B0` (point past a
distance across segments). `0x00422440`'s 5 m halving test sits on the branch where the end is
higher, so it never applies; the sixth-of-the-distance tangents use the overwritten
`param_4` slot (distance / 6), not `k`.

**Attack power is looked up by the `+0x2C` key** (`0x00AC8520` → `BattleParameterImplement`
slot +8 `0x00D75420`, `assets::param_attack`): the `AttackTrack` `No` (soldier attack 4 = 40
on Normal, not record 4's 60), Sam's grab damage (`0x35` = 60). Plain parameters
(`0x00AC8660`, hit points, timers) are looked up by the record's id.

**The result word** each handler relays back to Raiden (vt +0x198 → his hit callback
`0x00BDA310` → `+0x27D0`): `Brain::raiden_hit` returns `HitReply { outcome, word }`;
`word` is `None` when nothing is relayed. Soldiers: 1, |0x40 with the cut flag and usable
energy, 0x40 → 0x20 for `+0x8C` 0x8000 / kind 0x92, 2 for a rolled guard, |0x20000 (0x20040)
for the lift, |0x80 at death. Gekko: 1, 0x41 with the cut flag once armour is broken,
|0x20000 for the lift, |0x80 at death. Sam: 1 (none for the counter throw).

**Thinks and `+0xDD4` bit 22** (`0x00B3FF10`, every frame): set unless the target is
out of sight and the navigation has not arrived at its point, or in sight beyond 20 m.
The blade and gun thinks only turn, strafe for a lost target or walk off while it is
set; without it the wait's think runs to the target (`0x14`). The port has no
navigation mesh (arrived = within 1.5 m). Before this a soldier that lost Raiden at
over 10 m flipped between the combat wait and a strafe every few frames. The hit
direction is taken relative to the facing (`+0x914`) and picks the motion: light front
`0x195..0x197`, back `0x198/9`, sides `0x19A/B` / `0x19C/D`; heavy `0x19F` (back) /
`0x1A0` / `0x1A1` / `0x1A2`. These come from the exe's windows (45°..135°; back = d² ≥ (π/2)²
for heavy, front = d² < (π/4)² for light). After a reaction comes a step away when the
target is close and in front.

### Ledge jumps *(exe; `em0010/ledge.rs`)*

The walks `7` / `0x22`, the runs `0x13` / `0x14` and `MSG_START_ATTACK`'s run `0xA` test, from
their second frame, three jumps and two back jumps. Where their data comes from:

- **Navigation link flags** (`0x00A8D3D0(n)` → `0x00C68A70`): bit n of the flags of the link the
  soldier's navigation agent (`+0x7D8`) is on (`+0x824`, set from `0x00C69C60` as the route
  advances, `0x00C70800`). The graphs are the phase's `_path.bin`, `_path_navi.bin` and
  `_path00..03.bin` (`0x00C75F70` → `0x00C74490`, a big-endian `InputBinaryArchive`: header
  `version` 0x20111216, node count, `dataType`, `linkBufferSize`, `append`; per node id,
  position, radius, flags, `groupNo`, `extendId`, a u16, link count and u16 link indices
  (0x30-byte nodes); then 16-byte links: target id, `width`, `flags`, length; then
  `hasParent` / `extendData` / `roomNum`). Every link of pa10 and pa15 has flags 0 (ignored test
  `r00_path_links_have_no_flags`), so the jumps `0x120000` (bit 10, `0x00B2EA70`) and `0x120004`
  (bit 7, `0x00B2E920`) never start in R-00 and are not ported.
- **`+0xD94`** (`0x00AC4D60(n)`, the back jumps `0x26` / `0x27` of `0x00B41B10`, `0x00B56420`,
  `0x00B567C0`): four words, each frame the OR of `soFlag0..3` of the areas of
  `<phase>_territory.bxm` containing the soldier (`0x00C3DAC0` from the pre-update `0x00AC7E90`;
  loaded into the manager `0x01D64300` by `0x00C49A40` at the phase start `0x00D44A00`, records
  `soWorkNo`, a u16, `soFlag0..3`, `soValue` and an area primitive `0x00D95780`). pa10 / pa15
  have no `_territory.bxm` (29 other phases do), so `+0xD94` stays 0 and the back jumps never
  start in R-00.
- **The ledge** (`0x00B2E9B0`, data-free): the floor check `0x00B33C90` (`"Em0010FloorCheck"`, a
  0.3 m cast down from 2 m up and 1 m ahead; floor = a hit less than 1 m below the feet, `+0x1928`)
  finds none, the wall check `0x00B33DE0` did not hit this frame (`+0x194C`) and the soldier
  stands on the ground (`0x008E2740` on its proxy `+0x764`) → the jump `0x120001` (`0x00B43870`)
  toward the cast's hit: `0x2D6` (ground contact with motion flag 12), `0x2D7` drifting 0.06 m a
  frame until the landing test, `0x2D8`; then the queued action `+0x1ADC` (the walk `7` resumes;
  the others `SetWait`). Not ported: the held-object test `0x00B35500` (→ `6`) and think 7's
  contact test `+0x1B18` (`0x00B355E0`, → `0x1000A`). The exe's request also swaps any request
  for a queued `+0x1ADC`; the port uses the queue only at the jump's end. Gun soldiers run the
  walks' tests; their own run thinks (`0x00B57C10`, `0x00B583C0`, ...) are not ported.
- `0x00B41B10` (think `0xA`): with `+0xDD4` 4 (the wall check's 30 frames) it clears the bit and,
  within √10 m of the target, `SetWait`.

## Gun soldiers *(exe)*

`SetType` 1 carries the rifle (`wp0040`, weapon type 2), 2 the RPG (`wp1003`, type 3).
Before battle the gun hangs on the back (bone `0x520`, the weapon's `_0000` pose);
in battle it is in the right hand (bone 9, `_0001`), and the body shows `hand_mac`
(the gripping hands; `0x00B3A3A0` / `0x00B3A480` switch the hand meshes).

* **Rifle**: the combat wait `0x20000` (`2405`) with its think `0x00B57760`: walk
  (`0x20003/4`), run (`0x20005`, `2419`), and the burst `0x00B46D20`: the first round
  after battle parameter `0x8E` + random up to `0x8F` frames, then one every 6 frames
  (`0x0163D2F8`) while the magazine (`0x9B` rounds, `0x00B4D140`) lasts, then the
  reload `0x2000E`. A shot needs battle, the soldier's own cooldown, ≤ 40 m and a
  clear line (`0x00B30D00`). The round (`0x00B38210`, fired by the update `0x00B51460`
  on `+0x12D8`): from the gun bone + (0, 0.01, 0.39), 0.8 m a frame with drag 0.998,
  range 100 (125 frames), damage 3, spread ±1.5° (±3.5° while the soldier is off
  screen, `0x00B2E440`); a pool bullet (`0x00AE0640` / `0x00AD2750`).
* **RPG**: the wait `0x30000` (`6005`, think `0x00B57F20`), "RPG FIRE" `0x3000B`
  (`0x00B477B0`: warning line, aim for `0x8E` + random `0x8F` frames, fire through
  `0x00B38500` — the rocket at the target, damage `0x7D`), reload `0x3000C`. The rocket
  (`BehaviorBulletBase` kind `0xF`, `0x00AD7100`): 1.2 m a frame, speed × 0.96^dt +
  0.005 a frame for 2 frames then + 0.02 (cruise 0.5), homing beyond 3 m ahead by
  min(0.1 × angle, 3°) a frame, range 300, hit sweep 0.15 m, exploding at the end.
* **Projectiles** (`gun.rs`): muzzle flash (EST 0 of the weapon's pack), the sounds of
  `SeBullet.bxm` (`wp0040_se_gun_fire`, `core_se_bullet_pass`; `wp1000_se_rpg7_fire` /
  `_pass` / `_exp`), tracers drawn as streaks, the rocket's smoke (EST 1 of `wp1003`).
  Raiden deflects rounds in a ninja run (the codec says so) and with the sword (Blade
  Mode, guard, parry, swings; *inferred*): sparks (core EST 52) and `core_se_grd_bullet`.
  Rockets explode on Raiden or the stage (core EST 333, blast 3 m: Raiden and nearby
  soldiers).

## The Gekko `em0030` *(exe)*

The class lives in `em/em003f.dat` (`em0030_*.mot`, `Em0030_35xx` legless motions,
`em0030_animationMap.bxm`, `Em0030_battleParameter.bin`, `em0030.eff`); the body is
`em/em0030.dat` (53 bones, 28 meshes, 13 hit bodies), with guns on the head unit
(bones `0x010` / `0x020`): `wp0302` / `wp0303` launchers for `SetType` 1, else `wp0300` /
`wp0301` machine guns (shown; their firing actions are not done). Startup `0x00B722B0`: capsule 4 m /
1 m, hit points battle parameter `0x14` (250 on Normal; `0x3E` with `SetFlag 0x400`),
leg damage under `0x16`, stagger after `0x25` damage within `0x26` frames, attack
interval `0x32`. The action table (handlers, motions) is at the top of
`enemy/em0030.rs`; in short: the combat wait's think (`0x00B73040`) turns toward the
target, walks in (`0x00B73910`), and picks by distance and angle between the front kick
`2000`, forward kick `2050`, stomp `2020` (sometimes stuck in the ground), back kick
`2030`, the four-hit combo `2120..2126` and the jump slam `2300` (an arc to the target,
progress +0.04 a frame, 6 m high). Hits stagger it or play the heavy reactions by side;
a parry knocks it back.

**Leg cuts** (`0x00B688A0` cut evaluation, state `+0xDC0`): a lower leg off → state
7 / 8 (one side) or 0xB / 0xC (both), an upper one 9 / 10 / 0xD / 0xE, everything 0xF.
The Gekko falls (`0x90000`: `3530` / `3510` / `3550` / `3540` / `3560`) and lies
(`0xB0000`), crawls toward the target (`0xB0001`) and, with one leg left, attacks
(`0xB0002`). Legless it can be cut through, and the core exposes the spine (Zandatsu).
Death (`0x00B6CFB0`): `4000`, `em0030_se_dmg_spark_death`, then the explosion (core 333)
and a 90-frame fade. Its cries are `em0030_vo_*` (found, fall) plus the motions' SE tracks.

## Limbs *(exe + inferred)*

A soldier's arms (`R_arm_` / `L_arm_`), legs and head can be cut off in Blade Mode
(`docs/combat.md`): the part is skinned, sliced and becomes a piece; the body hides
the part and shows its `*_DEC` cap. The cut damages by battle parameter `0x7A` (50,
read by the soldier's cut evaluation `0x00B392C0`); the right arm drops the weapon, the
head kills, a leg puts the soldier on the ground (`5300` / `5301`, ours `LIMB_CUT`).

## Item drops *(exe)*

`enemy/item.rs` (function table in `docs/re/functions.md`, "Enemy item drops"). The soldier's
vanish (`0x00B346D0`, also at once for a body cut apart via `0xB0002`) and the Gekko's death
explosion (`0x00B67710`) call the class drop `0x00ACF6E0`: only for an EnemySet enemy, once
per (corps, `SetNo`) (`0x00C2A5B0`), not when a Zandatsu gut was taken out (`+0xBFC`). With
`ItemAlias` (`SetInfo`) the aliased item drops every time (R-00's `em0142` soldiers:
`0x36F036E1` FallViscera, the "self-repair units" of `pa10_HINT_ITEM`; Gekkos
`0x5E77DF51` FallVisceraMeca); otherwise the class rate table `em0010_ItemRate.bxm` /
`em0030_ItemRate.bxm` rolls 0..=100 on the unit of the class key (`0x00B347F0` /
`0x00B67800`) — `em0140`: 30 % InfoChip(S), `em0142`'s keys 3..5 are empty. The viscera
(`It0500`, model `it0500` with `et0501`'s textures) is thrown out (0.06–0.1 m a frame,
0.05 up), falls (+0.001 m a frame², ≤ 0.2), lands, glows cyan (EST 5), is picked up inside
Raiden's 1.5 m × 2 m volume one frame after landing, and gives `Viscera_Hp` / `Viscera_En`
of the difficulty (Normal 400 hit points, 400 energy; `ItemCureParam.bxm`) with
`core_se_sys_item_get`; it blinks after 20 s and goes after 22 s.

## Messages from the triggers *(exe + inferred dispatch)*

`cActEmMsgDirectByNumber` (`0x00C88350`) posts a named message (`enemy::MESSAGES`, the
table `0x014B13F0`) to the enemy manager's queue `0x00C5E350` with a target of
(corps, `GroupList`, `SetNo`). The port delivers it the next tick to the matching
members (`EnemyMessages`; dispatch *inferred*). Soldiers (`0x00B403F0`) act on
`MSG_START_ATTACK` (0xA): caution stack pushes by `InitialRtn`, then the run 0xA
(`0x00B29440`). pa10 sends it at `road` to corps 1 group 1 members 0 / 1: the two
`em0220` of Very Hard / Revengeance (class not ported yet).

A spine cut out and not taken settles and becomes a FallViscera item where it lies
(`0x00AE1C40` → `0x00951970`): moved > 0.5 m with |vy| < 0.1, or slower than 0.1,
while Raiden is not slowed.

## Per tick (`enemy_tick`)

Each soldier gets `TargetInfo` from `PlayerStatus` (distance², horizontal distance²,
height difference, yaw to the target relative to the facing — the exe's `+0xA84..+0xAA0`
from `BehaviorEmBase_updateTargetInfo` `0x00AC4490`). It runs its tick at the world time
scale (so it slows with Zandatsu / perfect-parry slows), and is moved by its root motion
through the stage collision as a 1.9 / 0.5 capsule (`physics::move_shape`). Then it is
pushed apart from Raiden and the other soldiers, posed, and its sounds are posted at the
chest (sound objects 200 + index). `EnemyPresence` (nearest enemy, nearest one in battle)
feeds the BGM director, so the stealth / battle switch of `bgm_pa10_statusSB_*` follows
real enemies unless `--enemy-at` scripts them. `MGRR_ENEMY_LOG=1` logs every soldier and
Raiden twice a second.

## Deviations

| Area | Exe | Here | Why |
|---|---|---|---|
| Caution manager | `cEnemyCautionStateManager` update, alert sharing, search routes | the update translated (`enemy/caution.rs`); eye / line of sight approximated, `SetInfo` cones over rows 1–2, no noise test, no level drops / search / return, group sharing inferred | drops, sharing and noise not traced |
| Notice | action 4 runs to the noticed point (`0x2C` / `0x2D`) | looks; the manager's meter decides battle | run-to not traced |
| Brain | `Em0010_thinkBlade` with the caution manager's group tactics, paths | the blade branch (simplified `canAttack`: own cooldown + one attacker at a time) | tactics not traced |
| Gun thinks | `0x00B57760` / `0x00B57F20` and the walks `0x00B51D50` / `0x00B47100`, runs `0x00B57C10` / `0x00B583C0` (read in full 2026-10-12: **no cover behaviour exists in the exe**; the side walks are the rifle's `0x20003/4` and back `0x20002`, the RPG's `0x30002..4`) | side / back walks by the four room probes (1-in-3 each, timer 1..2 s when the line is blocked), walk end by timer + 10 m or no room, turns, runs, bursts, rockets | patrol (`+0xB08`), lost weapon `0x23`, group-event camera link, comrade RPG `0x1000C`, blade / weapon switch not (no R-00 data) |
| Projectiles | `BehaviorBulletBase`, the bullet pool, flying along the gun bone | the exe's speeds, drag, ranges, spreads, damage, rocket homing (`gun.rs`); aimed at Raiden; the rifle sweep 0.05 m, 3 m blast, tracer streaks | the aim node as the exe (`update_aim`, `play_aim`), its target point Raiden + 1.2 m inferred; the shot layers `0x325` / `0x327` on layer 2 end with their motion (flag 0x10 not decoded); `"balkan"` sweep size and the blast not traced |
| Soldier hits | `Em0010_onHit` in full | the blade soldier's branches (`Soldier::on_hit`); not: armour strips, the shield guard, hit stops on a block / hit, the legless `0x6000x` reactions, the dead soldiers' reactions (`0x00B3C880`), `0xA000D` / `0xA0007`, Raiden's busy tests (taken as idle), the launch's horizontal speed `+0xA24` (its vertical `+0x894` taken as metres a frame); no navigation mesh for `+0xDD4` bit 22 | not traced / no R-00 record reaches them |
| Gekko turns | side by the target's angle | turn motion `0x3F` for the target on the left, `0x42` on the right | sides not verified |
| Group alert | messages 1 / 2 to the corps (`0x00A85670`, handler `0x00B403F0`) | the same, delivered next tick; the sight sharing `0x00A88C40` | the queue's dispatch; the comrade flag `+0xDD8` 0x200000 taken as "in battle" |
| Difficulty | `Difficulty` bits, battle parameter columns | bit *n* = difficulty *n* (0 Easy .. 4 Revengeance) | inferred from the data |
| `em0220` and the others | their classes | not spawned (warning) | later |
| RNG | the game's generator (`0x00DDE2A0` / `0x00DDE2D0` / `0x00DDE300`) | xorshift per soldier | deterministic captures |
| Separation | Havok proxies collide | horizontal push apart of the capsules | proxy world not traced |
| Death / cut bodies | `BehaviorDebrisEmActor`, `ModelCutCtrl` with `CutInfo.bxm` regions, `.sop` | dead: vanish after the motion; cut: CPU-skinned body sliced by `mgrr-cut` into Rapier pieces (`docs/combat.md`) | the exe's cutter not traced |
| Spine | `et0501` animated (`et0501_0000..0002`), follows the cut | bind pose, scaled 0.5, at the chest bone, then in Raiden's left hand | motions not hooked up |
| Effects | `em0010.eff` / `em0030.eff` by `EffectTrack` and the class's own events | the motions' `EffectTrack` (EffDataType 0) and the death effects 2 / 3 spawned; most of these ESTs use PART types the simulation skips; core 50 / 52 / 55 / 93 for hits and cuts | effect ids per hit not traced |
| Waves | triggers / phase scripts start the corps | `--waves`: next corps when the previous is down | subsystem 15 |

### Gekko wire in the world *(exe; `enemy/gekko_wire.rs`)*

* The AI throws `0x5000A` from the wait (`0x00B73B40`: 6..10 m, level, 1 in 5 of `rng(0,0x32)`); `0x00B6BC60` creates the wire (`wp/wp030b.dat`, motions `wp030b_<name>`, skinned like the other models) and `0x00B70D90` drives it; the zone request `0x00B68090` is made every frame against `EffectZones`.
* The throw's window `No` 22 (bone 19) against Raiden's capsule starts the grab (`0x00B68250`, kind `0x32`, `0xA0002`); Raiden runs action `0xE4` (`0x00B659E0`): placed by the Gekko's root, units `0x185/0x187/0x188/0x189`, mash prompt `0x4000` ("REPEATEDLY PRESS ANY BUTTON" on PC), hurt per flag 11, release `0xCD` / `0xDB` (`0x00B6E640`). A looping unit counts as finished once it wraps (`0x00A94CE0`).
* Checked in R-00 (`--spawn em0030@0,8@180`): throw, catch, tug (3 hits), release, Gekko kick follow-up.
* *Inferred*: the wire sits at the Gekko's transform (no extra root offset); frames synced to the Gekko's; `+0xA98` is |dy|; the wire is dropped if a hit leaves the throw; the `+0x2600` mash source is not modelled (only the pad press count).
* Not ported / not found: camera calls (`0x00DC1270`, `0x00B80920`), weapon call `0x008E3C10`, hit kind `0x33` and record `0x17` target, wire window `No` 23 (knock-back; target unknown), zone producers (smoke bullets, `0x0052FF40`), `0x50007` rush, queued attack at the turn end (param bit `0x40000`).

*Gekko legs, effect stops, nudges (2026-10-20, `enemy/em0030/legs.rs`).* The two leg objects `+0xE54` / `+0xE58` carry an attack permit `+0xBB0` and a flag `+0xBAC`: the request clears the permit and sets `+0xBAC`; the idle wait `0x00B60BC0` grants the permit leg by leg and the legless bodies (`0x00B621D0` / `0x00B62330` / `0x00B6D6D0`) both at once, each through the gate `0x00C158C0` (game state bits 0x400 / 0x40000000 / 0x8000000 / 0x20000000 of `DAT_01BEA060` clear, *taken as clear*; the second corps cooldown `EnemyQueries +0x48` run out), arming that cooldown for 5 s (`0x00C272A0`; `AttackCooldown.1`, `TickIn::leg_cooldown`). The parried / heavy-hit / stuck / death bodies stop their own effect 9 with fade 10 (`0x0043F5B0` on the custom controller `+0x798`, `TickOut::effects_stop`). The alert wait `0x10001` nudges the look-at yaw by −90° on loop 1 and +90° on loop 2 within (4 + √9)² = 49 m² while its 600 frames last. The turn `0x40001` leaves step 3 through its think `0x00B737E0`: the attack (`0x50005` beyond 135°, else `0x50000`, parameter 3) is queued and step 4 starts. The walk goal `0x00B67D50` follows the target; its arrival (1.5 m, 4 m in `0x40002`) is *inferred* as the horizontal distance (no navigation work). The death `0x00B6CFB0` picks `0x102..0x105` by the `+0xE68` family bits and breaks all three armour parts without their effects. Not ported: `0x00A8D280` (time group 5 into `+0x760`), the `+0xA50` call vt+0x344, the death's part toggles `0x00AC8D80` and its effect wait, the request's weapon link `0x009F8B10` / vt+0x314.

*Gekko vtable slots, placement, walk (2026-10-20, `enemy/em0030/vt_slots.rs`).* The small slots are pure functions: the foot targets `+0xE20` / `+0xE30` follow the body on set-position (by the old object position minus the new one, `0x00B61760`) and move-by (`0x00B617C0`); the legless think `0x00B61920` (within 2 m in step 1 and free → `+0x93C` = 90, step 2; `+0xD94` bit 1 or the `+0xE68` 0x4000 timer `+0x928` → step 3 to 4); the hold release `0x00B62140`; set-visible `+0xE6C` 0x20000; the leg slots `+0xE54` / `+0xE58` (attach sets the leg's `+0xBAC`, detach clears it, pre-draw `0x00B69B40` clears both). Placement `0x00B69F50`: a route with `+0xAFC` = 1 walks it (`0x10005`, home `+0x18B0` = `+0xB8C`), a path `+0xB24` follows it (`0x10009`, unit 9 at 0.05 × dt, `0x00B63170`), `+0xB84` 1 / 2 enters by a jump (`0xC0000`, or `0xC0001` on the path at 0.7 × dt, `0x00B6A9A0`; kind 2 uses the units `0x8C..0x8E` and leaves stuck-ready set); `SetFlag` 0x20 queues `0x40006`; the sight cones are `ReflexView*` / `ScoutView*` in degrees. The `SetInfo` offsets are not mapped to `set::SetInfo` yet, so placement has no caller. Live: the lost body `0x20001` (`0x00B6AE90`: `0x4D`, then `0x10008` to the home point), the walk `0x40002` with all six steps (stop `0x38`, `0x39` past frame 23, then the queued action), its think `0x00B73910` (the turn side from the target's facing to the Gekko, `0x00B62AD0`: ≤ 0 → 3, else 4), the queued branch of the turn end `0x00B6B4B0` (roll 0..7: 1 jump slam with room, 2 combo, 5 wire throw; queued behind `0x40000` with parameter 0x40000) and the landing recovery `0x00B6A460` (→ `0x40000`, cooldown held every frame).

*Gekko parry, fade-out, battle wait (2026-10-20, `enemy/em0030/parry.rs`).* The parry reaction `0x00B6B850` is `parry::parry_reaction`: modes 2 / 4 react unless the record carries `[0x23]` 0x10000000 (or mode 4 with armour off); over half its hit points the turn `0x40003` with parameter 0x40002 (kind `0xC1` also turns it round and sets `+0xE68` 0x10), else, unless already in `0x30002`, the knock-back `0x30002` queued with the side 3 / 4 / 0x80000000 by kind (`0xBE` / `0xC6`, `0xBF` / `0xC1` / `0xC7`, `0xC0` / `0xC5`, swapped when mirrored; other kinds turn); kind `0xC3` passes hit kind `0x2D` to the attacker's held object, `0xC4` releases; mode 1 marks `+0xE68` 0x2000 / 0x4000 / 0x800. The rewrite's parry has no hit kind, so `Gekko::parried` uses kind `0xBE` (*inferred*). The fade-out `0x80002` (`0x00B64C10`) lowers the alpha by 1/90 a frame (not by dt). The battle wait `0x00B736C0` beyond 10 m grants each leg its permit and arms the second corps cooldown, and plays `0x2E` mirrored by `+0xE50`.
