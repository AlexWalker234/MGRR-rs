# Enemies: R-00's cyborg soldiers

Code:

* `crates/mgrr-game/src/enemy/set.rs`: `<phase>_EnemySet.bxm` (placements) and the
  sub-phase's `EnemyRequest`;
* `enemy/assets.rs`: what a soldier loads (class, body, hit bodies, weapon, motions,
  battle parameters);
* `enemy/em0010.rs`: `Soldier`, the `Em0010` action machine (perception, movement,
  attacks, hit reactions, knock-down, death);
* `enemy/mod.rs`: `EnemyPlugin` (spawning, the per-tick `enemy_tick`, weapon posing,
  the BGM director's view of the enemies), `SpineModel`;
* `enemy/cut.rs`: a soldier skinned on the CPU at its pose and sliced (Blade Mode), the
  Zandatsu spine;
* the fight itself (attack volumes, damage, parry, lock-on, cuts, Zandatsu) is
  `crates/mgrr-game/src/combat.rs`, described in `docs/combat.md`.

*(exe)* marks what was read from `METAL GEAR RISING REVENGEANCE.exe` (Ghidra names from
this work, saved in `re/ghidra`) or from the game's data. *(inferred)* marks guesses,
which are listed again under "Deviations".

```text
FixedUpdate 60 Hz, GameSet::Objects
  player_tick   Raiden (controller: guard / parry / damage / Blade Mode / Zandatsu acts)
  enemy_tick    every soldier: sight -> action handler -> motion + root motion -> capsule,
                separation, pose, sounds; AttackCooldown; EnemyPresence (BGM director)
  combat::resolve   attack volumes both ways, parry, target, Blade Mode cuts, spines
  blade::apply_cuts ...
GameSet::Motion: pose_weapons (machete in the hand / on the hip), spine_pose
```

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
(`SetRtn` 6, `SetType` 0, `SetFlag 0x4228C1`) behind the crane. The other corps of pa10
also have `em0140` soldiers, `em0030` (Gekko) and `em0220`. We only spawn the soldier family
(`0x20010 / 0x20140 / 0x20142 / 0x20144`), and log the others as not implemented.

`--enemies 0,3` (or `none`) replaces the request. Enemies spawn in play mode, or
whenever `--enemies` is given.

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
* **Start routine** `SetRtn` 6: the blade is drawn (`Em0010_drawBlade` `0x00B3A190`,
  machete on the right hand, bone `0x009`) and the soldier walks (`0x100003`). Other
  routines: the stance (blade) or the no-weapon wait.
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
| `0xB0000` | death `41a0..41a2`, `em0010_se_dmg_spark_death`, then after up to 1 s and 180 frames `em0010_se_dmg_vanish` / `spark_explosion` and removal (`Em0010_vanish` `0x00B346D0`) |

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
60° / ±15° / 15 m, `ScoutView` 60° / ±20° / 25 m). *(inferred)* How the manager
decides is not traced: inside the reflex cone the soldier is found at once; inside the
scout cone it notices, and is found when the look ends (1.2 s). A hit always alerts.

**Hits** (`Em0010_onHit` `0x00B4DDD0`, the parts R-00 needs): hit points down, battle at
once, death at 0. Otherwise the reaction is knock-down (launch), heavy, or light. The hit
direction is taken relative to the facing (`+0x914`) and picks the motion: light front
`0x195..0x197`, back `0x198/9`, sides `0x19A/B` / `0x19C/D`; heavy `0x19F` (back) /
`0x1A0` / `0x1A1` / `0x1A2`. These come from the exe's windows (45°..135°; back = d² ≥ (π/2)²
for heavy, front = d² < (π/4)² for light). After a reaction comes a step away when the
target is close and in front.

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
| Caution manager | `cEnemyCautionStateManager` update, alert sharing, search routes | reflex cone → found, scout cone → notice then found after the look; no search / return | the manager's update not traced |
| Notice | action 4 runs to the noticed point (`0x2C` / `0x2D`) | looks, then battle | same |
| Brain | `Em0010_thinkBlade` with the caution manager's group tactics, paths, guns | the blade branch only (simplified `canAttack`: own cooldown + one attacker at a time) | R-00's soldiers are blade soldiers |
| Rifle / RPG soldiers, Gekko, `em0220` | `Em0010_thinkGun`, `Em0030` … | not spawned (warning) | follow-up (§7 row 13b) |
| RNG | the game's generator (`0x00DDE2A0` / `0x00DDE2D0` / `0x00DDE300`) | xorshift per soldier | deterministic captures |
| Separation | Havok proxies collide | horizontal push apart of the capsules | proxy world not traced |
| Death / cut bodies | `BehaviorDebrisEmActor`, `ModelCutCtrl` with `CutInfo.bxm` regions, `.sop` | dead: vanish after the motion; cut: CPU-skinned body sliced by `mgrr-cut` into Rapier pieces (`docs/combat.md`) | the exe's cutter not traced |
| Spine | `et0501` animated (`et0501_0000..0002`), follows the cut | bind pose, scaled 0.5, at the chest bone, then in Raiden's left hand | motions not hooked up |
| Effects | `em0010.eff` sparks / blood on hits and death | pack loaded, not spawned | effect ids per event not traced |
