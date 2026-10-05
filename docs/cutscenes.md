# In-engine cutscenes (events) — `mgrr-game::cutscene`, `event_camera`

Format: `docs/formats/evn.md`. Movies (the other kind of scene event):
`docs/movies.md`. Exe addresses: `docs/re/functions.md` ("Events").

```text
phase trigger cActRoomEvent (0x00C7F450) ─► movie::SceneCalls ─► Cutscenes.requests
boss flow (RAY) ─────────────────────────► Cutscenes::request / play_built
cutscene_tick (GameSet::Objects, after the player and the boss flow) = the exe's
event work update 0x00E80A30:
  pause menu (cEventPauseMenu) · clock: fire range (prev, now], skip = jump to the end
  Control → positions interpolated (0x00E7CDD0) → Move (PosAct 6 last) → objects carried
  → camera (0x00E7FE20 + jiggle) → Effect → Graphic (rate ease, fade) → ModelControl
  → Se → Bgm → Vib → face motion, hide / show → end: objects released, filter, blend
camera.rs: CutsceneCamera (eye, target, FOV, roll) overrides the follow / boss camera
```

## When a command fires

`0x00E76BA0`: a command fires in the update whose time range (previous
time, now] holds its (`LaunchCutNo`, `LaunchFrame`) — every update moves
the clock one 60 Hz frame. `LaunchSkipAct` (the switch of every executor
after the test): 2 = not while skipping, 3 = only while skipping, else
always. `LaunchPassAct` 1 re-fires the record every cut length within its
cut (a no-op for non-looping cuts).

**Skip** (`cEventPauseMenu`): the pause key (Esc / Start) or B opens the menu and stops the world
(`bgm_Paused_Movie_Enter`, `core_se_sys_pause_movie_in`); `0x009A5930`:
two items, the cursor on the first, Up / Down move it
(`core_se_sys_cursor`), Confirm on the first resumes (`decide_s`), on the
second skips (`decide_l`), Cancel moves the cursor back to the first or,
there, resumes (`core_se_sys_cancel`); closing posts `..._out` / `_Exit`.
A skip sets the clock to the event's end and runs one update firing
everything in between with skip semantics (moves, sounds with SkipAct ≠
2, no new effects). *Inferred*: the skip target `+0xB0 / +0xB4` is the end.

## Camera (translated)

`event_camera.rs` is the exe's evaluator (`0x00E7FE20` and callees): active
key = last record reached; a key with `CommonFlag` bit 0 leaves the game
camera on (`0x00E69960`, e.g. pa10's gate: the player keeps playing);
`InterType` 0 none / 1 lerp toward the partner (`InterTarget` 0 next key,
1 previous key or the start view, 2 the key shown before) / 2 cardinal
spline through (previous key of the same InterType or the start view, the
key, the next, the next's next) / 3 arc: the eye moves linearly and the
target swings about it / 4 arc: the target moves linearly and the eye
swings about it (`0x00E74C40` / `0x00E74E40`: the eye → target vector is
split along the axis (0, 1, 0) — in the position parent's frame for 3, the
target parent's for 4 — the across part turns by `w` × the angle between
the keys about their common normal, its length blended; within acos 0.99
or opposite it falls back to the lerp; the roll goes through the wrapped
difference). Weight = time since the key − `KeepFrame` over `InterFrame`
(0 = until the next key), through `DisplaceRate` then `AccType` (1 in
`1 − cos(tπ/2)`, 2 out `sin(tπ/2)`, 3 in-out; `AccRate` < 1 mixes with
linear, ≥ 1 is an exponent).

Fixed keys use `Fovy` only with `Flag` bit 0 (else 50°) and the parent
types (1 position, 2 matrix, 3 = the position's); motion keys read bones
`0x7000` / `0x7001` (+ track 15 = FOV) at (time since the key −
`StartFrame`) × the time rate, clamped at 0, in the parent's current frame
with `Flag` bit 0.

**Jiggle** (`0x00E701F0`): a clock advancing 10 × the last view's
`JiggleSpeed` per frame (integer part kept, `0x00E7FE20`); seven noises
(`0x00E699D0`: `s0·s1 − s2·s3`, each `sin(wrap(((round(t·10·speed) mod
36000) / 36000)·2π + phase))·amp`, tables at `0x018D02A0`); the target
moves by 2 × `HandJiggleRate` × (eye–target distance / 5) × (n0+n3, n1+n4,
n2+n5), the roll by `RollJiggleRate` × n6. **Roll**: the up vector turned
about the view direction (*inferred*: the engine's view-matrix builder
behind `0x00DA4F60` is not traced).

Not translated: the parent's tilt added to a motion key's roll, the
spline tension field `+0x2C` (0.5 assumed), game-camera keys (types 3 /
4 use the start view, `0x00E7E640`).

## Other tracks

| Track | State |
|---|---|
| Move (`0x00E80030`) | `PosAct` (`0x00E76120`): 1 pos + yaw, 2 pos, 3 yaw, 5 back to the event start's place, 6 onto `PosObjId` (run after the others); only `Rot.y` is used (`0x009321D0`); 4 (yaw from the object's matrix) is a no-op here (*partial*). `PosInterAct` 1 / 2 between keys (`0x00E7CDD0` → `0x00E795B0` linear + wrapped yaw / `0x00E797A0` spline, `PosInterAccType` / `Rate` / `DisplaceRate`). `ScaleAct` 1: uniform `Scale.x`. Motions (`0x00E7EBE0`): `Flag` bit 1 = named after `MotObjId`, bit 0 = from the resource `MotResourceKind` / `No` (2 object DAT, 4 phase DAT), else the object's own `%04x`; `InterFrame` / `StartFrame` in 60 Hz frames, `MotionSpeed`; `MotionAct` 2 = speed, 3 = hand the object back, 4 / 5 = layer motion (Raiden's face `pl0106`, posed on the face part); `HideAct` 1 / 2 (`0x00E70980`). Not applied: `EventRno` (`Flag` bit 4, the object's own routine), `NullAct`, `CollisionAct` (`0x009333B0`), `Flag` bit 2 (clears motion flag `0x8000000`, meaning not traced: motions play once) |
| Effect (`0x00E7C490`) | `EffAct` 1 starts `EffEstId` of the object pack `EffResourceNo` at the object (`PartsAct`: on bone `EffPartsNo`) in slot `EffCode`, 2 ends the slot (`VanishTime` 0 at once, else fading); none while skipping; `SstAct` 1 / 2 / 3 room effect area on / off / reset. *Partial*: resource kinds 0 / 3 (the event's own `.eff`), `RateAct`, `CombineAct`, `MotSeqAct` |
| Graphic | `UnionType` 0 rate ease (`0x00E7C560`): the last reached record with `RateEaseAct` sets rate = time / `RateEaseFrame` (1 − that for act 2; 1 with no record); the rate blends the lighting toward the event's `ev%04x_00.gad` (`0x00A45590` → `0x00A28C40`: stage + (event − stage) × rate). Applied to the screen filter (`render::filter`); DEVIATION: the lights / fog baked into the materials are not blended. 1 focus (`0x009324E0`, empty in the retail exe). 2 screen fade (`0x00E7CAF0`): `BeginColor` → `EndColor` (bytes A, R, G, B) over `FadeTime` unless `SetAct` 1 |
| ModelControl (`0x00E7CD10`) | not started: Type 0 per-mesh flags `OnFlag` / `OffFlag` (`0x00E704C0`), 1 / 2 / 3 (`0x00E79230`, `0x00E705E0`, `0x00E792C0`); no R-00 event uses it |
| Se (`0x00E79F70`) | `SeEventId0` on the event (global) or the object (Raiden's emitter; DEVIATION: other objects and `PartsNo` bones not used); `Flag` bit 0 = listener preset `ListenerPresetNo` over `ListenerPresetFadeFrame` (`0x00E4AD10`; DEVIATION: no listener presets in mgrr-audio) |
| Bgm (`0x00E78640`) | `BgmEventId0` posted on object 0 |
| Control (`0x00E80720`) | `UnionType` 0 (`0x00E7E6D0`): `PlayableAct` 1 player keeps control / 2 locked (`0x009319B0`; locked = Raiden held in `Act::Event`, the gauges hide — *inferred*), `SkipSettingAct` recorded, `ProgressAct` / `CustomFlagAct` (empty `0x00931A10`) not applied. 4 custom (`0x009325B0`): `CustomParamType` 0 with a string starts that radio sequence (`0x0093B4A0` → `0x00938DB0`, R-00's `pa15_008`); type 1 (`0x00DC1300`) not applied. 1 / 2 / 3 / 5 (slow, cut jump, …) not applied |
| Vib (`0x00E710F0`) | `AttackTime` / `HoldTime` / `ReleaseTime` envelopes of the left / right motors (`*ForceL` / `*ForceR`), `LoopTimes`, to the pads' strong / weak motors |
| End | Raiden back to play (`end_scripted`), RAY back to waiting, hidden objects shown, face back to `pl0106_0000`, moved stage objects lose their collision (the gate, *inferred*), the stage filter back, blend to the game camera over `EndCameraInterFrame` (smoothstep, *inferred*) |

## R-00's events

| Event | Where / trigger | Content |
|---|---|---|
| pa10 ev2000 | `pa10.trg` #52 at `road`: RoomEvent 0x2000 | the road gate `ba0053` opens (`ba0053_0100`, 171 frames); `CommonFlag` 1 + `PlayableAct` 1: the game camera stays and the player keeps playing |
| pa15 evcf01 | `pa15.trg` #30 at `btl_ray_ev` (after codec `pa15_018`) | "What?! They have a Metal Gear?": 3 cuts, Raiden `pl0010_a010..a012` + face `pl0106_a010..a012` (phase DAT), motion cameras in his frame (cut 0 arcs in from the game view: InterType 4, InterTarget 1), lighting `evcf01_00.gad` eased out over the last 25 frames |
| pa15 ev2000 | #304 at `waterway_start` | Raiden's step `pl0010_0021` / `0022`; 5 fixed telephoto keys (InterType 1 / 2) with hand / roll jiggle and roll; the event's GAD eased out from frame 292 |
| pa15 ev0100 | #502 at `btl_ray02_1_start` (the roof) | RAY `Em0200_4f20` (741 frames) with its camera (arc in from the game view), Raiden placed at 200 and `pl0010_0401` at 373, room effect area 8, codec `pa15_008` at 439, listener presets |
| RAY's end | after the free cut (`crate::boss`; DEVIATION: the exe runs `Em020a` units `0x8B` / `0x94` scripted) | built event: Raiden `Pl0010_90a4` falling from RAY's locator `0xF00` to the ground (*inferred* fall), the motion camera in Raiden's frame, RAY's effect `em0200` 149 (embers, flame pillars, its `esp08` light); RAY's halves' cut faces glow hot (`cutscene::HotCut`, *inferred*) |
| pa50 ev1000 / evcf00 | `pa50.trg` #30 / #40 | Sam's fight (wired; Sam is another subsystem) |

Verified headless (`MGRR_CUT_LOG=1`, internal captures under `re/`): the
waterway's jiggle and roll, cf01's face motions, the RAY's end camera. An
`esp08` light of `em0200` 149 does not change the RAY's-end frames
(captures with and without `MGRR_FX_SKIP_KINDS=8` are identical while it
lives); the bright column there is the flame-pillar records 9–12.

Gaps: the event pause menu's UI is not drawn (the world stops while it
is open: `ui::menus::Paused`, the menu runs in `cutscene::event_pause_menu`
outside the paused sets); room events are not
loaded; the bone copies between event objects (`0x00E73DF0`); the
event's `.eff` pack; ModelControl; `ActorSeq` (`0x00E78250` / `0x00E73D70`).

Dev: `mgrr --stage pa15:btl_ray01+btl_ray02_1_start --cutscene cf01@1.0`,
`MGRR_CUT_LOG=1` (camera / roll / Raiden every 20 frames).
