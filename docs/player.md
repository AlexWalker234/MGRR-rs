# Player — Raiden in play mode

Code: `crates/mgrr-game/src/player/` (`controller.rs` states, `motion.rs`
animation map / sequences / constants / root motion, `physics.rs` the
character capsule, `mod.rs` spawning and the per-tick system),
`crates/mgrr-game/src/input.rs` (pad block, key config, input scripts),
`crates/mgrr-game/src/collision.rs` (stage collision world, `docs/formats/hkx.md`),
`crates/mgrr-game/src/follow_cam.rs` (game camera). Costume and parts:
`docs/re/player.md`.

Without `--anim` the game is in **play mode**: Raiden is driven by the
keyboard / mouse / pad (or `--input-script`), moves through the stage's Havok
collision, and the camera is the game camera. With `--anim` the old scripted
motion player and orbit camera are used (captures of single motions).

```text
FixedUpdate 60 Hz:  Input ─► Objects (player_tick) ─► Motion (pose, parts,
                    sword) ─► Effects (trail) ─► Collision ─► Camera
                    (FollowCam) ─► Sound (SFX at the player) ─► Clock
```

Everything below marked *(exe)* was read from `METAL GEAR RISING REVENGEANCE.exe`
(Ghidra names in brackets were given by this work) or from the game's data;
*(inferred)* values are fitted to footage / the MGRCraft live measurements
(`re/notes/`, not in git) and listed again in "Deviations".

## Input *(exe)*

The game polls once per frame (`Pad_update` `0x00A1E8A0`): XInput pads →
a 12-dword pad block (`Pad_readXInput` `0x00DDAAC0`, `XInput_toPadBits`
`0x00DD9BF0`): `[0]` held, `[1]` pressed, `[2]` released, `[3]` repeat bits,
`[4..7]` LX LY RX RY, `[8..9]` LT RT, `[10]` connected, `[11]` repeat count;
sticks are scaled to ±1000 with a radial dead zone of 200 and a digital
threshold of 600, triggers 1000 / 50 / 100 (`Pad_setStickParams`
`0x00DD99F0`); stick Y is negated (down = +). The keyboard and mouse are
merged into pad 0 (`Pad_mergeKeyboardMouse` `0x00A1D9E0`): W/S/A/D push the
left stick to ±1000 (±500 with the walk key), each bound key sets its
action's pad bit (`Pl0000_keyBindingToPadBit` `0x00B79F30`), mouse motion
moves the right stick (100 units per pixel).

Pad bits: D-pad L/R/D/U 0x1/0x2/0x4/0x8, A 0x10, B 0x20, X 0x40, Y 0x80,
Start 0x100, Back 0x200, LB 0x400, LT 0x800, L3 0x1000, RB 0x2000,
RT 0x4000, R3 0x8000, left stick digital 0x10000.. Player action masks
(`Pl0000_initButtonMasks` `0x00B79E20`, control type 0):

| Action | Pad | PC default (`KeyConfig_defaults` `0x009C42F0`) |
|---|---|---|
| Move | left stick | W A S D (Tab = walk) |
| Camera | right stick | mouse (middle button = reset, R3) |
| Jump | A | Space |
| Light attack | X | left mouse |
| Strong attack | Y | right mouse |
| Zandatsu / interact | B | F |
| Blade Mode (hold) | LT | Shift |
| Ninja Run (hold) | RT | Ctrl |
| Sub-weapon | RB | E |
| Lock-on | LB | C |
| Item | D-pad down | Q |
| Ripper / execution / Defensive Offense | — | R / X / Z (handled by the player directly) |
| Pause | Start | Esc |

`Pl0000_updatePadInput` (`0x00A9A4C0`) copies the block to the player
(`+0xCF8`) and keeps 10-tick press buffers for attacks and jump.

**Input scripts** (`--input-script file`, deterministic captures; the devices
are ignored) and **recording** (`--record-input file`, writes what was played
in the same format):

```text
# comment
1.0-2.4 W Ctrl          # keys held from 1.0 s to 2.4 s
5.2 Space               # a single time = held for one tick (a tap)
1.5-2.0 mouse 4 -1      # mouse pixels per tick (camera)
2.0-3.0 stick 0 -700    # left stick override (pad units, +y down)
2.0-3.0 cam 500 0       # right stick override
3.0 pad:x               # pad buttons (a b x y lb rb lt rt start back l3 r3 up down left right)
```

Keys: `W S A D Tab Space LMB RMB MMB Shift Ctrl F R E C Q 1 2 3 Esc X Z`.
Times are game seconds from the stage start (tick = t × 60).

## State machine

The exe's player is `Pl0000` with a state machine built by
`StateMachineFactoryPl0010_create` (`0x00B91CC0`); states request each other
with `StateMachineContext_requestState(state, priority)` (`0x00D82510`).
State vtable: [3] enter, [4] execute, [5] execute (post), [6] ground check,
[8] exit. State ids: 1 AnyDiveRoll, 2 AnyHighOverJump, 3 AnySliding,
4 AnywayHighJump, 5 AvoidEnemy, 6 AvoidMiddleOverJump, 7 AvoidSliding, 8 Body,
9 CatLeap, 10 Dash (= ninja run), 0xC DiveRoll, 0xD DownwardCliffOverJump,
0xE FreeFall, 0xF Global, 0x10 HighOverJump, 0x11 Idle, 0x12 Jump,
0x13 Landing, 0x14 LongCliffOverJump, 0x15 LowOverJump, 0x16 MiddleCatLeap,
0x17 MiddleOverJump, 0x18 MiddleWallPop, 0x19 MostHighWallPop,
0x1A–0x1C NarrowScaffold Idle / Run / Walk, 0x1E OvercomeContainer,
0x21 OvercomeTrainToTrain, 0x22 QuickDash, 0x23 QuickTurn, 0x24 Run,
0x25 ShortCliffOverJump, 0x26 Sliding, 0x27 SlipFall, 0x28 SlipLanding,
0x29 Turn, 0x2A TwoStageJump, 0x2B UnevenCliffOverJump, 0x2C Walk,
0x2D / 0x2E WallEdgeGrab Below / Over, 0x2F WallPop, 0x30+ Zangeki (Blade
Mode). Combat (attacks, guard, Zandatsu) runs as `Pl0000` actions outside
this machine.

Ours (`controller::Act`), with the exe state it reproduces and its
animation-map ids (`pl0010_animationMap.bxm`, looked up by
`AnimationMap_findUnit` `0x008D7D70`, played by `Behavior_playAnimationMap`
`0x00AA3F60`):

| Act | Exe | Motions (map id → `pl0010_xxxx`) |
|---|---|---|
| Idle | Idle 0x11 (`IdleStatePl0010_enter` `0x00BAB440`) | 4 `0000` sheathed, 5 `0200` drawn |
| Walk | Walk 0x2C (`0x00BB2550`) | 29/28 `0010`/`0210` start, 31/30 `0011`/`0211` loop |
| Run | Run 0x24 (`0x00BB0D60`) | 18/17 `0020`/`0220` start, 20/19 `0021`/`0221` loop (6.05 m/s root motion) |
| Stop | walk / run stops | 34/32 `0012`/`0212`; 25/26 `0022`/`0023`, 23/24 `0222`/`0223` by foot |
| NinjaRun | Dash 10 (`0x00BC9C70`, execute `0x00BDD4E0`) | 54 / 55 `6000` start, gear 2 loop 59 / 60 `6001` (+ mirror, 11.56 m/s), gear-up 61 / 62 `6010` / `6018`, gear 3 loop 64 / 65 `6011` (+ mirror), lean sides 67 / 68 `6002` / `6003` (gear 2), 69 / 70 `6012` / `6013` (gear 3) |
| NinjaStop | Idle from Dash (`0x00BAB310`) | gear 3: 8 / 9 `6014` / `6015`; gear 2: 10 / 11 `603C` / `603D`, by the leading foot |
| Jump | Jump 0x12 (`0x00BAB960` / `0x00BDEE30`) | 92 `0030` / 91 `6020` take-off, 95 `0031` / 94 `6021` air |
| Fall | FreeFall 0xE (`0x00BAA6C0` / `0x00BDE9A0`) | 117 `0032`, 115 `6022` |
| Land | Landing 0x13 (`0x00BABD30` / `0x00BDF1A0`) | 103 `0033`, 101 `0034` (high), 100 `6023` (ninja) |
| Vault | LowOverJump 0x15 / MiddleOverJump 0x17 | 164/165 `6042`/`6043` (0.5 m up, 1 m on), 130/131 `6040`/`6041` (1 m up, 2 m on), alternating sides |
| Attack | `Pl0000` actions | light `2100 2101 2120 2121 2122`, strong `2200 2203 2206` *(inferred order)* |
| Sheathe | `0x482`/`0x483` end → `+0xB74` = 1 (`0x00BAB570`) | 1154 `0203` |

Transitions (per tick, before the motion step): ground states take, in order,
a buffered jump, a buffered light / strong attack, the stick (ninja run while
RT/Ctrl is held, run above half stick, walk above `kLowerLimitOfWalk` = 300);
start motions continue into their loops when they end; stops and landings
can be left at their `FlagsTrack` move-cancel window or the map's
`cancelStartFrame`; the ninja run jumps, attacks, vaults when an obstacle is
ahead, and stops / falls back to a run when RT or the stick is released;
attacks chain while the combo window is open, cancel into movement or jump
at the cancel windows, and return to idle (blade drawn) at their end; after
4 s of drawn idle Raiden sheathes. Walking off a ledge more than
`kNeedHeightFreeFall` (0.5 m) high starts a fall; the ninja run sheathes the
blade (as in the game).

**Turning** *(exe)*: the player's turn (`Pl0000` vtable +0x308,
`Pl0000_turnToward` `0x00A984B0`, called from `Pl0000_applyTurn` `0x00B8A370` toward the target
yaw of `Pl0000_updateTargetYaw` `0x00B8AF00`, camera-relative stick) uses
rate `+0x4180`, threshold `+0x4184`, max `+0x417C`: inside the threshold no
turn; past it the rate ramps in over 15° (×12/π per radian, `0x0163D9D0`);
then `rate` of the remaining angle, at most `max` per tick
(`Math_approachAngle` `0x00DDE210`);
rate 1 with max π snaps. Walk / run: 0.3, 30°, no threshold. Ninja run
(`0x00BDD4E0`): start motions 0.3 / π / 0, loop `kNinjaRunInterpolateTurnRate`
0.075 / `…MaxAngle` 15° / `kThresholdAngleOfRotation` 7°. Free fall
(`0x00BDE9A0`): 0.075 / 15° / 0 (used for our jumps too).

**The ninja run** *(exe, `DashStatePl0010_enter` `0x00BC9C70` / `_execute`
`0x00BDD4E0`)*:

* **Enter**: from a landing / vault, or when Raiden was already moving (the context's
  `+0x34`: run, jump, fall, a ninja stop), the gear's loop starts at once with a 5-frame
  blend; from a standstill the start `0x36` plays with EST 9 (the kick-off) and the loop
  follows when it ends.
* **Gears**: `+0x2C` starts at 2 (reset by Idle and Run). 100 frames of held run in the
  loop (`+0x44`) shift to gear 3 through the gear-up `0x3D` / `0x3E` (EST 9 + 8), then
  1 s (`+0x48`) before anything else.
* **Foot phase** (`0x00BA9E10` / `0x00B8AFD0`): every pair (loops, gear-up, stops) picks
  the unit whose start pose has the same leg forward as Raiden now (bone `0x012` minus
  `0x016` along his facing), so a loop or a stop continues the stride.
* **Lean** (blend node `0x00BA9ED0`, "GearMin" / "GearMax"): the loop is blended with
  its two side units at ±60 (`+0x54`). The parameter `+0x58` is the remaining turn
  `+0x9F0` in degrees, less the 7° threshold outside it, clamped to ±60 and eased by
  0.2 a frame. `6003` at +60 leans left.
* **Release**: letting go starts a 10-frame timer (`+0x38`); the run ends only when it
  runs out with RT still up, so a short release does not stop the run. Stick released →
  NinjaStop (gear 3: `8` / `9` + EST `0x20` / `0x21`; gear 2: `10` / `11`), RT released
  with the stick held → Run.
* **Mirrored units**: map entries with the mirror flag play the motion reflected across
  Raiden's centre plane (`Skeleton::mirror_map` pairs bones by their reflected bind
  positions; `BoneTransform::mirrored` negates x and the y / z rotation terms; root x and
  yaw flip).
* The QuickTurn (`0x23`) on a stick reversal is not done (the ground turn rate is used).

**Effects** *(exe; `player/fx.rs`)*: the states start Raiden's pack `pl000f` ESTs by
number (`FUN_004039A0` + `FUN_00A963E0`):

| When | EST | What |
|---|---|---|
| ninja run start (enter) and its frame 16 | 9, 10 at the contact | kick-off |
| gear-up | 9 + 8 | lightning, dust |
| each foot contact in the ninja run, landings, vaults (`FUN_00BD39D0`) | 10 at the contact | sparks |
| the same with RT held (`FUN_00BD3910(0xB, 0xA)`) | 10 / 11 by foot | sparks on the knees (their `PART` bones) |
| landing enter | 15 (normal), 7 (ninja / high) | dust |
| ninja stop, gear 3 | `0x20` / `0x21` | spray + dust |
| run steps (`RunStatePl0010_execute`) | 12 | empty in the retail pack: no run dust |

Walk and idle start none. The motions' `EffectTrack` events (data id `0x10010`) start
`pl000f` ESTs too (the Zandatsu's 155, the attacks' 206 / 207). A `PART` of **type 104**
is an attribute call: `FWK[0]` is a `CallId` of `core/coreeff.dat` `EffectAttr.bxm`
(`0x009DC650`): the ground's attribute picks the effect, e.g. `0x7100` (slide) → core
110, `0x7101` (kick-off, short stop) → 118, `0x7109` (landings) → 115, water → 120 /
122; the record's `EMIF` repeats it. Contacts are the motion's footstep `SeTrack`
events (the exe's foot test for `+0x594` / `+0x598` was not traced) placed at the lower
foot on the ground; our collision has no surface attributes, so attribute 0 is used.

**Air control** *(exe)*: `kMaxVelocityOfJump` (0.12 m per frame) × 1.5 for
ninja jumps (`Pl0000_jumpVelocity` `0x00B8AE90`); normal jumps keep the
take-off ground velocity and steer up to 6 m/s *(inferred)*.

**Vaults** *(exe data, inferred probe)*: during the ninja run a ray at knee
height (0.3 m) looks `kMaxDistanceOfLowObstacle` (1 m) + capsule radius
ahead; the top of what it hits is found by a downward ray. Heights
0.15–0.99 m (`kMin/MaxHeightOfLowObstacle`) play the low vault, 1–2 m
(`…MiddleObstacle`) the middle one; the motion's root translation is scaled
to the obstacle (height / authored height, reach / authored reach) and moves
the body kinematically; at the end Raiden continues the ninja run on top or
falls off. Higher parkour (`HighOverJump`, wall runs, cliff jumps, slides,
`TwoStageJump` = 6130 / 6131) is not implemented.

## Motions *(exe data)*

`motion.rs`: the animation map unit gives the motion, loop flag,
`interpolate` (blend frames), start frame, cancel window
(`cancelStartFrame` / `cancelValidFrame`, `Behavior_isAnimationMapInCancelWindow`
`0x00A9F7D0`) and mirror flag. Each motion's `<motion>_0_seq.bxm` adds:

* `SeTrack` — sound events at frames → posted on the player's sound object
  at their sub-tick time (footsteps, cloth, swishes, voice);
* `EffectTrack` — effects at frames (`player/fx.rs`); `VibTrack` — not played;
* `SpeedTrack` — playback-rate windows (applied);
* `AttackTrack` — hit volumes; `PartsNo` 1792 (bone `0x700`) is the blade:
  its window drives the sword trail (`Effects.sword_trail`);
* `FlagsTrack` (`SeqFlagsTrack_readEntry` `0x00E42180`) — `Flag0` / `Flag1`
  bit windows. Meanings *(inferred statistically over 549 sequences)*:
  bit 0 = movement cancel, bit 1 = combo window, `0x20000` = action cancel.

Root motion: MOT bone −1 (translation in the character frame, +Z forward,
rotation about Y) is sampled per tick (`Motion::sample_root`) and moves /
turns the body; loops add the full-cycle offset at the wrap.

## Constants *(exe data)*

`pl0010_constant.bxm`, read by `Pl0010Constant_read` (`0x00BC9930`) into the
parameter block at `+0x40D4` (`+0x14C…`): `kLowerLimitOfWalk` 300,
`kLimitOfRotation` 300, `kThresholdAngleOfRotation` 7°, `kEaseInAngleOfRotation`
17, `kMaxVelocityOfJump` 0.12, `kNeedHeightFreeFall` 0.5,
`kDeclineRateForFreeFall` 0.98, `kNinjaRunInterpolateTurnRate` 0.075 /
`…MaxAngle` 15°, `kParkourInterpolateTurnRate` 0.05 / `…MaxAngle` 10°, and the
`<freerun>` block (obstacle, cliff, slide, dive-roll and bar sizes; e.g. low
obstacle 0.15–0.99 m at 0.9–1 m, middle 1–2 m at 1.5–2 m, high 2.01–3.5 m,
special landing above 10 m).

## Character body *(exe sizes, inferred solver)*

`Pl0000::startup` (`0x00C02660`) creates the `CharacterControl`
(`CharacterControl_create` `0x008EC660` → `CharacterControl_createCapsule`
`0x008EBEC0`) with height **1.8 m** and radius **0.35 m** (+0xF8 / +0xFC);
its gravity is the Havok world's × 5 (`0x008EBCD0`) × 0.75 for the player;
the free-run global state raises it to the full × 5 while it runs
(`0x00BAAAD0` / exit `0x00BAAF90`). With the world gravity at 9.8 m/s²
*(inferred)* that is 36.75 m/s² (49 in free run); a take-off speed of
13.2 m/s *(inferred)* then gives the measured jump (2.37 m peak after
0.36 s).

`physics.rs` sweeps the capsule as three spheres (0.35, 0.9, 1.45 m above the
feet) through the collision world: step up 0.3 m, collide and slide (4
iterations), step down / snap 0.25 m, walkable up to 50° *(all inferred)*,
gravity when airborne, depenetration. `CharacterControl_isOnGround`
(`0x008E2740`) is the proxy's support state; ours is the snap result.

## Collision world

`collision.rs` loads every `<room>_<n>_col.hkx` of the stage's rooms (world
space) and every placed object's `<id>_col.hkx` (× its LY2 transform), turns
hulls / boxes / capsules / meshes into one triangle list with a BVH, and
answers ray casts, swept spheres (face / edge / vertex time of impact,
two-sided, motion within 0.006° of a surface counts as parallel) and sphere
contacts. R-00: 5,082 triangles, 68 bodies, loaded in 0.08 s.

## Camera

`follow_cam.rs`. Data *(exe)*: `CameraFactorStandard.bxm` (128 entries; per
motion-number range, phase, area, situation), `CameraFactorGeneral.bxm`
`<Common>` (pitch limits −60°/65°, `DelayAngXByControlFrame` 120),
`CameraFactorGranular.bxm` (sensitivity 0.5–2). One entry
(`CameraFactor_readData` `0x00DB0EE0`): `Fovy`, `Dist`, `ViewFollowH/V`,
`PivotOffset`, `AngX` (+range, follow, min/max, delay), `AngY` (+range,
follow, apply min/max), `AngX/YType`, `EaseFrame[7]`, `DelayFrame[7]`,
`DefaultEaseIn/Out`; `ValueFlag` bit 31−g says which group g (0 fov, 1 dist,
2 follow, 3 pivot, 4 pitch, 5 yaw) the entry sets over the default (last,
unnamed) entry. The first entry whose `IncMotion` contains the player's
motion number (and no `ExcMotion`) applies — e.g. `Taiki` (idle), `Walk`,
`Dash`, `NinjaRunTest1`, `NinjaRun_Tobibako1` (vaults), `jump`, `Attack1`,
`Taiki(battou)` — and its groups ease in over `EaseFrame` frames.

`cCameraGame` (vtable `0x016A6BC4`, update `0x00DC7BC0`) runs a state machine
of `Camera::State*` classes (`StateNormal`, `StateBattle`, `StateLockOn`,
`StateSlashingNormal/Behind/Target` (Blade Mode), `StateRadio`, `StateRail`,
…; selection `cCameraGame_selectState` `0x00DC2F50`, switch / update
`CameraStateMachine_update` `0x00DA41A0`). `Camera::StateNormal` (vtable
`0x016C300C`, `CameraStateNormal_update` `0x00DD1F30`) *(exe)*:

* pivot = player position + 1.4 m (`DAT_0163C148`), followed per frame at
  `ViewFollowH` (x, z) / `ViewFollowV` (y) once 1 cm away
  (`Camera_followPivot` `0x00DB3540`);
* look-at = pivot + `PivotOffset` in camera space; its height is smoothed
  once more at 0.2 a frame and never more than 1.7 m behind
  (`Camera_updateLookAt` `0x00DB36C0`);
* eye = look-at − `Dist` along the view direction (yaw, pitch).

*(inferred)*: mouse 0.0045 / 0.0035 rad per pixel, stick 3.0 / 1.6 rad/s at
full deflection, the pitch returning to `AngX` at `AngXFollow` × 0.1 after the
input delay, `AngYType` 2 swinging toward `AngY` off Raiden's back, the wall
probe (a 0.2 m sphere from above Raiden's feet to the look-at, then back to
the eye; pulls in at once, eases out at 0.1 a frame), middle mouse / R3
resetting behind Raiden. `F1` toggles a free fly camera (dev; Raiden ignores
the keyboard meanwhile).

## Game hooks

* HUD: `PlayerStatus.life` (1.0 for now) feeds the life gauge in play mode
  instead of `--hud-at`; `PlayerStatus.energy` / `cells` the black gauge's energy bar
  and fuel cells (Blade Mode drain).
* Blade Mode: `Act::Blade` (`player/blade.rs`, `docs/blademode.md`) — the
  `Zangeki*` states, slow motion (`TimeScale`, Raiden's motion steps at the player
  rate), energy, cut commands into `blade::CutQueue`, the `SlashAim` camera.
* Sound: SeTrack events on the player's sound object at his position; the BGM
  director's stealth / battle input comes from the enemies (`EnemyPresence`) or
  `--enemy-at`.
* Effects: the sword trail follows the blade's `AttackTrack` window
  (+0.1 s lead, +0.12 s tail); the states' and motions' effects go through
  `PlayerEvents.fx` → `player::fx::player_fx` (after `player_tick`).
* Combat (subsystem 13, `docs/combat.md`): `Act::Guard` / `Parry` / `Damage` /
  `Zandatsu`, `Controller::on_enemy_hit`, 500 hit points, `CombatIn` (target,
  lock-on, coming attacks, spine). `PadState.extra_*` carries Ripper Mode /
  execution / Defensive Offense keys.

## Tools

```powershell
cargo run --release -p mgrr-game -- --stage pa10                     # play (window)
cargo run --release -p mgrr-game -- --stage pa10 --record-input my.input
.\target\release\mgrr.exe --stage pa10 --input-script crates\mgrr-game\examples\pa10_player.input --record out.mp4 --seconds 20
cargo run --release -p mgrr-game --example player_sim -- crates\mgrr-game\examples\pa10_player.input 15
cargo run --release -p mgrr-game --example collision_map -- pa10 re\shots\colmap.png 50
```

`player_sim` runs the controller and camera headless on the stage collision
and prints state / position / camera per tick interval (and "pop" lines when
the body is pushed up outside a jump) — the quickest way to lay out an input
script. `collision_map` draws the collision around the start (ground height,
knee-height obstacles, barriers) and lists the placed objects' bounds.

## Deviations / not yet from the exe

* Attack chains: the exe's player combo table was not found (the random
  combo-node table at `0x018A8010`, `Pl0000_pickRandomComboNode` `0x00B7E9B0`,
  is not it); chains are the motions in number order, linked through their
  `FlagsTrack` windows, whose bit meanings are statistical.
* Walk / run threshold (half stick), jump take-off speed, world gravity,
  sheathe delay (4 s), normal-jump air speed: inferred.
* Character proxy: our own capsule sweeps instead of `hkpCharacterProxy`;
  slope limit, step height and snap distance are inferred.
* Turn / QuickTurn states (big reversals) are approximated by the ground
  turn; the ninja run's enemy steering during its start motion is not done.
* Parkour beyond the low / middle vault, wall run, slides, dive roll,
  catleap, cliff jumps: not implemented.
* Root motion across a cross-fade is blended between the outgoing and incoming
  motions (`MotionPlayer::blend_root`, Raiden only); the exe's root handling during
  blends was not traced.
* Effects: ground attribute 0 for every attribute call; foot contacts from the
  footstep events at the lower foot.
* Camera: the angle / distance part (`0x00DBE570`, `0x00DC4950`) and the
  other camera states were not traced (see above).
* `VibTrack` events are not played.
