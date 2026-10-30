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
| Walk | `Pl0000` action 2 (`0x00BBEF10`, input `0x00C0ED60`) | 29/28 `0010`/`0210` start (blend 10), 31/30 `0011`/`0211` loop (blend 2) |
| Run | `Pl0000` action 3 (`0x00BD9660`, input `0x00C0EEF0`); from the ninja run / a landing the state machine's Run 0x24 (`0x00BB0D60`) | 18/17 `0020`/`0220` start (blend 10), 20/19 `0021`/`0221` loop (blend 2; 6.05 m/s root motion) |
| Stop | the walk / run actions' step 4 | walk 34/35 `0012`/`0013`, drawn 32/33 `0212`/`0213` (blend 10); run 25/26 `0022`/`0023`, drawn 23/24 `0222`/`0223` (blend 5); by foot |
| NinjaRun | Dash 10 (`0x00BC9C70`, execute `0x00BDD4E0`) | 54 / 55 `6000` start, gear 2 loop 59 / 60 `6001` (+ mirror, 11.56 m/s), gear-up 61 / 62 `6010` / `6018`, gear 3 loop 64 / 65 `6011` (+ mirror), lean sides 67 / 68 `6002` / `6003` (gear 2), 69 / 70 `6012` / `6013` (gear 3) |
| NinjaStop | Idle from Dash (`0x00BAB310`) | gear 3: 8 / 9 `6014` / `6015`; gear 2: 10 / 11 `603C` / `603D`, by the leading foot |
| Jump | Jump 0x12 (`0x00BAB960` / `0x00BDEE30`) | 92 `0030` / 91 `6020` take-off, 95 `0031` / 94 `6021` air |
| Fall | FreeFall 0xE (`0x00BAA6C0` / `0x00BDE9A0`) | 117 `0032`, 115 `6022` |
| Land | Landing 0x13 (`0x00BABD30` / `0x00BDF1A0`) | 103 `0033`, 101 `0034` (high), 100 `6023` (ninja) |
| Vault | LowOverJump 0x15 / MiddleOverJump 0x17 | 166 `6090`; 168 `6060` → 170 `6061` → 171 `6062` / 172 `6063`, 176 `6064` |
| Attack | `Pl0000` actions `0x4F` / `0x50` / `0x51` / `0x52` / `0x6B` / `0x6C` | the light string's node graph (21xx / 22xx units), the strong tree (225x), see "Attacks" |

Transitions (per tick, before the motion step): ground states take, in order,
a buffered jump, a buffered light / strong attack, the stick (ninja run while
RT/Ctrl is held, run above half stick, walk above `kLowerLimitOfWalk` = 300);
start motions continue into their loops when they end; stops and landings
can be left at their `FlagsTrack` move-cancel window or the map's
`cancelStartFrame`; the ninja run jumps, attacks, vaults when an obstacle is
ahead, and stops / falls back to a run when RT or the stick is released;
attacks chain while the combo window is open, cancel into movement or jump
at the cancel windows, and return to idle (blade drawn) at their end; the
blade stays drawn until a ninja run sheathes it (see "Sheathe"). Walking off a ledge more than
`kNeedHeightFreeFall` (0.5 m) high starts a fall; the ninja run sheathes the
blade (as in the game).

**Walk and run** *(exe)*: outside the ninja run Raiden's ground movement is
`Pl0000` actions, not the state machine: the state machine (`StateMachineFactoryPl0010`)
runs the free-run mode (action `0x47`, entered by `0x00B8A510` when `Pl0000` vtable
`+0x3EC` = `0x00B8A4C0` allows it: machine states Global `0xF` + Body 8; RT) and Blade
Mode (action `0x45`, state `0x44` Zangeki, entered by `0x00B7E090` when `0x00B89E20`
sees LT held — `0x00B7A500`: held, or held 15 frames while a QTE area `+0xF4C` / `+0xF58`
is up — and left by `0x00B89F80` / `0x00B8A140`). Its Walk / Run states (`0x00BB2550`, `0x00BB0D60`)
always play the drawn units. The actions: idle (`0x00C0EB60`) starts a walk past 300
(90000) and a run past 900 (810000; phase flags 7 / `0x1B` keep it a walk, `0x21` blocks
both); the walk (`0x00C0ED60`) goes on past 250 (62500) and becomes a run past 900;
the run (`0x00C0EEF0`) goes on past 850 (722500) — it never drops back to a walk
(only flag 7 does) — else both stop (step 4), and in the stop a push past 900 starts
the run again (from its start). Starts blend in over 10 frames, loops over 2 when the
start has less than 2 frames left, stops by the blade and the foot (`0x00B8AFD0`),
then the action ends into idle. Turning `vtable +0x308(0.3, 0.1°, 30°)` (flag `0x10`:
0.05 / 5°). Not yet: `+0x9A4` (run start without blend), `0x00B895D0` at the run loop.

**Landing** *(exe, `LandingStatePl0010` enter `0x00BABD30`, execute `0x00BDF1A0`,
update `0x00BCAA10`)*: the unit is `0x67` `0033`; with the stick and the ninja-run
button `0x64` `6023`; else out of the ninja air units (`0x73` / `0x5E`) `0x65` `0034`;
when the signed distance from the last ground `Pl0010::GroundTest` hit (`+0x41C0`) to
Raiden (`+0x41E8`, negative below, `0x00B95720`) is under −1.5 m the hard landing
`0x6E` `6024` (or `0x65` standing); a motion whose map `cancelToLanding` is 0 keeps
playing. Dust: `0x67` → EST 15, `0x64` / `0x65` → 7, `0x6E` → 8 / 9 (with stick and
button). With stick and button the run starts at once out of `0x67` / `0x65`, at the
end of `0x64` / `0x6E`; `0x64` without them goes to idle at once. Not ported: the
wall-ahead `0x6F` (`+0x4250` / `+0x4268`), the parkour states' units.

**The ninja run's deflect** *(exe)*: in the ninja-run mode (action `0x47`) the hit
records of the frame (`0x00BC4200`, `Pl0000` vtable `+0x3D0`: not record types 0 / 1 / 2 /
`0x1B0` / `0x147`, not flag `0x4000000`, the window `+0x2BD0` = 3 frames renewed while in
`0x47`) are deflected: the attacker gets `vtable +0x198(.., 2)`, `+0x2BFC` = 30 frames,
`+0x2BB4` = 1, and the Dash state's blade is drawn (`0x00C104B0`). The deflect machine
(`0x00B7D1B0`, `+0x1078`) then, while a loop of either gear plays, holds the block pose
`0x49F` `4511` on layer 1 (blend 2) and the hips on layer 2 (`0x4A5` / `0x4A6`, synced to
the run) for 30 frames (`+0x107C`, renewed by each deflect; the post-slash timer is
frozen meanwhile), then fades them over 4 frames and sets `+0x2C00`, which sheathes the
blade at once. The port deflects rifle rounds in `Act::NinjaRun` (`gun.rs`) and runs the
machine (`Controller::ninja_deflect`); the record-type filter and the attacker callback
are not ported (*inferred* which shots).

**Turn** *(exe, `TurnStatePl0010` 0x29: init `0x00B827D0`, enter `0x00BB1EB0`, execute
`0x00BB1F30`, update `0x00BCCAD0`, exit `0x00BB1FB0`; requested by `0x00BB8DD0`)*: in the
free-run Idle with the stick and RT, when the stick points 45° or more off the facing,
the turn (priority 75, over the ninja run's 25) snaps the facing to the stick
(`+0x94` = context `+0x74`) for one frame without a motion; the next frame the parkour
check and the move request (ninja run / idle) run. The port holds Idle that frame.

**Wall-ahead landing `0x6F`** *(located, not ported)*: `LandingStatePl0010`'s enter takes
`0x6F` for a hard landing when the free-run analyzer (`FreeRunActivity`, the query set up
by `0x00B95B30`) reports a wall within 3.5 m (`+0x4254` / `+0x4250`, or the analyzer
record `+0x4268 +0x544` / `+0x548`); it needs the analyzer, which is not ported.

**Free fall** *(exe, `FreeFallStatePl0010` enter `0x00BAA6C0`, update `0x00BAA8A0`,
ground check `0x00BAA9A0`)*: `0x75` `0032`, with the stick and the ninja-run button
`0x73` `6022` (`0x74` after `0xC6`), blended over 7 frames (`DAT_016A2400`); when the
playing motion's `cancelToFreeFall` is 0 it plays on and the fall's unit starts when it
ends (or at once out of a ninja-run blend node). Landing when `GroundTest` hits
within 0.36 m (`DAT_01640A9C`) or the proxy stands.

**The action jump, fall and landing** *(exe, `controller.rs` `ActionAir`)*: without the
ninja-run button Raiden jumps with `Pl0000` action 4 (`0x00BBF670`, requested by
`0x00B94500`, input `0x00BBF3B0`), not `JumpStatePl0010`. The blade goes into the sheath
at the take-off (`+0xB74` = 1; a retail capture shows the same). Take-off `0x5C` `0030`
(blend 2), then `0x5F` `0031` with the velocity `+0x890` (metres a frame): 0.12 along the
stick, up 0.03 plus 0.03 a frame while the button is held, for at most 7 frames and at
least 4 (`+0x924`; released with fewer than 3 left stops it). Every frame `Pl0000`'s
integrator (`0x00B7ADE0`) takes 0.01 off a rise (0 at the apex) and makes a descent
`(vy − 0.01)·0.999`; the steering eases x / z toward 0.12 along the stick ×0.9 a frame
(×0.93 toward rest); the turn faces the locked target (`0x00B87C60`) or the stick. The
velocity goes to the character proxy (`0x008E0C00`), which adds its own gravity for the
frame; the motion's root displacement goes through the motion accumulator as in every
state — `0x5F` is played with the same map flags (`0x8000000`, Y / Z ease off clear) here
and in `JumpStatePl0010`, so `0031`'s root lift applies in both (the jump peaks near
2.7 m with the button held; the airtime, about 0.65 s, matches a retail capture within
its frame rate). The landing test (`0x00B86EA0`: descending and the proxy standing or its
sweep hitting) runs past step 2 when not rising and starts the landing action `0xC`
(`0x00BC0630`): `0x67` `0033`, `0x6D` `0034` at ≤ −0.32 m a frame, `0x66` `0036` with the
stick past 900 (then the run without its start), `0x6F` `0035` at ≤ −0.9, the drawn
variants `0x77`..`0x7A`; blend 3; EST 15; its input (`0x00C0F180`) walks / runs at the
move-cancel window. Walking off a ledge, the input handlers start the fall action `0xB`
(`0x00BC03D0`: `0x75` `0032` over 12 frames, descent clamped at 1 m a frame) after 20
frames off the ground. The long-fall re-jump: a fall `0xB` / `0xD` (`0x00BC03D0`, steps 0 / 1)
with the proxy more than 120 frames without support (`+0x764 -> +0x120`; the port counts
`Body::grounded` ticks, inferred) asks for the jump (action 4) and sets `+0x2C5C` = 7; the dive's
loop (`0x00C09520`, step 3) does it after 60 frames with 20. `+0x2C5C` is the jump's forced-rise
timer: the jump input `0x00B94500` sets -1, the object update (`0x00ABB300`) counts it down while
it is >= 0, and `0x00BBF670` in its air steps (2 / 3), with it >= 0, clears the rising flag
(`+0x940`) and adds the rise `+0x920` (0.03) to the vertical speed every frame whatever the
button does (so the re-jump climbs 7 / 20 frames at +0.02 net a frame; `Controller::jump_force`,
`LONG_FALL_*`). The same test sits in the inputs of actions `0x9B`, `0xAD`, `0xAE`, `0xB3`
(60 / 120 frames, 20; not ported). Two dispatcher paths reset `+0x2C5C` to 0 (`0x00B8FB40`,
`0x00B8FDA0`: the tower hand-over and the event lock-down); not ported.

Out of the ninja run (free-run input `0x00C07A90`, not while `+0x4170` marks a parkour move)
the jump press goes through `0x00B94500(1, 0, 1)` (action 4, count `+0x261C` += 1), the run is
left (`0x00B8A620`), `+0x4198` = 0.25 (a timer only counted down in `0x00C064C0`; no reader
found) and the input changes 4 to **5**: the same handlers with the take-off `0xCF` `6025`
(for `0x5C`), air `0x7D` `6021` (`0x5F`), the steering goal 0.24 instead of 0.12 while the run
button is held (the start speed stays 0.12; nothing is carried over from the run speed), fall
`0xD` (`0x7E` `6022`) and landing `0xE` (`0x00C104B0`: 4 / 5 share `0x00BBF3B0`, `0xB` / `0xD`
`0x00BC02D0`, `0xC` / `0xE` `0x00C0F180`; the run landings `0x66` / `0x79` become `0x64`
`6023`, and the landing input re-enters the run with the button held). Outside the free run the
jump input tests the free-run entry first (run button held, stick pushed, `0x00B8A4C0`): the run
starts and the press is gone. The air unit's end hands over to the fall. `ActionAir::run` is the
5 / `0xD` / `0xE` flag. No R-00 input starts `JumpStatePl0010` from the run (the port's
`Act::Jump { ninja: true }` is gone); `0x0086EFB0` (0x100008 / 0x100009) is the DLC bodies' code
(`Pl1400` / `Pl1500` state machines), not Raiden's. Not ported: the apex hang `+0x3BC8`, the
step-0 flags of 5: action 5's step 0 sets `+0x26D4` = 0 and `+0x13F8` = 1 (action 4: neither).
`+0x13F8` is the first-frame latch of `0x00B954D0` (the object update's effect machine for the
part `0x720`: the movement-direction effects `0x700..0x703` by its +-0.09 m step, `+0x13F4`):
the jump / fall headers clear it every frame while the sheath flag `+0xB74` is set, the update
sets it and skips, so only action 5's first frame (flag 1) runs the machine; a visual effect of
a model the port does not have, so nothing to port. `+0x26D4` is read by `0x00B7F9E0` (true with
it set, the player manager's `vtable +0x68` = 2 and `DAT_01BEA090` bit 0x10 clear; asked by the
ground starts `0x00BBEB90`, `0x00BBEF10`, `0x00BD9660` and the landing `0x00BC0630`) and set by
`0x00BE9130` when the action-set bit 0x13 holds; the manager mode 2 is not R-00's Raiden as far
as traced (*not verified*), so no effect is ported.

**Aerial attacks** *(exe, `Act::AirAttack`)*: the jump's input past step 2 when not rising
and more than 7 frames in the air, and the fall's input any time, ask `0x00B86B00(1, 1, 1)`
(the action table `0x00C054D4` maps `0x5B`..`0x5E` to `0x00B99330`, `0x00B99680`,
`0x00B99960`, `0x00B99D60`; the inputs are `0x00B8D240`, `0x00B8D2F0`, `0x00C09520`,
`0x00C096E0`). With Raiden's weapon kind 0:
* the strong button (or its buffer) → `0x5C`: `2410` (`0x3B7`, 0.1 s), vertical velocity
  0.15, +0.01 a frame before frame 15, flag `+0x2654` bit 2; a second strong in the same
  jump is `0x5D` (the dive `2420`..`2422`, not ported) and with the stick past 300 and skill
  `0x2000` the directional `0x5E` (`2430`..`2434`, the skill is not owned on a new save);
* the light button (or buffer), the string not ended (`+0x268C`) and no light this jump
  (bit 1) unless asked from the light's own combo window → `0x5B`: the string's next unit
  `2400`..`2404` (`0x3B1`..`0x3B5`; the fifth ends the string; a light from the jump / fall
  starts it over), vertical velocity 0.03 and a lift of 0.06 m a frame added to the
  position; each frame horizontal × 0.97^r, vertical and lift × 0.94^r, lift − 0.005 r,
  `Flag0` bit 18 takes 0.004 r more off the vertical velocity.
* Both turn toward the stick past 300 (0.3, 0.1°, 16°), fall (`0xB`) at the unit's end,
  land through the action landing `0xC`, enter Blade Mode, and chain in their combo window
  (`Flag0` bit 1: the light `(1, 0, 1)`, the strong `(1, 1, 1)`). The flags and the string
  reset when a ground action or the jump starts (`0x00B94ED0`). `Pl0000`'s integrator runs
  on as in the fall (it is called from the object update, not the actions).
* A second strong in the jump → the dive `0x5D` (`0x00B99960`, input `0x00C09520`): facing
  the target, `2420` (10 frames), vertical velocity 0.2, the string index + 1, flag bit 3;
  rising and in the loop `2421` horizontal × 0.97, vertical × 0.994, the homing's vertical
  part − 0.1 r a frame (with `Flag0` bit 18 instead vertical − 0.005 and the homing); the
  loop's landing plays `2422`, its end idles; ground moves at its move-cancel window. It is
  reached from `2410`'s combo window (frame ~46), so only from a high jump.
* Homing (`0x00B8CED0(reach, stop, vrate, vmax)`; light `(4, 0.8, 0.08, 0.08)`, strong / dive
  `(4, 1.5, 0.1, 0.3)`) when a target lies within ±60° of the stick (`0x00B86410`): turn to its
  point (0.2 / 0.1° / 30°); in the `Flag0` bit-5 window a metre lower (0.1 / 0.01° / 5°) and,
  when it is between `+0x26CC` (−0.5) and `+0x26D0` (2.0) above Raiden's waist and within
  `reach · +0x26C4` (0.5) horizontally, a displacement toward it: (horizontal distance −
  `stop`) · 0.15 · `+0x26C4` long, its vertical part the height difference · `vrate ·
  +0x26C8` (1.0) within ±`vmax · +0x26C8` (battle parameters `0x198`..`0x19B`). The object
  update (`0x00ABB300`) adds it to the position and scales it by 0.7^r every frame. Inferred:
  the target part's `+0x1380` / `+0x1384` taken as 0; the displacement applied in the air
  only and dropped on the ground.
* The strong's bounce: a blow of the strong landed (`+0x27C0`, Raiden's hit callback
  `0x00BDA310`; `combat::resolve` sets it) → vertical velocity 0.3 (`0x00B8D2F0`); a new
  action clears the flag (inferred).
* The jump's aerial attacks are off while `DAT_01BEA090` bit `0x800000` is set
  (`0x00416D50(8)`): the scripted-control functions `0x009378B0`..`0x00937A30` set it with bit
  `0x8000` (no Blade Mode out of the attacks). `Controller::no_air_attacks`, not driven yet.
* `0x5E` (skill `0x2000`, not owned on a new save): hosted by `controller/aerial_5e.rs` (behaviour `0x00B99D60`, input `0x00C096E0`; batch 15 raiden 2). The dive's loop re-jumps after 60 proxy air frames (see the jump).
* The sub-weapon actions `0x8F`..`0x92` (`0x00B9F3C0`..`0x00B9F850`) play motions from the
  object at `+0xFFC` ("Pl0010_SUBWEP2", `0x00B949B0`): the loadout (`0x009C7E10` /
  `0x00C23E90`) gives category 1 (R-00) sub-weapon index 0 in both slots, and the slot loader
  (`0x00C245E0`) loads slot 1's `0x018A9A08[0]` = `0x31000` (`wp/wp1000.dat`, whose `.mot`
  members hold Raiden's `25Ax` / `261x` motions). Not ported (sub-weapons).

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

* **Slashes** (`0x00BDD4E0`): X (the press bit 6 of `+0xCFC`), except during the start
  `0x36` / `0x37`, plays `0x29A` (`3F60`) on the upper-body layer 4 with `0x146` /
  `0x4D` on layers 3 / 5, or `0x29B` (`3F61`) while `0x29A` plays (and back): the run
  goes on underneath, the blade is drawn (`+0xB74` = 0) and their `AttackTrack`s (No
  240) hit. While one plays, the next press waits for its `Flag0` bit-1 window
  (`FUN_00A8C760(1)`), which caps the rate. The slash blends in over 4 frames
  (`0.0667` s); a fresh slash adds `0x146` (`0F01`, helper `0x720`) on layer 3 and
  every slash the gear's hip layer 5 (`0x00BA9A40`: `0x4D` `3F63` below `GearMax`,
  `0x4E` `3F62` at it, `0x4F` `3F66` during the gear-up; from the base motion's
  frame + 1). Ours plays the slash as `MotionPlayer::overlay` (faded out over its
  last 6 frames, *inferred*) and the others as `MotionPlayer::aux` layers.
* **Free-run strong `0x7A`** (`Act::FreeStrong`, `controller/freestrong.rs`; execute
  `0x00B9D430`, input `0x00C0B9F0`): the free-run input `0x00C07A90` enters it on a strong
  press with the run button held and the stick pushed (`+0x40CC`), after the jump press, before
  the light slash; the press is consumed. Without the run button the strong is the ordinary
  chain (`0x51`). Phase 0: unit `0x4B` (`7500`, blend 4 frames), attack target, snap to it,
  attack reset (leaves the free run), `+0xB74` = 1 (blade sheathed). In the `Flag0` bit-5 window it
  turns toward the target in front of the stick (0.3, 0.01 deg, 16 deg) or the stick past 300
  (0.3, 0.1 deg, 16 deg). Hits come from the unit's `AttackTrack`s like every attack. Input:
  parry (flag 31 clear); after a landed blow (`+0x27D0` bit 0) a light or strong press in
  flag 11 -> `0x79` (unit `0x2A9`, blade drawn, same turn / cancels, its input `0x00C0B820` tests
  Blade Mode first); Blade Mode (gate: flag 23, flag 1 or hit stop) outside flag 11; the chooser
  in flag 1; jump in flag 28; run button pressed + stick in flag 17 -> free run; at flag 0 the
  chooser / free run / walk / run; the motion's end -> idle chooser (back to the run when held).
  Radar zoom: `ui` leads on `FreeStrong` too. **Zangeki jump** (`controller/zangeki_jump.rs`, `player/et000d.rs`): Blade Mode
  wanted (`0x00B89F30`) inside flag 11, with not `0x00BC32B0` (at most one cell holding energy
  and cell 0 partly filled), not `0x00BDA140` (energy <= `PTR_0163B564` = 0), not
  `0x00416D50(0)` (the prologue; bits 31 also turns the first two off): `0x00B7DF20(0x2AA,
  motion name)` puts `Et000d` (`et/et000d.dat`, loaded at spawn) at Raiden (position, yaw;
  no slow reset since the motion is `7500`) and gives it action 4 (`0x005CBB20`), then
  `0x00B89C20(0x79, 0, 8, Et000d, 0, 30, 30)` -> action 0x46 -> `ZangekiEventQte` **event 8**:
  the enter (`0x00BCDBC0` case 8) starts the Blade Mode slow (180 frames, ease 0.3, timer kept)
  and plays unit `0x2AB` (`7503`, 9 frames) from frame 6; `+0xDC` / `+0xE0` -> `ZangekiIdle`,
  whose stance in kind 8 with a target is the air stance `0x13E` (`8a02`, blend 0;
  `0x00BD6370` / `0x00BBC850`; ours one frame later). Set-up `0x00BCF000`: `Et000d` the target,
  `+0x3E60` / `+0x1C0` = Raiden's position / rotation, the BGM. Raiden is held where he is
  (the proxy put on him every frame). `Et000d` action 4 (`0x005CCB80`): its `7500` (301 frames;
  root +Z 0 -> 6 m, linear) runs at the world rate while Raiden holds LT (or is out of the
  event) with energy >= 10 and the motion not ended, moving it along its yaw; then 15 frames
  (`0x005CBEF0`; 16 counts, the motion still running), then action 0x37 (`+0x87C`). The execute
  `0x00BF9C40` keeps `+0x1F0` = `Et000d`'s position every frame without Zandatsu; on `+0x87C`
  Raiden faces `+0x1C0`, stands at `+0x1F0` with the proxy 0.1 m up, the slow stops
  (`0x00B7AA80`), Blade Mode is left with the fall (`0x00D82510(0xB, 100)`), EST `0xE` stops
  (`0x00A8CA50(0xE, 1, 0)`). Test `free_strong_zangeki_jump_trigger_to_end`. The target
  drift: each running frame the lock target (`0x00A81330` → `0x00A7C8A0`) with `+0x330` set,
  `(+0x330)+0xCC` clear and `+0x4B0` != `0x20110`, whose projection (`0x00D9FA80`) has w > 1 and
  lies inside the screen, is moved (its `vt+0x70`) by 0.01 x (anchor - its `+0x40`); the anchor
  is `Et000d`'s root translation + 1.5 x up + (1.5 - 0.005 x `+0xCC`) x forward (angles rebuilt
  in euler order 5); `+0xCC` += 1 every running frame, target or not (`drift_anchor` /
  `drift_step` / `drift_on_screen`, the anchor on `TickOut::zangeki_pull`; the gates, projection
  and move are the caller's; the `+0xCC` reset was not found). The Zandatsu branch
  (`0x00BE6620(.., 100, 0, 0)` != 0): Raiden at his own bone 5's x / z with his height, facing
  `+0x1C0` (`zangeki_jump_zandatsu_place`; its proxy radius 1.9 / teleport / layer 6 not ported).
  Not ported:
  `Et0006`'s Blade Mode effect (Raiden's `+0x4BC`, not `Et000d`: `0x005CA330` 0.65 / 2 / 1 is
  its effects' size scale, `0x00BBB050` its placement; see `docs/blademode.md`), `+0x10A8` (reader not found), proxy layers, `0x00DA0D70`, the prompt. Also not
  ported: game mode 5 (`0x00B80980`, the entry gate, not part of the jump), vtable `+0x314`
  (called first every frame of the execute) / `+0xEE8` / `+0x11A4` / `+0xB78` side writes,
  sound bits `0x00B94790`.
* **Sheathe** — the exe's whole rule (Alex's report, settled from the exe): the
  blade is sheathed **only** by the ninja run (and by phase starts / scripted
  actions: the phase-start setter `0x00B94810` from `0x00D5E1A0`, the message
  handler `Pl0000` vtable `+0x108` (`0x00B7D840`, 2 = sheathe), the codec walk
  action `0x21` (`0x00B95ED0`, `DAT_01BEA090` bit 30), the weapon setup
  `0x00B88590`). **Idle never sheathes by itself**: `IdleStatePl0010`'s enter /
  execute / update / exit (`0x00BAB440` / `0x00BCA750` / `0x00BAB570` / `0x00BAB7C0`)
  and the idle action `0x00BBEB90` have no timer; every `+0xB74` writer in
  `0x00B70000..0x00C20000` was checked. The run sheathes (`0x00BA9BF0`, guarded by
  context `+0x78`, skipped in phases `0x740` / `0x750` in mode 5, `0x00BA9990`):
  * when it starts with the blade drawn (enter `0x00BC9C70`, argument 1);
  * 2 s after its last slash ended (`+0x90` = `DAT_0163B740` 2.0, counted down by the
    frame time, frozen while the deflect state `+0x1078` is 5; `+0x2C00`, the
    deflect's end, sheathes at once; slot 8 `0x00B90D00` resets it to −1);
  * when it ends into Idle drawn (exit `0x00BAA250`; the sheathe goes on in Idle,
    which sets `+0xB74` when `0x482` / `0x483` has played, `0x00BAB570`); into any
    other state a sheathe in progress ends at once (`+0x78` → `+0xB74` = 1).
  The motions: outside the prologue `0x482` `0203` on layer 3 (+ `0x487` `4500` loop
  on layer 4, not played: how layer 4 combines with layer 3 on the same bones was not
  traced); in the prologue (`DAT_01BEA090` bit 31, R-00) `0x483` `0400` blended in
  over 5 frames, the hip layer `0x4D` on layer 5 (from frame 0 at the run's start,
  else the base frame + 1) and the sheath relinked to the left hand `0x701`
  (`FUN_00A9E120(3, 0x701, 0)`; back on the hip `0x711` at the end or on a slash);
  `0x146` on layer 2 in both. After a ninja stop Idle plays unit 5 `0200`
  whatever the blade (`FUN_00AA9280(5)`), in the prologue only once the sheathe
  has played.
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
  Raiden's centre plane (`BoneTransform::mirrored` negates x and the y / z rotation terms;
  root x and yaw flip). The partners are the exe's list (`GlobalStatePl0010` enter
  `0x00BAAAD0` → `0x00A95E20`: legs, arms, fingers `0x2xx` ↔ `0x1xx`, twist bones, the
  hand helpers `0x701` ↔ `0x700`; `controller::MIRROR_PAIRS`); other bones keep the
  geometric partner (`Skeleton::mirror_map`, *inferred*).
* A stick flick back is the QuickTurn `0x23` (see "QuickTurn" below).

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
foot on the ground. The attribute is the surface body's `hkAttr` `MainAttrValue`, which
the call's ray hits (`0x009F3F30` reads it at `+0x2C`; not the name's `M###` code).

**Air control** *(exe)*: `Pl0000_jumpVelocity` (`0x00B8AE90`, through
`0x00B8AD30`): with the stick past `kLowerLimitOfWalk`, |stick| ×
`kMaxVelocityOfJump` × 0.001 × 1.5 per frame along the facing (10.8 m/s at full
stick, every jump); without stick the jump (`0x00BDEE30`) keeps 0.8 of the last
velocity a frame, a fall out of the free-run (`0x00BDE9A0`) keeps its speed ×
`kDeclineRateForFreeFall`. The jump state plays `0x5C` / `0x5B` (ninja) then
`0x5F` / `0x5E`, lands on `CharacterControl_isOnGround` (or `GroundTest`
≤ 0.36 m) and falls (`FreeFall`) once below its start height.

**The jump's rise** *(exe, `JumpStatePl0010` init `0x00BAB8B0`, enter
`0x00BAB960`, execute `0x00BDEE30`, post-motion `0x00BABA60`, ground check
`0x00BABBC0`)*: there is no take-off speed. The take-off unit (`0030` /
`6020`, 3 frames, no vertical root motion) stands on the ground; when it
ends the jump velocity goes to the proxy (y = 0) and the air unit plays.
`0031`'s root translation lifts Raiden (0.95 m by frame 18, back down by
frame 47; the ninja jump `6021` has none). The proxy integrates its gravity
every update (`0x008E9360`: velocity y += g·dt², `+0xF4` is the signed
gravity, x / z cleared each update), and the jump state adds back
`−g·dt²` a frame (cumulative, along Raiden's up, `0x00A8BAC0`) for the
first `min(22/60 − t, 10/60)` s of the air phase, so gravity takes hold 10
frames late. From the first frame Raiden ends lower than he started it
(by > 1 mm) the jump lands when `Pl0010::GroundTest` (`0x00B95720`: a
sphere of the proxy radius cast 0.5 m below the feet) finds ground within
0.36 m or the proxy stands, and falls (`FreeFall`) below its start height;
after the air motion's end the same tests run every frame. The standing
jump peaks at about 0.85 m and lands after about 25 frames on flat ground.
The free fall (`0x00BDE9A0`) takes the jump velocity (none without the
stick: the proxy clears x / z) or, out of the free-run, the decline.

**QuickTurn** *(exe)*: in the ninja run (not its start motion) a stick
drop of at least 0.15 between two frames latches the old direction; a push
of at least 0.7 within 5 frames at ≥ 120° from it (dot ≤ −0.5) enters
`QuickTurnStatePl0010` (`0x00BB0C10`: `0x48` `6016` / `0x49` `6017` by the
foot phase; at its end the ninja run if held, else idle). A slow swing turns
at the run's rate. (`TurnStatePl0010`, a one-frame snap, was located; its
requester not.)

## Damage *(exe, `player/damage.rs`)*

Raiden's damage handler (`0x00C04430`) turns the hit's level byte (set by
the enemy class's attack builder, `docs/combat.md` "Damage", `enemy/hits.rs`)
and flag words (`+0x8C` bit 28: levels below 6 do nothing; `+0x90` bit 25:
at least 4, bits 23 / 21: 7, bit 29: 5) into a reaction level:
0–3 → 0 (no reaction: rumble 0.3, counted), 4–5 → 1 (`0xC5`), 6–7 → 2
(`0xC6`), 8–10 → 4 (`0xC9`, or `0xCB` one time in three), above 10 none.
Ten level-0 hits make a level 1, six level-1 reactions a level 2; the
reactions' weights (1 / 2 / 2 / 3 / 3) add up within a 300-frame window and
reaching 8 is the stagger `0xD0` (`0x443` → `0x444` held 300 frames →
`0x445`). `Flag0` bit 8 of Raiden's motion means no reaction. In the air
every hit is counted; the fifth, or any level ≥ 2, knocks him down (`0xD5`
`0x44D`; landing → the quick get-up `0xCC` `0x434` / `0x435`, invincible 15;
`0x44D`'s end in the air → `0xD6` `0x44E`, whose landing is `0xD7` `0x44F` →
`0xCD`); `+0x90` bit 24 in the air (the Gekko's attack 8) is `0xD3` (`0x44B`,
falling 0.3 m a frame + 0.05 more each frame; landing → `0xD4` `0x44C`, 15
frames, `0xCD`); level 7 sends him flying (`0xD1` `0x448` up 0.432 m a frame →
`0xD2` `0x449`; landing → `0xCC`), 8–9 is `0xD4`. Lying in `0xC9` / `0xCA`, a
run or jump press in the motion's `Flag0` bit-0 window gets up at once (`0xCC`).
*Inferred*: the `+0x890` velocity of `0xD1` / `0xD2` integrated by the proxy's
gravity. Units: `0xC5` `0x414..0x417` /
`0xC6` `0x41E..0x421` by the side the attack came from (`|a| > 135°`
front, `< 45°` back, the sides between; sheathed +4); `0xC9` / `0xCA` a
knock-back pair picked at random (`0x42A` → `0x430` or `0x437` → `0x438`)
facing the attacker, `0xCB` `0x439` → `0x43A`, then the get-ups `0xCD`
(`0x42D` / `0x431` sheathed) or `0xCE` (`0x42F` / `0x432`). The reactions
set 10 frames of invincibility (the stagger 15). Below 30 % life the first
time, and at death (`0xDA` `0x45C`), every group stops at 0.1 for 45
frames. The battle parameter's fourth int is `HitStopTime`, not a level
(`0x00D75D00` names the columns).

## Attacks *(exe)*

`player/combo.rs`; the `Pl0000` action dispatcher (`0x00C104B0`, input
handlers) and the behaviour table (`0x00C05000` → `0x00C054D4`):

* **Light (X)** — `0x00C059E0` walks a random graph of 35 combo nodes
  (`0x018A8010`; node = map unit, id, three successor ids, three link units).
  A string starts at one of three roots (`0x018A809C`: nodes 0 / 1 / 3) picked
  with the game's LCG (`0x00DDE2D0`); each press in the `Flag0` bit-1 window
  picks a successor at random (`Pl0000_pickRandomComboNode` `0x00B7E9B0`). A
  branch with a link unit plays it as action `0x50` (`0x00B97F00`, no blend)
  before the node's unit as `0x4F` (`0x00B97C70`, blend 4 frames after a link,
  else 1/6 s). An X in a node's bit-25 window (without bit 1) is the special
  `0x6C` (unit `0x269` = `2360`).
* **Strong (Y)** — `0x51` (`0x00B98190`) steps the state `+0x263C` (−1 fresh):
  0 → 1 (Y) / 2 (X, bit 1) / 12 (X, bit 25); 1 → 3 (Y) / 5 (X); 2 → 4; 3 → 10
  (X), Y = the rush `0x52`; 5 → 6; 10 → 11; 12 → 13 — units `0x188..0x195`
  (`2250..225A`) (`0x00C08CA0`). Y in a bit-25 window of states 0 / 1 / 3 is
  `0x6B` (unit `0x294` = `3500`). After an X step, X with bit 1 starts a
  light string. Y from a light node (bit 1) starts the tree fresh.
* **Rush** `0x52` (`0x00B986A0` / `0x00C09080`): `0x191`; Y presses after its
  frame 10 lead into the loop `0x192` (60 frames, 30 more per Y within a
  120-frame budget), else straight to the finish `0x193`.
* **Homing**: in a motion's `Flag0` bit-5 window the attack turns toward the
  target (rate 0.3, ≤ 8° a frame) or else the stick (0.3, ≤ 16°, 0.1°
  threshold).
* Move cancel: `Flag0` bit 0 with the stick past 300 (walk) / 900 (run,
  `0x00C0EB60`: stick² > 810000).

### Action inputs *(exe, `controller/action_inputs.rs`)*

Each action has an input handler (the dispatcher `0x00C104B0`) that runs before its
execute. The attack chooser `0x00C070A0` takes a flag block from the caller; in these
handlers its entries 4 / 6 are set, so it takes a press only in the `Flag0` bit-1 window
(bit 24 with `+0x39E0` too: not modelled), except in the move-cancel tail. The common tail
is `0x00B94500(flag 28, flag 17, flag 28)` (jump in the bit-28 window, the free run again
on a run press with the stick pushed in the bit-17 window), then in the bit-0 window the
chooser, the free run, walk / run. Blade Mode in these handlers is `0x00B89F30`: `Flag0`
bit 23 or 1, or the chance slow, with the Blade Mode input.
* **`0x61`** (`0x00C09930`): parry; Blade Mode; in phase 1 (the first unit) with bit 1 and
  a light press (`+0xCFC & +0xE20` or the buffer `+0x2568`) phase 2: the execute
  `0x00B9A3D0` plays the pair's second unit (`+0x940`: the pair the first one took;
  `0x25A` / `0x25C` / `0x25E` / `0x262` / `0x264`, blend 1/15 s), snaps toward the target
  at the side's offset (`0x00B7B270(1, 0.01°, π, offset)`), the attack reset, and from then
  (phase 3) homes in the bit-5 window toward the target with offset 0 (`0x00B7B270(0.3,
  0.01°, 10°, 0)`). With bit 25 and a light press: the special `0x6C`, or with more than
  15 frames of light hold (`+0xE84`) the hold attack `0x53` (no skill test). Else the
  chooser and the tail.
* **`0x69`..`0x6C`** (`0x00C0A340`): no input past phase 5 (the hold follow-up `0x27A` /
  `0x27B` of `0x00B9B1D0`: not ported); parry; with `Flag1` bit 11 (flag `0x2B`, in
  `3500` = unit `0x294`): `vtable +0x1D4(1)` (not ported), Blade Mode, in bit 1 the aerial
  attacks `0x00B86B00(1, 0, 1, 1)`; else Blade Mode, the chooser; the tail.
* **`0x6E`** (`0x00C0A9A0`): parry; a forced event (`vtable +0x34C`) leaves (not modelled);
  below phase 4 Blade Mode and the chooser; the tail.
* **`0xC6`** (`0x00C0FBA0`, the heavy reaction): from phase 1 the chooser (bit 1), else in
  the bit-0 window `0x00B94500(1, 1, 1)` (free run, jump), else the parry. No walk / run
  and no Blade Mode: it ends with its motion.
* Not in the port (their actions are not): `0x62` (`0x00C09BC0`, entered by the light
  opener choice `0x00BF4E00`, not ported), `0x68` (`0x00C0A140`; entered by the QTE-area
  mapper `0x00BF75D0` and other classes, not traced), `0x6D` (`0x00C0A740`; only
  `0x006AD880` enters it, outside Raiden's code), the sub-weapon stances `0x7D` / `0x7E`
  (`0x00C0BE20` / `0x00C0C050`: "GREKAMAE" / "GUNKAMAE"), `0x87` / `0x8E` (`0x00C0C8F0` /
  `0x00C0CA50`: entered by the held-stance inputs `0x00B8E000`.. / `0x00B7F640`..), the
  custom-weapon actions `0x97`..`0xB4` (`0x00C09F10`, `0x00C0CC20`, `0x00C0CF10`..
  `0x00C0E940`: their executes play the weapon object's motions, `0x00B7D0C0() + 0x494`;
  the port has weapon kind 0 only), and `0xF`..`0x17` (`0x00C0F0D0`..`0x00C0FAA0`: units
  `2512` / `2513`, `2520`..`2522`, `2530`, `2540`, `6801`, `0a00`; only `0x14` is set by
  Raiden's code with a constant (by `0xF` / `0x10`'s input `0x00C0F330`), so who enters
  the others was not found).

## Parry *(exe)*

`Pl0000_updatePadInput` (`0x00A9A4C0`) arms the parry buffer (10 frames) when
the light attack is pressed while the stick has been past
`kLowerLimitOfWalk` for 1–14 frames (freshly pushed) and keeps that stick
direction; `Pl0000_tryParry` (`0x00B8CD60`) enters the stance `0xB7` when the
target lies within 60° of it (not during a hit stop). The stance
(`0x00B96BD0`, unit `0x3DF` = `4615`) snaps to the parry direction; a hit
(`Pl0000_enemyHitCheck` `0x00BE9590`) is parried only inside the stance's
`Flag0` bit-11 window (0–70 frames of `4615`) while the 90-frame counter
runs, and is **perfect** inside the `Flag1` bit 12 / 13 / 14 window by
difficulty (Easy 0.62 s, Normal 0.45 s, Hard and above 0.30 s of `4615`)
unless the attack's hit record carries `0x1000`. A parry stops every time
group at 0.1 for 15 frames (`0x00B7AB80`); the parried motions (`0x00B96FA0`:
`0x3E0` perfect, `0x3DA` / `0x3DB` alternating) start the 45-frame 0.1 slow in
their bit-11 window. Its first frame tests the flags still of the stance (the entry pass
falls through to the per-frame tail), so the slow starts with the parry itself
(*inferred*: the new motion's flags reach `+0x790` on the next update; `0x3E0` has no
bit-11 window of its own).

## Hit stop *(exe)*

Raiden's blows have **no** hit stop of their own. The only ones are the
parry's (above) and the motions' `Flag0` bit 14 / 15 / 16 windows
(`0x00ABB5E8`: every time group at 0.01 / 0.05 / 0.1, renewed for 2 frames
while the window lasts; only `2590` has one among the 21xx–25xx units).

**Free-run analyzer and over jumps** *(exe, `player/freerun.rs`)*: every
frame the analyzer (`0x00B95B30` → `0x00D89720`) casts from Raiden's feet:
the wall ahead (`0x00D85250`: a ray at 0.195 m, 10 m ahead; its top from
10 m above; its thickness) and the obstacles (`0x00D89130`: a ray at 0.15 m,
the ground at the foot of what it hits, then per record the block test above
the range's top, the top just past the face rounded to cm, the thickness, the
ground a hop past it). Records: low (0–1 m away, 0.15–0.99 m high), middle
(2.0–2.5 m, 1–2 m), middle cat leap (0–1.5 m, 1–2 m), high (0–3 m,
2.01–3.5 m; a taller wall below 4 m counts as 3.5 m), anyway-high (wall
≤ 6 m). With the stick past `kLowerLimitOfWalk` and RT, `0x00B8B610` picks
anyway-high, high, middle, middle cat leap, low in that order; the ninja run
(no slash playing) and the landing request it. Ported states: LowOverJump
(`0xA6`, root lift scaled by height / 0.5, collision back at frame 10, then
FreeFall / ninja run / Idle) and MiddleOverJump (`0xA8` → `0xAA` lifted by
height / 1 → `0xAB` down or `0xAC` onto a thick high top, `0xB0` running on
with the stick, then FreeFall or Landing). Both turn toward the stick at the
parkour constants.

**Cat leaps and the uneven cliff** *(exe)*: which kinds R-00's collision gives
was counted with `--example parkour_scan` (pa10 / pa15, every standing spot
in 8 headings): besides the ported ones, MiddleCatLeap, UnevenCliff and CatLeap
(the analyzer's records 3 / 7 / 11 — downward cliff, middle wall pop, two-stage
jump — are not analysed, so their kinds never come up). MiddleCatLeap
(`0x00BAC720` / `0x00BDF590` / `0x00BCAEE0`): `0xAD`, `0xAE` scaled by
(distance, height, distance) of record 8, `0xAF`, the collision off; the wall
request outside `0xAE`; at the end on the ground the ninja run / Idle (the
parkour request is overridden by the later dash / idle at the same
priority), off it the end check; in `0xAF`'s cancel window the parkour turn,
the ninja run with stick and button, else a parkour. UnevenCliff
(`0x00BB21F0` / `0x00BE0E30`): scales y = height / `kBaseHeightOfUnevenCliff`,
z = distance / `kBaseDistanceOfUnevenCliff` (distance − 0.5 with the run-up
`0x9E`), the jump `0x9F` at 1 / z (at least 0.8) with the collision off, the
landing `0xA0` (`0xA1` far side high and over 2 m thick) or `0xA2` running on
(stick released, or a parkour in `0xA0`'s first 5 frames: from that frame);
Landing from `0xA0`'s frame 20 near the ground; the end check at the end.
CatLeap (`0x00BA9690` / `0x00BDD2F0` / `0x00BA97C0`): `0xCA` → `0xCB` → the
air unit `0xCC` (no root motion) flying (cos, sin)(50°) · 17 m/s · t in
Raiden's frame under the proxy's gravity, the wall request every frame (a
grab onto the ledge), Landing once descending near the ground. Not ported:
MiddleCatLeap's `0xB1` (record `+0x28`), the foot effects.

**Wall grabs and the wall pop** *(exe)*: `0x00BD3620` (from the middle over
jump every frame, the high jumps at `0xB5` frame 8 and the grabs' ends; with
the run button held) tries the grab from over (`0x00B8B920`: falling, the
wall's top 0.9–1 m above the feet, no ground within `GroundTest`, the wall
within 1 m), from below (`0x00B8B9C0`: rising, 1–1.1 m, within 1 m), then the
pop (`0x00B8B840`: not in the prologue — so never in R-00 — once an air time,
falling, the top over 1 m up and the wall within 0.75 m). Its pre-move pulls
Raiden in Raiden's frame to the absorb point (grabs: up by top − 1, on by
distance − 1; pop: on by distance − 0.75) with the collision off. The grab
plays `0xC4` (over) / `0xC5` (below) then `0xC7` (`0xC6` needs `+0x38`, which
nothing sets), the pop `0xC0` (`0xC1` over 2 m); their ends run the parkour end
check (`0x00BB90C0`: FreeFall or Landing), the pop lands from frame 35 on
ground within 0.36 m. Landing and the free-run state clear the once-an-air-time
flag `+0x507C`. Not ported: the turn during the pop, the effect `0x22`, the
calls from the cat leaps, the downward / uneven cliffs, `OvercomeEnemy` and the
jump's `+0x84` mode. In flat test runs the high jump's frame-8 request finds
Raiden still rising ~1.8 m from the wall, so it makes no wall state there.

**The analyzer's casts** *(exe)*: `BehaviorUtility::checkRay` (`0x00A86290`) queues a
`RayCastSingleHitWork` / `RayCastMultiHitWork` (`0x0090B490` / `0x009104A0`) that runs
`hkpWorld::castRay` (`0x01193350` / `0x01193290`) into Havok's stock closest / all-hits
collectors (`0x0114F770` / `0x0112C0B0`: every hit, no normal test); the works only drop
disabled bodies (`0x0090A5D0`). So rays hit mesh triangles from both sides and convex
shapes only where they enter them (Havok's convex casts report nothing from inside):
`CollisionWorld::raycast_havok` (`Tri::solid`, convex faces oriented out of their shape at
load).

**Ledge edge and gap jumps** *(exe)*: `0x00D87F90` casts along the run from just under the
ground: the first hit with a surface between it and the origin is the far side of a gap
(`0x00D87BA0`), a ray back from it finds the edge — its signed distance (`+0x4250`, kept
within radius + keep behind). `0x00D87200` measures the drop past it. With an edge,
`0x00D883A0` looks for the gap's far side from 0.5–2 m below the feet, the landing just past
its face and its thickness (`0x00A8A0A0`, ported with the Havok casts): a level landing up
to 6 m with the edge within 1 m is a **long cliff** (`LongCliffOverJumpStatePl0010` 0x14:
`0x99` → `0x9A`, or `0x9B` → `0x9C` alternating; the second scaled (d/4, 1, d/4) at the rate
4/d (at least 1), the collision off, FreeFall / Landing at its end, the landing `0x69`); a
landing on a thin top (≤ `kMaxThicknessOfShortCliff`, up to `kMaxHeightOfShortCliff` up)
with the edge within 1.5 m is a **short cliff** (`ShortCliffOverJumpStatePl0010` 0x25: hop
units by height and foot `0x82`..`0x8A`, or the "CliffOverShort" node `0x8C` / `0x8D` by
distance, scaled by distance / `kBaseDistance…` and height / `kBaseHeightOfCliff`, rate
1/scale within 0.85..1.15, collision off; further hops while the second-hop record holds
and the stick and button do; then FreeFall, the ninja run / Idle or the next parkour). The
uneven, high and cat-leap records are filled too (their states are not ported). The edge
also gives the landings `0x6F` (≤ 3.5 m) and `0x6D` (≤ the radius) and gates the obstacle
analysis. DEVIATION: the node plays its nearest child; the parkour units' root motion
follows the incoming unit through a cross-fade (*inferred*: blending it loses the scaled
distance); the proxy's penetration recovery is `depenetrate`.
**Dive roll and slide** *(exe; in R-00 only pa15 has the bits: the roof room `ra1b`'s `M000F007` hull (`0x84010c`, dive roll) and the placed object `bh0016` (`0x82010c`, sliding); found with `--example parkour_scan`)*: the bodies'
`hkAttr` `FlagValue` (`0x008F92A0`; the `.hkx` scene nodes' attribute groups,
`collision.rs` `hk_attrs`) marks dive-roll (`0x40000`) and sliding (`0x20000`)
surfaces. The probes (`0x00D85B80`, `0x00D85E10`) cast `kFrontMaxLenght`
forward from 1.175 m / 0.175 m up; such a body with nothing between is "seen",
within `kDistanceOfDiveRoll` (2) / `kDistanceOfSliding` (5) it is requested, and
`0x00B8B610` puts both first (kind `0x11` → `DiveRollStatePl0010` 0xC, `0x10` →
`SlidingStatePl0010` 0x26); seen out of reach they hold the other kinds back.
The dive roll: `0x30` with the collision off; at its frame 6 the stick yaw and
the turn `kTurnRateForDiveRoll` / `kTurnMaxAngleForDiveRoll` (as radians); at its
end the collision back and `0x32` on / near the ground, else `0x31` in the air
with the speed of the moment along the facing decaying by
`kDeclineRateForFreeFall` a frame (`0x32` on landing); `0x32`'s end → ninja run
/ Idle, FreeFall without ground, or a parkour ahead. The slide: `0x2C` → the
loop `0x2D` (collision on, the stick yaw at `kTurnRateForSliding` /
`kTurnMaxAngleForSliding`°); once the probe finds room (nothing at 0.175 m within
1.37 m ahead or behind) the end `0x2E` (`0x2F` airborne) and a parkour ahead;
the end's end → ninja run / Idle or FreeFall. *Inferred*: the roll's velocity
is its last displacement / dt; no turn before frame 6; re-requesting the
playing end unit does not restart it. Not ported: the foot effects, the
`AnyDiveRoll` / `AnySliding` / `AvoidSliding` variants.
The downward cliff, the middle wall pop and `TwoStageJump` (records 3 / 7 / 11,
kinds 0xC / 3 / 7) never come up in the exe: the analyzer `0x00D89720` fills
none of them. Record 3's writer `0x00D863E0` has no caller and no pointer in the
exe (dead code); records 7 and 11 are only read (`0x00B8B610`, `0x00D87330`).
Their states are not ported.
OvercomeMissile (0x20, except from its own post), OvercomeTrainToTrain (0x21), QuickDash (0x22),
SlipFall (0x27) and SlipLanding (0x28) are never requested anywhere in the exe (every `0x00D82510`
call read), so they are not R-00's either. **Zandatsu exits** *(exe)*: the short / jump states'
exits (`0x00BB3420` / `0x00BB2E30`) reward a gut still held (a Zandatsu left before its crush) and
the jump's starts the R3 camera reset (`controller/datsu_exit.rs`, `FollowCam::request_reset`); the
short exit zeroes the velocity `+0x890`; the rest (camera blend / shake, `DAT_01BEA060` bits,
the 斬 display globals, Blade Mode work fields, proxy layers) is mapped in that file's header.
**The short Zandatsu's walk** *(exe, `controller/datsu_short.rs`)*: the enter `0x00BB2F50` keeps Raiden's position on the floor a 10 m ray finds below him (`+0x60`, "zangekiDatsuJumpSafeCheck") and the frames `+0x3C` = 0, `+0x40` = 40 (`+0x44` = 70: reader not traced); in those frames of its unit the execute `0x00BF0530` moves the root `k` = whole frame / 40 of the way to the place where the locator `0xF00` sits on the gut (x / z; y the kept floor) and turns the yaw `k` of the way toward the gut (no wrap). The gut point is the lock target's bone `+0x980` (`0x00A12210`), taken as the gut's position (the bone id `BehaviorDatsu` sets at its init `0x00ACDF10` was not resolved). **The gut's flash**: EST `0xAE` / `0xAF` (`0x00AE24F0`) is started only by the Zandatsu states' `Flag0` bit 22 and by four non-R-00 classes (`0x0089D880`, `0x0089F120`, `0x008CF660`, `0x008D3810`); the gut's appearance starts only its kind's EST (`0x00AE2430`), so `combat.rs` no longer spawns 174 there.
**The jump Zandatsu** *(exe, `controller/datsu_jump.rs`)*: `0x00BEF4C0` plays `0x521` `8580`
(take-off) → `0x522` `8581` (the leap: Raiden put at gut − R·(−0.192, 2.913, 2.073), then in
frames (0, 52] his locator `0xF00` kept on the gut; the grab at frame 52, proxy off) →
`0x523` `8582` (dropped onto the floor under bone 0, ray +1 / −10 m; **crush at `Flag0` bit 11**,
frame 40; its end leaves). It replaced `8550` with the crush at 3.0 s. Not built: the chain
Zandatsu (`Flag1` bit 0, `0x00BD5D10` / `0x00BE6620`, `+0x370`), the gut's bit-22 motion
(`0x00AE24F0`), the camera blends, the water check, the QTE branch (`+0xDC`).
**Event QTEs 9 and 0x16** *(exe)*: **event 9, the vault's Zangeki** (`controller/zangeki_vault.rs`,
ported 2026-10-13). Trigger: the free-run input `0x00C07A90` while the MiddleOverJump down unit
`0xAB` (`6062`) plays (MiddleOverJump `0x17` and AvoidMiddleOverJump `6`, the vault over an enemy,
both play it), Blade Mode held in its `Flag0` bit-23 window (frames 2..17), the Zangeki-jump energy /
prologue gates, and **a slow already running** (`0x00416DB0`: `+0x341C` > 0). The same branch would
start a chance slow over an avoided `em0140` (context `+0x90`, object id `0x20140`, message 0x24
accepted) at `Flag1` bit 0, but `pl0010_6062` has no `Flag1` bits, so in R-00 the slow must come from
elsewhere. Then `0x00B7DF20(0x52A, "6062")`: `Et000d` at Raiden (his yaw), action 9 (`0x005CBB20`),
and, the motion not being `7500`, the slow reset (timer 5, rates 1, 斬 off); `0x00B89C20(0, 0, 9,
.., 0, 30, 30)` → action 0x46 → `ZangekiEventQte`. Enter `0x00BCDBC0` case 9: the chance slow
`0x00B85350(180, +0x4068, +0x406C, 1, 0, 0.1)` (strong rates, chance flag, no 斬), its timer kept
(`0x00BBC2A0` / `0x00BBC310`), `+0xDC` = 1 → `ZangekiIdle` (the air stance `0x13E`); no unit, no
Blade Mode slow, no `Et0006` size, no BGM. Set-up `0x00BB39D0`: `Et000d` the target (`+0x30`,
context `+0x534`), the proxy's gravity off, layer `0x1F`. `Et000d` action 9 (`0x005CC060`): its
`6062` (31 frames; root still; bone 0 (0, 0, 0) → (0, −0.285, 1.056), turning about X from 130°
to 180°) runs at rate 1 (no `0x00A96030`, no energy test) while LT is held, then 15 frames, then
action 0x37 (`+0x87C`). Execute `0x00BFA4F0` each frame: the slow timer held, the placement
`0x00BCF3E0(1, 1, 30, 30)` (`player::event_aim`, as RAY's arm event) around `Et000d`'s bone 0
(`0x00A12210(0)`): the aim stick swings Raiden 1.5 m around the point 1.5 m up the bone (±30°
each); at rest he is on the bone in its frame, so he rides the flip upside down; `vtable +0x220(2)`;
aim pitch `+0x374` = 0, energy drain, `Et0006` placement (`0x00BBB050`), prompt 2. End on `+0x87C`: rotation (0, y, 0) with y what the
Euler split (`asin(−x.z)`) left (the yaw, or π − yaw past ±90°), slow stop, proxy gravity on,
layer 6, `0xB` at 100 (the fall), R3 reset `0x00DA0D70`. Not ported: `0x00E36AC0`, context `+0x378`, the prompt, proxy
layers, `+0x10A8`. AvoidMiddleOverJump (below) reaches `0xAB` too.
Test `vault_zangeki_event9`. Type 0x16 is raised only by Raiden's action `0x43`
(`0x00BC7740`, `d120` `0x14D` → `d125` `0x14E`, the held object told `0x80004` / `0x80005`; in
`Flag1` bit 0 the chance slow, then LT → `0x00B89C20(0x44, 0, 0x16, ..)`), the end of the
`0x40`..`0x43` object chain (`d1xx` units, kind `0x20120` = `em0120`); no R-00 code requests
Raiden's action `0x40` (only `0x41` itself), so type 0x16 (set-up `0x00BB5300`: as type 9's plus
`+0x64` = 20°; execute `0x00BFF080`) is **not R-00**.
**AvoidMiddleOverJump** *(exe, `controller/avoid_vault.rs`, `enemy/em0010/vault_over.rs`, ported
2026-10-13)*: Raiden's state 6, the ninja run's vault over a soldier. Request: the ninja-run execute
`0x00BDD4E0`, while the start unit `0x36` / `0x37` plays and no quick turn (`0x23`) is requested, sets the
turn parameters to 0.3 / π / 0 and searches (`0x00C272E0`, the list at `0x01BEBD80` `+0x3C`, *inferred*
the enemy list) for the nearest enemy with `+0x4C0` bit 0x20 (set by every enemy's init `0x00AC7C10`),
not dying (`+0x4E4`), at distance² 0.2..3 (height included) and within ±30° of Raiden's forward (acos of
the dot); if it accepts message 0x24 (vt+0x14C) it is the context's avoided enemy (`+0x90`) and, with an
object id in the soldier family (`0x20010`, `0x20140..45`, `0x20150..53`, `0x20160/61`, `0x20170/71`),
state 6 is requested at 100 (a later parkour request at 100 replaces it; a Gekko found nearest blocks
it). Enter `0x00BA9180`: turn parameters saved, `0xA8`, next unit `0xAB`, the enemy handle, gravity off
with vertical speed 0. Execute `0x00BDD120`: `0xA8` done → `0xAA` with root scale (1, 2, 1) and, the
enemy still accepting, message 0x24 (vt+0x150) plus the lock-on marker `0x00B7B380` (not ported);
`0xAA` done → `0xAB`; in `0xAB` / `0xAC` the stick turn at the parkour constants. Post `0x00BC97C0` /
`0x00BB90C0` and slot 6 `0x00BA9290`: the last unit done → gravity back, FreeFall or Landing as the
MiddleOverJump's end; exit `0x00BA9340` restores. Event 9 can start in its `0xAB`. The soldier
(`Em0010` vt+0x14C `0x00B2FE10` for 0x24: hit points, not dying, vt+0x274 (`+0xA48`, not modelled: 0),
not legless, not busy (`0x00B2E880`: guard flags 5 / 6; `+0xDD4` 0x800 is set only by `0x005FB330`,
`+0xDD8` 0x200000 has no R-00 writer), `+0x19B8` clear (`SetType` 8); vt+0x150 `0x00B40880` → action
`0xA000E` `0x00B36870`: `0x1D7` (blend 8 frames), battle (`0x00A88250` → the found callback, which keeps
an `0xA....` action), the held item released, at the motion's end `SetWait`; the gun motion (`0x20170`)
and the shield RPG drop (`0x20150` / `0x20152`) are not R-00's). The `em0140` chance slow of
`0x00C07A90` needs `Flag1` bit 0 in `6062`, which `pl0010_6062` lacks: not ported. Tests
`ninja_run_vaults_a_soldier`, `vaulted_over_with_the_install`, `search_band_cone_and_nearest`,
`request_needs_family_and_acceptance`.
**The parkour proxy** *(exe)*: the states' "`+0x764` `+0x104` = 1" is the proxy's
**gravity** switch (`0x008E0AF0`; the update `0x008E9360` adds no g·dt² then),
not its collision: the root motion / flight still goes through the colliding
proxy (`physics::move_free`: the whole displacement swept at once, sliding,
*inferred* like the walk solver). Before this the port moved Raiden kinematically
and the anyway-high jump flew into a 5 m wall; now it stops at the face, falls
and lands. A 5 m wall is not climbed: the anyway-high jump
(`0x00BA8CD0`) launches for 3 m + the radius at 3 m ahead (the record's height only counts for
the `_hvk_4m` bodies of phase 0x710, `0x00D87330`), so Raiden hops at the face again and again
(`ninja_run_anyway_high_jump` asserts that; its earlier expectation, ending on a 5 m top, had no
basis in the exe). After the flag clears, the proxy with gravity (root lift + gravity,
inferred).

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
*(inferred)* that is 36.75 m/s² (49 in free run). The jump has no take-off
speed (see "The jump's rise"); the earlier inferred 13.2 m/s is gone.

`physics.rs` sweeps the capsule as three spheres (0.35, 0.9, 1.45 m above the
feet) through the collision world: step up 0.3 m, collide and slide (4
iterations), step down / snap 0.25 m, walkable up to 50° *(all inferred)*,
gravity when airborne, depenetration. `CharacterControl_isOnGround`
(`0x008E2740`) is the proxy's support state; ours is the snap result.

## Collision world

`collision.rs` loads the `<room>_<n>_col.hkx` files that the room's
`<room>_colLink.bxm` links (`0x00935B70`: for each of the root's first 16
`<Group>`s, the first child's `<Unique>` value n through `atoi` picks the n-th
member containing `_col.hkx`; a room without a link file loads none, and
unlinked files such as `ra1a_2` / `ra1b_2` are never loaded; `ra1a_2` was the
invisible wall at the city door after RAY phase 1) (world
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
`DefaultEaseIn/Out`, `EaseFlag` / `DelayFlag` / `ControlFlag`; `ValueFlag`
bit 31−g says which group g the entry sets over the built-in defaults
(`0x00DA3530`, `0x00DAE980`): 0 fov (bit 31), 1 distance (30), 2 pivot offset
(29), 3 `AngX` block (28), 4 `AngY` block (27), 5 follow rates (26), 6
`AngXDelayByControl` (25). The first enabled entry (`Flag` bit 31) whose
conditions hold applies (`0x00DAEB80`) — e.g. `Taiki` (idle), `Walk`, `Dash`,
`NinjaRunTest1`, `NinjaRun_Tobibako1` (vaults), `jump`, `Attack1`,
`Taiki(battou)`.

**Factor work** (`cCameraGame +0x6E8`, `0x00DC25C0` / `0x00DBAFD0`): on an
entry change the current values become the "from" block; each group waits its
`DelayFrame` (when its `DelayFlag` bit is set) and eases over its `EaseFrame`
(`EaseFlag` bit) or `DefaultEaseIn` (`DefaultEaseOut` of the old entry when
none applies). The ease value is `S(sin(t·π/2))` (`0x00DB51C0`) with `S` a 20 %
cosine S-curve blended into the linear ramp (`0x00DA58C0`); values lerp from →
target by it. Vertical camera input holds the `AngX` group for
`AngXDelayByControl` / `DelayAngXByControlFrame` (120) frames.

`cCameraGame` (vtable `0x016A6BC4`, update `0x00DC7BC0`) runs a state machine
of `Camera::State*` classes (`StateNormal`, `StateBattle`, `StateLockOn`,
`StateSlashingNormal/Behind/Target` (Blade Mode), `StateRadio`, `StateRail`,
…; selection `cCameraGame_selectState` `0x00DC2F50`, switch / update
`CameraStateMachine_update` `0x00DA41A0`). `Camera::StateNormal` (vtable
`0x016C300C`, `CameraStateNormal_update` `0x00DD1F30`) *(exe)*:

* **field of view**: toward `Fovy` (50° without the group) by the group's
  ease step `1 / ((1 − e)·EaseFrame + 1)`;
* **automatic pitch / yaw** (`0x00DD0E40`): with the entry's `AngX` group, the
  pitch toward −`AngX` outside `AngXRange`, within `AngXMin..Max`, at the ease
  step × `AngXFollow` (`0x00DBB350`); else, while Raiden moves (stick past 300)
  and the camera was not handled while standing (`0x00DB82C0`), the pitch back
  to 7° at 2 % × weight × (1 − recent input); the yaw: with the `AngY` group
  toward Raiden's yaw ± `AngY` (`0x00DC2D90`) while the camera is
  `AngYApplyMin..Max` off his back, else while moving 3 % a frame toward his
  back (weight `+0x8E4` ramping by 0.05 to the smoothing rate); each at most 4°
  a frame;
* **target point** = feet + 1.4 m, followed at `ViewFollowH` / `V` once 1 cm
  away (`0x00DB3540`);
* **input** (`0x00DB9880`): right stick / mouse (100 units per pixel) ×
  1/2550: past 0.1 (yaw) / 0.2 (pitch) a squared response × 0.4 rad, at most 8°
  a frame, × the sensitivity option (`0x00DA7500`); R3 / middle mouse turns
  behind Raiden at 25 % a frame (up to 10 frames);
* **distance** (`0x00DBD4B0`): `Dist` (3 m) + 1 m with more than one enemy
  within 12 m + up to 1 m running toward the camera, through the group's ease
  step, then 3 % a frame;
* **angles** (`0x00DC4950`): the sum of input / reset / automatic velocities
  (the automatic yaw dropped when the camera faces Raiden's front, 150°),
  × `atan(3 / distance)`, smoothed toward at 0.15 (moving) / 0.35 (standing)
  with at most 3° of change a frame; pitch (positive = above, looking down)
  within `DefaultAngXMin..Max` (−60°..65°);
* **eye** (`0x00DB36C0`): target − `Dist` along the view; its height eased at
  0.2 a frame within ±1.7 m of the exact one, except for the 120 frames after
  camera input;
* **view** (`0x00DD03E0`): the pivot offset applied in camera space
  (`0x00DB9090`: x along −side, z along −forward); the **wall test**
  (`0x00DCAD20`): a 0.15 m sphere from Raiden's chest (1.4 m, lowered when the
  waist → head cast hits a ceiling) to 0.5 m past the eye; a hit puts the eye
  on the sphere, the look-at on the plane through the target and the chest
  line, and clips the pivot offset to what fits — at once, every frame.

**Lock-on** (`Camera::StateLockOn`, vtable `0x016C3F34`; `lockon_cam.rs`)
*(exe)*: entered from the current view (`0x00DC6ED0`), it keeps three views of
the Raiden → enemy line: the main one, its mirror across the line and an
escape view. Each frame (`0x00DD1CF0`) both characters' velocities are smoothed
(× 0.8 + step × 0.2, `0x00DB2B80`) and the enemy predicted by
`LockOnMovePredictiveRate` (`0x00DBC080`); a view (`0x00DD0900`) turns its yaw
by the line's turn-in (`LockOnIntoTurnYAng` × 0.3), the enemy's screen columns
(`LockOnIntoTurnYMargin`) and, standing, the `LockOnDirYMin..Max` window (× 0.1)
under ease 1 (`0x00DC3EA0`), escapes an overlap (`0x00DBBF50`), pitches from
`LockOnAngXBase` toward the upper / lower look rows by the height difference
beyond 1 m (`0x00DC4030`), frames both characters within 0.1 of the screen
edges (`0x00DBF6E0` / `0x00DC3A00`), slides the look-at to 0.25 m of Raiden
along the view (`0x00DBBD10`), takes `LockOnDistMin` plus the pull-back below
`LockOnPullBackLineY` (`0x00DC3B10`) and the height (`0x00DBBE30`: 1.4 m +
`LockOnHeightBase`, −1.2..0 by the slope to the enemy), all under ease 2, then
keeps Raiden inside 0.1 of the edges. 0.1 m sphere casts at 0 / ±10° from
Raiden's chest to the eye (`0x00DCC340`) flip to the mirror (when the camera
faces within 45° of it and its ±30° 0.5 m casts are free, `0x00DCC620`) or to
the escape view, which searches twelve directions round the line for a free
5 m cast (`0x00DCBF70`) and is held 15 frames. The camera blends toward the
chosen pose spherically about the up axis at an eased 0..0.08 a frame
(`0x00DC6F70`, 10 frames), fov 50°. R3 (*inferred*: pad bit `0x8000` of
`DAT_01B7B914`) flips to the mirror. Deviations: the pull-back `+0x120`
(grows while Raiden is grounded with vertical velocity ≤ 0, `docs/re/camera_raiden.md` §4) stays 0; the escape view's
height fit `0x00DBFFB0` is inferred; the screen is 1280×720 for the ratios;
bodies' extents `+0x160` come from the capsules.

Not translated: the wall steering while running (`0x00DCC900` / `0x00DCA7C0`,
documented in `docs/re/camera_raiden.md`); camera blends and sway are not driven
(their writers: same file §2; R-00 triggers use none of them). `F1` toggles a free fly
camera (dev; Raiden ignores the keyboard meanwhile).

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

* Attacks: the light string (node graph) and the strong tree are the exe's
  (above). Sam's duel (`DAT_01BEA090` bit 0x10) turns every attack into `0x7B`
  (`0x00B9BFD0`: `a0e4` in the prologue, else `a305` / `a306` every second;
  homing 0.05 / 2°; a press restarts it, `0x00C0AD40`) and the stick only walks.
  What R-00 cannot reach: the light hold `0x53` (`0x00C059E0`: X held 25
  frames, skill 0x10), the counter `0x63` (skill 0x800), the skill attacks,
  the sub-weapon modes 1..5. Not ported: the specials' hold extensions
  `0x27A` / `0x27B` (they need the victims' hit-result words, `+0x27D0`), the
  sub-weapon blades; the LCG is seeded 0 per Raiden (the exe's generator is
  global); a string ends when Raiden leaves the attacks (*inferred*).
* World gravity (9.8): inferred.
* Character proxy: our own capsule sweeps instead of `hkpCharacterProxy`;
  slope limit, step height and snap distance are inferred.
* Turn / QuickTurn states (big reversals) are approximated by the ground
  turn; the ninja run's enemy steering during its start motion is not done.
* Parkour: the vaults, gap jumps, high jumps, dive roll, slide, wall grabs,
  wall pop, cat leaps and the uneven cliff are ported; the downward cliff,
  middle / most-high wall pops, `TwoStageJump` and the avoid moves are not
  (their analyses neither).
* Root motion across a cross-fade is blended between the outgoing and incoming
  motions (`MotionPlayer::blend_root`, Raiden only); the exe's root handling during
  blends was not traced.
* Effects: foot contacts from the
  footstep events at the lower foot.
* Camera: `Camera::StateNormal` is translated; the lock-on state, wall
  steering (`0x00DCC900`), blends, override slots and sway are not, and the
  Havok cast filter is approximated (see "Camera").
* `VibTrack` events are not played.
