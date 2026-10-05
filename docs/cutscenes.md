# In-engine cutscenes (events) — `mgrr-game::cutscene`, `event_camera`

Format: `docs/formats/evn.md`. Movies (the other kind of scene event):
`docs/movies.md`. Exe addresses: `docs/re/functions.md` ("Events").

```text
phase trigger cActRoomEvent (0x00C7F450) ─► movie::SceneCalls ─► Cutscenes.requests
boss flow (RAY) ─────────────────────────► Cutscenes::request / play_built
cutscene_tick (GameSet::Objects, after the player and the boss flow):
  load <phase>.evn → ev%04x.evn (Event) · camera keys (0x7F0000's CameraSeq, motions loaded)
  per 60 Hz frame: fire commands whose (cut, frame) is reached (Move first),
                   carry objects by their motions, evaluate the event camera,
                   end → Raiden back to play, end-camera blend
camera.rs: CutsceneCamera overrides the follow / boss event camera
```

## Camera (translated from the exe)

`event_camera.rs` is the exe's evaluator (`0x00E7FE20` and callees): active
key = last record reached; `InterType` 0 none / 1 lerp toward the next key
(or the previous key / the start view with `InterTarget` 1, the key shown
before with 2) / 2 cardinal spline through four keys of the same InterType /
3 and 4 arcs (DEVIATION: blended linearly); weight = time since the key −
`KeepFrame` over `InterFrame` (0 = until the next key), through
`DisplaceRate` then `AccType` (1 in `1 − cos(tπ/2)`, 2 out `sin(tπ/2)`, 3
in-out; `AccRate` < 1 mixes with linear, ≥ 1 is an exponent); fixed keys use
`Fovy` only with `Flag` bit 0 (else 50°) and the parent types (1 position, 2
matrix, 3 = the position's); motion keys read bones `0x7000` / `0x7001` (+
track 15 = FOV) at the key's time − `StartFrame`, in the parent's current
frame with `Flag` bit 0.

Not yet: hand / roll jiggle (`0x00E701F0` noise tables `0x018D02A0`..), roll,
the arc blends' rotation (`0x00E6F970` / `0x00E6FBE0`), the spline tension
field `+0x2C` (0.5 assumed), game-camera keys (types 3 / 4 use the start view).

## Other tracks

| Track | State |
|---|---|
| Move | positions (`PosAct`: `Pos` + `Rot.y`, world), motions (`MotionAct`, `"%s_%04x"`, `InterFrame` blend, `StartFrame`, `MotionSpeed`) for Raiden (root motion from the place), RAY (`action::EVENT`), placed stage objects (bone 0 only: DEVIATION, not skinned); `HideAct` / `CollisionAct` / `SequenceAct` / `EventRno` / `BlendPos` not applied (*partial*, executor not traced) |
| Effect | `SstAct`: room effect area on (`SstAreaNo`); `EffAct`: the object's effect pack id `EffResourceNo`, EST `EffEstId` at the object (*partial*) |
| Se / Bgm | Wwise ids posted on object 0 at the command's frame (*partial*: `ListenerPreset` not applied) |
| Control | `UnionType` 4 with a string argument = codec sequence (R-00's `pa15_008`, *inferred* from the name); playable / progress / skip settings not applied |
| Graphic, ModelControl, Vib | not started |
| Skip | Esc / B ends the event (Move commands still run so actors end in place; *inferred*); the exe's skip rules (`LaunchSkipAct`, `SkipSettingAct`) not traced |
| End | Raiden back to play (`end_scripted`), RAY back to waiting, moved stage objects lose their collision (the gate), blend back to the game camera over `EndCameraInterFrame` (smoothstep, *inferred*) |
| HUD | gauges hidden during an event (subtitles stay) |

## R-00's events

| Event | Where / trigger | Content |
|---|---|---|
| pa10 ev2000 | `pa10.trg` #52 at `road`: RoomEvent 0x2000 | the road gate `ba0053` opens (`ba0053_0100`, 171 frames), fixed camera |
| pa15 evcf01 | `pa15.trg` #30 at `btl_ray_ev` (after codec `pa15_018`) | "What?! They have a Metal Gear?": 3 cuts, Raiden `pl0010_a010..a012` with motion cameras in his frame |
| pa15 ev2000 | #304 at `waterway_start` | Raiden runs (`pl0010_0021` / `0022`) — 5 fixed telephoto keys, InterType 1 / 2 |
| pa15 ev0100 | #502 at `btl_ray02_1_start` (the roof) | RAY `Em0200_4f20` (741 frames) with its camera, Raiden `pl0010_0401`, room effect area 8, codec `pa15_008` at 439 |
| RAY's end | after the free cut (`crate::boss`; DEVIATION: the exe runs `Em020a` units `0x8B` / `0x94` scripted) | built event: Raiden `Pl0010_90a4` falling from RAY's locator `0xF00` to the ground (*inferred* fall), the motion camera, RAY's embers (`em0200` 149); RAY's halves' cut faces glow hot (`cutscene::HotCut`, *inferred*) |
| pa50 ev1000 / evcf00 | `pa50.trg` #30 / #40 | Sam's fight (wired; Sam is another subsystem) |

Dev: `mgrr --stage pa15:btl_ray01+btl_ray02_1_start --cutscene cf01@1.0`,
`MGRR_CUT_LOG=1` (camera / Raiden every 20 frames).
