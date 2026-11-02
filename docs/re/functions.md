# Function map

`address | name | subsystem | status | notes` — status: **translated** (the
Rust re-implements it 1:1), **partial** (some cases / inferred parts),
**not started** (located, not re-implemented). Other subsystems' maps live in
their docs (`docs/player.md`, `docs/enemies.md`, `docs/bosses.md`,
`docs/ui.md`, `docs/radio.md`, …); this file collects the decompile-first
work from subsystem 16 on.

## Movies and events (16) — coverage 46 / 71 rows translated (65 %), 20 partial, 5 not started

Before the 16b executor pass: 33 / 50 (12 partial, 5 not started). The pass
traced the per-frame event work and every executor R-00 uses (21 new rows),
moved 9 rows up (arcs, jiggle, readers, pause menu logic) and one down (the
motion camera key: the parent tilt in the roll is not applied).

### Movies, requests, slots

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x016A3030` | scene event table (55 ids) | translated | `movie::SCENE_EVENTS` |
| `0x00C1D5B0` | `SceneEvent_request` (id, sub-phase) | translated | `movie::request`; 30-frame fade |
| `0x00C30000` | `SceneEvent_task` (states 0–8) | partial | `movie.rs` (fades, bgm/se start/end, pause → skip); event viewer phase `0xF0A` rules not ported |
| `0x00E77000` | `Event_setup` (movie / evn / dummy) | translated | `movie::movie_path`, `cutscene::load_event` |
| `0x00931A40` | `EventConfig::getMoviePath` | translated | `movie/ev%04x.usm` |
| `0x00C7FED0` | `cActMoviePlay::execute` | translated | `radio::trigger::Out::MoviePlay` |
| `0x00C7FFF0` | `cActSceneMovie::execute` | translated | `Out::SceneMovie` (phase, sub-phase, event) |
| `0x00A4AC40`, `0x00A4AAF0` | phase change with event | partial | `NextStage`; chapter table not traced |
| `0x00C7F450` | `cActRoomEvent::execute` | translated | `Out::RoomEvent` (0x3E room / 0x5A phase) |
| `0x00C1D810` | room / phase event request | partial | `Cutscenes.requests`; room events not loaded |
| `0x00994520`, `0x00994370`, `0x009A5930` | `cEventPauseMenu` (+ `cPauseMenuBg`): create (BGM `bgm_Paused_Movie_Enter`, SE), update (cursor 0 / 1, decide / cancel) | partial | `cutscene::PauseMenu` (in-engine events; the movie player skips on Confirm); the UI layout (parts 0xB / 0xC / 1 / 0x15 / 0x16 / 0x32 / 0x34, `CORE_MANUAL_11/12`) is not drawn; the world stops (`ui::menus::Paused`) |
| `0x00CE1670`, `0x00CE19B0` | event subtitle load | translated | `MessageBank::load_event`, `EventLine` |
| `0x012DF280`.. | CRI Mana / Movie / Sound | translated (format) | `mgrr-movie` (MPEG-1, ADX) — the library itself not decompiled |
| `0x012E9B50` | `AttachSubAudioInterface` | partial | voice mixed as sub audio; CRI downmix inferred |
| `0x012EB5D0` | `CriManaSoundAtomVoice` | partial | PCM stream on the master bus |
| `0x01DDA500` | event slots (8 × 0x34) | translated (concept) | one playing event at a time (R-00 never overlaps) |
| `0x00E80990`, `0x00E80BE0`, `0x00E80C40` | event slot get / load / start | partial | |
| `0x00E67BC0` | event read-unit state machine | partial | loading is synchronous |
| `0x00E815E0`, `0x00E813D0`, `0x00E81490`, `0x00E816A0` | slot state update, start, cleanup, flush | partial | |
| `0x00E80EC0` | per-frame update of playing events | translated | `cutscene_tick` order |
| `0x00E73DF0`, `0x00E6F720` | bone copies between event objects | not started | |

### The event work's frame (`0x00E80A30`) and the executors

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00E80A30` | event work update: clock, then Control, Actor, motion sync, position interpolation, Move, camera, effects, Graphic, ModelControl, Ui, Se, Bgm, Vib | translated | `cutscene_tick` order (Actor / Ui: not used by R-00) |
| `0x00E7D0E0`, `0x00E7D250`, `0x00E70C30`, `0x00E79970` | clock flags, time jumps (skip `0x1000` → `0x2000` = skipping this update), advance | partial | `Playing.prev` / `frame`; skip target `+0xB0 / +0xB4` assumed = the end; `ProgressAct`'s `0x80000` not applied |
| `0x00E76BA0` | does a record fire: (previous time, now], exact match on cut jumps, `LaunchPassAct` 1 per cut length | translated | `cutscene::reached`; `LaunchSkipAct` 2 / 3 in every executor: `cutscene::runs` |
| `0x00E803A0`, `0x00E80030` | Move executor (`PosAct` 6 after the others): place, scale, motion, `EventRno`, hide, null, collision | partial | `cutscene::fire_move`; `EventRno` (object vtable +0x108), `NullAct` (`0x00E6A1D0`), `CollisionAct` not applied |
| `0x00E76120`, `0x009321D0`, `0x00E79540` | `PosAct` sources (1 pos + rot, 2 pos, 3 rot, 4 rot from the object, 5 the object entry's start place, 6 another object), place keeping rot x / z | partial | `fire_move` / `place`; 4 is a no-op |
| `0x00E7FBC0`, `0x00E7EBE0`, `0x00E75E20`, `0x00E793F0` | motion: `MotionAct` 4 / 5 layer, 1 / 4 / 6 / 7 / 8 play (`Flag` bits 0 / 1 name + resource, bit 2 clears `0x8000000`, bit 3 `0x40`, `InterFrame` / `StartFrame` ÷ fps, `MotionSpeed`), 6–8 blended `MotionNo0..3` | partial | `cutscene::motion`; `0x8000000` meaning, `SequenceAct` (`0x00E70700`), blend motions 6–8 not applied |
| `0x00E6A280`, `0x00E70870` | `MotionAct` 2 speed, 3 hand back (blend out, `0x009321A0(obj, 0)`) | translated | |
| `0x00E70980`, `0x009322D0` | `HideAct` 1 / 2 | translated | `Playing.hidden` → `Visibility` |
| `0x009333B0` | `CollisionAct` on / off by `CollisionType` (Raiden: all three) | not started | logged |
| `0x00E7CDD0`, `0x00E795B0`, `0x00E797A0` | `PosInterAct` 1 linear (+ wrapped yaw), 2 spline (tension 0.5, `0x0163B5E4`) with the key's acceleration | translated | `cutscene::pos_interpolation` |
| `0x00E7FE20` (+ `0x00E69960`) | event camera update: key with `CommonFlag` bit 0 = game camera; jiggle clock | translated | `cutscene_tick`, `event_camera::Jiggle::advance` |
| `0x00E7E900`, `0x00E7C490`, `0x00E79020`, `0x00E70450`, `0x00E69D70` | Effect executor: `EffAct` 1 start in slot `EffCode` / 2 end (`VanishTime`), `SstAct` 1 / 2 / 3, `MotSeqAct` | partial | `cutscene::exec_effect`; resource kinds 0 / 3, `RateAct`, `CombineAct`, `MotSeqAct` not applied |
| `0x00E7C560`, `0x00A28A20` (→ `0x00A45590`, `0x00A28C40`) | Graphic rate ease → lighting blend stage → event GAD | partial | `cutscene::graphic` + `blend_filter` (the screen filter); material lights / fog not blended. `0x00A28C40` itself lerps 13 floats of the light block `0x0189F6F0` (not the filter Work, `docs/re/shaders.md`) |
| `0x00E7C7D0` | Graphic focus → `0x009324E0` (empty in retail) | translated | no-op |
| `0x00E7E9C0`, `0x00E7CAF0` | Graphic screen fade (`SetAct`, `FadeFlag`, `FadeTime`, colours) | translated | `Playing.fade` → `UiState::event_fade` |
| `0x00E7CD10`, `0x00E704C0`, `0x00E79230`, `0x00E705E0`, `0x00E792C0` | ModelControl Types 0–3 | not started | logged; no R-00 event uses it |
| `0x00E7D3C0`, `0x00E79F70`, `0x00E76AC0`, `0x00E4AD10` | Se executor: event / object sound, listener preset, `MotSeqAct` | partial | object emitters other than Raiden's, listener presets not applied |
| `0x00E78640`, `0x00E5E1E0` | Bgm executor | translated | posted on object 0 |
| `0x00E808B0`, `0x00E80720`, `0x00E7E6D0` | Control dispatch by `UnionType`; 0 = state (`PlayableAct` → `0x009319B0`, `SkipSettingAct`, `ProgressAct`, `CustomFlagAct` → empty `0x00931A10`) | partial | `cutscene::exec_control`; `ProgressAct`, UnionType 1 / 2 / 3 / 5 not applied |
| `0x00E78D00`, `0x009325B0`, `0x0093B4A0` | Control custom call: type 0 string → radio sequence (`0x00938DB0`) | partial | type 1 (`0x00DC1300`) not applied |
| `0x00E7A150`, `0x00E710F0` | Vib: attack / hold / release envelopes, loops | translated | `cutscene::Vib` → `GamepadRumbleRequest` |
| `0x00E78250`, `0x00E73D70` | ActorSeq show / hide by object | not started | no R-00 event has an `ActorSeq` |

### The event camera

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00E80660` | camera apply per event | translated | `CutsceneCamera` |
| `0x00E849B0` | active camera key | translated | `event_camera::active` |
| `0x00E84670` / `0x00E846D0` | next / previous key of the object | translated | `next_of` / `prev_of` |
| `0x00E7E590` | key view by `Type` | translated | `cutscene::eval_key` (types 3 / 4 approximate) |
| `0x00E7BD30` | fixed key view (`Fovy` with `Flag` bit 0, default 50°) | translated | |
| `0x00E78740`, `0x00E787E0` | target / position parent types | translated | parts-number bones not applied |
| `0x00E7BF90` | motion camera key | partial | bones `0x7000` / `0x7001`, track 15 FOV, frame (time − `StartFrame`) × rate, parent with `Flag` bit 0; the parent's tilt in the roll not applied |
| `0x00E7F510` | `InterType` 1 linear | translated | |
| `0x00E7F5B0`, `0x00E74A70`, `0x00E71B30`, `0x00E6B810` | `InterType` 2 spline | translated | partner rules of `0x00E7F5B0`; tension `+0x2C` assumed 0.5 |
| `0x00E7F6C0`, `0x00E7F890`, `0x00E74C40`, `0x00E74E40`, `0x00E749D0` | `InterType` 3 / 4 arcs about the eye / target, axes from the parents | translated | `event_camera::arc_about_eye` / `arc_about_target`, `cutscene::arc_axis` |
| `0x00E6F970`, `0x00E6FBE0`, `0x00DDBA30` | arc split along the axis, arc rotation (acos, ±0.99 limits), angle wrap | translated | `arc_parts`, `arc_rotate`, `wrap_angle` |
| `0x00E697D0` | view lerp | translated | `CamView::lerp` |
| `0x00E7BE60` | blend weight | translated | `event_camera::weight` |
| `0x00E7A060`, `0x00E7A000` | key time / time to next key | translated | |
| `0x00E71A60` | acceleration curve | translated | `accelerate` |
| `0x00E6B6A0`, `0x00E6B710`, `0x00E6B780` | ease in / out / in-out | translated | |
| `0x00E75120`, `0x00E701F0`, `0x00E699D0`, `0x00E81F40` | view out with hand / roll jiggle, noise | translated | `event_camera::Jiggle::apply`, `jiggle_noise`; tables `0x018D02A0` (7 × 12 floats) |
| `0x00E70CD0`, `0x00E6A8C0` | event time rate | partial | rate 1 |
| `0x00E864A0` | view copy (jiggle cleared) | translated | |
| `0x00E7E640` | game-camera key | not started | |

### Readers

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00E6F8E0` | motion name `"%s_%04x"` | translated | `cutscene::motion_of` |
| `0x00E6D070` | `ObjList` reader | translated | `evn::EventObject` |
| `0x00E6EC80` | launch header reader | translated | `evn::Seq` (+0x8 object index, +0xA cut, +0xC frame, +0x10 flag, +0x14 SkipAct, +0x15 PassAct, +0x16 length) |
| `0x00E72A90`, `0x00E6D7C0`, `0x00E6D9E0` | camera record readers | translated | fixed sub-record at +0x3C (Pos +0x40, Target +0x4C, Roll +0x58, Fovy +0x5C, PosParentType +0x60, TargetParentType +0x61), motion sub-record (+0x40 kind .. +0x58 ParentSubNo) |
| `0x00E73540` | move record reader (0x94 bytes) | translated | layout in `docs/formats/evn.md` |
| `0x00E73020`, `0x00E73B80`, `0x00E6DE90`, `0x00E6DDA0`, `0x00E6E4A0`, `0x00E6E620`, `0x00E6EFC0`, `0x00E68CC0`, `0x00E6EE60` | effect / se / control custom / slow / graphic rate / graphic fade / vib / model control / state readers | translated | fields in `docs/formats/evn.md` |
| `0x00E88650` | bgm record reader | translated | |
| `0x00E892C0` | camera holder link (records → cuts) | translated | absolute frames |

Counted per row (a row with several addresses counts once): 46
translated, 20 partial, 5 not started.

## Gameplay logic 1:1 pass (11b / 13c / 14b) — coverage summary

Counted per row below (a row with several addresses counts once). Part 1
of the pass took the first column to the second; part 2 (branch
`logic-1to1-b`) to the third, part 3 (branch `logic-1to1-c`) to the
fourth, each adding rows for what it located. Part 4 (branch `ray-roof-run`,
the second PC) covered the roof's run and the left-arm QTE.

| Subsystem | Before the pass | After part 1 | After part 2 | After part 3 |
|---|---|---|---|---|
| Game camera (`cCameraGame`, `Camera::StateNormal`, lock-on) | 3 / 31 translated (10 %) | 20 / 31 (65 %), 6 partial, 5 not started | 23 / 34 (68 %), 6 partial, 5 not started | 26 / 34 (76 %), 6 partial, 2 not started |
| Raiden's actions, combos, parry, hit stop, jump, damage | 3 / 31 (10 %) | 15 / 31 (48 %), 14 partial, 2 not started | 25 / 41 (61 %), 14 partial, 2 not started | 25 / 42 (60 %), 15 partial, 2 not started |
| Enemy caution manager, group messages, guns, bullets | 0 / 14 (0 %) | 6 / 14 (43 %), 4 partial, 4 not started | 9 / 23 (39 %), 9 partial, 5 not started | 15 / 31 (48 %), 13 partial, 3 not started; aim pass (branch `enemy-aim`): 17 / 33 (52 %) |
| Zandatsu / Blade Mode cut | — | — | 0 / 4 translated, 3 partial, 1 not started | 2 / 7 translated, 4 partial, 1 not started |
| RAY roof (`Em020a`, `docs/bosses.md` for the rest) | — | — | 2 / 5 translated, 1 partial, 2 not started | 3 / 6 translated, 3 partial, 0 not started; part 4: 4 / 20, 11 partial, 5 not started; event QTE + triage: 22 / 102, 38 partial, 42 not started |

### Game camera — 26 / 34 translated, 6 partial, 2 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00DC7BC0` | `cCameraGame_update` | partial | `FollowCam::tick`: velocity rate 0.15 / 0.35 (`+0x6E0`), manual flag, R3; only `StateNormal` (+ the inferred lock-on overlay) |
| `0x00DC2F50` | `cCameraGame_selectState` | partial | R3 → `0x00DA0D70`; the other states not chosen |
| `0x00DB0EE0` | `CameraFactor_readData` | translated | entry layout `+0x10..+0x78` (`CamFactor`) |
| `0x00DA3530` | factor defaults | translated | `CamParams::default` |
| `0x00DAE980` | target entry by `ValueFlag` | translated | `CamFactors::target`; groups 31 fov, 30 dist, 29 pivot, 28 AngX, 27 AngY, 26 follow, 25 AngX delay |
| `0x00DAEB80` | entry selection | partial | `CamFactors::select_ctx`: `Flag` bit 31, `IncMotion` object + number (`0x00DA32D0`), `ExcMotion` (`0x00DA3330`), `IncPhase` with sub-phase bounds (`0x00DA3390`, `phase_order::SubPhaseTable`), `IncArea` slot 0 only (`0x00DA3440`), `IncSituation` bits of `+0x8B8` (`0x00DA34C0`); the area predicate (area manager `vtable +0x24`) and the situation writers are not traced, so such entries never apply. In the retail table no entry with an area / situation / sub-phase condition covers R-00's phases 0xA10..0xA17 |
| `0x00DB17F0` | factor work init | translated | `FactorWork::new` (collapse 60 f, limits from `<Common>`, first update resets) |
| `0x00DC25C0` | factor work update | translated | `FactorWork::update`: ease / delay clocks, AngX control delay, limit ease |
| `0x00DBAFD0` | current values | translated | `FactorWork::compute` |
| `0x00DB51C0` | ease value | translated | `Ease::value` (`_CIpow` cases included) |
| `0x00DA58C0` | S curve | translated | `s_curve` |
| `0x00DD1F30` | `CameraStateNormal_update` | translated | `FollowCam::tick` order |
| `0x00DD0E40` | automatic pitch / yaw | partial | `auto_follow` + `camera_steer::{pitch_goal, airborne_run_case, walk_flag_yaw}`: high-target pitch, airborne run case, `0x00DB57D0` halving, `0x00DCC900` ported; not built: event yaw `0x00DB34C0` (not R-00), the caller that sets `FollowCam::walk_flag` (+0x265C), work `+0x155` |
| `0x00DB1AB0`, `0x00DBB350` | AngX follow | translated | types 0 / 3 / 4 (1 / 2 are lock-on types) |
| `0x00DBB3D0`, `0x00DC2D90` | AngY follow | translated | types 0 / 3 / 4 |
| `0x00DB3540` | `Camera_followPivot` | translated | target point 1.4 m, `ViewFollowH/V` |
| `0x00DB9880` | stick / mouse input | translated | squared response, dead zones 0.1 / 0.2, 8°/f cap, R3 reset turn |
| `0x00DA7500`, `0x00DA7570` | sensitivity options | translated | option 5 = 1; inversion flags |
| `0x00DBD4B0` | distance | translated | `update_dist` (+1 m with enemies within 12 m: `0x00B85D20` → `0x00C4D9A0`); override slots not |
| `0x00DC4950` | angles | translated | `apply_angles` (150° rule, `atan(3/d)` scale); the timed turn `+0x7C4` not |
| `0x00DA90C0`, `0x00DA0E40` | pitch / yaw apply | translated | velocity smoothing, 3° step, pitch limits |
| `0x00DB36C0` | `Camera_updateLookAt` (the eye) | translated | eye height smoothing 0.2, ±1.7 m, off for 120 f after input |
| `0x00DB82C0` | "camera handled" flag | translated | `update_manual` |
| `0x00DA0D70` | R3 reset start | translated | |
| `0x00DB9090` | pivot offset → world | translated | `offset_world` |
| `0x00DD03E0` | final view | partial | offset + wall test; event blend, shake / sway, collision of other states not |
| `0x00DCAD20` | wall test | translated | `wall_test` |
| `0x00DC9770` | camera sphere cast (Havok, layer "CameraGame") | partial | our BVH sweep; Havok's object filter `0x00DBEA90` approximated by skipping `musen` walls |
| `0x00DAF390`, `0x00DA2980` | `CameraFactorEnemy_readLockOn` (0x68-byte record) + group fallback | translated | `LockOnParams` (26 fields: `ValueFlag`, `ControlFlag`, `BoundRateY`, escape overlap, battle offsets, height, distances, AngX, turn-in, direction window, upper / lower look, prediction, pull-back); `ValueFlag` bit `31 − k` takes group k from the entry, else the default record (`LockOnTable::for_object`) |
| `0x00DCC900`, `0x00DCA7C0` | wall steering while running | translated | `camera_steer.rs`; `docs/re/camera_raiden.md` §3 (yaw steer 20 frames ahead, view slide 10 % toward the wall tangent) |
| `0x00DBE570`, `0x00DA5CD0` | camera override slots | translated | `follow_cam::apply_overrides`: 3 slots × 0x40 (pitch goal / rate, a point the yaw turns halfway to, distance goal / rate), step limits `0x018BC3FC` (30°, 30°, 2°); not driven: their writers were not located |
| `0x00DB8AD0`, `0x00DA0060`, `0x00DA6B30`, `0x00DA8810` | state blend | translated | `crate::camera_blend::StateBlend` (start = last final view, lerp to the state's view; linear: the port's `+0x8C8` stays 0), driven by Raiden's `CamRequest` (Zandatsu states / exit, event `0x24` end) |
| `0x00DB3E80`, `0x00DB3ED0`, `0x00DB3F20`, `0x00DC4FC0` | direct view slot `+0x580` entry blend | translated | `crate::camera_blend::DirectBlend` (not a shake); the slot's writer not found, so never entered (`docs/re/camera_raiden.md` §2) |
| `0x00DBE1B0` | hand-held sway | translated | `follow_cam::Sway`: new goals every 18 frames (rand × `+0x30`, 0.25° under `0x00DB5740`), angles × 0.95 + goal × 0.05, the target turned about the eye; not driven (its switch is set by no state the port runs) |
| `0x00DD1CF0`, `0x00DC6F70`, `0x00DB2B80`, `0x00DC6ED0`, `0x00DBC080`, `0x00DBC340`, `0x00DD0900`, `0x00DD0AC0`, `0x00DCC340`, `0x00DCC620` | `Camera::StateLockOn` (vtable `0x016C3F34`) update | translated (`lockon_cam.rs`; with `0x00DC3EA0`, `0x00DC4030`, `0x00DC3B10`, `0x00DBBE30`, `0x00DBBD10`, `0x00DC3A00`, `0x00DBF6E0`, `0x00DC0240`, `0x00DCBF70`, `0x00DBBF50`, `0x00DB72F0`, `0x00DA73A0`, `0x00DC04C0`, `0x00DC0730`, `0x00DC05D0`, `0x00DB75F0`, `0x00DB71A0`, `0x00DB6E20`, `0x00DB6FD0`, `0x00DB6590`, `0x00DC3840`, `0x00DC41E0`, `0x00DC4260`, `0x00DB28B0`); `0x00DBFFB0` inferred, `0x008E2740` pull-back not driven | structure traced: target / player velocity smoothing 0.8 / 0.2 (`0x00DB2B80`), prediction by `MovePredictiveRate` (`0x00DBC080`), the yaw toward the line + `IntoTurnY` (`0x00DC3EA0`, `0x00DD0AC0`), pitch from the upper / lower look screen bounds (`0x00DC4030`), distance `DistMin` + pull-back (`0x00DC3B10`), height (`0x00DBBE30`, −1.2..0 by the height difference), obstacle sphere casts at ±10° / ±30° (`0x00DCC340` / `0x00DCC620`, 15 m / 30 m), the 0.08-eased view blend (`0x00DC6F70`); its screen-space helpers (`0x00DBF6E0` 1.9 KB, `0x00DC0240`, `0x00DBFFB0`, `0x00DBFE60`, `0x00DC0730`, `0x00DC05D0`) not translated: the inferred overlay is kept. Part 3 read the frame (`0x00DD1CF0`: the `+0x6E4` clock up to `+0x6E0`, the player / target smoothing, the line, the obstacle casts flipping `+4` into the avoiding state `+0x2F0` for 15 frames (`+0x6F0` / `+0x6F4`), then the view blend `0x00DC6F70` with its `0x00DB51C0` ease × `DAT_0163CF84`; `0x00DB2B80` velocities = old × 0.8 + step × 0.2) but did not translate it |

### Raiden — 25 / 42 translated, 15 partial, 2 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00C104B0` | `Pl0000` action dispatcher (input handlers) | partial | the attack / parry handlers below; others in `controller.rs` as before |
| `0x00C05000` (+ table `0x00C054D4`) | action behaviour jump table | partial | mapped for 0x4F..0x53, 0x61, 0x69..0x6E, 0x74 / 0x75, 0xB7..0xBC, 0xC5..0xDA |
| `0x00C070A0` | attack chooser | partial | Sam's duel (`DAT_01BEA090` & 0x10) first: a light or strong press → `0x7B` (ported); light → `0x00C059E0`, strong → `0x51`; the skill attacks: forward double tap + X `0x69` / + Y `0x6E`, reverse tap + X `0x74` / + Y `0x75`, stick rotation + Y `0x77`, each gated by its skill bit (`cPlayerManager +0xAC`: 1 / 4 / 2 / 8 / 0x20; none owned on a new save); sub-weapon types 1..5 (`vtable +0x68`) not |
| `0x00C059E0` | light attack | translated | node graph; the hold `0x53` after 25 held frames with skill 0x10; the directional `0x61` when the target is ≥ 50° off the facing (angle² ≥ 0.7615) and the stick points to a side / behind |
| `0x00B84E50` | stick command detector | translated | `combo::StickCommands`: octant timers (22 f, > 5 live = rotation `+0x25E8`), fresh push past 800, double tap within 20 / 10 frames: forward (< 45°) `+0x25F8`, reverse (> 135°) `+0x25F4`, 10 frames each |
| `0x00B9A3D0` | `0x61` directional attack | partial | `combo::DIRECTIONAL` units by side × alternation, the target kept at the side's offset (π / ±π/2), turn 1 / 15° at the start, 0.3 / 10° in the bit-5 window; its state-2 follow-up and the pull toward bone `0xF00` not |
| `0x00B9CAB0`, `0x00B9CC50`, `0x00B9BB40`, `0x00B98CE0`, `0x00B9B1D0` | skill attacks `0x74` / `0x75` / `0x6E` / `0x53` / `0x69` | partial | first units `0x29F` / `0x2B2` / `0x17F` / `0x28D` / `0x268` (`Chain::Skill`); their later states not |
| `0x00B7E9B0` | `Pl0000_pickRandomComboNode` | translated | `combo::pick_next` |
| `0x018A8010`, `0x018A809C` | combo node table / roots | translated | `combo::NODES` / `ROOTS` |
| `0x00DDE2D0` | the game's LCG | translated | `combo::Lcg` |
| `0x00B97C70` | `0x4F` light node | translated | blend 1/6 s, homing in the bit-5 window |
| `0x00B97F00` | `0x50` link | translated | then `0x4F` with blend 4 f |
| `0x00B98190` | `0x51` strong tree | translated | `combo::strong_next` / `strong_map` |
| `0x00C08CA0` | strong transitions | translated | `combo::strong_step` |
| `0x00B986A0`, `0x00C09080` | `0x52` rush + its input | partial | phases and timers; the loop's speed-up per press not |
| `0x00B9B1D0` | `0x6B` / `0x6C` specials | partial | unit only. The hold extension (not ported): for `0x6C` / `0x69` with X held (`+0x924` frames, `+0xE20`), for `0x6A` with Y; when the last hit's result word `+0x27D0` (written by Raiden's hit callback `0x00BDA310` from the victim's reply) has `0x801` and not `0x400`, `+0x27D8` = 0, the 3-frame timer `+0x920` run out, `Flag0` bit 11 and more than 10 frames held → step 6, `0x27B` / `0x27A`; step 7 ends at the unit's end with action 4. Needs the enemies' result words (`Em0010_onHit` etc.) first |
| `0x00C088E0`, `0x00C08B10`, `0x00C0FFA0` | light / link / strong handlers | partial | combo windows (bits 1 / 25), move cancel at stick 300 / run 900 |
| `0x00B8CD60` | `Pl0000_tryParry` | translated | buffer + target within 60° |
| `0x00A9A4C0` | `Pl0000_updatePadInput` | partial | press buffers, parry buffer (stick 1–14 f), the stick commands; other buffers not |
| `0x00B96BD0` | parry stance `0xB7` | translated | snap, bit-11 window |
| `0x00B96FA0` | parried `0xB8..0xBC` | translated | units `0x3E0` / `0x3DA` / `0x3DB` / `0x3DC`, bit-11 slow |
| `0x00BE9590` | `Pl0000_enemyHitCheck` | partial | `controller/parry_check.rs` (batch 16 raiden 3): first step of `0x00C04430` (before the invincibility `0x00A8EF10` / flag 6); see "Batch 16 (raiden 3)" |
| `0x00C04430` | Raiden's damage handler | translated | `player::damage`: hit level → reaction (`<4` 0, 4–5 1, 6–7 2, 8–10 4, > 10 none), 10 light hits → 1, 6 flinches → 2, the weights 1/2/2/3/3 over a 300-frame window → stagger `0xD0` at 8, air hits (5th or level ≥ 2 → `0xD5`), `Flag0` bit 8 = no reaction, low life (< 30 %) and death hit stops 45 f at 0.1, death `0xDA`; the hit's flag words from the enemies' records (`enemy::hits`: `+0x90` bit 25 the knock-back, bit 24 in the air → `0xD3`); the knock-flying reactions `0xD1`..`0xD4` driven (the `+0x890` velocity through `Pl0000`'s integrator `0x00B7ADE0` (`vtable +0x31C`; `vtable +0x33C` = `0x00B7AD90` true outside `0xE8` / `0xE9`; the reactions call `vtable +0x314` = `0x00AC0C90` every frame: `+0x884` = 0, proxy gravity on): rise −`+0x8A8` a frame, the apex hang `+0x3BBC` / `+0x3BC4` (15, 22 after a launch) / `+0x3BC8` at 0.05 of the fall, damped fall; `player/knock_air.rs`); guard and the special kinds `0xE2` / `0xD9` not |
| `0x00BF33A0`, `0x00BF35C0`, `0x00BF39D0`, `0x00BF3C30`, `0x00BC1790`, `0x00BC1880`, `0x00BF3E10`, `0x00BF46D0`, `0x00BF4950`, `0x00BF4B50` | reaction behaviours `0xC5`, `0xC6`, `0xC9`/`0xCA`, `0xCB`, get-ups `0xCD` / `0xCE`, stagger `0xD0`, air down `0xD5` / `0xD6`, death `0xDA` | partial | units by side (`damage::side_unit`), knock-back pairs, get-ups by blade state, stagger hold 300 f; the air overlay `0x451`, the knock-back velocity of `0xD5`, `0xD6`'s end (*inferred*: its loop's first cycle) not |
| `0x00BF4070`, `0x00BF4280`, `0x00BF4480`, `0x00BF4570` (stubs `0x00C052BB`..`0x00C052CA`) | knock-flying `0xD1` / fall `0xD2` / down `0xD3` / landing `0xD4` | partial | the handler's rules (level 7 → `0xD1`, 8 / 9 → `0xD4`, `+0x90` bit 24 in the air → `0xD3`; `DamageWork::react_level`) and the behaviours' data (`damage::KNOCK_FLY*`: units `0x448` / `0x449` / `0x44B` / `0x44C`, launch 0.432 (0.54) m a frame, push × 0.2 / 0.15, fall −0.3 then −0.05 a frame, 15 frames then `0xCD`); not driven: the levels come from the hit flag words our attacks do not set |
| `0x00B36ED0`, `0x00B63500`, `0x00AEBA00`, `0x0041EE70`, `0x004105D0`, `0x00A9F960` (part) | enemy attack builders (vtable +0x130) of soldier / Gekko / RAY / Sam, the record's defaults, the attack collision that calls them | translated (level + flag words) | `enemy::hits::hit_spec`; the record types (`+0`) and `+0x84` not kept |
| `0x00D75D00` | battle parameter column names | translated | `AtkPower`, `AtkHavokMulScalar`, `AtkHavokPow`, `HitStopTime`, `Int0..5`, `Float0..3`, `No`, `EASY` / `HARD` / `VERYHARD` / `GOD` (the 4th int is `HitStopTime`, not a hit level) |
| `0x00B7AB80` | hit stop (`+0x343C`) | translated | `Slow::hit_stop` |
| `0x00ABB5E8` | `Flag0` bit 14 / 15 / 16 hit stops | translated | 0.01 / 0.05 / 0.1 |
| `0x00BC27A0` | `Pl0000_updateSlow` | partial | hit-stop group scale added; groups as before |
| `0x00B8AE90`, `0x00B8AD30` | `Pl0000_jumpVelocity` | translated | |
| `0x00BAB8B0`, `0x00BAB960`, `0x00BDEE30`, `0x00BABA60`, `0x00BABBC0` | `JumpStatePl0010` | documented | no R-00 input starts it from the free run (`0x00C07A90` requests action 5); the port's code was removed (2026-10-12), see "The action jump" in `docs/player.md` |
| `0x00B95720` | `Pl0010::GroundTest` | translated | a sphere of the proxy radius cast 0.5 m below the feet: `physics::ground_distance` |
| `0x008E9360`, `0x008EB310` | character proxy update / prediction | partial | velocity y += g·dt² per frame (`+0xF4` signed gravity), x / z cleared every update; the Havok solver itself not |
| `0x00BDE9A0` | `FreeFallStatePl0010_execute` | translated | jump velocity (zero without stick) or the free-run decline, turn 0.075 / 15° |
| `0x00BB0C10`, `0x00BE08F0`, `0x00BCC570`, `0x00BB0CE0` | `QuickTurnStatePl0010` | translated | `Act::QuickTurn`: `0x48` / `0x49` by the foot phase, at its end dash or idle |
| `0x00BDD4E0` (flick test) | the ninja run's QuickTurn request | translated | stick drop ≥ 0.15 latches, a push ≥ 0.7 at dot ≤ −0.5 within 5 frames |
| `0x00BDD4E0` (layers) | the ninja run's slashes | translated | X → `0x29A` / `0x29B` on layer 4 (+ `0x146` / `0x4D`), not in the start `0x36` / `0x37` |
| `0x00AD3E80` | bullet kind 0 (RAY's lasers' damage) | translated | straight at its velocity for `+0x2FC` frames, "Bullet" sweep |
| `0x00AE5AD0`, `0x00AD8440` | bullet kinds 6 / 7 (RAY's shoulder missiles) | partial | stick where they hit, fuse 360, effects 2 / 4, blast; the stuck model's motion `0001` and the stuck-missile contact rule not |
| `0x00D5E1A0`, `0x00D5E5E0`, `0x009CB6E0` | phase start / sub-phase switch / sound boot | partial | `bgm_pstart_p…_sub` / `bgm_psub_p…_sub`; `bgm_init` only at boot |
| `0x00C0EB60` | idle handler | partial | walk above 300, run above 900 |
| `0x00BABD30`, `0x00BDF1A0`, `0x00BCAA10` | `LandingStatePl0010` enter / execute / update | partial | units `0x67` / `0x64` / `0x65` / `0x6E` by stick + button, ninja air units, the −1.5 m drop (`+0x41E8`), `cancelToLanding`; EST 15 / 7 / 8 / 9; run / idle transitions; the wall-ahead `0x6F` and the parkour units not |
| `0x00BAA6C0`, `0x00BAA8A0`, `0x00BAA9A0` | `FreeFallStatePl0010` enter / update / ground check | translated | `0x75` / `0x73` by stick + button (blend 7), `cancelToFreeFall` (map field parsed) waits for the motion; `0x74` after `0xC6` (a parkour unit) not |
| `0x00BC4200`, `0x00B7D1B0`, `0x00B7D560` | ninja-run deflect: hit filter + deflect machine + reset | partial | `ninja_deflect`: `+0x2BFC` 30, blade drawn; block pose `0x49F` layer 1 + hips `0x4A5` layer 2 for 30 frames (renewed), then the sheathe (`+0x2C00`); event `0x2B` in `+0x3730` and its stop (fade 10) ported (`ar_mode`), the 3-frame window `+0x2BD0` (`free_run_deflect_open`, read by the rounds); the record-type filter, `vtable +0x198`, rumble and the `0x4A5` / `0x4A6` per-frame swap not |
| `0x00BB8DD0`, `0x00B827D0`, `0x00BB1EB0`, `0x00BB1F30`, `0x00BCCAD0`, `0x00BB1FB0`, `0x00A8EC30` | free-run turn request + `TurnStatePl0010` | translated | ≥ 45° (`DAT_0163DB48`) between the facing and the stick → a one-frame snap, then the run (`Controller::idle_turned`) |
| `0x00B95B30`, `0x00D89720` | the free-run analyzer's query and entry (`FreeRunActivity` at `Pl0000 +0x4250`, records at `+0x4268`) | partial | `player/freerun.rs`; every frame (exe: in free-run mode); the ledge edge `0x00D87F90` / `0x00D87BA0`, the drop `0x00D87200`, the cliffs `0x00D883A0`, sliding `0x00D85E10` and the dive roll `0x00D85B80` (on the bodies' `hkAttr` `FlagValue`) ported; the avoid probes `0x00D85790` / `0x00D859E0` and the forced long cliff `0x00D87970` ported |
| `0x00D85250` | wall ahead (record 12: `+0x544` / `+0x548` distance / `+0x54C` height / `+0x554` thickness) | partial | thickness measured as the same body's exit distance (`0x00A8A0A0` casts out of a convex shape and back) |
| `0x00D89130`, `0x00D87330` | obstacles: a ray at `kMinHeightOfLowObstacle`, the foot of the face, records 5 low / 6 middle (`kMin/MaxDistance` + 0.5) / 8 middle cat leap / 9 high, record 10 from the wall's height when the high one is too tall (< `kMaxHeightOfMostHighOBstacle` → high, ≤ 6 m → anyway-high) | translated / partial | `0x00D87330` codes 1..5, top rounded by `0x00DDB510(x, −2)`, far-side hop test; the collidable flag `+0x28` and `+0xE10` limit not read |
| `0x00B8B610`, `0x00BB8AE0` | the parkour kind (stick past `kLowerLimitOfWalk` + ninja-run button) and its state request | partial | the ported records' priority (dive roll `0x11` → 0xC and sliding `0x10` → 0x26 first, seen-but-far holds the rest); kinds 3, 7, 0xC request states the port lacks (their records are not analysed either) |
| `0x00BAC520`, `0x00BDF470`, `0x00BCADE0`, `0x00BAC670` | LowOverJump 0x15 enter / execute / end / exit | translated (execute partial) | `0xA6` with the root lift × height / `kBaseHeightOfLowObstacle`, collision off until frame 10, parkour turn constants, end → FreeFall / dash / idle; the foot effects (`0x00BD3730`..) not |
| `0x00BAC920`, `0x00BDF6E0`, `0x00BCB0F0`, `0x00BACA50`, `0x00BACB00` | MiddleOverJump 0x17 | translated (execute partial) | `0xA8` → `0xAA` (lift × height / `kBaseHeightOfMiddleObstacle`) → `0xAB`, or `0xAC` (far side high and thicker than 2 m), `0xB0` running on (stick, or a parkour ahead in `0xAB`'s first 5 frames); end → FreeFall / Landing; the wall request `0x00BD3620` every frame (`Act::WallGrab` / `Act::WallPop`) |
| `0x00BB90C0`, `0x00BB8D00` | parkour end (FreeFall / Landing), request dash or idle | translated | |
| `0x00BABD30`, `0x00BCAA10` | Landing enter / [14] | partial | the parkour units' landings, the hard landing → `0x6F` with a wall within 3.5 m, `0x6D`, per-unit dust; [14]'s parkour / dash / idle requests; the ledge edge, the previous-state cases and the context flag not |
| `0x00B95720` (`+0x41C0` / `+0x41E8`) | `GroundTest`'s last hit and signed drop | translated | `Controller::last_ground` / `ground_drop` |
| `0x00BBF670`, `0x00BBF3B0`, `0x00B7ADE0`, `0x00B86EA0`, `0x00BC03D0`, `0x00BC02D0`, `0x00BC0630`, `0x00C0F180` | action jump 4 + input, the velocity integrator, the landing test, fall `0xB` + input, landing `0xC` + input | partial (ported) | see `docs/player.md` "The action jump": velocity rise 0.03 + 0.03 / held frame (4..7 frames), gravity `+0x8A8` 0.01, decay 0.999 / 0.99; landing units by `+0x2C60`; action 5 (the ninja-run jump, same handlers: take-off `0xCF`, air `0x7D`, goal 0.24, fall `0xD` `0x7E`, landing `0xE`) is ported; `0x00C07A90` takes the jump press before the attacks |
| `0x00BBEF10`, `0x00C0ED60` | walk action 2 + input | translated | start `0x1C` / `0x1D` by `+0xB74` (blend 10), loop when < 2 frames left (blend 2), stops `0x20` / `0x21` / `0x22` / `0x23` by blade and foot (blend 10); goes on past 250, run past 900, else stop; the input's QTE / wire (`0x00B7C5B0`), lock-on step `0xB`, flags `0x21` / 7 / `0x1B`, the comm-walk turn (flag `0x10`) not |
| `0x00BD9660`, `0x00C0EEF0` | run action 3 + input | partial | start `0x11` / `0x12` (blend 10), loop (blend 2), stops `0x17`..`0x1A` (blend 5); goes on past 850, stops below, restarts past 900 while stopping; `+0x9A4`, `0x00B895D0`, the ground-type effects at the end not |
| `0x00B89E20`, `0x00B7E090`, `0x00B89F80`, `0x00B8A140`, `0x00B7A500` | Blade Mode in / out from the actions | partial | LT held (15 frames while a QTE area is up: RAY's part QTEs) → action `0x45` + state `0x44` (Zangeki); called from the idle / walk / run / jump / fall / landing inputs, so Blade Mode also starts in the air |
| `0x00B8A4C0`, `0x00B8A510` | free-run mode allowed / enter | partial | action `0x47`, states Global `0xF` + Body 8 (the port enters `Act::NinjaRun` directly) |
| `0x00BB8000` (air part), `0x00BB6C40`, `0x00BB6D20`, `0x00BB6DA0`, `0x00BBB430`, `0x00BBB500`, `0x00BBB3A0`, `0x00BBB570`, `0x00BBC850`, `0x00BD6370` (air unit), `0x00BD6CA0` (air test) | aerial Blade Mode | partial | `Blade::air` (`+0x188`, set when Ready enters off the ground, vertical velocity 0), the integrator at Raiden's rate, the landing test each frame, `ZangekiLanding` (0x3F: `0x13F`, velocity 0, the stance at its end, priority 0x19) requested at 100 from Ready / Idle / Hold / the slashes when no cut runs; the air stance `0x13E`; no `ZangekiMove` in the air. the air hold poses `0x528` / `0x119` (`0x00BD6860`); `+0x3EC` = 0xB = the action Blade Mode resumes (`0x00B8A040`: the fall `0xB`, velocity cleared). Not: the cut-flag words (*inferred*: a slash whose cut is made) |
| `0x00B79E20` | `Pl0000_initButtonMasks` | translated | (earlier) |
| `0x008EBEC0` | `CharacterControl_createCapsule` | translated | 1.8 / 0.35 (earlier) |
| `0x00BC9930` | `Pl0010Constant_read` | translated | offsets `+0x14C..` (kMaxVelocityOfJump `+0x15C`) |
| `0x00B827D0`, `0x00BB1EB0`, `0x00BCCAD0` | `TurnStatePl0010` | not started | a one-frame snap to the context's yaw, then parkour or dash / idle; its requester not found |
| `hkpCharacterProxy` setup | slope / step / snap | not started | |
| `0x00BAB440`, `0x00BCA750`, `0x00BAB570`, `0x00BAB7C0` | `IdleStatePl0010` enter / execute / update / exit | partial (update, exit translated) | no sheathe timer (the exe has none: the inferred 4 s `SHEATHE_DELAY` and `Act::Sheathe` are gone); a ninja run's sheathe goes on in Idle and sets `+0xB74` when `0x482` / `0x483` has played; after a ninja stop unit 5 `0200` (`FUN_00AA9280(5)`), in the prologue once the sheathe has played; the exit ends a sheathe in progress |
| `0x00BA9BF0` | the ninja run's sheathe | partial | `Controller::start_dash_sheathe`: `0x482` on layer 3, prologue `0x483` (blend 5 f) + `0x4D` on layer 5 + the sheath on the left hand `0x701` (`FUN_00A9E120(3, 0x701, 0)` → `0x00A9CBA0` sets connection 3's parent bone); `0x146` on layer 2; `0x487` (layer 4, outside the prologue) not played |
| `0x00BAA250`, `0x00B90D00`, `0x00BAA0F0` | `DashStatePl0010` exit / init / update | translated / partial / partial | exit: layers 5..2 off, sheath to `0x711`, into Idle drawn the sheathe, else a sheathe in progress ends at once; init: `+0x90` = −1 |
| `0x00BAB440`, `0x00BCA750`, `0x00D82410` | `IdleStatePl0010` enter / execute, state switch | partial | a new node's `+0x2C` = the old node's id (`+4`, written by `0x00D82410` as it builds the next state), so Idle's `+0x2C` == 0x44 means it came from `ZangekiState` (Blade Mode): unit 6, `+0x30` = 1; execute then calls `0x00AA9280(7)` each frame once the state time `+0x8` (frames, added by `0x00D82260`) is past 1 |
| `0x00B895D0` | upright | partial | `0x00B893E0((0,1,0), 1)`, then the frame `+0xB0` copied to `DAT_01BEA560`, its inverse to `DAT_01BEA5A0`, `DAT_01BEA6C0` = 0; called by `0xD4`'s enter (`0x00BF4570`); `0xD1` (`0x00BF4070`) inlines the same |
| `0x00B7ADE0` (damping), `0x00FDC1F0` | air integrator's damping | partial | `0x00FDC1F0` is the CRT x87 `pow` (ST1^ST0); the vertical speed is multiplied by 0.999^rate (`DAT_0163E0C0`), 0.99^rate during the apex hang (`DAT_01641008`), 0.5^rate (`DAT_01646BC0`) on a rise that crosses 0 after a frame with `+0x3808` set (then set to 0 anyway). `+0x3BC0` (launch): `0x00C04430` sets it for `+0x90` bit 21, clears it for bit 23 (both: level 7) |
| `0x00BDD4E0` (sheathe timer) | the run's post-slash sheathe | translated | `+0x90` = 2.0 s (`DAT_0163B740`) when a slash ends without a press, counted down by the frame time, then `0x00BA9BF0`; `+0x1078` = 5 freezes it and `+0x2C00` sheathes at once (deflect, not in the port) |
| `0x00BA9A40` | slash hip layer | translated | `play_dash_hips`: `0x4F` during the gear-up, `0x4D` / `0x4E` by gear, base frame + 1 |
| `0x00BA9990` | sheathe veto | translated | phases `0x740` / `0x750` in mode 5 only: never in R-00 |
| `0x00B94810`, `0x00B7D840`, `0x00B95ED0`, `0x00B88590` | other `+0xB74` writers | not started | phase start (`0x00D5E1A0`, phase field `+0x1AC`), message handler (`+0x108`: 1 draw, 2 sheathe), codec walk `0x21` (`DAT_01BEA090` bit 30), weapon setup (sheathed) |

### Zandatsu and the Blade Mode cut — 2 / 7 translated, 4 partial, 1 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00BE6620` | Zandatsu request | partial | targets within 10 m (distance² ≤ 100), the B prompt while in reach (`+0xBB8` = 2, hint kind 2), short (state `0x33`) when grounded with the spine ≤ 1.8 m up, else the jump (`0x32`); used by the chain window (`controller/datsu_chain.rs`: B in the window, prompt without it); the Zangeki sub-states that force the jump and the `datsuTransitionCheck` rays not |
| `0x00BCD870`, `0x00BB2F50`, `0x00BF0530` | `ZangekiDatsuShortStatePl0010` | partial | the `Datsu_Blend` node: children `0x509` / `0x508` / `0x507` at 0 / 1 / 2, parameter 0 below 0.6 m, h × 1.25 up to 1.6 m, else 2 (played as the 1-D node around `0x508`, `MotionPlayer::lean` at (p − 1) × 60); above 1.6 three in five the `0x525` grab; crush at `Flag0` bit 11; the gut's own motions `0x537` / `0x539`, camera calls (`0x00DA8810` / `0x00DB3E80` 20 or 40, 80; `crate::camera_blend`), crush slow (stop, (180, 1, 1) held), grab at frame 36 (`+0x33C`, `0x00AE4660`), bit-22 gut effect, chain window and count `+0x370` (`controller/datsu_chain.rs`) ported; the frame window `+0x3C..+0x40` that walks Raiden so locator `0xF00` meets the gut, the ground probe `zangekiDatsuJumpSafeCheck` and the QTE safety casts not |
| `0x00BCD390`, `0x00BEF020`, `0x00BEF4C0` | `ZangekiDatsuJumpStatePl0010` | partial | `0x521` → `0x522` → `0x523`, placement on the gut (offset, locator `0xF00` to frame 52), landing ray, crush at `8582` `Flag0` bit 11 (`controller/datsu_jump.rs`); camera calls, gut bit-22 effect, chain window (`controller/datsu_chain.rs`), the enter's "DatsuJump::SafeCheck" (gut out of walls, the port's copy only), the landing fallback `+0xB4` = height at the init; the gut-floor ray into `+0xC0`, water / QTE checks not |
| `0x00BD43F0` (+ `0x00B83EE0`, `0x00B83FB0`) | the cut's plane (effect request kind 5) | translated | `blade::plane_frame` / `cut_command`: the screen line pushed 100× out and clipped to a 10000 circle, its angle `acos` against +x (negative when it runs up), origin Raiden's root + 1.35 m along his up axis (shifted by the line's middle / 900 when it passes within 200 of the centre), rotation roll (angle + π) · pitch `+0x374` · Raiden's; the plane = the frame's XZ plane; sent as the plane effect scaled 2.0 (`0x00DFFB90`). It is the plane *effect*: the cutter that slices (the sword's sweep) was not located, the port cuts with this plane and the *inferred* reach |
| `0x00BD5700` | the cut's line effects `0x5F` / `0x60` | not R-00 (only with context `+0x520`, set by `0x00BDA7A0` alone, whose caller `0x00BE8F00` is unreferenced) | same line angle; origin 1.35 × `0x00A926E0` + 3 × `0x00A925A0`, rotated π about Y and by the camera angles `0x01BEA3B0..B8`; not spawned |
| `0x00B8BB40` | aim pitch setter | translated | `+0x374` clamped to ±84° (`0x016A22B0`): `blade::PITCH_LIMIT` |
| `0x00BD5F40` | Blade Mode aim stick → `+0x378` / `+0x374` | translated | stick × sensitivity (`0x00DA7500` / `0x00DA7570`) × `0x0164970C`, limits from the caller (degrees); the port's pitch stays 0 |

### Enemy caution manager, group messages, guns, bullets — 17 / 33 translated, 13 partial, 3 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00A89560` | `cEnemyCautionStateManager` update | partial | `CautionManager::update` + the sight sharing hook and the search stack's tick; the sight bit is kept at level 4 too (the soldier's `+0x18F0`); the noise test not |
| `0x00A82B40` | table install | translated | `CautionRow::install` (yaw limits squared) |
| `DAT_018A7C18` (`DAT_018A7B88` alt) | caution table | translated | `DEFAULT_TABLE` |
| `0x00A88B50`, `0x00A85340` | set level | translated | `set_level` |
| `0x00A87FF0` | level up | translated | `up` |
| `0x00A88080` | battle | translated | `battle` |
| `0x00A87EA0` (+ `0x00A873E0`..`0x00A877B0`) | level change and callbacks | partial | enter 2 / 3 / 4; exits (`vtable +0x2A4` / `+0x2A8`) not |
| `0x00A87430`, `0x00A87550` | level 2 / 4 entries with the send flag | translated | the group message 1 / 2 (`TickOut::group_msg`) |
| `0x00A85670`, `0x00A85780`, `0x00C5E350` | group messages | partial | addressed to the corps (`+0xB9C`), the point = the target's last position; fields traced in batch 16: delay 0.5 s, duration 0 / 180 s, see "Batch 16 (enemies)" |
| `0x00B403F0` | enemy message handler | partial | 1 → `0x00A883F0(2)` notice at the point, 2 → battle (`Brain::group_message`); 4, 9, 10, 0xF, 0x15..0x21 not |
| `0x00A883F0`, `0x00A88180` | message → level | translated | level 2 only from below, no message passed on |
| `0x00A85AA0` | target height 2.1 m | translated | |
| `0x00A853D0` | line of sight | partial | a ray to the body's middle |
| `0x00B48ED0` | `Em0010_onNotice` | partial | action 4 |
| `0x00B490E0`, `0x00B491F0` | drop-back callbacks (`0x20` / `7`, `0x21`) | not started | `0xB000A` when `+0x1744` = 1, else look (`7`) at the last point or `0x20` / `0x21`, `0xC0007` |
| `0x00A88620`, `0x00A87BA0`, `0x00A82D70`, `0x00A87B00` | the search-point stack and its timer | translated | `caution::SearchStack`: push (level, frames) sets the timer (negative = forever), the timer runs down by the time scale and pops at 0; the search's end `0x00B40AF0` pushes (4, 600) + (2, 600) or (3, 600) + (2, 600). Not fed (the search action is not ported); the reader of the entries' level (the drop back itself) not located |
| `0x00B3FF10`, `0x00B40AF0` | search run / search end | partial | the run to the point (pops on arrival within 0.5 m, 2.5 m for kind 3, or facing it within 90° under 1 m), the end's look units `0x44B` / `0x44C` (`0x4` / `0x24E` for type 1) |
| `0x00C46EF0` | noise test | translated | counts the noise sources (manager `+0x40` list, entries 0x44: position `+0x10`, velocity `+0x20`, radius `+0x30`) whose sweep (pos → pos + vel) meets a 10 m sphere round the enemy (`0x00D92360`); any → level up. The sources' writers not traced |
| `0x00A88C40` | sight sharing | partial | `CautionManager::sees` + `Soldier::perceive`: owner `SetFlag` 0x8000; a corps member's body (feet to 1.7 m) in either cone with line of sight → battle; one sharing a frame (`DAT_01D64270`). *Inferred*: the member's flag `+0xDD8` 0x200000 taken as "in battle"; `0x00B2ED90` and the second global not traced |
| `0x00CA1790`, `0x00B2EC00`, `0x00B2ED32` | `SetInfo` `ReflexView*` / `ScoutView*` and their install | translated | read by `0x00CA1790`; `0x00B2ED32` copies `DAT_018A7C18` to `+0xD80`, `0x00B2EC00` writes the views (degrees → radians) over levels 1 and 2 when the view's distance is above 0, reinstalls (`0x00A82B40`) and keeps the level: `CautionManager::new` |
| `0x00B295A0`, `0x00B297B0` | the gun aim `+0x1590` (rifle / RPG) | translated | `Soldier::update_aim`: pitch from bone 5 to the target × 4/π (`DAT_0163EB00`), clamped ±1, eased 0.1 a frame; *inferred*: bone 5 at its bind height, the target point Raiden + 1.2 m (`+0x1ABC` / `+0x1AC0` not traced) |
| `0x00B2AB60`, `0x00B2AC70`, `0x00B2AFC0` | "ASS WAIT", "ASS WALK", "RPG WAIT" blend nodes | translated | `Soldier::play_aim`: children at −1 / 0 / +1 (`FUN_00A9F600`'s 4th argument): `2405` / `2402` / `2404`, `2435` / the walk / `2434`, `6005` / `6002` / `6004`, the parameter = the aim (`FUN_00A947E0`), as `motion::Lean`; shots fly along the gun's bone-0 +Z (headless: 1–5° off Raiden's chest, the lag of the turn) |
| `0x00B46D20` | `Em0010_rifleBurst` | partial | first shot after param `0x8E` + rand `0x8F`, 6 frames apart (8 once the target's `vtable +0x1FC` holds), ammo param `0x9B` / `0x9C`, then `0x2000E` with 60–180 (+120) frames; each shot is the partial motion `0x325` |
| `0x00C76690`, `0x00C769E0` | `EffectBullet.bxm` / `SeBullet.bxm` readers | translated | (data, `gun.rs`) |
| `0x004105D0`, `0x00410710`, `0x0041CF30`, `0x00416E30`, `0x0043FE30` | bullet description: defaults, start / target / rotation / speed / range (flag bit 1 = along the rotation, bit 0 = at the target) | translated | `gun.rs` header: word 5 damage, `0x44` BulletId, `0x45` behaviour kind, `0x58` speed (m a frame), `0x59` range, `0x5A` / `0x5B` gravity / drag, `0x64` / `0x65` spread angles; defaults speed 1, range 100, drag 1 |
| `0x00AD3BE0`, `0x00AD00B0` | bullet object creation / init (`"bullet"` by object id) | partial | velocity from the flag, the two spread rotations (`gun::spread`), lifetime = range / speed; the bone target `+0xBD4`, the effect / sound set-up not |
| `0x00AE2BC0`, `0x00AE0640`, `0x00AE0EA0`, `0x00AD2750` | the bullet pool (250 slots × 0x470): create, update | partial | `Projectile::step` (rifle): move by vel × dt, vel.y += gravity, vel × drag^dt, range counts down; the hit sweep from the last position (`"balkan"`, type 5) — its size not traced (*inferred* 0.05 m) |
| `0x00B38210` (from `0x00B51460` on `+0x12D8`) | the rifle round | translated | gun bone 0 + (0, 0.01, 0.39), speed 0.8, range 100, drag 0.998, BulletId 25, damage 3, spread ±1.5° (±3.5° off screen); DEVIATION: along the gun bone that the aim node points (`enemy-aim`) |
| `0x00B2E440` | soldier on screen (`+0x18E8`) | translated | `enemy::on_screen` (root projected inside the screen, depth > 1) |
| `0x00B38500` | `Em0010_fireRocket` | partial | launcher bone 0 + (0, 0.01, 0.39), speed 1.2, range 300, BulletId 84, kind `0xF`, object `0x31002`, damage param `0x7D`, spread ±1° (±1.5° / ±3.5° off screen), homing point the target's bone 0 (+ (0, 0.8, 0), *inferred* for our hips point); the same aim DEVIATION |
| `0x00AE8970` | `BehaviorBulletBase` update (vtable `+0x300` slot of `0x0169FE04`) | partial | the kind switch: 0 / 8 / 0x3E / 1 / 0xD / 0x25 / 0x26 / 0x28 / 2 / 3 inline, 4 / 0x27 `0x00AD97E0`, 5 `0x00ADA800`, 6 / 7 `0x00AE5AD0`, 9 `0x00AD8570`, 0xA / 0xB `0x00ADAA00`, 0xC `0x00AD1980`, 0xE / 0xF `0x00AD7100`, 0x10 `0x00AD7B40`, 0x11 / 0x29 `0x00AE4E70`, 0x12 / 0x13 `0x00AD8150`, 0x14..0x16 `0x00AE2DF0`, 0x17 `0x00AE32E0`, 0x18 inline, 0x1A..0x20; only 0xA / 0xB / 0xF translated |
| `0x00AD7100`, `0x00ACC460`, `0x00DE2BC0`, `0x00ACB320` | rocket behaviour (kinds 0xE / 0xF) | translated | 2 frames at speed × 0.96^dt + 0.005·dt, then + 0.02·dt (0.01 twice for 0xF), 3° a frame roll, homing beyond 3 m ahead: turned by min(0.1·dt × angle, 3°·dt²); hit sweep 0.15 m (`"Bullet"`); at the end of its range it explodes; `0x00ACB320` (bullet ray "Bullet") is `obj_base_ac2::Bullet::sweep` |
| `0x00ADAA00` | RAY's pod bullets (kinds 0xA / 0xB) | partial | `Projectile::step` (`Pod`): 15 frames speed × 0.85^dt falling 0.03 m a frame, then + 0.004 a frame, homing rate 0.06 (≤ 3°·dt²), sweep 0.5 m; its state 4 (rate 0.2, `0x0163E4D8`) and the effects not |

### Enemy item drops and the viscera pick-up — 31 / 49 translated, 18 partial

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00ACF6E0` | class drop (vtable +0x364) | partial | `item::drop_items`: set slot once, gut taken, ItemAlias, rate table; the collectable (SetFlag bit 28, `0x00957BD0`) only logged |
| `0x00AC96C0` | drop by rate table | translated | `class_object` + `drop_items` (0x20071 / 0x20081 fold) |
| `0x00AC4C20` | drop by ItemAlias (vtable +0x36C) | translated | `drop_items` (alias path) |
| `0x00B347F0` | Em0010 drop key (vtable +0x368) | translated | `item::drop_key` (flag +0xDD8 0x4000 not set by the port) |
| `0x00B67800` | Em0030 drop key | translated | `item::drop_key` (flags +0xE68 not set by the port) |
| `0x00950700` | rate unit roll | translated | `ItemRate::pick` |
| `0x00957640` | ItemDropEmCheck drop | partial | `drop_items`: rate items other than the viscera only logged |
| `0x009577E0` | ItemAliasCheck drop | partial | `drop_items` (viscera kinds spawned) |
| `0x009568F0` | item ground check | partial | `drop_position`: a ray 2 m above to 0.1 m below; the first all-hits cast's material filter not |
| `0x00954A90` | item kind → drop object | partial | type 9 (viscera) only |
| `0x00952DB0` | viscera drop object | partial | `Viscera` component + `it0500` / `it0510` draws |
| `0x0094DF20` | item by id | translated | `ItemList::by_id` |
| `0x0094DFD0` | item by alias | translated | `ItemList::by_alias` |
| `0x0094CB90` | itemlist.bxm entry | translated | `ItemList::parse` |
| `0x00955CB0` | itemlist.bxm | translated | `ItemList::parse` |
| `0x00953960` | ItemRate.bxm | translated | `ItemRate::parse` |
| `0x00953680` | ItemRate unit | translated | `ItemRate::parse` (first `ParamSet` for every entry, as the exe) |
| `0x00A92A30` | load the class rate table | translated | `load_assets` (em0012 / em003f) |
| `0x0094B5E0` | ItemGenericParam / ItemCureParam | translated | `read_generic` / `read_cure` |
| `0x0094B1F0` | object block | translated | `read_generic` |
| `0x0094B3D0` | viscera block | translated | `read_generic` |
| `0x0094AC80` | cure block | partial | viscera rows only |
| `0x0094EAF0` | item param defaults | translated | `ObjectParams` / `VisceraParams` defaults |
| `0x00DDE2A0` | LCG int | translated | `Lcg::int` (own seed) |
| `0x00DDE300` | LCG float | translated | `Lcg::float` |
| `0x00C2A5B0` | set slot drop gate | translated | `ItemDrops::dropped` |
| `0x00C9EEF0` | counter per corps / SetNo | translated | `ItemDrops::dropped` |
| `0x005EB6A0` | It0500 init | partial | `Viscera::new` (roll order); textures via 0x005E8070 |
| `0x005EB860` | viscera splash | partial | `Viscera::new`; Raiden's velocity source (+0xC20 / +0xC28) inferred |
| `0x005ED850` | item fall physics | translated | `Viscera::step` |
| `0x005EC7B0` | landing cast | partial | `Viscera::step`: a ray, same span; no bounce for viscera |
| `0x005EA150` | horizontal move / wall stop | partial | `Viscera::step`: a ray instead of the linear cast |
| `0x005EB7E0` | move per state | translated | `Viscera::step` |
| `0x005EC410` | It0500 update / pick-up gain | partial | `viscera_tick`: hp + energy + SE + effects; the HUD message 0x76 / 0x78 not drawn |
| `0x005E8FC0` | lying blink / vanish | translated | `viscera_tick` |
| `0x005E86F0` | pickable | translated | `Viscera::pickable` |
| `0x005E9430` | get flag | translated | `viscera_tick` (`touched`) |
| `0x00950420` | viscera get | translated | `viscera_tick` |
| `0x009508B0` | drop list update / pick-up test | partial | `viscera_tick` (viscera only) |
| `0x00D9C6C0` | pick-up volume test | partial | `in_pickup_volume`: cylinder between the cap planes |
| `0x00955380` | pick-up volume constants | translated | radius 1.5, height 2, offset −0.3 |
| `0x00B877B0` | life gain | translated | `viscera_tick` |
| `0x00BDA060` | energy gain | translated | `item::add_energy` |
| `0x005E9110` | glow colour | partial | variation 0 cyan on `light_mesh` (prefogcolor_enhance mapping inferred) |
| `0x005E8280` | glow on | translated | EST 5 of the item's pack |
| `0x005E81E0` | glow off | translated | `stop_id(5)` |
| `0x00B346D0` | Em0010 vanish | partial | `TickOut::drop_item` at the vanish |
| `0x00B3F940` | Em0010 death 0xB0002 | partial | drop at once for a cut body |
| `0x00B67710` | Em0030 death explosion | partial | `TickOut::drop_item` |
| `0x0094D560` | viscera pick-up marker request (item vtable +0x28) | translated | `item::viscera_tick` pushes a `ui::pickup::Mark` while not touched (`0x005E9460`); same for `0x0094D750` / `0x009500F0` (other kinds, not spawned) |
| `0x00CBB410` | item target cursor: register (object, count -1, message, flags 0xF00) | translated | `PickupHud::update` slot assignment (20 slots, existing key keeps its slot, else the first free) |
| `0x00D30ED0` | item target cursor: slot pass | translated | `PickupHud::update`: within 20 m of the camera (inferred position) a part is fed; counter 0..3 while drawn (inferred: on screen) |
| `0x00D30E40` | item target cursor part (factory 0x27) | translated | `ui::pickup::Part` |
| `0x00D01450` | item target cursor part update | translated | `Part::update` / `PickupHud::place`: scale `1.2 - min(d*0.05, 1)*0.3` moved 0.1 a frame, layout states 0 / 1, drawn at counter 3 |
| `0x00D25090` | item target cursor layout | translated | `hud0002` of `hud` (VR / prologue `hud_white` 3 not used) |
| `0x00CE4C50` | cursor part wrapper update | translated | state 0 → init, 1 / 2 → update (`Part::update`) |

### Em0010's hit reactions (part)

`0x00B4DDD0` asks for `0xA0000` and, every second light hit (`+0x13D4` odd),
`0xA000A` (`0x00B3DDB0`: `0x1CD` / `0x1CE`); the light and heavy hits end
with the step away and the counter `0x00B3CB30` (a blade soldier within
2.5 m, 1 in 2, the second slash); the parried recoil does neither. Not yet:
the guard stance `0x110001`..3 (soldiers block in it; needs Raiden's hit
records' kinds and flags), launches `0xA000D`, the other reactions.

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00B4DDD0` | `Em0010_onHit` | partial | guard branch, hit kinds / flag words not |
| `0x00B50B00` / `0x00B3CC60` / `0x00B3DDB0` | light / heavy / second light hits | translated | |
| `0x00B3CB30` | the hits' counter | translated | |

### Em0010's guns (rifle / RPG thinks, walks, turns, reloads)

`enemy/em0010.rs` `think_gun` / `burst` / `rpg_fire`: the thinks run by action
before the action. Behaviour changes: no 40 m / wall line test or own
cooldown on firing (the exe's `0x00B30D00`: sight, the reload's fire delay
`+0x19DC`, no enemy in the line of fire); the waits do not turn — ±60° asks
for the turn actions; side / back walks by the room probes; the run starts
when unseen within 50 m (rifle also seen beyond 30 m) and ends in sight
within 6 m; the burst's states with the reload refilling at once; the
reload motions `0x3B` / `0x117`; the RPG reloads as soon as it is empty.

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00B5D990` / `0x00B5DD90` | think dispatch | partial | |
| `0x00B57760` / `0x00B57F20` | wait thinks | partial | all exe branches except patrol, lost weapon, camera link, comrade RPG, blade / weapon switch (no cover in the exe; side walks done) |
| `0x00B51D50` / `0x00B47100` | walk thinks | partial / translated | |
| `0x00B57C10` / `0x00B583C0` | run thinks | partial | navigation links not |
| `0x00B46D20` | burst | partial | target `+0x1FC` (8-frame rate), layer motion `0x325` not |
| `0x00B30D00` | can shoot | translated | global flags, `0x00AC8410` not |
| `0x00B34080` | line-of-fire cast | partial | shape *inferred* |
| `0x00B477B0` / `0x00B47610` | RPG fire, its think | partial | layer motion `0x327` not |
| `0x00B46500` / `0x00B472D0` | turns | translated | |
| `0x00B46AB0` / `0x00B47AE0` | reloads | partial | |
| `0x00B2AE30` / `0x00B2B270` / `0x00B2B0D0` | runs, RPG walk | translated | |

### Enemy lock-on parts (`cLockOnParts`)

`enemy/lockon.rs`: the enemy manager's part table (`0x01BEB908` `+0x3C`,
0x70-byte records) as `LockOnParts`, refreshed every tick after the
enemies; the classes' registrations as data (`SOLDIER`, `GEKKO`, `SAM`,
`RAY01`, `ray02()`); queries `best` (`0x00C58490`), `around` (`0x00C58840`
/ `0x00C58B60` / `0x00C58E90`) and `on_screen` (`0x00C58180`) for the
lock-on and Blade Mode Intercept (`0x00BFF980`). No R-00 class sets flag
0x10 at registration (its setter was not found): the Intercept query is
empty until it is traced.

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00C151F0` / `0x00C57830` / `0x00C15270` | fill / register / extra | translated | `PartDef` |
| `0x00C15010` | part point | translated | bone world × offset |
| `0x00C26190` | usable | partial | `+0x6EC` taken as set |
| `0x00C58490` | best in a direction | partial | `+0x64`, the `0x00C4E8F0` fallback not |
| `0x00C58180` / `0x00C58840` / `0x00C58B60` / `0x00C58E90` | screen / flag queries | translated / partial | angle frame (`0x009F8C60`) = world yaw (*inferred*) |
| `0x00C4D1A0` | enable by owner | partial | enabled = alive |
| `0x00B53390`, `0x00B722B0`, `0x004357E0`, `0x00AF6E90`, `0x0054D190` | the classes' registrations | translated (data) | soldier bone 3 / 8 m; Gekko bone 3 (0, 0, −0.29) / 30 m; Sam root / 100 m; RAY bone 6 + 2 arms; roof bone 6 + `0x806..0x815` |

### Em0010's blade fight (thinks, moves, slashes)

`enemy/em0010.rs`: the blade thinks run by action before the action
(`0x00B5D0A0`), sight = the caution manager's suspicion bit at every level,
room to move from the four probes, `+0x1824`, `+0x940`, the wall check.
Behaviour changes: the run no longer stops at 3 m (only its timer or its
think), the run-to stops within 1.5 m, the combat wait does not turn, the
jump slash plays at speed 1 with its root motion scaled by the distance,
steps never slash (R-00's `+0xDDC` = 0), turns can; the follow-ups use the
shared cooldown. Not modelled (no R-00 counterpart): grenades, navigation
links / jump-downs, the comrade slots (`0x10008` / `0xA0021` / `0x1000C`
from `0x00B52C90` / `0x00B529E0` / `0x00B52B60`), the idle `0x110001`, the
weapon switch, the step chain `+0x1080` / `+0x1084`.

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00B5F130` / `0x00B5D0A0` | think dispatch by weapon / by action | partial | blade, actions 0xE / 0x10..0x14 |
| `0x00B54DB0` | combat wait think | partial | the order of requests as the exe (last wins) |
| `0x00B55850` / `0x00B55C60` | side strafe thinks | partial | room −X / +X, attack within 6 m, unseen 1 s → step |
| `0x00B56070` | back strafe think | partial | attack within 5 m, `0x10008` faced at 2.5..4.5 m |
| `0x00B56420` | run think | partial | `0x10009` 1 in 2 within 5 m; by `+0x940` jump < 4 m / combo < 2.5 m |
| `0x00B567C0` | run-to think | partial | blocked → strafe |
| `0x00B37D40`, `0x00B30BF0`, `0x00B34510` | move-area probes | translated | `Soldier::probe` |
| `0x00B33DE0` | wall check | partial | 1 m forward, r 0.1 (*inferred* vectors); 30 frames → `+0xDD4` bit 4 |
| `0x00B56940` / `0x00B56DB0` | after-turn / step attacks | translated | `turn_attack` / `step_attack` |
| `0x00B5D5A0`, `0x00B56AF0`, `0x00B56C50` | turns | translated / partial | 0x18 taken as 0x17's mirror |
| `0x00B5D750`, `0x00B56FF0`, `0x00B57160`, `0x00B572D0`, `0x00B573E0` | steps, back steps | partial | step chain not |
| `0x00B44640`, `0x00B574D0`, `0x00B44850`, `0x00B44B20`, `0x00B44D10`, `0x00B308E0` | slashes | translated / partial | `attack` |
| `0x00B45C60` | `SetWait` | partial | modes `+0x1744` not R-00's |
| `0x00B29A70`, `0x00B29FA0`, `0x00B2A210`, `0x00B42FD0`, `0x00B43190`, `0x00B37650`, `0x00B377E0` | waits, strafes, run, run-to | translated / partial | navigation end not |
| `0x00B52800` | `canAttack` | partial | `+0xDAE` gate = battle, on screen = true (*inferred*) |
| `0x00B34D00`, `0x00A82E80`, `0x00A85630`, `0x00B3FF10` | class test, caution 3 / 4, stack top, target point | translated / partial | |

61 trivial class functions (30 no-ops, 26 constants, 3 field getters, 2
destructors) are `replaced` in `r00_functions.tsv`: engine glue with no
behaviour.

### Deflected rounds' hit effect

The ninja run's deflect calls Raiden's hit relay with flag 2; the hit
effect takes the bullet's `EffectAttr` call (`EffectBullet.bxm`
`AttrCallId`, BulletId 25 → 1286) with attribute 230: core EST 66 (the
port drew core 52, a full-screen flare, before). `enemy/gun.rs`
`deflect_fx` / `wall_fx`, `player/fx.rs` `AttrTable::hit`.

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00A8CDE0` | Pl0000 vtable `+0x198`: hit-landed relay (own `+0x19C`, attacker `+0x1A4`) | partial | the attacker's (bullet's) side not modelled |
| `0x00B94DA0` | Pl0000 `+0x19C`: lock-on marker `0x00B7B380`, hit effect | partial | marker not |
| `0x00AA07C0` | hit effect request: attribute 230 for flags 2 / 4 / 0x200 / 0x40000 / 0x80000, 231 for 8, call = record `+0x84`, at record `+0x100` in the record's frame | translated | the record frame = the round's direction (*inferred*) |
| `0x009EC4B0` | hit attribute request: defaults (`+0x44` = −1 → the player's `+0x4BC`; `+0x3C` = 0 → the player's bone `+0x24` matrix `0x00A12210` + 0x10, both only with `+0x20`), `0x009D1F40`, the stage remap (dead: `0x00A4A2D0` returns 0), attribute `+0x28` = 0x13 when `DAT_01BEA060 & 0x40` and the target is not `pl` / `em`, lookup `0x009E5FD0`; kind 2 or `+0x40` below the entry's radius `+0x14` → 1; call `DAT_0188F5E0` (1) while the latch `DAT_01B78850` is on → 0; else queued (`0x009E5D90`, while `DAT_01B7A890 < DAT_01B7A88C`) | partial | `fx::attr_request::hit_request`, `Effects::attr_effect`; the queue limit and the `+0x3C` bone default not modelled |
| `0x009E5FD0` | call lookup by `+0x2C`: `FrameCallBan` (`+0x14` / timer `+0x18`) first; the `AttrList` block of `+0x28`: its ObjId list by the target id `+0x44` (stride 0x18, key `+0x10`), else `0x009DC560` (category by id class: slot 5 the `0x009D1E40` ids, 6 class 0xF0000, 3 DLC / 0x9 / 0xD / 0xE / 0xF / 0x700000, 1 `pl`, 2 `em`, 4 `wp`, else 0 `_All`); nothing → `AttrAll` (`0x009E5E80`: ObjId list, else `0x009DC560`); no `AttrAll` → 0 with a log | translated | `AttrTable::lookup` (slot names in the bxm's order All/Pl/Em/Scr/Wp/Car/Ba, *inferred*) |
| `0x00A4A2D0` | 3-byte stub `XOR EAX,EAX; RET` (`L:` listing 2026-10-19): always 0 on PC, so the EffectAttr call-id remap table `0x01B7A938` (by stage `DAT_01B78858`, 0x1C-byte entries) in `0x009EC4B0` / `0x009F26B0` and the alternative latch call `DAT_0188F5E4` never run; also read by `0x00A08C10` and `0x00B7C*` (always the 0 branch) | translated | `fx::attr_request::stage_remap_on` |
| `0x009D5B00` / `0x009D58F0` | effect object enable test / its pause test: `0x009D58F0(obj)` is true with `DAT_01BEAA60`, or an owner `+0x8C` that is not the player handle `0x01EE11F4` and whose `+0x48` has `+0x6C0`; else true while the speed handle `+0x7C` (`+0xC`) is below 1 (no handle reads 0; with effect flag 8 (`DAT_01B78874 & 0x800000`) a missing handle counts as full speed); else the manager's `+0x1F7C` | translated | `mgrr_fx::esp_enable::{enable_test, pause_test}`, run per object by `sim::step` (*inferred*: `+0x7C` = the instance's rate); the owner-set state `EffectInstance::enable` / `pause` (defaults: no player / manager bits) |
| `0x009E5D90` | effect matrix from the request, scale 1 | partial | |

The rounds on the stage use call 1286 on the surface's attribute (concrete →
core 32): *inferred* path, the pool round's stage hit was not traced.

### Dropped spines and the triggers' enemy messages

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00AE1C40` | BehaviorDatsu update | partial | `combat::spine_pose`: states 0..2 and the settle test → FallViscera (`0x00951970`); the throw velocity / Havok body inferred (Rapier) |
| `0x00951970` | viscera from a dropped gut | translated | `item::spawn_viscera` without the splash + `core_se_sys_item_drop` |
| `0x0094FE80` | gut viscera drop object | translated | `item::spawn_viscera` |
| `0x00416DB0` | Raiden slowed | translated | `PlayerStatus::slowed` in the gut's settle gate |
| `0x00C88350` | cActEmMsgDirectByNumber | translated | `radio::run_triggers` → `EnemyMessages` |
| `0x00C5E350` | enemy message queue | translated | `enemy/msg_queue.rs` (`EnemyMessages`), see "Batch 16 (enemies)" |
| `0x014B13F0` | message name table | translated | `enemy::MESSAGES` |
| `0x00B403F0` | Em0010 message handler | partial | `Brain::group_message`: 1, 2, 0xA (`Soldier::start_attack`); 4 / 9 / 0xF / 0x15..0x21 not |
| `0x00B29440` | Em0010 action 0xA (start-attack run) | translated | `action::START_ATTACK` |
| `0x00A82D70` | caution stack push | translated | `SearchStack::push` (used by `start_attack`) |

### RAY on the roof (`Em020a`) — 22 / 102 translated, 38 partial, 42 not started (with Raiden's event QTE)

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x005473C0` | `Em020a_think` | translated | the 13-entry cycle (`ray::think2`) |
| `0x00559860` | `Em020a_dispatchAction` | translated | 6 / 7 → `0x00555980`, 8 → `0x00556010`, 9 → `0x00557130` |
| `0x00555980` | side steps (actions 6 / 7) | partial | `R2_STEP` / `R2_STEP_MID`: `6220..6222` / `6228..622A`; the slide only in the start unit (steps 0 / 1) in its `Flag0` bit-0 window: x to Raiden's x + 3 (300.5..318.5) or 310 by 0.2^dt (≤ 0.5 m a frame), z to the lane − 3 (113.5) by 0.2^dt ≤ 0.5 m (with the stream flag 0.3^dt ≤ 1.5 / 0.8 m); the end snaps z to 116.5 and eases 0.2 a frame; the wait by difficulty. Not: the y ease to `+0x20E8` (0.2^dt ≤ 0.3 m; the ground follow holds y), the head-hit interrupt (`+0x20FC` → action 0xC) |
| `0x00556010` | pod salvo (action 8) | partial | `Ray::salvo`: `0x14` easing x to 318 (0.15^dt ≤ 0.5 m) / z to 116.5 (0.3^dt ≤ 1.5 m), `0x15` up to 720 frames: after 90 frames a pod bullet from `0x806 + n` every 6 / 12 frames (4 / 8 above Hard), 60 after sixteen, two rounds, 0.3 m a frame; stopped by Raiden's stagger (his `vtable +0x354` = action `0xD0`); the gun bone `0x12` pitched toward Raiden (0.2^dt), `0x15` 120 frames while the pitch returns 0.5° a frame, `0x16`, the wait; phase flag 0x33. Not: steps 4 / 5 (`0x17`, 180 frames, x − 0.04 a frame to 311.5, bullets at 0.15 m a frame every 8 / 15 frames (4 / 9 above Hard)) — no caller sets them; the y ease (0.2^dt ≤ 0.3 m), the stream hand-over (`+0x2100` → `+0x20F0..`) |
| `0x00557130` | arm shots (action 9) | partial | `Ray::arm_shots`: side by `Lcg(0, 1)` (`0x19..0x1E` / `0x20..0x25`), the lane x toward Raiden (319..337, then 300.5..318.5 in `Flag0` bit 0), aborted when he is on the other side, eight bullets every 15 frames (8 above Hard) from the side's pods, 0.3 m a frame aimed 30 m along the pod, then 90 frames; the end easing to x 310 / z 116.5 by 0.05. *Inferred*: the x eases' `_CIpow` bases (taken from action 8); the stream interrupt `+0x20FC` and the part toggles `0x00C4D210` not |
| `0x00A981B0` | approach with a step cap and a snap | translated | `ray::approach` |
| `0x0054F6A0` | `Em020a` hit handler | partial | the run rule (`Ray::start_run`): hit points below 11 → 10, action 0xB then `0x00547EB0` (0xE, `+0x4A0` = 1), RAY to (310, 17.45, 212.5), phase event 2, `+0x4E4` = 1. Not: the tail pools `+0x1D8C` / `+0x1D94` (`back_tail` / `front_tail` off, `Em020aTail` `0x20202`), the head pool `+0x1D84` → action 0xC with QTE area 0xC (`0x00548600`, `0x0054AF90`), the bullet hits `0xBB` / `0xBC` → `+0x20FC` (`0x00547CB0`) |
| `0x00547250` | message handler (vtable `+0x150`) | partial | 0xE → action 0x16 (the director's `start_arm_qte`), 0x11 → 0x17 (the end), 0x12..0x14 → 0x19; the messages come from `boss_tick`, not Raiden's QTE areas |
| `0x0054B430` | the run's first salvo (action 0xE) | translated | `Ray::run_pods`: unit `0x52` (`4f28`); in `Flag0` bit 10 a missile every frame, every 10 in bit 25, pods `0x806`.. in turn, lane points 0..26 (`ray::run_point`, the stack table rebuilt from its x87 stores), 0x3B003 at 0.33 m a frame, range 200, damage 50; at the unit's end 0xF. The global `DAT_01B7B914` bit `0x1000` end not |
| `0x0054BC30` | the run's loop (action 0xF) | partial | `Ray::run_loop`: `0x3A` (`2068`); a missile every 14 frames toward the 30 points 5 m up, 20 skipping a pod with Raiden within 25 m (`+0xA90` ≤ 625). Its steps 2 / 3 (range 40, every 7 frames) not |
| `0x00AD97E0` | `BehaviorBulletBase` kind 4 (RAY's arm missiles `0x3B003`) | partial | `Missile::step` (`Arm`): 10 frames along the pod's axis, homing on Raiden (rate 0.06, ≤ 3° a frame) until within 15 m, range / speed frames, then the end; landed on (states 4 / 5): velocity zeroed, fall speed (v − 0.003) × 0.94 a frame, 190 frames. The `0x27` variant's run-target registration (`0x00D7DEA0`), the effects and the state-0 velocity scale not |
| `0x00D59630` | `pa15` script of `btl_ray02_2_start` | partial | Raiden riding past z 182.5 → `0x00B8FBA0` (message 0xE to both) = `start_arm_qte`. Not: the tower object `0xF0017` toggles at z 117.5 / 102.5, the forced hop targets on RAY's bones `0x10C` / `0x110` / `0x101` (by RAY's frame windows, within 1.396 rad² of Raiden's facing, `0x004F9DC0`), the wait for phase event 3 and Raiden's fall `pl0010_908a` from (270.53, 191.64, 259.23) |
| `0x00558D60` | left-arm QTE, RAY's side (action 0x16) | partial | `Ray::arm_qte`: step 0 hides `left_arm` / `kata_L` / `missilepod_L` / `wp_al` (the cap `qtelh` shows) and makes `Em020aLeftHand` (`em0205`, `0x20205`, `boss::props`) playing `9050`; `0x66`..`0x69` play `9051`..`9054` on it too; `9054` frame 142 deletes it; `0x6B` `907f`, `0x78`..`0x7B` `9080`..`9083`, then phase event 3. Not: `Em0200 Sho` (`0x20208`, removed on `9054` frame 8), `Em0200_PlBlade` (`0x10102` on bone `0xE00`), the arm's hit bodies (vtable `+0x358(0x18)`) |
| `0x00548800` | left-arm QTE, Raiden's side (`Pl0000` action `0xF8`) | partial | Raiden plays the partner unit of RAY's motion (`Pl0010_9050`..`9083`) on RAY's locator `0xF00` (40-frame blend). Step 1's Blade Mode window (flag 0x20 of `9050`, count `+0x40A4` from battle parameter `0x104`, the 140-frame 0.01 slow, LT in (1, 90)) → the event QTE `0x24`, and step 4 setting RAY's step 4 (`boss::arm_window`). Not: the face unit `0x75` (`Pl0106_907f`), the `TOWER` placement at `9083` |
| `0x00BA5950` | the missile ride (`Pl0000` action `0x3D`) | partial | 0.2 m over the missile (`DAT_0163B7D4`); facing along it not |
| `0x00B89DB0` | the event window's slow | translated | `+0x341C` = 0, then `0x00B85350(140, +0x40A0, +0x40A0, 1, 斬 on, ease)` (`boss::arm_window`) |
| `0x00B7AB30` | holds the slow's timer | translated | only while a slow runs (`boss::arm_window`) |
| `0x00B7DBE0` | event QTE start: `Et000d`, slow reset | partial | `Et000d` (`0x4000D`) found / made and its handle in `0x01D61AB8`; event → its action (`0x24` → 0x1E); unless 5: slow timer 5, rates 1, 斬 off; `+0x10A8` = −1. Here: the slow reset (`Controller::start_event_blade`) and `Et000d`'s 0x1E timing (`boss::EtCam`); its placement / camera not |
| `0x00B89C20` | event QTE request | translated | `+0x3DF4` / `+0x3DF8` return action / step, `+0x3DF0` event, the target handle, `+0x3E00`, action 0x46, the context's `+0xF4`.. (`Controller::start_event_blade`) |
| `0x00B896F0` | action 0x46 → `Zangeki` | partial | kind `+0x40C8` = 8, the context's timer `+0x328` = `+0x3E00` (100 when 0), state 0x44 asked. Not: event 4's unit 0x35 |
| `0x00B95140` | event QTE return | partial | `Zangeki` left → action `+0x3DF4` step `+0x3DF8`; for `0xF8` the target's step too (`boss::arm_window`); the `+0x10A8` ≥ 1 branch asks for action 0x49 (`0x00BC14E0`, `controller/event_unit.rs`); `+0x40B8` only after return action 0xB (event types 0xD / 0xE, not R-00) |
| `0x00B93090` | EventQte stance choice | translated | the context's `+0xDC`: Idle (0x3D) when set, else Ready (0x43) |
| `0x00BCDBC0` | `ZangekiEventQte` enter | partial | event `0x24`: the Blade Mode slow (`0x00BBC0E0`, ease 0.3), flags `+0xDC` / `+0xE0` / `+0xEC`, `ZangekiIdle` (`Controller::start_event_blade`); the other 35 events, the camera pitch `0x00B8BB40`, the `+0x1C0`.. work not |
| `0x00C05F10` | `ZangekiEventQte` execute | partial | the per-event function (`0x24` → `0x00BFDBD0`); the target handle's `+0x500` flag, the `+0x10C` effects and the bone line `0x00B7DAB0` not |
| `0x00BCE980` | `ZangekiEventQte` exit | partial | kind `+0x40C8` = 0 (`Controller::end_event_blade`); the camera / grab release and the `+0x1C0` work not |
| `0x00BE2090` | event set-up | partial | per event (`0x24` → `0x00BB4A90`: the target = `Et000d`, the camera locks); not ported beyond the target |
| `0x00BFDBD0` | event `0x24` execute | partial | Blade Mode while `Et000d` lives and its `+0x87C` is 0: the aim / placement `0x00BCF3E0(1, 1, 30, 30)`, invincibility 2 (`vtable +0x220`), aim pitch 0, drain, Zandatsu check, reach 5 m (`controller/event_arm.rs`); then Raiden takes `Et000d`'s rotation, the slow off, `0xB` at priority 100, the R3 reset (`boss::arm_window` → `end_event_blade`). `Et0006` follows (`0x00BBB050`), its `+0x8D0` = 0 and the camera blend / shake off at the end. Not: `0x00E36AC0(0, 0)`, the globals, the context's `+0x378` / `+0x500` / `+0x32C` |
| `0x00BB4A90` | event `0x24` set-up | partial | the context's target = `Et000d` (`0x01D61AB8`); the character proxy cleared (`0x008E3C10`), collision sub-layer 0x1F (`0x008E5C50`, not a camera mode), its `+0x1C0` = 0 (`0x008E0B70(0)`) — the port's `pinned`; the state's `+0x1B4` = Raiden's yaw; prologue prompt globals (`DAT_01D61384` = 0x10 with `0x009C4BF0` < 3) not |
| `0x005CEA30` | `Et000d` action 0x1E | partial | motion `9051`; waits for its end while Raiden (kind 8) holds LT, else on at once; then 15 frames (`0x005CBEF0`), then action 0x37 (`+0x87C` = 1) (`boss::EtCam`). Its camera placement not |
| `0x00546E40` | camera call wrapper | documented | `0x00E36AC0` on the game camera; not ported |
| `0x00546F50` | stops the `+0xDD0` effect slot | partial | fade 10; RAY's effects end with its actions here |
| `0x00547010` | handle set | translated | Rust reference |
| `0x005470E0` | hit hook: the record, flag `0x1000000` while `+0x7D8 +0x810` | documented | not ported |
| `0x00547120` | position hook keeping `+0x1D50` / `+0x1D60` | documented | the tail points) in step (not ported |
| `0x00547170` | position hook | partial | as `0x00547120` |
| `0x005471F0` | move hook | partial | as `0x00547120` |
| `0x00547240` | empty vtable slot | translated | returns 0 |
| `0x00547350` | damage kinds 0x12..0x14 taken only while `0x00AC82F0` is 0 | documented | not ported |
| `0x00547380` | vtable slot | translated | returns −1 |
| `0x00547390` | handle reset / set | translated | Rust reference |
| `0x00547550` | the roof's 13-entry cycle | translated | `+0x20B0`; 5, 6, 8, 7, 9, 1, 4, 6, 1, 7, 9, 1, 4) when `+0xE84` < 0 (`ray::think2` |
| `0x00547760` | action 10: unit `0x51`, then action 0 with `+0x20E8` = y (`docs/re/ray_followups.md` §4) | documented | not ported |
| `0x00547800` | action 0xD: unit `0x35`, effects off, `+0x58D` = 1, then the action end | documented | not ported |
| `0x00547930` | a point in `NEWTOWER`'s | documented | `0xF0015`) frame (the tower; not ported |
| `0x00547990` | a point in `NEWTOWER`'s bone 1 frame | documented | the tower; not ported |
| `0x00547BD0` | sends RAY's distance to Raiden | documented | `0x00B74960`; not ported |
| `0x00547EF0` | action-end callback: action 0, 2 with `+0x20E0`, 0xF with `+0x4A0` 1, 0x10 with 2 | partial | 0xF in `Ray::run_pods` |
| `0x00547F50` | the lock-on point: bone 6 − 1 m | documented | ≥ a floor), per action (6 / 7 / 0xC: + 1 m; 8 / 9: bone 0x13; the tower) (not ported |
| `0x005483F0` | starts stream 2 | documented | `+0x2268` = 2, `+0x2278` = 3) (not ported |
| `0x00548420` | `NEWTOWER` | documented | `0xF0018`) tilt camera from Raiden's height (not ported |
| `0x00548500` | clears the three head-pool slots and their effects | documented | not ported |
| `0x00548550` | any head-pool slot both set and hit | documented | not ported |
| `0x005486C0` | the `+0x2100` effect timer: ends the `+0xDD0` slot | documented | not ported |
| `0x00548790` | action 0x16's think: none | translated | gets Raiden |
| `0x005487B0` | target-lost callback | partial | vtable `+0x388` |
| `0x00549240` | empty vtable slot | translated |  |
| `0x005495B0` | actions 0x17 / 0x18's think: none | translated | gets Raiden |
| `0x005495D0` | empty vtable slot | translated |  |
| `0x00549F60` | type cast | translated | `0x01BE9CE0` |
| `0x00549FA0` | teardown | translated | Rust drop |
| `0x0054A0A0` | pre-update: the boss gauge feed | partial | `boss::BossGauge`), timers `+0xE80` / `+0xE84` / `+0x2030` / `+0x2088` / `+0x20C0`, `0x00547BD0` |
| `0x0054A1F0` | bullet description for parameters 0x15 / 0x16 → kinds `0xBC` / `0xBB` | partial | the pod bullets, `boss::mod` |
| `0x0054A310` | action 0: unit 8, yaw π, effects off; the soldiers' `+0xD90` once `+0x2088` ran out | partial | not |
| `0x0054A4F0` | action 2: unit 8, y = `+0x20E8` − 4 | translated | `ray/lane.rs` `lane_drop` |
| `0x0054A8E0` | action 0x10 | documented | tower): unit `0x3F` on `NEWTOWER` (not ported |
| `0x0054A9A0` | action 0x11 | documented | tower): unit 8 on `NEWTOWER`, 60 frames, then the action end (not ported |
| `0x0054ADC0` | the head-pool slots' bones `0xE00` / `0xE10` / `0xE11` | documented | not ported |
| `0x0054AE90` | head-pool slot state 0 | documented | not ported |
| `0x0054AF10` | head-pool slot state 2: 15 frames | documented | not ported |
| `0x0054B090` | action 0xC: the head hit | documented | not ported |
| `0x0054C680` | action 0x15: unit `0x47`, an effect at its frames | documented | not ported |
| `0x0054C820` | hit relay to the parts | documented | `core_se_impact_kick` for flag `0x20000000`) (not ported |
| `0x0054C910` | arms a head-pool slot at a point | documented | not ported |
| `0x0054D190` | `Em020a` startup: hit points, hit bodies | partial | `Ray::new` roof body); the parts' collisions, cameras and objects not |
| `0x0054FF60` | action 1, the move | partial | `ray::execute2` `R2_MOVE` |
| `0x005502E0` | action 3 | documented | not ported; not in the think's cycle |
| `0x005509C0` | action 4, the missiles | partial | `ray::execute2` `R2_MISSILES` |
| `0x00551070` | action 0xB: unit `0x2F`, phase event 2 at its start and end | partial | `R2_STAGGER`; the effects not |
| `0x005511C0` | actions 0x12 / 0x13 | documented | tower; not ported |
| `0x005515F0` | action 0x14 | documented | tower; not ported |
| `0x00551900` | the layer unit `0x58` by `+0xE88` / flag 0x35, the `+0x1630` meshes | documented | not ported |
| `0x00551B80` | event camera call | documented | `0x20200`) (not ported |
| `0x00551BF0` | event camera call at a point | documented | `0x20200`) (not ported |
| `0x00551D10` | stream 1 | partial | `+0x2268` = 1): the shoulder missiles (`R2_STREAM`, not started by the think |
| `0x00552BE0` | stream 2 | documented | `+0x2268` = 2) along `NEWTOWER` (not ported |
| `0x005549F0` | head-pool slot state 1 | documented | not ported |
| `0x00554D40` | action 0x19: the head down | documented | `head_down` / `in_head_down`) (not ported |
| `0x005552E0` | action 5, the laser | partial | `ray::execute2` `R2_LASER` |
| `0x00557E00` | `em0200_ray` effect / object set-up for the head | documented | not ported |
| `0x00558280` | removes every object of a type | documented | the arm QTE's `0x20208`; not ported |
| `0x00558300` | action 0x19's think | documented | not ported |
| `0x00558760` | head-pool helper | documented | not ported |
| `0x00558D10` | the three head-pool slots' update by state | documented | not ported |
| `0x005599B0` | `Em020a` update: think by action | partial | 0 → `0x005473C0`, 2 → `0x00547550`, 0x10..0x13 → `0x0054A690`, 0x19 → `0x00558300`), the dispatcher, the layer unit, the head pool (`ray::think2` / `execute2` |
| `0x0055B4F0` | empty vtable slot | translated |  |
| `0x0055B500` | empty vtable slot | translated |  |
| `0x0055B520` | empty vtable slot | translated |  |
| `0x0054A690` | the tower think (actions 0x10..0x13) | documented | by Raiden's height (`+0xA84 +0x44`): ≤ 178 the `NEWTOWER` (`0xF0018`) tilts, ≤ 151 action 0x12, ≤ 90 action 0x14 and the stream off |
| `0x00551D10`, `0x00552BE0` | the stream (modes 1 / 2 of `+0x2268`) | not started | shoulder missiles `0x3B002` kind 9 (BulletId `0x57`, damage 100) at 1.3 / 1.1 / 0.9 / 0.5 / 1.1 / 0.9 m a frame along the `NEWTOWER` paths; set by actions 0x12 / 0x13 (`0x005511C0`) — the port's `R2_STREAM` is the old inferred stand-in, no longer started |
| `0x0054AAD0` | arm-cut restore (`btl_ray02_3_start`) | not started | the left arm off without the QTE (`qtelh` on, `kata_L` / `left_arm` / `missilepod_L` off), `+0x4A0` = 2, action 0x13 |
| `0x00D59E90` | `pa15` script of `btl_ray02_3_start` | not started | sets up the end after the tower |
| `0x0054C9B0` | the end, RAY's side (actions 0x17 / 0x18) | partial | `boss` `Stage::Final` / `Stage::End`: units `0x88` `90a0`, `0x8D` `90af`, `0x89` `90a1` (the mash), `0x8A` `90a2`; step 8: RAY (0x17) at (305.5, ·, 224.5) plays `0x8B` `90a4` and hides (`+0x58D`), `Em020b` (made hidden at step 0, action 0x18) shows and plays `0x8F` `90ac` (`boss::props`); phase event 4 at `90a4` frame 490 or its `Flag0` bit 10 → the outro. Not: `Em020b` running the sequence itself (we start its `90ac` at step 8), `wp_al` / `L_side` mesh toggles on `Em020b`, RAY's layered `0x89` weights `+0x920` |

### RAY's first fight (`Em0200`, R-00) — 46 translated, 28 partial, 8 not R-00 (pass of 2026-10-07)

| Address | What | Status | Notes |
|---|---|---|---|
| `0x00AF91B0` | RAY wait think | translated | (ray.rs think_wait) |
| `0x00AFFFF0` | RAY per-action think | partial | (ray.rs think; part outcome part_done; damage on cut not) |
| `0x00AEBD10` | RAY walk think | translated | `enemy/ray.rs` |
| `0x00AEC5E0` | RAY stomp R follow-up think | translated | `enemy/ray.rs` |
| `0x00AEC6D0` | RAY stomp L follow-up think | translated | `enemy/ray.rs` |
| `0x00AEC7C0` | RAY barrage think | translated | `enemy/ray.rs` |
| `0x00AEC860` | RAY laser2 think | translated | (weak blade slam) |
| `0x00AEC8D0` | RAY arm missiles think | translated | `enemy/ray.rs` |
| `0x00AECA00` | RAY arm missiles 0x1A think | translated | `enemy/ray.rs` |
| `0x00AECA80` | RAY tail think | translated | `enemy/ray.rs` |
| `0x00AF5240` | RAY jump think | translated | `enemy/ray.rs` |
| `0x00AE9920` | RAY pattern mid | translated | `enemy/ray.rs` |
| `0x00AE9A30` | RAY pattern far | translated | `enemy/ray.rs` |
| `0x00AE9AB0` | RAY pattern tail | partial | (third row threshold param not traced) |
| `0x00AF6BF0` | RAY pattern near | translated | `enemy/ray.rs` |
| `0x00AF0630` | RAY walk | translated | (route turn n/a: no route) |
| `0x00AEBF20` | RAY charge | partial | (TOWER aim left out) |
| `0x00AF0AC0` | RAY shoulder missiles | translated | `enemy/ray.rs` |
| `0x00AF1390` | RAY hop back | translated | `enemy/ray.rs` |
| `0x00AF1FF0` | RAY roar | translated | `enemy/ray.rs` |
| `0x00AF95F0` | RAY head laser | translated | (IK flags not) |
| `0x00AFDCF0` | RAY stomp R | translated | `enemy/ray.rs` |
| `0x00AFE400` | RAY stomp L | translated | `enemy/ray.rs` |
| `0x00AFEB10` | RAY barrage | partial | (arm overlay unit 0xD5 not) |
| `0x00AF2480` | RAY arm slam | translated | `enemy/ray.rs` |
| `0x00AF2B30` | RAY blade slam + QTE area type 9 | translated | `enemy/ray.rs` |
| `0x00AF3100` | RAY laser 2 | translated | (IK limits not) |
| `0x00AF4190` | RAY arm missiles 0x19 | translated | `enemy/ray.rs` |
| `0x00AF4780` | RAY arm missiles 0x1A | partial | (bullet kind 2 flown as kind 4) |
| `0x00AF4CD0` | RAY tail | translated | `enemy/ray.rs` |
| `0x00AF52A0` | RAY jump / press | translated | (IK flags not) |
| `0x00AF6180` | RAY tail hit reaction | translated | `enemy/ray.rs` |
| `0x00AF6240` | RAY stagger | translated | `enemy/ray.rs` |
| `0x00AF63A0` | RAY leg reactions | translated | `enemy/ray.rs` |
| `0x00AF6520` | RAY arm stuck | partial | (steps 2..5 unreached in R-00) |
| `0x00AFD4E0` | RAY leap | translated | `enemy/ray.rs` |
| `0x00AFB2B0` | RAY leap Bezier path | translated | `enemy/ray.rs` |
| `0x00AFB020` | RAY leap route search | partial | (RAY's set has no route) |
| `0x00AED900` | RAY 40 m probe behind | partial | (collision layer 0x19 approximated) |
| `0x00AEBE20` | RAY leap path drift | translated | `enemy/ray.rs` |
| `0x00AECFE0` | RAY posture weight | translated | `enemy/ray.rs` |
| `0x00AFC7E0` | RAY take hit | partial | (flinch layer 0xD1, _lreg layer change not) |
| `0x00AE9670` | RAY attack result | translated | (parried / landed flags) |
| `0x00AE9080` | RAY parry kind | translated | (0xB5 -> QTE) |
| `0x00AE8ED0` | RAY accepts event | translated | `enemy/ray.rs` |
| `0x00B016A0` | RAY action dispatcher | partial | (unrequested 0xD/0xE/0xF/0x1E/0x24/0x25/0x2D) |
| `0x00AEAFE0` | RAY pre-update | partial | (probe, walk mode, cooldowns, gauge; leg fade, proxy radius not) |
| `0x00AF9B80` | RAY down state 0x1F | not R-00 | (no requester found) |
| `0x00AF9EB0` | RAY down state 0x20 | not R-00 | (no requester found) |
| `0x00AECB60` | RAY action 0x24 | not R-00 | (no requester found) |
| `0x00AF22C0` | RAY action 0x15 | not R-00 | (no requester found) |
| `0x00AE93C0` | RAY player +0xD90 flags | not R-00 | (only from unrequested actions) |
| `0x00AE97E0` | RAY hit bodies off by motion flags 0x32..0x34 | translated | (Ray::hurtbox_on) |
| `0x00AFA5D0` | RAY eye effect 2 by flag 0x35 | partial | (head layer unit 0xCF not) |
| `0x00AFB740` | RAY stomp effect 0xCE at the locator | partial | (not attached) |
| `0x00AFAF20` | RAY own effect start | translated | (TickOut.effects) |
| `0x00AFAF90` | RAY effect at a position | translated | (TickOut.effects_at) |
| `0x00AE8D00` | RAY part-QTE glow stop | partial | (the glow on +0x1B10 is not drawn) |
| `0x00AED090` | RAY glow / bullet stop at action start | partial | (hit-target reset; effect stops partly) |
| `0x00AED150` | RAY glow / bullet stop at action start | partial | (hit-target reset) |
| `0x00AF6980` | RAY armless 0x36 | translated | (unit 0x10B; teleport in the QTE) |
| `0x00B00770` | RAY QTE with Raiden | partial | (enemy/ray.rs qte, boss) |
| `0x00AF6E90` | RAY startup | partial | (hit points, pools, eyes, walk mode; proxy and cloth not) |
| `0x00B01870` | RAY update | partial | (look-at ported, `boss::lookat`; `+0x4A0` / `+0x1F80` not) |
| `0x00AFA7E0` | RAY foot planting | partial | (not ported: foot IK) |
| `0x00B00540` | `Em0200RightHand` breaks into bodies | documented | on QTE1's `0x108` frame 3: the hand's bone groups `0x900`..`0x907` (by the bits of `+0xA60`) become Havok chains (`0x00AE4860`) of 20 kg, pushed −3 m/s per group (not ported: the hand keeps playing `90c7`) |
| `0x00AFFE60` | `Em0200RightHand` (`em0201`, `cRayRightHand` vtable `0x0169D99C`) startup | translated | `boss::props::RayProp`: plays `0000`, hides `m017_01`; its 16 body-chain slots (`+0xA68`) not |
| `0x00AFC210` | `Em0200RightHand` cleanup | partial | the chain slots freed; the prop is hidden |
| `0x00B00100` | `Em0200RightHand` update | documented | the broken chains' phantom hits ("Ray RoghtHand") → hit effects 0x18 / 0x19 by its id (not ported) |
| `0x00AEA400` | `Em020aLeftHand` (`em0205`, `cRayLeftHand` vtable `0x0167C6EC`) startup | translated | `boss::props::RayProp` (time group 2) |
| `0x00AEA450` | `Em020aLeftHand` update | translated | follows its owner (`0x00AC5490`; `RayProp` on RAY's root, *inferred*) |
| `0x005495E0` | the end, Raiden's side (`Pl0000` action `0xFB`) | partial | `Pl0010_90a0` (`0x91`), `90af` (`0x96`), `90a1` (`0x92` with the layers `0x99` / `0x97` / `0x98` / `0x95`: the mash weight `+0x920`, the X prompt `0x1000`), `90a2` (`0x93`), `90a4` (`0x94`; `0x9C` the face), `90a5` (`0x9A`); placed on RAY's locator. Ours: the four units with the mash, then `90a4` (the built event, or on the locator with `--no-movies`); the layers, the slash `0x164` in the lift's first 60 frames, the camera channels not |
| `0x00AFF410` | RAY debris removal by object id | partial | (boss part_done) |
| `0x00AFFF60` | cFixedList insert | translated | (container helper, no port needed) |
| `0x00AE90B0` | empty vtable slot | translated | `enemy/ray.rs` |
| `0x00AE9FA0` | empty function | translated | `enemy/ray.rs` |
| `0x00AEA040` | empty function | translated | `enemy/ray.rs` |
| `0x00AEA4A0` | empty function | translated | `enemy/ray.rs` |
| `0x00AE9080` | RAY parry kind | translated | `enemy/ray.rs` |
| `0x00AE9030` | RAY event filter for cuts 0x12..0x19 | partial | `enemy/ray.rs` |
| `0x00AEA310` | `Em0200RightHand` plays `90c5` | translated | `Ray::props_out` → `boss::props::ray_prop_tick` (flag 0x8100000 / 0x8000000), its `+0xA4C` bit 1 and bones `0x16` / `0x17` freed from the motion (`+0xA2` bit 2) |
| `0x00AEA390` | `Em0200RightHand` plays `90c6` | translated | `Ray::props_out` → `boss::props::ray_prop_tick` (flag 0x8100000 / 0x8000000) |
| `0x00AEA3C0` | `Em0200RightHand` plays `90c7` | translated | `Ray::props_out` → `boss::props::ray_prop_tick` (flag 0x8100000 / 0x8000000) |
| `0x00AEA8A0` | cRayArmor attach | partial | (armour debris rides RAY's bone in boss.rs) |
| `0x00AEA930` | cRayArmor bone copy start | partial | (0x00ACF8B0) |
| `0x00AEA9D0` | cRayArmor fade-out update | partial | (alpha fade 1/60 not) |
| `0x00AEF570` | RayArmorDebris kick impulse | partial | (pieces dropped, impulse not) |
| `0x00AEF4C0` | RayArmorDebris collision filter pairing | partial | `enemy/ray.rs` |
| `0x00AE11F0` | BehaviorDatsu ride on the cut piece | partial | (enemy/cut.rs spine; cloth not) |
| `0x00AE2430` | BehaviorDatsu glow effect set-up | translated | EST by colour `+0x87C` (0→0, 1→1, 2→2, 3→4, 4→3, else 0) of the gut pack at its object matrix (`0x00E00B40(+0x4B0)`, `0x00A8C930`): `blade/datsu_gut_updates.rs` `gut_setup` |
| `0x00AE24F0` | BehaviorDatsu effect by kind (kind `+0x870` 0 → EST `0xAE`, 3 → `0xAF`, on the gut) | translated | the Zandatsu states' `Flag0` bit 22 (`controller/datsu_chain.rs`, Raiden's pack EST `0xAE` at the gut) |
| `0x00AE4160` | BehaviorDatsu update, kind 0 | translated | stage 0 waits for the parent; 1: `+0x960` = 1, cut to `0001`, show; 2: rate 2.0 while `0001` plays else timer `0x01BE9450` scale; armed + motion end → `0002` (0.2) and the cloth (`_1_0_clp.bxm`, `+0x76C` created by `0x00DD3500(0xBE0)`/`0x009FAD80`, set up `0x00A04230`, on, `+0xBAC` = 1); show/set-up once; step 3 disarms and hides (`vtable +0x20`): `gut_update_k0` |
| `0x00AE4460` | BehaviorDatsu update, kind 3 | translated | stage 0 shows + `0001` (0.2); rate 2.0 / timer `0x01BE939C` scale while `0001` plays, else timer `0x01BE9450`; motion end with `0001` present → `0000` (0.2); show/set-up once; deleted at step 3: `gut_update_k3` |
| `0x00AE8B50` | BehaviorDatsu update dispatcher | translated | `0x00A8B7F0`; mode `+0x618` 0 `0x00AE4E30` / 1 `0x00ACE2A0` / 2 `0x00AD3010`; `vtable +0x64`, `0x00ACE440`, `0x00AC6A70`, `0x00AE1C40`, `0x00AE4000`; `+0x934` set, `+0x4C0` bit 0 clear and `+0xAC8` 0 → `0x00EAA6E0(1.0, 0)` + delete; mode ≠ 1 and armed → `0x00D9FA80(.., +0x50)`: `datsu_gut_updates::dispatch` (call order; the engine runs the calls) |
| `0x00AE2910` | BehaviorBulletBase hit-record dispatch by kind | partial | (enemy/gun.rs, boss/missile.rs per kind) |
| `0x00AE2C30` | bullet kind 0x17/0x18 setup with its own _col.hkx | partial | (not created by R-00's RAY) |
| `0x00AE78B0` | bullet kinds 0x2F / 0x30 | partial | (sticky charge; creator not traced, not ported) |
| `0x00AE8D70` | Em0200 route setup | partial | (RAY's set has no route) |
| `0x00AE8DB0` | Em0200 position hook keeping +0x1CA0 / +0x1CB0 in step | partial | (tail chain not ported) |
| `0x00AE8E00` | Em0200 position hook | partial | (as above) |
| `0x00AE8E80` | Em0200 move hook | partial | (as above) |
| `0x00AE9590` | feeds RAY's target distance to Raiden | partial | (0x00B74960; not ported) |
| `0x00AE97A0` | stops the 18 barrage-mark effect slots | partial | (mark effects one-shot in the port) |
| `0x00AE9FC0` | target-lost callback | partial | (vtable +0x388) |
| `0x00AEA630` | armour debris hit: front / back mesh off, em0200_se_dmg_spark | partial | (not ported) |
| `0x00AEA920` | cRayArmor wrapper of 0x00A8E5D0 | translated |  |
| `0x00AEA9C0` | empty vtable slot | translated |  |
| `0x00AEABE0` | fills debris ids 0x42200 | translated |  |
| `0x00AEAC00` | RayArmorDebris start: mesh colours 1, collision pairing | partial |  |
| `0x00AEACB0` | empty debris vtable slot | translated |  |
| `0x00AEACC0` | debris vtable stub | translated |  |
| `0x00AEACE0` | empty debris vtable slot | translated |  |
| `0x00AEACF0` | empty debris vtable slot | translated |  |
| `0x00AEAD00` | empty debris vtable slot | translated |  |
| `0x00AEAD10` | debris collision group set | partial |  |
| `0x00AEAD40` | fills debris ids 0x42200 | translated |  |
| `0x00AEAE60` | Em0200 teardown | translated | (Rust drop) |
| `0x00AEF850` | RayArmorDebris type getter | translated |  |
| `0x00AEF860` | RayArmorDebris destructor | translated |  |
| `0x00AF6B00` | Em0200 hit-record dispatch | partial | (vtable +0x19C; combat.rs) |
| `0x00AFCFB0` | Em0200 late update: foot IK, beam attachment matrices | partial | (beams drawn by boss.rs) |

### RAY's roof props (`Ba0017` / `Ba0012` / `Ba0105`)

| Address | Name | Status | Notes |
|---|---|---|---|
| `0x00AB0040` | `Ba0017` ctor | translated | `boss::props::spawn_props` |
| `0x00AB8E00` | `Ba0017` destructor | translated | Rust drop |
| `0x00AB0080` | `Ba0017` type | translated | — |
| `0x00404740` | `Ba0017` startup | partial | the `_damage` collision parts off, the camera hook; its collision not moved |
| `0x00404610` | `Ba0017` teardown | translated | Rust drop |
| `0x00404A80` | `Ba0017` hits | partial | the base's hit handling; the bell takes none in R-00 |
| `0x00404AA0` | `Ba0017` update | translated | action 0 `0000` once, action 1 → `0x00404800` (`props::bell_tick`) |
| `0x00404800` | `Ba0017` action 1, the fall | translated | `0001`; bones `0x005`.. pulled toward Raiden's x / z by 0.1 in frames (40, 290] (`props::bell_tick`; children *inferred*) |
| `0x00404680` | bone pull | translated | `props::bell_tick` |
| `0x00404670` | `Ba0017` fall request | translated | `Bell::fall` |
| `0x00404990` | `Ba0017` reset | translated | `Bell::reset` (effects stopped, action 0, the bones back on the motion) |
| `0x00AAFF30` | `Ba0012` ctor | translated | `TOWER`: nothing of it moves in R-00 (constant motions, one mesh) |
| `0x00AB8D90` | `Ba0012` destructor | translated | — |
| `0x00AAFF90` | `Ba0012` type | documented | — |
| `0x00402820` | `Ba0012` startup | documented | 400 hit points `+0xB30` / `+0xB34` |
| `0x00403910` | `Ba0012` teardown | documented | — |
| `0x00403C70` | `Ba0012` hits | documented | `0x00403A90` + the `HASHIRA1..4` links |
| `0x00403A90` | `Ba0012` hit records | documented | RAY01's blows (kinds ≠ 0 / 1 / 2 / `0x1B0` / `0x147`) → action 1, hit points down; at 0 the `_BF` → `_AF` mesh swap (absent in R-00's model) |
| `0x00404180` | `Ba0012` update | documented | action 2 while RAY01's action 0x2B with `+0x1FF4` (never set in R-00's code); actions 0..3 |
| `0x00403440` | `Ba0012` action 0 | documented | `0000`, `0x00402AA0` |
| `0x00403E30` | `Ba0012` action 1 | documented | `0003`, EST 1, then action 0 |
| `0x00403F10` | `Ba0012` action 2 | documented | `0003`, the mesh swap, `0x00403560` |
| `0x00403490` | `Ba0012` action 3 | documented | `0001`, then hidden |
| `0x00AB1310` | `Ba0105` ctor | translated | stays a static instance: nothing in R-00 sends its event |
| `0x00AB97C0` | `Ba0105` destructor | translated | — |
| `0x00AB1330` | `Ba0105` type | translated | — |
| `0x00405740` | `Ba0105` startup | translated | the `SubPhaseSlot` (channel 0x3B); no R-00 effect |
| `0x00405790` | `Ba0105` teardown | translated | — |
| `0x004056B0` | `Ba0105` event | partial | `_bridge_start` → `0100`, collision off; no R-00 data names it (not ported) |
| `0x00D59630` | `btl_ray02_2_start` script | partial | the bell's fall / reset (`props::bell_tick`) and the arm-QTE start; the run camera's look points (`+0x3F10`, `0x004F9DC0`) and the 908a landing not |

### Blade Mode cutter and debris (`Pl001c`, `ModelCutCtrl`, `BehaviorDebris*`)

| Address | Name | Status | Notes |
|---|---|---|---|
| `0x00BB9F50` | slash cut set-up | partial | the plane matrix (`player::blade::plane_frame`); `DAT_01D618B4` / `DAT_01D618B8` = the clipped line's middle x / y × 1/900 (`DAT_01649564`), written every call (`player::blade::setup_offset`, kept on `Et0006::slash_offset`; read by `0x00BBB050` after a stroke); the rest of the `DAT_01D61850`.. block (on flag, the plane matrix copy `+0x10`, `+0x18C` → `..A0`, mode `..A8`) not |
| `0x00B93000` | cut request to the blade | translated | `0x005EE330` on Raiden's blade |
| `0x005EE330` | blade: arm the cutter | translated | matrix `+0x880` turned 90° about the normal, mode, `+0x984` (`CutCommand::cutter`) |
| `0x005EDD30` | `Pl001c` startup | ported | flag `+0x4C0 \|= 0x10`, `+0x640 = 1`; matrix `+0x880` identity, `+0x8C0..+0x8CC` 0, action 0; table `+0x8F0..+0x964` from globals / 1.0 (read only by actions 2..9, not reached in R-00); `+0x97C = 1`, `+0x984 = 0`, `+0x8DC = 0`, reach `+0x980 = DAT_0164544c` |
| `0x005EFB40` | `Pl001c` update | ported | `0x00A8B7F0`, switch on action `+0x618` (0..9), vtable `+0x64`. R-00 reaches 0 and 1 only: the arm calls (`0x005EE330`) come from Raiden (`0x00BB9F50` → `0x00B93000`); the other callers (`0x008698C0` via `0x00874F80`, `0x008AABC0` via `0x008B6240`) and actions 2..9 are outside R-00's reachable set |
| `0x005EE4D0` | `Pl001c` action 1 | ported | placed at the matrix, `0000` at the world / player rate ratio (`in_cutter_boxes`) |
| `0x005EFBF0` | `Pl001c` attack volumes | ported | shape 3 hits → the cut request (`+0x94`, matrix, reach `+0x980`, 30°, mode, force); the request sits on the attack collisions built by `0x00A9F960` (`+0x7A4`, shape byte 0/1/2/4 → `0x00D7DF90` / `0x00D7DEA0` / `0x00D7DF40` / `0x00D7DEF0`), the overlap with bodies is the collision world's (`0x00D7xxxx`) and is not ported: every box in reach |
| `0x005EFA10` | `Pl001c` hit callback | documented | signals 0x13 / 0x14 (first hit, datsu target) |
| `0x005EDB20` | `Pl001c` action 0 | documented | while substate `+0x61C` = 0: matrix `+0x880` identity, `+0x8C0..+0x8CC` 0, substate 1 (idle) |
| `0x005EEA90` / `0x005EECC0` / `0x005EEFB0` / `0x005EF290` | `Pl001c` actions 2..5 | not in R-00 | substate 0 counts `+0x8DC` down by `DAT_0163b5e0`; substate 1 takes Euler angles of `+0x880`, places via vtable `+0x7C`, plays motion 5 / 4 / 7 / 8 (`0x00AA4080`, blend `DAT_0163b73c`); substate 2 ends on motion end or `+0x8D0` and returns to action 0 |
| `0x005EE7B0` / `0x005EDF80` / `0x005EF570` / `0x005EE0F0` | `Pl001c` actions 6..9 | not in R-00 | 6 same pattern as 2..5; 7 copies the owner's camera matrix (`0x00C13920`) into `+0x10` and offsets it by `DAT_0163d824`; 8 / 9 not read |
| `0x00A1CD90` | `ModelCutCtrl` job stages | replaced | 22-stage switch on `+0x18` (one stage per call: plane setup, vertex split `0x00A1A840`/`0x00A1A890`/`0x00A1A770`/`0x00A1A730` passes, cap `0x00A1BCD0`, piece data `0x00A1B750`, then `0x00A1C910`); aborts through `0x00A1A050` when the object vanished. DEVIATION: `mgrr-cut` slices in one call (deviations §9) |
| `0x00A1A540` | `ModelCutCtrl_execute` | replaced | `mgrr_cut::slice` |
| `0x00978340` | `MeshCut_cutModel` | replaced | `mgrr_cut::slice` |
| `0x00977DD0` | `MeshCut_createCutMeshData` | replaced | `mgrr_cut` |
| `0x00A1C910` | `ModelCutCtrl_createCutObjects` | ported | `blade::apply_cuts` spawns the halves; game-work part/hit counts in `combat.rs`; object `0xD024F` (`sd024f`) sets phase flag `0x38`; achievement `0xD` replaced |
| `0x00A1BAF0` | `CutModel` / `CutParts` creation | partial | object `0x42000` per piece (`pieces::spawn_piece`) |
| `0x00A1C790` | cut faces → effects / parents | partial | per piece `0x00A1C5B0` (`blade::cut_face_effects`); parent links not |
| `0x00A1C5B0` | `ModelCutCtrl_callCutFaceEffect` | partial | call 0 per cut face and piece at its point along its normal; the face's attribute `+0x64` / value `+0x60` not traced |
| `0x00D8B880` / `0x00A1C430` / `0x00974900` | cutter, cut request, box state | translated | `CutCommand::cutter`, `in_cutter_boxes` (any box cut) |
| `0x00973B50` / `0x00973A70` / `0x00973720` / `0x00973570` / `0x00D91DC0` / `0x00D91D90` | box vs cutter | translated | `mgrr_cut::cutter` (`box_state`, `face_in_reach`, `Obb::from_box`, `crosses`, `touches`) |
| `0x00A0F9D0` / `0x00A0F740` / `0x00A1A1F0` / `0x00974AA0` | WMB cut data, boxes | translated | `mgrr_cut::wmb::CutData` (tables 7 / 8 of the `+0x6C` section) |
| `0x00970120` / `0x00971360` / `0x00970600` / `0x00971ED0` / `0x00973EE0` / `0x00973C90` / `0x00971FC0` / `0x00A0F440` / `0x00A0F390` / `0x009740F0` | cut parts, part / box / group states after the cut | translated | `mgrr_cut::wmb::{CutPart, part_state, CutData::box_state, fold_groups}` (all-on-plane box → 3, group stays 3) |
| `0x009773C0` / `0x009772A0` / `0x00976060` / `0x00974F40` / `0x00980430` / `0x0097BAF0` / `0x0097E810` / `0x0097CDD0` / `0x009764D0` / `0x00976410` / `0x00976320` / `0x00975270` / `0x009751A0` / `0x009753E0` / `0x00975200` | piece build: pieces per cap mesh and side, slots per cut group and side, models by parent links | partial | `CapGroups::uncut_models`, `SliceResult::whole` (uncut clusters: own side-3 model); cut groups' per-slot models not ported (`docs/blademode.md` Slicing 10) |
| `0x00976640` / `0x0097A2B0` / `0x00976C70` / `0x00975AE0` / `0x00975790` | re-cut data: cap clusters (piece's cap mesh, view material, cap mesh `+6` bone set), new cap-mesh lists (chain clusters then caps), batch arrays | documented | caps tagged with a cluster of their own list (`mgrr_cut::slice`) |
| `0x00A13390` / `0x004FBD80` | model radius | translated | `mgrr_cut::wmb::model_radius` |
| `0x009FD240` | cut control creation | partial | `objects::load_cuttables` (cut data; stage models have cut depth `+0xCC` = 0, so no radius test); pieces under radius 0.1 are not re-cut (`pieces::MIN_PIECE_RADIUS`); `+0x4A0` bit 3 (clears `+0x364` 0x400000) not |
| `0x00A0FDC0` / `0x00A1B750` | piece model data setup (from `0x00A1CD90`) | documented | copies `+0x90..+0xC4` from the parent; `+0xC8` parent, `+0xCC` parent depth + 1, `+0xD0` a global cut serial, `+0xD8` = parent `+0x90` > 0 |
| `0x00AA94C0` | stage object init, `_param.bxm` | partial | `objects::ObjParam`; `CutZanMode` used, the Zandatsu target marker / carry / keyframed not |
| `0x00A8F780` | receive cut (`CutZanMode`) | translated | sword swings (unforced, *inferred*) skip `CutZanMode` objects |
| `0x0092B680` / `0x0092BCD0` / `0x0092AEB0` | `DRInfo` damage / update / commands | translated | `damage_rigid::DamageWork` + `blade::object_damage` (2026-10-19: every command word in the exe order as substrings: `MDEL` 4 / 6 chars, `DELAL`, `DEL` (5 chars, hex seconds × 60), `COMnn` → `CommandList` (`ALF` / `RECONST` / `HITDYNA` / `DYNA` / `GR`), `RTIME` (rand frames), `TIME`, `CUTOFF`, `BULLET` / `PL` / `EM`; per-frame hit list with the 20-frame lock counted inside `0x0092B680`; a timer from the next level's commands stops the damage carry; level meshes shown / hidden per level). Body operations (`ColList` per level, motion 4, dynamic, `+0x1FE`) are events only; the entry `+0x24` flags have no load-time source in the exe (0); no R-00 hit source wired |
| `0x009287C0` / `0x00928830` | level hit points / `EffKt` | translated | `DamageLevel::hp` (500 default), `eff_kt` |
| `0x009408B0` | debris: Blade Mode end | translated | `debris::DebrisManager::blade_end` |
| `0x00941A90` / `0x00942E00` / `0x0093E4F0` | debris: add handle, slot set-up | partial | `DebrisManager::add_handle` (wait, `addFrame`, centre at add = the added piece's position, `0x0093E110` → `0x005D9B40`; on success the slot's pieces without fade / set life restart their age, applied in `debris_tick`) and `debris::param_class` (the id remaps); not: the room, `+0x80` = 30, `+8` = 300 under `0x00D466F0`, the class-change re-pick, the closed flag `+0xA4` and the 12-entry id list of `0x00942E00` |
| `0x00943400` / `0x00941F50` / `0x009423C0` / `0x0093EB30` / `0x0093ED00` / `0x0093F4B0` / `0x009422F0` / `0x00941E50` | debris: slot frame | partial | `DebrisManager::update`; the VR branch `0x0093FBB0` and the `+0x78` keep-life case not |
| `0x00944030` / `0x00943B10` / `0x00943DC0` / `0x00943E80` / `0x00944300` | `DebrisExplodeParameter` | translated | `debris::DebrisParams` (`DEBRIS_CLASSES`) |
| `0x005D84F0` | debris set life | translated | `Piece::set_life` |
| `0x005D9490` / `0x0093EFC0` | debris explode | ported | explosion: an attribute request through `0x009EC4B0` (call id 0x400 at `+0x2C`, owner, position, up (0,1,0)); EffectAttr call 1024 picks the effect per class; no sound posted. The id lookup `0x00A4A2D0` always returns 0, so there is no stage remap. Position: the rigid body's (`0x00916D50`) when it has one, else `+0x40`; the port uses the piece's bounds centre, which is its body centre. Also `+0x8FC` = 1, the hit record reset (`0x009DBCF0`) and effect controller `+0x44` (`0x009D18A0`), which have no port counterpart since a piece despawns |
| `0x005DF3A0` | `BehaviorDebrisBase` startup | partial | timers, the `_DEB0` alpha, the body (`0x00923FF0`); self-explode timer ported (`blade::debris::SelfExplode`: spot-clear → `+0x890`=1, `+0x900` = 3.0 + 0.1 × rand(0..10), ExplosionSlot signal 0x1E); DiscreateSlot (signal 0x1F, 8-byte slot at `+0x908`, connected through `0x00D89EC0`) not ported: no 0x1F emitter found (searched `0x00A0F000-0x00A20000`, `0x00BC0000-0x00BE7000`) |
| `0x005DDA00` | `BehaviorDebrisBase` update | partial | timer `+0x958` → `0x005DC340`; timers `+0x948`/`+0x94C`; `DAT_01B372F8` set: delete all; `+0x928` set: return early. Life: `+0x920` → `DAT_0163d2f8`; ids from `0x009F9400` → `DAT_0163b75c`; `0x005D9DB0` ids 0x20030 / 0x20180 / 0x20190 → `DAT_0163c7b4`, 0x2022F → `DAT_0163b618`; `+0x89C` overrides with `+0x924`. Fade alpha = 1 − (age − (life − `DAT_0163b740`)) × `DAT_0163b5e4`; collisions off at alpha ≤ `DAT_0163bad8` (`0x0091ADF0`); alpha written to the child meshes. Explode branch (`+0x890`): `0x005D9490` at `+0x900`, deleted at `+0x900` + `DAT_0163d370`; `+0x894` deletes; `_DEB0` fade `+0x8E0` −= `DAT_0163dba4`. Ported: per-id lives (`blade::pieces::debris_life`: weapons 3, enemies 180 / 10 / 3, others 10), fade, collisions off, removal (`blade::step_pieces`). Not ported: the `+0x920` 6 s life and `+0x924` override (writers not traced), explode branch, `_DEB0` fade, timers, delete-all, child alpha; age `+0x884` ≥ `+0x900` → explode once (`0x005D9490`, `+0x8FC`), delete at `+0x900` + 7.0 (ported) |
| `0x005D9DB0` | debris life | translated | 10 s (`DEBRIS_LIFE`; setting *inferred* 0) |
| `0x005E1870` | debris activation push | ported | `pieces::cut_push` + `gate_push` (the hull vs the fixed stage); the id-listed contact nudges (`0x009F9460` family) are for ids not cut here |
| `0x005D95E0` | mean cut-face normal | ported | normalised mean of the piece's non-zero cut-face normals, (0, 1, 0) with none; the push goes the other way (`blade::pieces::face_push`, `CutFaces`). The exe keeps the face list per mesh part; the port keeps local planes and drops an old face from a half with under 3 vertices on it (*inferred*) |
| `0x00923FF0` | debris body build | partial | friction / restitution / damping / min mass (`blade::physics`); the parts' masses not: per part (0x18-byte entries, bone matrix from `+0x350`, 0xB0 stride) the shape is built by `0x008FAC40` / `0x008FACA0` and a per-part value (stack `+0x2A0`, filled by those calls) is summed; the body mass slot (zero or less → no body) goes to the mass-properties call `0x010615C0` with convex radius DAT_0163cce0 (0.01); the resulting mass is clamped to DAT_0163d194 (0.05) and friction is DAT_0163b5e4 (0.5). Which stack slot feeds the mass is aliased in the decompile, so `DENSITY` stays inferred |
| `0x005E04A0` | `BehaviorDebrisObject` startup | partial | per-id cases not R-00; early return for ids 0xE0040 / 0xE00D4 / 0xE0048 / 0xE005C / 0xE0121; word 0x225 = 1 for ids passing `0x009F94A0` / `0x009F9460` / `0x009F9480`; clears debrisFall state words 0x25D / 0x263, words 0x25E / 0x25F = `DAT_0163ec0c`; word 0x1A4 = (id == 0x20010). The `+0x880` gate has no writer found yet |
| `0x005DDE10` | `BehaviorDebrisObject` update | partial | → `0x005DDA00`; ids 0x20010 / 0x20140 / 0x20030 with `+0x880` set → `0x005DCDE0`; id 0x30330 with `+0x890` and `+0x7B4` set, age ≥ `DAT_0163d214` (1/6 s) and `0x00916970()` == 0: explode timer `+0x900` = age + rand(0..1) × `DAT_0163b728` (0.1). `0x005DCDE0` (debrisFall): once, a ray from the piece down `DAT_0163cf78` (30) on collision class 0x12 "debrisFall" stores the ground height (`+0x990`, hit flag `+0x994`); later, while unkeyframed and below ground + `DAT_0163b7d4` (0.2), the piece is put on the ground and each body's vertical velocity scaled by −1 (`DAT_0163b73c`) × `0x00915EE0()`. `+0x7B4` is the body (Havok wrapper: list `+8`, count `+0xC`, 0x18-byte entries); `0x00916970` = 1 when any of its rigid bodies has a collision layer (`+0x2C` & 0x1F) other than 0x1F; `0x00915EE0` → `0x00913530` = the motion's linear damping (`hkHalf` `+0x194`; 0 for debris), `0x00916D50` = the centre of mass (`+0x140`), `0x0091A5E0` / `0x0091A620` = get / set linear velocity (`+0x1B0`, ignored for fixed motion 5). Startup `0x005E04A0` clears `+0x98C` and may take the floor from the source object (`+0xBC` / `+0xC0`, under `0x009F8D30()`); no `+0x988` writer found. Port: `blade::debris_object` (`DebrisFall`, `debris_object_tick`: ray against the fixed stage, the snap moves the body so its centre of mass is on the floor (deviation), vy × −0 ; early explosion with the gate = the piece's collisions off, *inferred*); not: the source-ground floor |
| `0x00918D40` | apply linear impulse | replaced | Rapier `apply_impulse` (`PiecePhysics::apply_impulse`) |
| `0x0118F7B0` | `hkpRigidBodyCinfo` defaults | replaced | Havok; values in `blade::physics` |

### Enemy cutting (`CutInfo`, `Em0010_cutEvaluate`) and the combat log: 37 translated, 11 partial

| Address | Name | Status | Notes |
|---|---|---|---|
| `0x00A105C0` | `CutInfo.bxm` reader | translated | `enemy::cutinfo::CutInfo::parse` |
| `0x00A10300` | `Box` record | translated | max / min, index at `+0x20` |
| `0x00A10470` | `ClsInfo` record | translated | clusters name box *slots*; state 0 for the named boxes (`BoxStates::whole`); the vertex mapping is not ported (bind-position membership instead) |
| `0x00A101D0` | box state array | translated | states start at 2 |
| `0x00A10040` / `0x00A10000` | box state / listed by index | translated | `BoxStates::state` / `listed` |
| `0x00976700` | piece box states | partial | `BoxStates::split` (crossed = the plane parts the box's vertices) |
| `0x00A91D70` | three bit sets | translated | `damaged` / `gone` / `present` |
| `0x0043F830` / `0x0043F860` | damaged / gone | translated |  |
| `0x00B392C0` | `Em0010_cutEvaluate` | translated | `cutinfo::evaluate`; motion flags 5 / 6 and `+0xE94` read as 0 |
| `0x00B353C0` | body kind `0x4D` | translated | `EvalContext::kind_4d` |
| `0x00ACF1D0` | pieces to classes, main piece | partial | `cutinfo::main_piece`; the `+0x20` priority and the instance lookup not |
| `0x00B39E70` | no body piece: dies | translated | `cut_whole` |
| `0x00B4C530` | cut kind to reaction | translated | `Soldier::cut_reaction_for`; `0xA0020` / `0x60007` as the light hit / `SetWait` |
| `0x00B3EE20` | `0xA001A` leg cut | translated | `0x364` / `0x48F`; the reaction-time test `0x00B3B110` not |
| `0x00B3F0B0` | `0xA001B` / `0xA001C` arm cut | translated | `0x379` (mirrored for `0xA001C`) |
| `0x00B2F830` / `0x00B2FAA0` / `0x00B2FB40` | `0xA001D` / `0xA001E` / `0xA001F` | translated | `0x4E9`, `0x4EC` / `0x4EB`, `0x4EE` |
| `0x00B35B80` | soldier cut entry | partial (gate: `blade::cut_gate::soldier`) | traced 2026-10-12: `allowed` = the cut control `+0x370` `+0xC` is 0 (soldiers: 1 from the init `0x00B53390`, never cleared in Em0010), or Raiden in Blade Mode (`0x00AC82F0` = slot 203) with a slow mode (`0x00AC8350` → `0x00B8C050`: context `+0x528`, set at Zangeki entry for normal / strong / chance), or record `+0x8C` & 0x600 / `+0x90` & 0x40000 / 0x20000 (the last strips the armoured types' pieces). Needs the cut test `0x00AC8CD0` (`0x00A9F890`) and record `+0x94`; when not allowed only soldier `+0x810` (0: `0x00A91E90`, no other writer) would still cut through bone 0 (`0x00A8E680`; its 0.2 argument is unused). Cut → `0x00AC8D00`, vtable +0x1EC, +0x198(.., 0x100), return 1; refused → 0: the intake `0x00B5CCC0` gives the record to `0x00B53330` (ordinary damage). Not ported: armoured types `0x20150` / `0x20152` / `0x20170`, the `+0xDDC` 0x8000 facing refusal |
| `0x00AC8CD0` / `0x00A9F890` / `0x00A1B020` | cut permission | partial | 2026-10-19 `mgrr_cut::permit`: `0x00A1B020` (ECX = the cut control, arg 1 the object): owner ready (`+0x4F0`, `0x00C1D6C0` = 0, `0x00A7C7E0`, `+0x4C0` bit 0), model data `+0x14`, no cut job `+0x10`; forced (cut request `+0xDC`) passes; else refused when the cutter id (record `+0xF0` / request `+0xE0`) equals model data `+0xD4`, when word 0 (cut-off, `DRInfo` `CUTOFF`, `0x00AC8E10`) ≠ 0, or when the allow word `+4` (selector record `+0xEC` / request `+0xD8` = 0) / `+8` is 0. Stage objects (`0x00A8F780` → `0x00A8E5D0`, force 0) honour `CUTOFF` (`CuttableInstance::permits_cut`). `0x00A98220` = the permission alone. Enemies (2026-10-19, `enemy/cut_permit.rs`): soldiers `0x00B53390` cut on, `SetType` 0x14 → `0x00B4DA50` cut off; later Em0010 writers off `0x00B2F010` / `0x00B2F940` / `0x00B2FA30` / box `0x00B3B6F0`, on `0x00B3BB60` / `0x00B358D0` step 0 (not dispatched live); Gekko and RAY have no writer, RAY no `0x00AC8CD0` caller (scripted free cut). `Enemy::cut_permit` gates combat's soldier / Gekko entries. `0x00C1D6C0` = a scene event playing (`DAT_01BE9F94`, `SceneEvent_task` `0x00C30000`), `0x00A7C7E0` = process `+0x28 & 3 == 0`. Not traced: the Pl001c record's `+0xEC` / `+0xF0`, model data `+0xD4` writer |
| `0x00AC8710` | kill registration | partial | `GameWork::kill` once per enemy; class / kind counters not |
| `0x00C1B650` / `0x00C1B6E0` / `0x00C1B7F0` | game work hit / part / kill | translated | `crate::gamework` |
| `0x00C2C2D0` | chain timer | translated | 6 s, kills summed, best hits |
| `0x00C2C580` | game work frame | partial | only the chain (`0x00C2C2D0`); the stats blocks not |
| `0x00C42A90` / `0x00C42AA0` / `0x00C1B8C0` / `0x00C42AB0` / `0x00C1B070` | readers, frame clear | translated |  |
| `0x00CB5D80` / `0x00D2B040` | `cChainCombo` | translated | `mgrr_ui::chain::ChainCombo` |
| `0x00D2A690` / `0x00D2A6E0` | `cChainComboParts` create / setup | partial | intro effect parts not drawn |
| `0x00D2AC60` | parts update | partial | `0x00CB33D0` on the root not |
| `0x00D20FD0` | `cChainComboBase`: load `hud0039` | translated |  |
| `0x00D21060` / `0x00D13210` / `0x00D13620` / `0x00D137D0` | numbers | translated | label type-on shown at once |
| `0x00CEAD40` | number-change glitch | partial | not drawn |
| `0x00CB5C60` | hidden-HUD blink | partial | the flag is never set |
| `0x00CA84A0` | HUD number format | translated | `results::hud_number` |

### RAY's armour and part QTEs (`Em0200`, R-00) — 6 / 11 translated, 5 partial

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00AE9BD0`, `0x00AE9CA0`, `0x00AE9D70` | part-QTE window openers (head / right leg / left leg) | translated | `Ray::open_qte`: 10-frame delay (0 when the pool broke now), 60 frames, world slow (60, 0.01), phase flag 0x2D, skipped when the part's cuts are done; the glow effect `+0x1B10` not |
| `0x00AE9EA0` | window countdown | translated | `Ray::tick` |
| `0x00AEDAA0` | QTE area while the window is open | translated | `Ray::qte_area`: kinds by the cut bits `+0xDC4`, radius 200 / height 100 in `boss_tick` |
| `0x00AE8F30` | RAY's cut callback (vtable `+0x150`) | translated | `Ray::part_cut`: events 0x12–0x19 → actions 0x32–0x35 |
| `0x00AFB7A0` | severing (actions 0x32–0x35) | partial | `Ray::sever`: reaction units `0xC2`–`0xC5`, mesh swap, the debris object; effects `0x110`–`0x113` of the other regions and the action-5 requests not |
| `0x00AFFFF0` (part) | outcome in the think | translated | `Ray::part_done`: effect `0x36`, scar mesh, cut bits; the armour back when not cut |
| `0x00AEF8F0`, `0x00ACF8B0`, `0x00ACA990` | `RayArmorDebris` init, attach, bone copy | partial | `boss::spawn_debris`: baked at RAY's bone (one bone per object), a fixed piece riding it; its collision parts and `+0x87C` not; `0x00ACA990` itself is `obj_base_ac2::PartsModel::attach` (translated) |
| `0x00BF75D0` | Raiden's QTE-area mapper | partial | LT pressed in a type-4 area → (bone, event); the `+0xF5C` ≤ 14 test not |
| `0x00BB75F0` | `ZangekiOnParts` enter | partial | part type by bone (stand bone kept) |
| `0x00BFFF20` | `ZangekiOnParts` execute | partial | `Stage::PartQte`: units `0x52E` / `0x52C` / `0x530` / `0x531` / `0x52D`, Blade Mode on the part, kick SE; the stand point (target root), `Et000d` camera, the `+0x87C` end, EST `0x45` and the start-pos check not |
| `0x00B7A1F0`, `0x00A92820` | Raiden's set position / rotation (vtable `+0x7C`) | translated | read to place Raiden; the port writes `body.pos` / `yaw` |

## Jetstream Sam (`Em0020`, R-00, 14c) — 17 / 34 translated, 15 partial, 2 not started

`crate::enemy::em0020`, `radio::pa50_script`; `docs/bosses.md` "Jetstream Sam".

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x004377C0` | R-00 think | translated | 3000 hit points every frame, the finish check, the duel clock `+0x123C` (Raiden's `0xC9`..`0xCB` → `+0x120C` not) |
| `0x00438910` | update | partial | the clock `+0x14CC`; the side `+0x1104`, the HUD feed `0x00CAD2A0`, `0x00435CB0` / `0x0041D320` not |
| `0x004357E0` | startup | partial | the marks from parameters `0x57` / `0x58`; the rest of the fields not |
| `0x0041FF10` | proxy | translated | capsule 2.0 / 0.5, gravity × 0.5 |
| `0x00420B80` | request | partial | the R-00 wait rule, the draw detour `0x1000B` / `+0x1088`; the per-group state flags, `0x80008` counters and the camera / event side effects not |
| `0x00438A80`, `0x00439190` | think / execute dispatchers | partial | the ids R-00 reaches (table in `em0020.rs`) |
| `0x0041DD40` | distance band `+0x1108` | translated | `Sam::bands` |
| `0x00418510` | the taunting is over | translated | `Sam::time_up` |
| `0x004215F0` | idle think | translated | incl. the duel branch |
| `0x00437160` | battle-wait think | translated | turn / picker / back to idle / the dodge branch (`DAT_01B7B914` taken as clear) |
| `0x0041D7E0`, `0x0041BE30`, `0x0041D320`, `0x00438910` (side) | under attack, dodge choice, probes, Raiden's side | partial | probes cast every tick (exe: one per 5 frames); the wall leap's camera gate *inferred*; the duel's `0x80007` not |
| `0x00429D20`, `0x0041B990` | the wall leap `0x30021`, Raiden's duel repel `0xF3` | translated | `Sam::leap_step` (extra pushes `+0x1270` / `+0x12A0` left out), `Controller::duel_repel` |
| `0x0042DC20`, `0x0042DCD0`, `0x0042DE10`, `0x0042E1C0`, `0x00427FF0`, `0x0042DB90`, `0x00434A80`, `0x00434BD0` | dodges, cornered, dodge slash and their thinks | translated | `Sam::dodge`, `think_dodge` |
| `0x004213B0`, `0x0041EE70` (part) | hit hook, lethal arming | translated | the grabs, the knock-back `0xC9` and `+0x121C`, the duel's `0xF3` |
| `0x00425270`, `0x004253F0`, `0x00430500`; Raiden `0x00419ED0`, `0x0041A0D0`, `0x0041C230` | the grabs, both sides | translated | `em0020::Grab`, `enemy::sam_grab` (placement anchored at the grab's start, *inferred*) |
| `0x00D51AB0`, `0x00D67150` (step 4) | the duel's end | translated | `radio::pa50_script`: ev0042 then the title (phase `0xF07` not ported) |
| `0x004374D0` | turn think | translated | the `+0xAA0` test read as the angle (*inferred*) |
| `0x00436300` | taunt think | translated |  |
| `0x00421B90` | sheathe think | partial | near → wait; Raiden's `+0x354` / `0x00416D50` tests not |
| `0x004334E0` | attack picker | translated | R-00 branches (flag 0x10 clear and set) |
| `0x00426830`, `0x00426760` | finish-soon / duel pickers | translated |  |
| `0x00422950` | back to idle | translated | `Sam::leave_to_idle` |
| `0x00432480`, `0x0041DA40`, `0x00422F50` | the finish | partial | Raiden's life / clock / distance; his states `+0xB78`, `0x004183F0`, vtable `+0x14C`, the camera and the event objects not |
| `0x00434F00`, `0x0041BB20`, `0x0041BB80` | damage records | partial | hits / damage sums, knockback, strike back, the wait flinch; the Zandatsu-able guard `0x40010`, the `0x10000F` / `0x30019` grabs, `+0x10E4` / `+0x10B4` not |
| `0x00422E80` | attack result (R-00) | partial | parried → `0x40013`, `+0x1230`; hit / guarded results and Raiden's `+0x30C` feed not |
| `0x00435470`, `0x0042E9D0` | guard stance think, counters | partial | counters by band; the turn variants `0x20008` / `0x20009` and the `0x8000x` dodges not |
| `0x00430670` | flinch think | translated |  |
| `0x004273A0`, `0x00427490` | rush / rush-end thinks | translated |  |
| `0x004174A0`, `0x00421750`, `0x00421A40`, `0x00421C60`, `0x0042EB30`, `0x00423110`, `0x00421950`, `0x00420490`, `0x00417710` | idle, taunt, run-in, sheathe, guard stance, step, draw, wait, turn | translated | their units in `em0020.rs` |
| `0x00426E20`, `0x00426F10`, `0x00427000`, `0x00427150`, `0x004272A0`, `0x004274E0`, `0x00427580`, `0x004276D0`, `0x00427B00`, `0x00427C30`, `0x00428EE0`, `0x0042A6A0`, `0x0042DF40` | attacks | translated | play, track while flag 0, follow-ups |
| `0x00427DC0` | lunge | translated | 0.2 m a frame × 0.95 on frames 89..110 |
| `0x0041B310` | rush loop | partial | the 180-frame rush toward Raiden's point; the `em0020_fireSlash` ground check not |
| `0x004277E0`, `0x0042E600` | combo end, hop | partial | their first / last units |
| `0x004280D0` | dash | partial | straight, not the spline |
| `0x0042FDD0`, `0x00430030`, `0x00430290`, `0x004306B0`, `0x004307C0`, `0x00430D10`, `0x0042C180` | counters, flinch, knockback, recover, parried | translated |  |
| `0x00D51790` | `pa50` sub-phase script | partial | `em0020/battle2.rs` decides the steps, `radio::pa50_script` applies them: half life, the duel flag, Raiden at 1; the camera (`0x00A4D790`) and Raiden's `0x00D44940` / `0x00B8A040` not |
| `0x00D47A60`, `0x00D47AA0` | `pa50` steps | translated | flag 0xE once `0x0041DBB0` holds |
| `0x0041DB20`, `0x0041DBB0` | after the finish; fight 2 over | translated | `start_after_finish`, `second_fight_over` (Raiden's vtable +0x1FC taken as true) |
| `0x004198F0` and the `0x2000xx` handlers | paired events with Raiden | not started |  |
| `0x7xxxx`, `0x1000xx` | QTEs, guard breaks | not started |  |

### Sam: the exe-order ports over `SamOps` (batch 13)

`em0020/ops.rs` holds the engine calls as the trait `SamOps` (plus a recording mock) and
Sam's fields as `Work` (named by offset); the modules below keep each function's control
flow and call order. Not wired into the live `Sam` (he is not reached in R-00 beyond the
finish grab). Notes on the exe's own oddities, all ported as found:
`0x00422050` steps 0..1 fall into step 2 (unit `0x27` replaces `0x2E` in the same frame);
`0x0042A770` / `0x0042AA10` jump from step 1 to 4 when `0x45` ends (steps 2..3 unreachable);
`0x0042BFC0` step 2 sets the step back to 1 (`0xF3` replays while `+0x10E4` counts);
`0x0042DFF0` makes no update call and adds `+0x90` × (5, 0, 0) to `+0x50`;
`0x004290A0` picks the other wall point on later runs; the timers test `>= 0` (Ghidra's
`0 < f != (f == 0)`).

| Address | Status | Rust |
|---|---|---|
| `0x004170E0`..`0x004171A0`, `0x00417250`, `0x0041BA60`, `0x0041C610` / `670` / `6D0`, `0x0041D070`, `0x0041D5B0`, `0x0041D5E0`, `0x0041D610`, `0x0041D700`, `0x0041D980` | translated | `em0020/fx41.rs` |
| `0x0041D210`, `0x0041DC50`, `0x00420530`, `0x0041DE60`, `0x0041E8D0`, `0x0041F350`, `0x0041F500`, `0x0041EC40`, `0x00420150`, `0x004202B0`, `0x00422050`, `0x004222A0`, `0x00422E80` | translated | `em0020/setup3.rs` |
| `0x00418280` | translated | `helpers41::init_fields` (the four w words are uninitialised stack in the exe) |
| `0x0041A4D0` | translated | `player/controller/sam_struggle.rs` `pre_think` |
| `0x0041A530` | partial | `sam_struggle.rs`: camera / HUD calls and the same-frame end test after a unit start not built |
| `0x004229C0`, `0x00422DB9` | translated | `em0020/leap.rs` `leap_arc` / `land_tail` (the arc point's stores checked in the listing: the decompile's zeros are the zeroed out buffer) |
| `0x00428880`, `0x00428D30` | translated | `em0020/leap.rs` |
| `0x004290A0` | translated | `em0020/wallrun.rs` |
| `0x004206E0` | partial | `attacks::SLASH_WAVE` (constants); the spawn point / aim math over the euler matrix not |
| `0x0042A770`, `0x0042AA10`, `0x0042AD40`, `0x0042B810`, `0x0042BAE0`, `0x0042BE00`, `0x0042BFC0`, `0x0042C740`, `0x0042C800`, `0x0042DFF0`, `0x0042E3D0` | translated | `em0020/attacks.rs` (`0x0042AD40`: the glide vector store is register-mangled, read as (0, 0, 1) turned by his yaw) |
| `0x00425760` | partial | `em0020/finish2.rs` `think_struggle`: the effect point (Raiden's `+0x1190` bone 0 + 0.5 m through its euler round trip) is the caller's |
| `0x004259F0`, `0x0042C560`, `0x00432D20`, `0x00433120` | translated | `em0020/finish2.rs` |
| `0x00430F60`, `0x004312B0`, `0x00431610`, `0x00431700`, `0x00431A80`, `0x00431AE0`, `0x004320F0`, `0x00435DC0`, `0x00D51790` | translated | `em0020/battle2.rs` (`radio::pa50_script` applies `0x00D51790`'s steps; one Rust copy since batch 14) |
| `0x004357E0` | partial | `battle2::startup_params` (the parameter tail) and the lock latch; the field init and lock-on registration not |
| `0x00425EB0`, `0x004378A0` | documented | not ported (attack collisions; hit intake) |

## Front-end, saves, HUD (subsystem 17)

| Address | Name | Subsystem | Status | Notes |
|---|---|---|---|---|
| `0x00990D40` | `cGameOverNormalMenu` init | game over | translated | `gameover0000`, entry nodes 11..13 / 21..23, states 2 / 1, `bgm_Mission_Failed_Enter2` (`mgrr_ui::pause::GameOverMenu`) |
| `0x00990EC0` | game-over entry state | game over | translated | state 0 focused / 1 not, then layout state 4 |
| `0x00994150` | pause description line | pause | translated | `PAUSE_MSG_xx` by entry type on node 1, state 5 |
| `0x009940C0` | pause cursor states | pause | translated | per entry: state 0 under the cursor, 1 elsewhere (play / jump to end) |
| `0x00994EF0` | menu: slot of an entry type | title | translated | `TitleMenu::slot_of` |
| `0x00999D20` | message window kind states | message window | translated | yes/no 1+5, OK 2+5, yes/cancel 7+5 |
| `0x00999DA0` | message window cursor | message window | translated | state 5 then 1 / 0 (7 / 6) |
| `0x00999E10` | message window opened | message window | not started | `0x00D389F0` effect / sound requests 0x15 / 0x17 / 0x19 / 0x1A / 0x1C |
| `0x00999FA0` | `cMessWindowCtrl` update | message window | translated | left/right toggle, decide, cancel → NO then close; result cursor + 1 (`mgrr_ui::messwin`) |
| `0x009A2600` | `cGameOverNormalMenu` update | game over | translated | fade 0.066 / frame, up / down, RETRY at once, TITLE asks 0x35; mouse hit tests not ported |
| `0x009A5060` | `cPauseMenu` init | pause | partial | story list RESUME / HELP / OPTIONS / TITLE / RESTART; VR / chapter variants and the chapter-name block (`0x00C1B9A0` +0xA0) not ported |
| `0x009A5400` | `cPauseMenu` input | pause | translated | wrap, decide per type, cancel → RESUME, pause key closes |
| `0x009A6590` | title menu level 0 list | title | translated | CONTINUE / STORY / VR / COLLECTION / OPTIONS / CUTSCENES / CODECS / EXIT from the save |
| `0x009A6BA0` | title menu level 1 list | title | translated | CHAPTER / NEW GAME / JETSTREAM / BLADE WOLF / CUSTOMIZE |
| `0x009A6EE0` | title menu level 2 list | title | translated | EASY … REVENGEANCE (VH / REV unlock checks `0x009C7D30` / `0x009C7DA0`) |
| `0x009AA670` | `cMessWindow` update | message window | partial | setup (kind states, `CORE_SYS_MES_xx`, frame scaling by text), fade ±0.1 / frame; the autosave icon (messages 0xD / 0x33) not ported |
| `0x009AAC10` | `cMessWindowCtrl::open` | message window | translated | `core0002`, cursor YES except messages 8 / 10 |
| `0x009B4730` | `cPauseMenu` update | pause | translated | fade, dialogs 0x25 / 0x26, actions close / title / restart / options / help |
| `0x009B4B30` | `cTitleMenu` init | title | translated | node table, version string hidden, cursor per return phase |
| `0x009B50A0` | `cTitleMenu` update | title | partial | cursor, decide / cancel, levels, the New Game / Easy Assist / tutorial / exit dialogs; DLC dialogs 0x49 / 0x4B / 0x4C, mouse hit tests, VR / collection / chapter / options screens not ported |
| `0x009C45B0` | save: has checkpoint | save | translated | `Save::unlocks().continue_game` |
| `0x009C51B0` | save: files cleared | save | translated | `SaveData::cleared_through` |
| `0x009C6820` | save: receive record | save | partial | kind 0 checkpoint (phase + sub-phase) ported; kinds 1–3 (items, collection, customize) not |
| `0x009C7000` | save: story progress | save | translated | NEW GAME warning |
| `0x009C8990` | new game init | save | partial | difficulty, assist, checkpoint cleared; per-file records not |
| `0x00A4D650` | CONTINUE | save | translated | jump to the checkpoint's phase / sub-phase |
| `0x00C29A50` | player died | game over | partial | `bgm_Mission_Failed_Enter1`; the delay to the menu is inferred (2.5 s) |
| `0x00CDED00` / `0x00CDED80` / `0x00CDEE20` | node: play state / play unless playing / jump to end | UI layout | translated | `LayoutInstance::play_state_on`, `set_state_end_where` |
| `0x00CDF400` | layout: state done | UI layout | translated | `LayoutInstance::state_done` |
| `0x00CEA020` | `cUIEx1000` draw | UI | not started | quad sampling the frame (texel size 1/w, 1/h, states 0x67 / 0x3E); skipped |
| `0x00CEAF00` | `cCheckPointDispParts` init | HUD | translated | `core0011` state 3, hidden |
| `0x00CEAF50` | `cCheckPointDispParts` update | HUD | translated | states 2 → 0 (180 frames) → 1 (`mgrr_ui::checkpoint`) |
| `0x00D4F310` | checkpoint save | save | translated | phase + sub-phase record, save task |
| `0x00D5E5E0` | sub-phase start | save | partial | `isRestartPoint` → checkpoint (`save::watch_checkpoints`); the rest is the phase manager |
| `0x00A30800` | UI primitive → render list | UI render | partial | layer `0x67` (+ sort `0x00CB3840`), `0x69`, `0x61`, `0x3E` (subtract, sort 0); the port draws in node order |
| `0x00CB5540` | body line placement | HUD | translated | rotate to the target, end = start + d · progress |
| `0x00CCCCD0` | `cMsgPrimWork` render | UI text | translated | two glyph passes (shadow offset, mode → channel selector, colour, blend); kinds 3–5 not |
| `0x00CE4380` | text passes copy | UI text | translated | |
| `0x00CE66F0` | `cUIDrawMessage` setup | UI text | translated | passes, shadow offset f32 |
| `0x00D1FCF0` | message → glyph prims | UI text | partial | shadow offset / back buffer; the stereo sort adjust not |
| `0x00D20D90` / `0x00D20E70` | `cBodyLine` / `cBodyLineMark` load | HUD | translated | `hud0009` / `hud0008` |
| `0x00D29960` | UI parts factory | UI | translated | table `0x018B5878` (4 body line, 5 mark, 8 checkpoint, …) |
| `0x00D2A6E0` / `0x00D2AC60` | `cChainComboParts` init / update | HUD | not started | combat log `hud0039` |
| `0x00D2CFE0` | black gauge batteries | HUD | translated | (14s) + `+0x300` charged flag for the electricity |
| `0x00D3C7D0` | `cEnergyGaugeWhiteRaiden` update | HUD | translated | boot cases 1–8 with the body lines (`hud.rs`) |
| `0x00D426F0` | `cDryCellGauge2` update | HUD | partial | electricity core EST 355 while charged; the Ripper-mode variant 356 not |
| `0x00FCE3C0` | font channel selector | UI text | translated | mode 0 / 1 / 2 → (0,0,1) / (0,1,0) / (1,0,0) |

## Effects runtime (fx): esp objects, emitters, draws

The game's effect runtime (`cSceneEspManager`, the effect instances
`espEmtEst`, the record emitters `espEmt00`..`03` and the objects `esp<NN>`)
and where each function is translated. Status: **T** translated 1:1,
**P** partial (what is missing is listed), **–** not started. Addresses are
in `mgrr.exe` (Steam build). Code: `crates/mgrr-fx/src/esp.rs` (objects,
emitters), `sim.rs` (instances, classes not translated yet, draw output).

Verification: `mgrr-tool fx-sim <pack:id> [frames] [--every n] [--seed s]`
prints every emitter's and object's fields (`+0x118` age, `+0x190` world
position, `+0x150` velocity, `+0x1C0` rotation, `+0x100` drawn size,
`+0x250` colour, `+0x432` frame, `+0x114` generator state, `+0x30` flags)
step by step, to compare with the same fields read from the running game.

### Coverage

| Part | Functions | T | P | – |
|---|---|---|---|---|
| Shared object core (init, step, sine animations, fades, helpers) | 38 | 33 | 5 | 0 |
| Emitters (`espEmt00`..`03`) | 13 | 11 | 2 | 0 |
| Instances (`espEmtEst`, stops) | 9 | 3 | 4 | 2 |
| Draw path (draw work, quad builders, colour, shader constants, sort) | 23 | 9 | 9 | 5 |
| Type-specific slots (88 types × init / update / draw, `re/ca/esp_types.txt`) | 264 | 59 | 14 | 191 |
| Type helpers (model shader jack, shells, debris, strips, trails, tiles, globals, owner stops) | 72 | 57 | 15 | 0 |
| **Total** | **433** | **176 (41%)** | **56** | **201** |

Part 3 (`fx-1to1-c`): the effect controller's stops (`0x00EAA5B0` by id,
`0x00EAA6E0` all) with Raiden's state stops wired, the motion-bound list
`+0x7A0` traced (`0x00AA36F0`), the 10 s cleanup removed; types 6 / 21
(strips) and 27 / 29 / 31 / 33 / 50 (trails) translated.

Part 2 (`fx-1to1`, 2026-10-05) added types 11 / 12 (effect models + the
`ModelShaderJack`), 60 (shells), 32 (debris), 5 / 34 (two-point strips),
13 (tiled / border-faded quads), 3 / 24 (trails), 19 (projected), 25
(sounds), 114 (global value), the owner stop, and found the factory's types
34 / 44 / 53 the first survey missed (`re/ca/esp_types.txt`).

R-00 uses PART types (by record count) 0, 104, 1, 2, 12, 45, 41, 20, 9, 5, 18,
8, 47, 60, 32, 13, 19, 31, 44, 29, 3, 36, 21, 24, 100, 25, 114, 6, 17, 48, 15,
43, 28, 103, 40, 7, 33, 11, 26, 39, 101, 105, 109, 135, 34.

### Object layout (`cEsp`, shared by every type)

| Offset | Field (`esp.rs`) | Meaning |
|---|---|---|
| +0x24 | — | the movement block in use (`MOVE`; `EMMV` for emitters) |
| +0x30 | `f30` | state: `0x80000000` dead, `0x4000` moves (`MOVE` 0x20000000), `0x8000` faded in, `0x800` no RGB decay, `0x20` pre-multiplied blend, `0x2000000` instance scale, `0x4000000` emitter, `0x30000` type 0 (set by the emitter) |
| +0x34 | `f34` | `0x1000000` step skipped, `0x4000000` initialised, `0x200000` (`PART+4` 0x1000000), `0x8000000` colour curve restarts at 0, `0x800000` frame-buffer texture 0xFE |
| +0x38 / +0x3C / +0x40 | `f38` / `f3c` / `f40` | `PART+4` / `+8` / `+0x20`; `+0x38` gains `0x80000` / `0x40000` (random U / V flip), `0x400` (bones −4..−13), `0x200000` (no texture file) |
| +0x4C / +0x4E | `kind` / `bone` | PART type; bone (−2 free, −3 screen) |
| +0x50 | `attached` | the bone's matrix (positions are bone-local while set) |
| +0x100 | `draw_size` | drawn size (`0x00EFBD40`) |
| +0x10C | `bone_scale` | mean axis length of the bone matrix |
| +0x110 | `dt` | this step: world time scale × `TEX+0` |
| +0x114 | `rng` | LCG `s·0x19660D + 0x3C6EF35F` |
| +0x118 / +0x11C / +0x120 | `age` / `prev` / `life` | frames; lifetime `PART+2` (emitters: `EMIF+0xA` + 1) |
| +0x124 / +0x128 | `vis` / `vis2` | camera fades (`0x00EFED20`) |
| +0x140 | `wind` | world acceleration `MOVE` w85..87 (flag 0x40000) |
| +0x150 / +0x160 | `vel` / `acc` | `MOVE` w7..9 ± w10..12 (polar with 0x20000) / w14..16 |
| +0x170 / +0x180 / +0x190 | `pssa_off` / `pos` / `wpos` | sine offset, position, drawn world position |
| +0x1B0 / +0x1C0 / +0x1D0 | `rot` / `wrot` / `spin` | radians (`MOVE` w17..19 ± w20..22, w23..25 ± w26..28) |
| +0x1F0..+0x1FC | `size` | x = w33 ± w35, y = w32 ± w34, z = w92 ± w93, scale = w88 ± w89 |
| +0x200 | `m200` | orientation (the emitter's rotation for oriented quads) |
| +0x240 / +0x250 | `col_base` / `col` | `MOVE` w50..53 ± w54..57 |
| +0x260 | `size_v` | size mode 0: velocity (w36/w37/w43/w40 + rand · w45/w46/w47 · w42), damped by w38/w39/w44/w41; mode 1: curve clock, base x, base y |
| +0x270 / +0x274 | `col_k` / `col_dur` | mode 0: alpha factor w62 − rand · w63; mode 1: curve clock / duration |
| +0x278 / +0x2D0 / +0x328 | `szsa` / `pssa` / `rtsa` | sine animations (blocks 4 / 5 / 6; emitters 10 / 11 / 12) |
| +0x380 | `user` | `MOVE` w90 (callback mask) |
| +0x400 | `detach_at` | `PART+0x10`: frame the object lets go of its bone |
| +0x428 / +0x42C | `draw_type` / `soft` | draw type (shader); soft range `TEX+0x54` |
| +0x431..+0x442 | `frame_*` | flipbook: last, current, count, clock, speed, blend frame |
| +0x440 | `blend` | `TEX+0x25` |

Emitters add: +0x460 frame, +0x4A0 previous frame, +0x4E0 start frame,
+0x520 done bits, +0x524 timer (starts at −100), +0x52C object seed, +0x534
emitted time, +0x53C objects emitted, +0x550..+0x558 class parameters.

### Shared object core

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2D190` | base init (type 0 slot 1) | P | the `PART+4` 0x4000 root re-anchor, the manager's draw-layer flags (`0x009CDD70`, `0x009CDE30`, `0x009CE400`) |
| `0x00EFCBB0` | bone resolution | P | bone remap table (`+0xD8`), `PART+4` 0x8000 / 0x2000 / 0x4000 cases; the caller resolves bones |
| `0x00EDE4F0` | movement init | T | |
| `0x00EDCEA0` | movement init (pointer form, multi particles) | – | used by `0x00F119C0` |
| `0x00EDC5C0` | into a frame | T | |
| `0x00F26850` | texture init | P | texture lookups are the caller's |
| `0x00ED4FF0` | flipbook init | T | |
| `0x00F5E080` | draw type selection | P | soft range only; the selector table `0x016E1C18` not yet |
| `0x00EFD190` / `0x00EDFC20` / `0x00EDB3C0` | step context | P | event time rate (`0x00F41080`), instance follow vector (`+0x88`) |
| `0x00F12A40` | type 0 update | T | |
| `0x00F0B530` | object step | T | callbacks (`0x00F0B110`), flash timer (`+0x3F8`), parent velocity (`+0x84` flag 0x40) |
| `0x00EDB270` | age / lifetime / stop countdown | T | `Esp::advance`, `Esp::stop_countdown` |
| `0x00EDFDA0` | flipbook | T | |
| `0x00F0AFE0` | fade-in, colour mode | T | |
| `0x00EF9D70` | colour mode 0 | T | |
| `0x00EDB410` | colour mode 1 | T | |
| `0x00EDFFC0` | soft range fade | T | |
| `0x00EF8ED0` | velocity | T | |
| `0x00EF9850` | spin | T | |
| `0x00EFA160` | size | T | |
| `0x00EDBA60` | size mode 0 | T | |
| `0x00ED4A90` | size mode 1 | T | |
| `0x00F3C060` / `0x00F3C120` | sine channel init | T | |
| `0x00F3C2A0` / `0x00F3C4C0` / `0x00F3C1B0` | sine animation init | T | |
| `0x00F3FD00` | sine channel step | T | |
| `0x00EFB130` | drawn position / rotation | T | |
| `0x00EFBD40` | drawn size | T | parent instance scale (`+0x84` flag 0x10) |
| `0x00EFED20` | visibility | T | stop fade `+0x9C / +0x90` included; manager pitch fade (`PART+8` 0x800) in `sim.rs` |
| `0x00EDBF30` | near fade | T | |
| `0x00EDC040` | far fade | T | traced from the listing (the decompiler loses the stack) |
| `0x00DDE300` / `0x00DDE2A0` | random float / int | T | |
| `0x00DDC1D0` | euler matrix | T | modes 3 and default |
| `0x00DDCAA0` | matrix lerp | T | |
| `0x00DDD140` | scaling matrix | T | |
| `0x00FDC1F0` / `0x00FDEE60` / `0x00FDED30` / `0x00FDEF70` | pow / sin / cos / sqrt | T | |

### Emitters

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F09BA0` | init (class 0) | P | `PART+4` 0x2000 root frame |
| `0x00F0A320` / `0x00F0A410` / `0x00F0A4E0` | class 1 / 2 / 3 init | T | |
| `0x00F25140` → `0x00F1DAD0` | update | P | object budget (`0x00F41620`), camera cone / distance gates (`PART+8` 0x800000 / 4, `EMIF+0x12`), child links (`+0x530`); a stopped emitter stops what it emits (`Emitter::adopt`) |
| `0x00F0A1E0` | age / end / stop countdown | T | the child-link condition (`+0x530`, `+0x520` 2) taken as no links |
| `0x00EF6850` / `0x00EF6870` / `0x00EDAD00` | class 0 / 1 / 2 placement | T | |
| `0x00EDADA0` / `0x00EDACF0` | class 3 rotation / no-op | T | |

### Instances

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F201E0` | update | P | event time, follow vector |
| `0x00F12490` | record start | P | seed advance translated; owner / phase checks, the `0x00F3BE60` delay term |
| `0x00F39810` | start delay test | T | |
| `0x00F43B00` / `0x00F42180` | object creation | P | pools not modelled |
| `0x00EF79A0` | instance age / lifetime / stop countdown | T | same as `0x00EDB270` |
| `0x00EDBE30` | stop (delay, fade; `MOVE` bytes 0x152 / 0x153 override) | T | `Esp::stop`; `+0x6C` 0x20 guard taken from the caller |
| `0x00F430B0` / `0x00EAA5B0` / `0x009E8560` | stops (`0x00F430B0`: the whole manager by EST id / pack, not by owner; `0x00EAA5B0` controller by id; `0x009E8560` all but type 101) | P | `EffectInstance::fade_out` / `stop_objects`, `Effects::stop_global` / `stop_id`; `0x009E8560` not; callers: `docs/fx.md` "Owner stops" (no 10 s cleanup any more) |
| `0x00F0AE40` | start frame choice (`+0x440` / `+0x480`) | – | |
| `0x00F0ACF0` → `0x00EF7AA0` | instance init: lifetime `+0x120` = max over records of `EMIF` u16 +8, + 2, + the caller's extra (`+0x4D8`) | – | objects outlive their instance (no kill on its death, `0x00EF79A0` only ends the instance); an object without lifetime / fade (core 131 record 6, a screen flash) ends only by an owner stop: its controller (`+0x84`) lists it (`0x00EAA260` → `+0x98`) and `0x00EAA5B0` / `0x00F430B0` fade it (`0x00EDBE30`); game objects call these (`0x00A8C9B0` / `0x00A8C9F0` from ~100 character-code sites, script wrappers `0x00DFFCD0..` with owner 0x80000000 = all at phase changes). `sim.rs` keeps its 10 s cleanup until those owners call `Effects::fade_owner` |

### Draw path

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2D650` | type 0 draw | P | draw work fill in `sim.rs` |
| `0x00F26B40` | texture / mask / blend frame | P | blend frame (`+0x442`) not drawn |
| `0x00F204B0` / `0x00F20370` | draw build / quad dispatch | P | |
| `0x00F0CCE0` | camera-facing quad | T | quad vertex order of the draw (`(−1..0)²` assumed) to verify |
| `0x00F0D230` | oriented quad | P | |
| `0x00EFD280` | screen-space quad | P | `Esp::screen`; anchorless screen records draw with the game's shaders over the pixel ortho `0x00A28070` / `0x009D5E00`; the screen taken as 1280×720, `TEX+8` not applied |
| `0x00F0B6F0` / `0x00F0BF60` | `PART+4` 0x20 / `PART+8` 1 quads | – | |
| `0x00EFE330` / `0x00EFE790` | `PART+8` 0x100000 extras | – | |
| `0x00F49500` → `0x00F46F60` | draw colour | T | flash colour (`+0x3DC`, `+0x3F8`), parent colour |
| `0x00F49230` | per draw type constants | P | quad types (`Esp::draw_work`); multi-particle (0x4F..0x5F), projection, light 0x2D/0x49+ not |
| `0x00F45D60` | draw flags | – | |
| `0x00EDC9E0` | sort bucket / key | – | |
| `0x00F5E080` + selectors `0x016E1C18` (`0x00F5B4E0`..`0x00F5C0B0`) | draw type selection | T | `Esp::select_draw_type` |
| draw functions of `0x016E30A8` (`0x00F6D130`..`0x00F78CD0`) | samplers / constants per draw type | P | `esp::DRAW_BINDINGS` (80 types); the game's shaders run translated (`mgrr-game` `fx/esp_render.rs`); render states: blend, depth test, address modes; filters / colour write bits not |
| `0x00EC4C90` | shader objects (names, constant handles) | T | `esp::DRAW_SHADERS` |
| `0x00F458A0` | render states of a draw (blend, z func / enable / write, colour write) | P | blend, z enable; z func / write, colour write not |
| table `0x016DFCF0` | blend states | P | `sim::Blend` |

### Type-specific slots

`re/ca/esp_types.txt` maps every type to its vtable (slot 1 init, 2 update,
4 draw); 34 (`0x00F360D0` / `0x00F1A9B0` / `0x00F27B30`), 44 (`0x00F379B0`
/ `0x00F1C620` / `0x00F37BD0`, a multi-particle) and 53 (`0x00F38E60` /
`0x00F25110`, type 12's init) are registered through `LAB_` create
functions the first survey missed. Types whose update is `0x00F12A40` (0,
18, 39, 51, 52, 117, 118) step exactly as translated. Translated classes
below; still on the older per-class code in `sim.rs` (**P**): spawners 1 /
2, bursts 40 / 42 / 43 / 46 / 48, ambient 7, flag 105. Not run: 26 (a force
field registered in the manager's 32-slot list `+0x1C10` by `0x00ECB4F0`;
its reader is not found), 36 (`docs/fx.md`: a type-27 line to a bone; its
walker `0x00EF35D0` decompiles garbled), 44 (local screen blur, `0x00F24BA0`
/ `0x00F2BD60`), 47 (model parts, `0x00EF5B10` / `0x00EF5CA0` /
`0x00ECA280`; drawn as a plain effect model), 100 (range light: draw type
0x49 / 0x4A, `0x009D6170` / `0x009D6280` constants, the `g_ViewPos` source
not traced), 101, 103, 109, 135, ...

Effect models (types 11 / 12; `crates/mgrr-fx/src/esp_model.rs`, output
`ModelDraw` = `Effects::models`, drawn by the model renderer; the fx pass
keeps a stand-in):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F38E60` / `0x00F38C30` | type 12 / 11 init | P | `ModelProxy::init`; the child effect on the model (FWK byte 0x13, never set in the data) not started |
| `0x00F38A30` / `0x00F2CFB0` | model object, model id `MJSG+0x14` (pack, else core; 0xF000.. fixed slots) | P | the model object is the renderer's |
| `0x009F6260` | batch range (FWK byte 0x17 − 1, −2 random; model 0 = one batch, no jack) | T | |
| `0x009F2A20`, `0x009DD0D0`, `0x00F8EE60` | the jack: textures, UV scrolls, curves, constants | T | |
| `0x009D25B0` → `0x00FAE800`, table `0x018DAFB0` (`0x00FAD470`) | the `Vfx<00/10/20/30>_<5 letters>` shader | T | `ShaderKey`; names resolve through `shadersetting.bxm` |
| `0x009DD2E0` / `0x009DD430` | render settings per batch material | P | `ModelRender` raw (blend byte `MJSG+0x16`, layer / group, flags) |
| `0x00EF7EC0` / `0x00EF7FE0` | the model's motion (`MJSG` bytes 0x10..0x12) | – | no core / R-00 effect model has motions |
| `0x00F23160` → `0x00F15F30` / `0x00F22F80` → `0x00F15360` | update | P | modes 3 / 4 (`0x00F03640`, the mode-4 matrix) unused by the data; the ≥ 500 m frustum test is the renderer's |
| `0x00F0F590`, `0x00EE0200` | model matrix (bone, `+0x200`, camera-ward `TEX` f2, camera-facing mode, X→Y→Z rotation, scale, pivot `MJSG` f1..f3) | T | `model_world` |
| `0x00F02FA0` | upright camera-facing matrix (mode 5) | P | Z / X product order from the call order |
| `0x00ED8080` / `0x00DDE510` | face the motion (mode 2) | T | |
| `0x00EF7BD0` → `0x009F0FC0`, `0x009DCE10`, `0x009DD660` | jack step (skipped while dt == age) | T | |
| `0x009ECCA0` → `0x009E6CC0` | batch parameters (colour, alpha ≥ 0.01, UV transforms by size, textures) | T | `ModelProxy::draw` |
| `0x00EC90D0` / `0x00EC6E40` | texture flipbook (chop-mode rounding) | T | `TexAnim` |
| `0x00EC9270` / `0x00EC9530` / `0x00EC94A0` | UV scroll (scale, speed ± random, decay, quarter turns) | T | `UvScroll` |
| `0x00ECA5A0` / `0x00ECA680` / `0x00EC8EA0`, `0x00ECA3B0` / `0x00ECA490` / `0x00EC8C70` | fresnel / distortion curves (fade-in / hold / decay, linear keys) | T | `Curve`; the spline keys (flag 0x40000000) are used by no record |

Shells (type 60; `ShellProxy`, output `ShellDraw` = `Effects::shells` for
the followed character's renderer):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x009F5C20`, `0x009DB5D0`, `0x009E5390`, `0x009F1D70`, `0x009DB710` | init: render slot / layer, jack, batch range, thickness | T | |
| `0x009E5290` → `0x009DBA90`, `0x009D16E0` | update | T | |
| `0x009F5DE0` | the packet for `0x009F23B0` (mode 0..5, textures, curves) | T | drawing it (`espmodelshadershellpolygon*`) is the renderer's |

Debris (type 32; `crates/mgrr-fx/src/esp_debris.rs`, drawn as `ModelDraw`
with the model's own materials):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F35BC0` | init | P | the model's motion (bytes 0x10 / 0x12) not played |
| `0x00F2A8A0` | update: ray test every 3.999 frames (after 6), reflection, restitution, bounces, group start at the hit | T | `DebrisProxy::collide`; the game passes the stage collision (`step_with`) |
| `0x00F26E90` / `0x00F27000` / `0x00EE0710` | texture, model, batches | P | render settings raw |
| `0x00EFEE50` / `0x00F22BB0` | model matrix (pivot `TEX` f5 / f6) / colour, texture, UV | P | kinds 1 / 5 |

Two-point strips (types 5 / 34; `crates/mgrr-fx/src/esp_strip.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2E1E0`, `0x00F2E570`, `0x00F360D0` | inits | T | type 5 needs the owner's model (bone B) |
| `0x00F13B20` / `0x00F1A9B0` | updates | P | the parent motion `+0x3B0` not added; 34's stop test `0x00ED90D0` *inferred* as `0x00ED7C20` |
| `0x00EE29D0` / `0x00ED6550` | Hermite positions / UVs | T | including the game's A/B mix-up for short segments |
| `0x00EE3FD0` / `0x00ED6FF0`, `0x00E13960` | natural-spline bands / UVs, factor table | T / P | the UV mode-1 terms `0x01EE11F8` / `FC` (never written) taken as 0 |
| `0x00F2E930` / `0x00F144A0` / `0x00EEDD30` | type 6 init / update / bands: one history per bone of the chain min(bone, `FWK` s3) ..= max, longest segment `FVWK` f3 · 0.1, a spline band between neighbouring histories | T / T / T | `StripProxy::init_6`; `FVWK` f0..f2 and byte 0x10 stored only, as in the exe |
| `0x00F34820` / `0x00F17AE0` / `0x00F29990` | type 21 init / update / draw: centre history, `FWK` s3 the frames it grows, `FVWK` UV scrolls; the edges ± `normalize(view × segment)` · width (head `+0x100` → tail `+0x104`) | T / P / P | `init_21`, `vertices_21`; parent motion `+0x3B0` not added; the view direction taken as the camera forward |

Trails (types 3 / 24; `crates/mgrr-fx/src/esp_trail.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F12B50`, `0x00F2DF00`, `0x00F34B70` | inits | T | |
| `0x00F12E40` / `0x00F2A260` → `0x00F233D0` | updates | P | parent motion not added |
| `0x00F18340` | 24's ray-tested bounces / ground plane | P | the hit is not turned back into bone space (`0x00EFD1F0`) |
| `0x00EE0D40` / `0x00ED5520` / `0x00ED6110` | ribbon / UVs / scroll | T | |
| `0x00F34FF0` / `0x00F18F60`, `0x00EF1980` / `0x00ED8880` / `0x00ED89F0` | type 27: type 3's history kept raw (`+0x4A0`), jittered into the drawn one (`FVWK` f1..f3, `FWK` byte 0x10 period, 0x11 ends) | T / P, T | parent motion not added; the random is the object's generator (*inferred*) |
| `0x00F35560` / `0x00F19B60` | type 29: the points through each bone of a chain (n − 3 bones) or through two bones (`FWK` s7 / byte 0x10) | T / T | |
| `0x00F358C0` / `0x00F1A100`, `0x00ED8FA0` | type 31: a rope (pull `FVWK` f0, segment f1, damping f2, gravity f3..f5 in the world / bone / root frame, the segment's rate f6 after `FWK` s6 frames; ends when it reaches 0) | T / T, T | |
| `0x00F35FA0` / `0x00F1A6E0` | type 33: the history in the bone's space, drawn through its current matrix | T / T | |
| `0x00F38380` / `0x00F1D470`, `0x00EDA250` | type 50: type 29's points, the chain's length for the V scale (UVs without U scroll) | T / T, P | UV mode-1 constants `0x018D6B6C` / `70` taken as type 3's |

Others:

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2FBC0` / `0x00F16B60` / `0x00F2FF00` | type 13 init / update / draw (FVWK UV scroll, size tiling, quarter turns, 9-slice border fade) | T / P / T | camera roll taken as 0; drawn as ribbons in world space |
| `0x00F34080` / `0x00F17700` / `0x00F342B0` | type 19 (projected: bone-anchored mode 1, world mode 0) | T / T / P | occlusion query not run; behind the camera hidden |
| `0x00F34D30` / `0x00F18B70` | type 25: event id = `(s0 · 10000 + s1) · 10000 + s2`, posted at the object (`0x00E5E130`), s3 = 1 follows (`0x00E58E40`) | T / P | owner-visibility gate (byte 0x10) not applied |
| `0x009D94E0` / `0x009D95D0` / `0x009CF120` | type 114: global value request by priority | T | `0x009F3EC0` stores it in `0x01BE5568`; its reader is not found |
| `0x00F430B0` / `0x00EAA5B0` | stops (manager by EST id / pack / by controller list `+0x84` → `+0x98`) | T / T | `Effects::stop_global` / `stop_id`; Raiden's call sites (`0x00A8C9B0` from `IdleStatePl0010_enter`, `RunStatePl0010_enter`, `ZangekiStatePl0010_exit`) wired |
| `0x00EAA6E0` | stop all of a controller but movement flag 0x8000 (the model's `0x00A8CA80`, the enemies' member controllers) | T | `Effects::stop_all`; the enemies' calls not wired |
| `0x00AA36F0` → `0x00A8C9F0` | the model's motion-bound list `+0x7A0`: starts with an animation-map handle (`+0x144`) stop at fade 0 when the motion ends | P | `release_motion` stands in; which starts carry the handle not traced |

Attribute calls (type 104, `EffectHitSystemProxy`; `crates/mgrr-fx/src/esp_attr.rs`,
the surface test and `EffectAttr.bxm` lookup in `mgrr-game` `Effects::run_attr_call`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x009D86D0` | type 104 init | T | `AttrProxy::init` |
| `0x009F6AA0` | type 104 update | T | `AttrProxy::fire` |
| `0x009CFE70` | type 104 draw (none) | T | |
| `0x009F3F30` | surface call (ray, orientation modes 0..4) | P | mode 4 *inferred* (garbled decompile); collision mask 0x15 / hit categories not modelled |
| `0x009F4BA0` | call where the object is | P | the drawn-frame branch takes the oriented quad's matrix; orientation modes not applied there |
| `0x009F26B0` → `0x009E5FD0` / `0x009E5D90` | cut-face attribute request: the `0x009EC4B0` defaults / override / lookup; call 0 keeps the frame's target list `0x01B7A974` (a repeat → 0) and sets the latch `DAT_01B78850` = 1 for `DAT_0188F5DC` (10) frames; then kind 2 / radius → 1, else the effect | P | `fx::attr_request::cut_face_request`, `Effects::cut_face_effect`; the face's attribute / value and the follow flag not traced |

Camera shake (type 20; `crates/mgrr-fx/src/esp_shake.rs`, applied by
`mgrr-game` `camera::scripted_camera`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F34640` / `0x00F17840` / `0x00ED8630` | type 20 init / update / draw (none) | T | `ShakeProxy`; the pause test `0x009D58F0` and the manager's shake switch `+0x1ED4` taken as off |
| `0x00DB1FC0` / `0x00DA39C0` | set jitter / axis shake (slot 0) | T | `CameraShake::set` |
| `0x00DA3EF0` → `0x00DA3B30` | shake update | T | frame time `0x01BE942C` taken as 1 frame |
| `0x00DA3F20` → `0x00DA3CA0` | shake offset (camera-yaw frame) | T | |
| `0x00DB1E20` / `0x00DB53C0` | strongest slot → eye / target offset | P | one slot; the rotation offset not applied |

Effect lights (type 8; `crates/mgrr-fx/src/esp_light.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2F2D0` / `0x00F14900` / `0x00ED7E10` | type 8 init / update / draw (none) | T | `LightProxy`; the enable test `0x009D5B00` (global condition bits) not applied |
| `0x00F00AD0` | the light handed to the scene | P | `LightProxy::light` (visibility, camera-ward offset, colour, radii); the stage light scale `0x018D5DF0` (runtime) taken as 1; the scene's light slots (`0x00EC70E0`) and the models' `point_light1/2` constants are not fed yet: the lights still draw as glow sprites (`sim.rs`) |

Lens flare (type 18; `crates/mgrr-fx/src/esp_flare.rs`, drawn by `EffectInstance::flare_sprites`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F32270` | type 18 init | T | `FlareProxy::init`; the element list built at draw time from the EST records |
| `0x00F12A40` | type 18 update | T | the plain step |
| `0x00F32A90` | type 18 draw: fades, element chain | P | `FlareProxy::draw`; the occlusion query (`0x00EC9D50` / `0x00ECA1E0`) stands as the stand-in shader's depth test at the source; the sun's extra visibility (`0x00E04780`) and the camera roll not applied |
| `0x00F29530` | element draw | P | screen quad of draw type 1 per element |
| `0x00EF13F0` | texture-in-use test | – | |

Screen overlay / radial screen blur (type 9; `crates/mgrr-fx/src/esp_screen.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F2F550` / `0x00F14960` / `0x00F2F790` | type 9 init / update / draw | T | `ScreenProxy`; the pause test `0x009D58F0` taken as off; the screen 1280×720 |
| `0x00F27F10` | custom screen quad draw | P | the quad through `Esp::screen`; the draw-work allocators `0x018D6B50` not traced; blurs draw before the other effects (our frame copy is the scene before the effects) |
| `0x00F49230` 0x66 / 0x6B / 0x6C | blur constants | T | `Esp::draw_work` |

GPU multi-particles (`crates/mgrr-fx/src/esp_multi.rs`; the game's own
shaders draw the shared meshes in `mgrr-game` `fx/render.rs`):

| Address | Function | Status | Notes |
|---|---|---|---|
| `0x00F372B0` / `0x00F37C90` | type 41 / 45 init | T | `Multi::init` |
| `0x00F1BE10` / `0x00F1C960` | type 41 / 45 update | T | `Multi::step` |
| `0x00F47730` / `0x00F48000` / `0x00F48C80` / `0x00F48FC0` | multi draw work (constants `+0x90..+0x130`) | P | `Multi::draw_work`; FWK / FVWK reads around `0x00F48000` unclear in the decompile |
| meshes 12 / 13 / 15 (`0x018D74E0`, seed 0xDEEDBEEF) | shared point / quad / strip meshes | T | `MultiMesh`; mesh 14 (0x5D) not built |
| `0x00F70DC0` | draw type 0x52 (point sprites, mesh 12) | T | drawn as instanced strips (`PairOptions::point_sprite`; the shader's D3D clip z sizes them, `d3d_depth`); 0x4F / 0x53 draw nothing (`0x00F5C0D0`) |

Types 40, 42, 43, 46, 48 still run the older burst code.

## Rendering 1:1 (R-00) — coverage 32 / 54 rows translated (59 %), 13 partial, 9 not started

Light manager, per-draw light constants, `ShaderSign.dat`, the fog table and
`filter00`, the directional shadow maps and the effect models are
translated; the glare / exposure / DOF chain is located, not ported.
Details: `docs/re/lights.md`, `docs/re/shadows.md`, `docs/re/shaders.md`.

### Light manager and per-draw lights

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x01B83D20` | light manager (GAD Work at `+0x10`, pool `+0x20E0`, active list `+0x2E0E0`) | translated | `mgrr_stage::light::LightManager` |
| `0x00A4B080` | graphics step: light manager, shadow fit | translated | `render::lights::step_lights`, `render::shadow::fit_shadows` |
| `0x00A45590` | area → Work, Work blend start, shadow parameters | partial | `LightManager::update`; the event (`e6b900 == 3`) branch not ported |
| `0x00D900C0` | graphic-area primitive test (hexahedron) | translated | `light::AreaPrim` |
| `0x00A36590` | Work → manager state | translated | `LightState::from_work` |
| `0x00A40E10` | frame values (directions, premultiplied colours, room lights) | translated | `LightManager::frame`, `light_dir` |
| `0x00A2DEE0` | per-object point-light ranking | translated | `light::select_lights` |
| `0x009FD700` | object category from the object id | translated | `light::object_category` |
| `0x009F8B80` | object fog index | translated | `light::object_fog` |
| `0x009F9370` | player weapon category | translated | `upload_model` |
| `0x00A382A0` | add effect light (type 8) | partial | `PoolLight::effect`; apply flag / group fixed (the effect side hands over position, colour, radius) |
| `0x00A33CF0` | `<Shadow>` parameters (split fix-up) | translated | `gad::ShadowParam` |
| `0x00FB0040` | per-draw constant block | translated | `render::d3d::fill_constants` + the light buffer overrides |
| `0x00FAC7D0` | light colour / `lightpos` | translated | `mgrr_light_color`, `mgrr_light_pos` |
| `0x00FAF0B0` | `ambient_rate_rate`, light-map variant | translated | `mgrr_ambient`, `mgrr_ambient_rate` |
| `0x00FAF2F0` | light colour scales, point lights | translated | `mgrr_point` |
| `0x00FAF990` | fog registers | translated | `mgrr_fog_color`, `mgrr_fog_param` |
| `0x00FC9CE0` | c40 material block, c61 / c76 uploads | translated | `fill_constants` |
| `0x00FB0190` | `prefogcolor_enhance` / `finalcolor_enhance` | partial | w = 1 for cutouts (alpha-to-coverage) |
| `0x00FAEF10` | UV scroll of `+0x320..` | not started | `ShaderSign::uv_scroll` located |

### Shader settings

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00FB2B80` | `shaderTblCreate` (`shadersetting.bxm`) | translated | `D3dShaders::load` |
| `0x00FB73D0` | `createShaderSetting` (`ShaderSign.dat`) | partial | pass, scale5; blend / alpha-test states not traced (`render_state` inferred) |
| `0x00FAE630` | sign → setting switches | translated | `mgrr_formats::shadersign` |
| `0x00A085E0` | caster / Z-map shader of a material | translated | `D3dShaders::shadow_pair` |
| `0x00A16950` | per-draw cull / z / `g_ShadowUse` | partial | `g_ShadowUse` source (`+0x364`) not traced: 0 under the light manager |
| `0x00A3B200` | graphics startup (shader list) | translated | the shader DATs, the receiver / filter translations at boot |

### Shadow maps

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00A45A50` | shadow fit: directional path | translated | `mgrr_stage::shadow::ShadowFit::fit` |
| `0x00A45A50` | shadow fit: pool (spot / point) path | translated | |
| `0x00A3C710` | cascade boxes, grown sizes, far | partial | texel snapping (`0x01B83D3C & 0x100` clear) not ported |
| `0x00DDCBB0` | `D3DXMatrixOrthoOffCenterRH` | translated | `shadow::ortho_off_center_rh` |
| `0x00DE01A0` | look-at (RH, degenerate fallbacks) | translated | `shadow::look_at_rh` |
| `0x00A43440` | cascade pass registration (caster k, receiver k) | translated | cascade cameras before the game camera; receivers in order |
| `0x00A42BA0` | caster pass (map, clear 0 / depth 1) | translated | `render::shadow` cascade cameras |
| `0x00A3C4F0` | caster registers (c28 / c32 / c184) | partial | PS limit `+0xE84[k]` = 1 (directional path does not write it) |
| `0x00A2FD70` | receiver target / blend (first cascade all, then MIN on blue / alpha) | translated | `receiver_descriptor` |
| `0x00A3A4C0` | receiver c184 / c185 (margin × 0.1 / 0.25, pixel offset) | translated | `fit_shadows` |
| `0x00A33BB0` | receiver matrices | translated | `fit_shadows` |
| `0x00A42ED0` | receiver stencil (NOTEQUAL 1 / INCR), c189, draw | partial | mask clear value inferred (1) |
| `0x00A42C80` | shadow blur | not started | |
| `0x00FBE3C0` | HDAO constants | not started | |

### Post chain

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00EB50C0` | fog table, filter00 block (`hdr_range`, pitch) | translated | `FilterGpu::registers`, `write_buffer` |
| `0x00EB5C50`, `0x00EB5760` | filter / fog Work blend (start: weight, timer 0, the area's frames; step: timer +1 per frame, w = timer / frames, then `0x00EAC200`) | partial | `FilterParams::lerp` (Work lerp), `lights::drive_filter`; the timer's first-frame order not checked |
| `0x00EB0240` | DOF block change of the area Work (not fog): see `0x00EAB260` | translated | `render::dof::DofState::area` |
| `0x00EB1010` | final-pass upload (`FilterShaderGather` c184 g_MulColor, c185 g_AddColor, c186 g_Saido, c187 g_BloomColor, LUT s2) | translated | `FilterGpu::registers`, `filter::prepare_filter` |
| `0x00EB84F0` | final pass draw: `FilterShaderGather(Noise)` with s0 the frame, s1 glare G `0x01BE08E0`, c188 g_Brightness | translated | `filter::filter_pass` |
| `0x00A20B10` | final pass driver: with the glare drawn (`DAT_018D1F70`) the noise offset step, c189 / c190, the noise texture, the variant (plain in Blade Mode); else a plain copy (`0x00EB76A0`) | partial | `filter::step_noise_offset`, `lights::step_noise`; the pause bit `DAT_01BEA080 & 0x100000` and the speed handle of `t` not ported |
| `0x00A3AEC0` | frame pass registration (slots 7, 0x5E, 0x62) | partial | located; our `Core3d` order mirrors it |
| `0x00A3AB10` | final composite | replaced | |
| `0x00EBDF20` | glare (`cFilter::vftable[1]`): Filter05 of the frame → G 320×176, blur steps P / Q / R, Filter08 composite (`docs/re/shaders.md` "Glare") | translated | `render::glare::chain` |
| `0x00EBBFD0` | `FilterScrShot*` glare sibling: no caller, no vtable | not reached | |
| `0x00EBA2B0`, `0x00EBB5E0` | DOF draw (HexagonalBlur1/2/3) and CoC variant: no caller, no vtable, no pointer in the image | documented (not reached) | |
| `0x00EB0A90` | glare step: optional Filter05 of the source, copy, Filter02, copy, Filter01 (glare tint), copy | translated | `render::glare::blur` |
| `0x00EAE060` | filter quad (Filter01/02/03/05/06/07; blend none / alpha / add) | translated | |
| `0x00A476E0` | GAD `<Filter>` reader (`kido_*`, `glare*`) | partial | colour, saido, add colour, tone curve, `hdr_range`, `glareRange` used; `kido_*` read, unused |

### Effect models

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x009ECCA0` / `0x00F15F30` output | effect model draw (types 11 / 12 / 32) | partial | `render::fx_models`: colour c40, jack constants c41.. (order inferred), maps by sampler name |
| `0x009F6260` | batch range | translated | `first..=last` |
| `0x009F23B0` | shells (type 60) | not started | `Effects::shells` not drawn |

<!-- raiden-pass:begin -->
## Raiden and Zangeki — decompile-first pass (`0x00B80000`–`0x00C20000`, 2026-10-07)

Status `documented`: read and described here, not yet ported. Slot numbers are vtable indices (`[n]` = `+4n`).
The Raiden state classes (`*StatePl0010`, vtables `0x016A1450`..`0x016A2180`) all derive from `StateMachineNode`
(ctor `0x00D82530`): `+4` owner, `+8` time in the state (s), `+0xC` / `+0x10` child nodes (each slot forwards to them),
`+0x14` phase (1 init, 2 enter, 3 execute, 4 post, 5 slot 6, 6 slot 7, 7 exit), `+0x20` entered, `+0x24` / `+0x28`
the requested next state and its priority (`0x00D82510(state, prio)`: kept when `prio` ≥ the stored one), `+0x2C` −1.
Slots: `[0]` type id, `[1]` destructor, `[2]` init (field reset), `[3]` enter, `[4]` execute, `[5]` post-execute
(earlier notes call it "[14]": where the state requests its successors), `[6]`, `[7]`, `[8]` exit, `[9]`.

Naming note: `+0x341C..+0x342C` (set by `0x00B85350`, cleared by `0x00B7AA80`) are the Chance slow fields (debug names m_ChanceSlowTime, m_EmChanceSlowRate, m_PlChanceSlowRate, m_interEmChanceSlowRate, m_interPlChanceSlowRate printed by `0x00C064C0`); rows below that say "hit stop" about them mean this slow. The hit stop proper is `+0x343C` / `+0x3440` (`0x00B7AB80`).

### Boilerplate slots

| Functions | What |
|---|---|
| `00B80BA0` AnyDiveRoll[2], `00B80CE0` AnySliding[2], `00B80F50` AvoidSliding[2], `00B81850` LongCliffOverJump[2], `00B818E0` LowOverJump[2], `00B81AB0` MiddleWallPop[2], `00B81B40` MostHighWallPop[2], `00B81CB0` NarrowScaffoldIdle[2], `00B81D50` NarrowScaffoldRun[2], `00B81EC0` NarrowScaffoldWalk[2], `00B822F0` QuickDash[2], `00B82380` QuickTurn[2], `00B82680` SlipFall[2], `00B82740` SlipLanding[2], `00B82870` TwoStageJump[2], `00B829A0` Walk[2], `00B82B70` WallPop[2] | `[2]` init with no own fields: only the base reset `0x00D82210` (time `+8` = 0, phase `+0x14` = 1) |
| `00B81020` Body[8], `00B812B0` Dead[8], `00B826C0` SlipFall[8] | `[8]` exit with no own work: base exit `0x00D82360` (children `+0x10` then `+0xC` slot 8, phase 7) |
| `00B80BD0` AnyDiveRoll[9], `00B80C80` AnyHighOverJump[9], `00B80D10` AnySliding[9], `00B80DC0` AnywayHighJump[9], `00B80E60` AvoidEnemy[9], `00B80EF0` AvoidMiddleOverJump[9], `00B80F80` AvoidSliding[9], `00B81040` Body[9], `00B810E0` CatLeap[9], `00B81220` Dash[9], `00B812D0` Dead[9], `00B81390` DiveRoll[9], `00B81430` DownwardCliffOverJump[9], `00B814C0` FreeFall[9], `00B81670` HighOverJump[9], `00B81700` Idle[9], `00B81760` Jump[9], `00B817F0` Landing[9], `00B81880` LongCliffOverJump[9], `00B81910` LowOverJump[9], `00B819B0` MiddleCatLeap[9], `00B81A50` MiddleOverJump[9], `00B81AE0` MiddleWallPop[9], `00B81B80` MostHighWallPop[9], `00B81CF0` NarrowScaffoldIdle[9], `00B81D90` NarrowScaffoldRun[9], `00B81F00` NarrowScaffoldWalk[9], `00B81FB0` OvercomeBridge[9], `00B82070` OvercomeContainer[9], `00B82120` OvercomeEnemy[9], `00B821E0` OvercomeMissile[9], `00B82290` OvercomeTrainToTrain[9], `00B82320` QuickDash[9], `00B823B0` QuickTurn[9], `00B82450` Run[9], `00B82580` ShortCliffOverJump[9], `00B82620` Sliding[9], `00B826E0` SlipFall[9], `00B82770` SlipLanding[9], `00B82810` Turn[9], `00B828A0` TwoStageJump[9], `00B82940` UnevenCliffOverJump[9], `00B829D0` Walk[9], `00B82A70` WallEdgeGrabFromBelow[9], `00B82B10` WallEdgeGrabFromOver[9], `00B82BA0` WallPop[9], `00B82C20` ZangekiChance[9], `00B82DD0` ZangekiCut[9], `00B82E10` ZangekiDatsuJump[9], `00B82EA0` ZangekiDatsuShort[9], `00B82F30` ZangekiEventQte[9], `00B830C0` ZangekiHold[9], `00B834C0` ZangekiIdle[9], `00B83540` ZangekiIntercept[9], `00B835D0` ZangekiLanding[9], `00B83660` ZangekiMove[9], `00B83700` ZangekiNormal[9], `00B83780` ZangekiOnParts[9], `00B83810` ZangekiReady[9], `00B83890` Zangeki[9], `00B83A30` ZangekiTate[9], `00B83BE0` ZangekiYoko[9] | `[9]` forwards slot 9 to the children (`0x00D823A0`); no own work |
| `00B80C10` AnyDiveRoll[0], `00B80CC0` AnyHighOverJump[0], `00B80D50` AnySliding[0], `00B80E00` AnywayHighJump[0], `00B80EA0` AvoidEnemy[0], `00B80F30` AvoidMiddleOverJump[0], `00B80FC0` AvoidSliding[0], `00B81080` Body[0], `00B81120` CatLeap[0], `00B81260` Dash[0], `00B81320` Dead[0], `00B813D0` DiveRoll[0], `00B81470` DownwardCliffOverJump[0], `00B81500` FreeFall[0], `00B81600` Global[0], `00B816B0` HighOverJump[0], `00B81740` Idle[0], `00B817A0` Jump[0], `00B81830` Landing[0], `00B818C0` LongCliffOverJump[0], `00B81950` LowOverJump[0], `00B819F0` MiddleCatLeap[0], `00B81A90` MiddleOverJump[0], `00B81B20` MiddleWallPop[0], `00B81BC0` MostHighWallPop[0], `00B81D30` NarrowScaffoldIdle[0], `00B81DD0` NarrowScaffoldRun[0], `00B81F40` NarrowScaffoldWalk[0], `00B82000` OvercomeBridge[0], `00B820B0` OvercomeContainer[0], `00B82170` OvercomeEnemy[0], `00B82230` OvercomeMissile[0], `00B822D0` OvercomeTrainToTrain[0], `00B82360` QuickDash[0], `00B823F0` QuickTurn[0], `00B82490` Run[0], `00B825C0` ShortCliffOverJump[0], `00B82660` Sliding[0], `00B82720` SlipFall[0], `00B827B0` SlipLanding[0], `00B82850` Turn[0], `00B828E0` TwoStageJump[0], `00B82980` UnevenCliffOverJump[0], `00B82A10` Walk[0], `00B82AB0` WallEdgeGrabFromBelow[0], `00B82B50` WallEdgeGrabFromOver[0], `00B82BE0` WallPop[0], `00B82C60` ZangekiChance[0], `00B82E60` ZangekiDatsuJump[0], `00B82EF0` ZangekiDatsuShort[0], `00B82F90` ZangekiEventQte[0], `00B83070` ZangekiForbid[0], `00B83100` ZangekiHold[0], `00B83500` ZangekiIdle[0], `00B83580` ZangekiIntercept[0], `00B83610` ZangekiLanding[0], `00B836B0` ZangekiMove[0], `00B83740` ZangekiNormal[0], `00B837D0` ZangekiOnParts[0], `00B83850` ZangekiReady[0], `00B838E0` Zangeki[0], `00B83A90` ZangekiTate[0], `00B83C40` ZangekiYoko[0], `00B91590` ZangekiCut[0], `00BD3610` StateMachineContext[0] | `[0]` type id: returns the class's static id word (`DAT_01BE9Dxx`/`9Exx`), compared by the RTTI-style cast `0x00DD6D80` |
| `00B90BC0` AnyDiveRoll[1], `00B90BE0` AnyHighOverJump[1], `00B90C00` AnySliding[1], `00B90C20` AnywayHighJump[1], `00B90C40` AvoidEnemy[1], `00B90C60` AvoidMiddleOverJump[1], `00B90C80` AvoidSliding[1], `00B90CA0` Body[1], `00B90CC0` CatLeap[1], `00B90DF0` Dash[1], `00B90F20` DiveRoll[1], `00B90F40` DownwardCliffOverJump[1], `00B90F60` FreeFall[1], `00B90F80` Global[1], `00B90FA0` HighOverJump[1], `00B90FC0` Idle[1], `00B90FE0` Jump[1], `00B91000` Landing[1], `00B91020` LongCliffOverJump[1], `00B91040` LowOverJump[1], `00B91060` MiddleCatLeap[1], `00B91080` MiddleOverJump[1], `00B910A0` MiddleWallPop[1], `00B910C0` MostHighWallPop[1], `00B910E0` NarrowScaffoldIdle[1], `00B91100` NarrowScaffoldRun[1], `00B91120` NarrowScaffoldWalk[1], `00B91170` OvercomeContainer[1], `00B91190` OvercomeEnemy[1], `00B911B0` OvercomeMissile[1], `00B911D0` OvercomeTrainToTrain[1], `00B911F0` QuickDash[1], `00B91210` QuickTurn[1], `00B91230` Run[1], `00B91250` ShortCliffOverJump[1], `00B91270` Sliding[1], `00B91290` SlipFall[1], `00B912B0` SlipLanding[1], `00B912D0` Turn[1], `00B912F0` TwoStageJump[1], `00B91310` UnevenCliffOverJump[1], `00B91330` Walk[1], `00B91350` WallEdgeGrabFromBelow[1], `00B91370` WallEdgeGrabFromOver[1], `00B91390` WallPop[1], `00B913B0` ZangekiChance[1], `00B915B0` ZangekiCut[1], `00B915D0` ZangekiDatsuJump[1], `00B915F0` ZangekiDatsuShort[1], `00B91610` ZangekiEventQte[1], `00B91680` ZangekiForbid[1], `00B916A0` ZangekiHold[1], `00B91810` ZangekiIdle[1], `00B91830` ZangekiIntercept[1], `00B91850` ZangekiLanding[1], `00B91870` ZangekiMove[1], `00B91890` ZangekiNormal[1], `00B918E0` ZangekiReady[1], `00B91900` Zangeki[1], `00B91AB0` ZangekiTate[1], `00B91C60` ZangekiYoko[1] | `[1]` scalar deleting destructor: vtable back to `StateMachineNode`, free on flag 1 (`0x00DD4920`) |
| `00B90EF0` Dead[1], `00B91140` OvercomeBridge[1], `00B918B0` ZangekiOnParts[1] | `[1]` destructor that first tears down a member (`0x00EAA9B0` / `0x00A60400`) then as above |
| `00B84B70` SlashStartSlot[0], `00B914E0` ZangekiCut::SlashFirstHitSlot[0], `00B91500` ZangekiCut::DatsuTargetCreateSlot[0], `00B91520` ZangekiCut::SlashKogekkoBallSlot[0], `00B91540` ZangekiCut::EntryCutTargetSlot[0], `00B91A30` ZangekiTate::SlashFirstHitSlot[0], `00B91A50` ZangekiTate::DatsuTargetCreateSlot[0], `00B91A70` ZangekiTate::SlashKogekkoBallSlot[0], `00B91A90` ZangekiTate::EntryCutTargetSlot[0], `00B91BE0` ZangekiYoko::SlashFirstHitSlot[0], `00B91C00` ZangekiYoko::DatsuTargetCreateSlot[0], `00B91C20` ZangekiYoko::SlashKogekkoBallSlot[0], `00B91C40` ZangekiYoko::EntryCutTargetSlot[0] | `Slot` destructors (the cut states' event slots) |
| `00B80FE0` Body[3], `00B81280` Dead[3], `00B81550` Global[3], `00B826A0` SlipFall[3], `00B82FD0` ZangekiForbid[3], `00B83090` ZangekiHold[3], `00B835A0` ZangekiLanding[3], `00B83630` ZangekiMove[3], `00B836D0` ZangekiNormal[3], `00B83A10` ZangekiTate[3], `00B83BC0` ZangekiYoko[3] | `[3]` enter, base only (`0x00D82220`): children enter, phase 2, `+0x20` entered = 1 once |
| `00B80FF0` Body[4], `00B81560` Global[4], `00B82FE0` ZangekiForbid[4], `00B835B0` ZangekiLanding[4] | `[4]` execute, base only (`0x00D82260`): children, phase 3, time `+8` += the frame's dt (`param+8`) |
| `00B81000` Body[5], `00B81290` Dead[5], `00B81570` Global[5], `00B81B60` MostHighWallPop[5], `00B81CD0` NarrowScaffoldIdle[5], `00B81D70` NarrowScaffoldRun[5], `00B81EE0` NarrowScaffoldWalk[5], `00B82930` UnevenCliffOverJump[5], `00B82C00` ZangekiChance[5], `00B82DF0` ZangekiDatsuJump[5], `00B82E80` ZangekiDatsuShort[5], `00B82F10` ZangekiEventQte[5], `00B82FF0` ZangekiForbid[5], `00B830A0` ZangekiHold[5], `00B834A0` ZangekiIdle[5], `00B83520` ZangekiIntercept[5], `00B83640` ZangekiMove[5], `00B836E0` ZangekiNormal[5], `00B83760` ZangekiOnParts[5], `00B83870` Zangeki[5] | `[5]` post-execute ("[14]"), base only (`0x00D822A0`): children, phase 4 |
| `00B80BC0` AnyDiveRoll[6], `00B80C70` AnyHighOverJump[6], `00B80D00` AnySliding[6], `00B80DB0` AnywayHighJump[6], `00B80E50` AvoidEnemy[6], `00B80F70` AvoidSliding[6], `00B81010` Body[6], `00B810D0` CatLeap[6], `00B81210` Dash[6], `00B812A0` Dead[6], `00B81380` DiveRoll[6], `00B81580` Global[6], `00B81660` HighOverJump[6], `00B81870` LongCliffOverJump[6], `00B81900` LowOverJump[6], `00B81AD0` MiddleWallPop[6], `00B81B70` MostHighWallPop[6], `00B81CE0` NarrowScaffoldIdle[6], `00B81D80` NarrowScaffoldRun[6], `00B81EF0` NarrowScaffoldWalk[6], `00B81FA0` OvercomeBridge[6], `00B82060` OvercomeContainer[6], `00B821D0` OvercomeMissile[6], `00B82280` OvercomeTrainToTrain[6], `00B82310` QuickDash[6], `00B823A0` QuickTurn[6], `00B82440` Run[6], `00B82570` ShortCliffOverJump[6], `00B82610` Sliding[6], `00B826B0` SlipFall[6], `00B82760` SlipLanding[6], `00B82800` Turn[6], `00B82890` TwoStageJump[6], `00B829C0` Walk[6], `00B82A60` WallEdgeGrabFromBelow[6], `00B82B00` WallEdgeGrabFromOver[6], `00B82B90` WallPop[6], `00B82C10` ZangekiChance[6], `00B82DC0` ZangekiCut[6], `00B82E00` ZangekiDatsuJump[6], `00B82E90` ZangekiDatsuShort[6], `00B82F20` ZangekiEventQte[6], `00B83000` ZangekiForbid[6], `00B830B0` ZangekiHold[6], `00B834B0` ZangekiIdle[6], `00B83530` ZangekiIntercept[6], `00B835C0` ZangekiLanding[6], `00B83650` ZangekiMove[6], `00B836F0` ZangekiNormal[6], `00B83770` ZangekiOnParts[6], `00B83800` ZangekiReady[6], `00B83880` Zangeki[6], `00B83A20` ZangekiTate[6], `00B83BD0` ZangekiYoko[6] | `[6]` base only (`0x00D822E0`): children slot 6, phase 5 |
| `00B82C90` ZangekiCut::SlashFirstHitSlot[4], `00B82CA0` ZangekiCut::SlashFirstHitSlot[5], `00B82CC0` ZangekiCut::DatsuTargetCreateSlot[4], `00B82CD0` ZangekiCut::DatsuTargetCreateSlot[5], `00B82CF0` ZangekiCut::SlashKogekkoBallSlot[4], `00B82D00` ZangekiCut::SlashKogekkoBallSlot[5], `00B82D20` ZangekiCut::EntryCutTargetSlot[4], `00B82D30` ZangekiCut::EntryCutTargetSlot[5], `00B83910` ZangekiTate::SlashFirstHitSlot[4], `00B83920` ZangekiTate::SlashFirstHitSlot[5], `00B83940` ZangekiTate::DatsuTargetCreateSlot[4], `00B83950` ZangekiTate::DatsuTargetCreateSlot[5], `00B83970` ZangekiTate::SlashKogekkoBallSlot[4], `00B83980` ZangekiTate::SlashKogekkoBallSlot[5], `00B839A0` ZangekiTate::EntryCutTargetSlot[4], `00B839B0` ZangekiTate::EntryCutTargetSlot[5], `00B83AC0` ZangekiYoko::SlashFirstHitSlot[4], `00B83AD0` ZangekiYoko::SlashFirstHitSlot[5], `00B83AF0` ZangekiYoko::DatsuTargetCreateSlot[4], `00B83B00` ZangekiYoko::DatsuTargetCreateSlot[5], `00B83B20` ZangekiYoko::SlashKogekkoBallSlot[4], `00B83B30` ZangekiYoko::SlashKogekkoBallSlot[5], `00B83B50` ZangekiYoko::EntryCutTargetSlot[4], `00B83B60` ZangekiYoko::EntryCutTargetSlot[5], `00C1A1C0` (c462C60 c463770), `00C1E230` (c40D3F0 c40D7C0) | empty `Slot` callbacks (`return;`) |

### Repeated small functions (identical bodies)

| Functions | What |
|---|---|
| `0x00BAEBE0` NarrowScaffoldRun, `0x00BAF6A0` NarrowScaffoldWalk, `0x00BB27E0` / `0x00BB2930` WallEdgeGrab Below / Over, `0x00BB2AB0` WallPop (`[8]` exit) | base exit, the proxy's collision back (`proxy +0x104` = 0), `+0x4170` = 0 |
| `0x00BA8C40` AnySliding, `0x00BABCA0` Jump, `0x00BB0B80` QuickDash, `0x00BB1E20` SlipLanding (`[8]`) | base exit, the turn params restored from `+0x4188..+0x4190` |
| `0x00BA9540` AvoidSliding, `0x00BA98F0` CatLeap, `0x00BAA620` DownwardCliffOverJump, `0x00BB1900` Sliding (`[8]`) | the same plus `+0x4170` = 0 |
| `0x00BAA4C0` DiveRoll, `0x00BAC870` MiddleCatLeap, `0x00BB24A0` UnevenCliffOverJump (`[8]`) | collision back, `+0x4170` = 0, turn params restored |
| `0x00B80C30` AnyHighOverJump, `0x00B80D70` AnywayHighJump, `0x00B81620` HighOverJump (`[2]`) | init: `+0x40`, `+0x48`, `+0x50`, `+0x54` = 0, speed scale `+0x58` = 0.8 |
| `0x00BA8BB0` AnySliding, `0x00BA94B0` AvoidSliding, `0x00BB1870` Sliding (`[4]`) | execute: the stick yaw (`0x00B8AF00`), turn params from `kConst +0x24` (rate) / `+0x20` (deg), base execute |
| `0x00B82D40`, `0x00B839C0`, `0x00B83B70` (`EntryCutTargetSlot [6]` of ZangekiCut / Tate / Yoko) | `DAT_01D61AC4` = 1 |
| `0x00B913D0`, `0x00B91920`, `0x00B91AD0` (`SlashFirstHitSlot [6]`) | manager `vtable +0x28(0)`; the target's Blade Mode work `+0x3E0` = 1 |
| `0x00B91420`, `0x00B91970`, `0x00B91B20` (`DatsuTargetCreateSlot [6]`) | the same, work `+0x3E4` = 1 |
| `0x00B91470`, `0x00B919C0`, `0x00B91B70` (`SlashKogekkoBallSlot [6]`) | manager `vtable +0x28(0)`; with a target and the event data: `0x00B8BE50(its vector)` |
| `0x00C0B0E0`, `0x00C0B2B0`, `0x00C0B480`, `0x00C0B650`, `0x00C0B820` (inputs `0x73`, `0x74`, `0x75`, `0x76`, `0x79`) | common start; Blade Mode (no `DAT_01BEA090 & 0x8000`; button `0x17` / `1` or the hit stop, `0x00B89E20`) → `0x00B7E090(0)`; parry `0x00B8CD60`; the attack chooser `0x00C070A0`; the jump input; button 0 → chooser, free run (`vtable +0x3EC` → `0x00B8A510`); stick > 300 → run (`3`, past 900 without `DAT_01BEA090` `0x1000000` / `0x10`) or walk (`2`) |
| `0x00C09F70`, `0x00C0AB70`, `0x00C0AD40`, `0x00C0AF10` (inputs `0x66`, `0x6F` / `0x70`, `0x7B`, `0x71`) | the same with the parry tested first |
| `0x00C0BC80`, `0x00C0C270`, `0x00C0C410`, `0x00C0C5B0`, `0x00C0C750` (inputs `0x7C`, `0x80`, `0x81`, `0x82`, `0x86`) | common start, `+0x26D8` / `+0xB94` = 1, forced event → `vtable +0x388(0)`; parry; Blade Mode from the air path (`0x00B89F30`); chooser, free run, walk / run as above |
| `0x00C0FD90`, `0x00C0FE40`, `0x00C0FEF0` (inputs `0xCC`, `0xCD`, `0xCE`, get-ups) | step; past phase 0: not parrying and no attack, button 0 off or the jump input refused, then button 0 → parry |
| `0x00C13920`, `0x00C14BB0`, `0x00C1BD10`, `0x00C1C650`, `0x00C1CF50` | global getters: `0x01BEA100` (player manager), `0x01BEA104`, `0x01BEA188`, `0x01BEA18C`, `0x01BEA190` |
| `0x00C196A0`, `0x00C19E40`, `0x00C1A020` | entity list n (< 32, 0x7170 bytes each, base `+0x20`): count / get / … (`0x00C9E380` / `0x00C9EA70` / `0x00C9EB80`) |
### `0x00B804F0`–`0x00B86010`: weapons, state inits / constructors, targeting, hit stop

Raiden (`Pl0000`/`Pl0010`) offsets: `+0x94` yaw, `+0x4F0` model, `+0x910` frame dt, `+0xD28` stick magnitude² (pad units, 300² = 90000 "pushed"), `+0xD30` stick yaw (camera relative), `+0xCFC` / `+0xE48` button words, `+0x618` (`param[0x186]`) current action, `+0x61C` (`[0x187]`) action phase, `+0x920` (`[0x248]`) action timer.

| Address | What | Notes |
|---|---|---|
| `0x00B804F0` | `cPl0000Weapon` slot 16 (also from `0x00B8FF70`) | if `0x00A999C0` passes: `0x00A92FB0(1)`, `0x00E08640`, `0x00AA4980({1,1,1})`; on success `+0x8C0` = 1, `+0x8C4` = 0 |
| `0x00B80560` | `cPl0000Weapon` slot 19 | `0x00AA9D00` then its own `vtable +0x64` |
| `0x00B80580` | `cPl0000SaiWeapon` slot 17 | frees `+0xDD4` (`0x00905E50`), `0x00A8C820`, `0x00AA1C50` |
| `0x00B80700` | test `+0x984` ∨ `+0x980` | used by the action-0x9E input `0x00C0D8A0` |
| `0x00B80720` | back to action 1 sub 4 | when the current action `+0x618` is 1 or 2 → `0x00A8CAF0(1, 4)`; called from the parry / reaction behaviours (`0x00B96FA0`, `0x00BA1840`, ...) |
| `0x00B80760` | walk toward a handle | (flag) stores the handle at `+0xB84`, action 2 (from `0x00BA65D0`) |
| `0x00B80840` | "free action allowed" | false if `DAT_01BEA060` has `0x2000000` / `0x40000000` / `0x8000000` / `0x400`, `0x00C17700`, `vtable +0x368` / `+0x36C` / `+0x32C` / `+0x354`, `0x00416910(6)`, or `+0xF50` = 0; from `0x00BC8C50`, `0x00BF75D0` |
| `0x00B808D0` | refresh a handle when `+0x58` = 0 | (`0x00A7C960`) |
| `0x00B80920` | external attach request (enemy code `0x0046…`..`0x0088…`) | stores `+0x110C` / `+0x1110` / `+0x1114` / `+0x1134`, `+0x1118` = 0, `+0x111C` = 1 |
| `0x00B80980` | "game mode 5 with `+0x1400`" | the global `0x01BEA100` (`0x00C13920`) `vtable +0x68` = 5 ∧ `+0x1400`; asked by enemies |
| `0x00B80E20`, `0x00B80EC0`, `0x00B810A0`, `0x00B81350`, `0x00B813F0`, `0x00B81490`, `0x00B816D0`, `0x00B81970`, `0x00B81A10`, `0x00B81F60`, `0x00B82030`, `0x00B820E0`, `0x00B82190`, `0x00B82250`, `0x00B82410`, `0x00B82540`, `0x00B825E0`, `0x00B82900`, `0x00B82A30`, `0x00B82AD0` | state inits `[2]` | AvoidEnemy `+0x34`/`+0x38` 0; AvoidMiddleOverJump same; CatLeap `+0x40..+0x48` 0; DiveRoll `+0x30` = 1.0; DownwardCliffOverJump `+0x38..+0x48`, `+0x54` 0; FreeFall `+0x34` 0, `+0x50` = 1.0; Idle `+0x34` = −1; MiddleCatLeap `+0x40..+0x5C`, `+0x6C`, `+0x70` 0; MiddleOverJump `+0x34..+0x4C` 0; OvercomeBridge `+0x30`, `+0x38` 0 and sets `DAT_01BEA060 \|= 0x8000000` (blocks `0x00B80840`); OvercomeContainer `+0x34`; OvercomeEnemy `+0x34..+0x4C`; OvercomeMissile `+0x40..+0x54`, `+0x74`; OvercomeTrainToTrain `+0x30`, `+0x34`; Run `+0x30` = −1, `+0x34`, `+0x38` 0; ShortCliffOverJump `+0x34` = −1; Sliding `+0x34` 0, `+0x30` = 1.0; UnevenCliffOverJump `+0x38..+0x40` 0; WallEdgeGrab From Below / Over `+0x34` / `+0x38` / `+0x3C` 0 |
| `0x00B81590` | GlobalState `[7]` | base forward (phase 6) |
| `0x00B812F0`, `0x00B81FD0`, `0x00B82140`, `0x00B82200`, `0x00B82E30`, `0x00B82EC0`, `0x00B82F50`, `0x00B83680`, `0x00B837A0`, `0x00B838B0`, `0x00B83A50`, `0x00B83C00` | state constructors (all from the factory `0x00B91CC0`) | Dead, OvercomeBridge, OvercomeEnemy, OvercomeMissile, ZangekiDatsuJump, ZangekiDatsuShort, ZangekiEventQte, ZangekiMove, ZangekiOnParts, Zangeki, ZangekiTate, ZangekiYoko: `StateMachineNode` ctor + member handles (`0x00A7C930`) / lists |
| `0x00B82D90` | ZangekiCut enter `[3]` | first entry: `0x00C5FD80(&DAT_01D61860)` (the cut-target list reset), then base |
| `0x00B81BE0`, `0x00B81DF0` | yaw toward a point in a frame | (p + offset) through the matrix's rotation, out = (0, atan2(dx, dz), 0); from `0x00BAD100` / `0x00BAED20` (narrow scaffold) |
| `0x00B83E50` | character idle test (enemy code) | `+0x2F4..+0x300` = 0, `+0x304` < 1, `+0x5D8` ≤ 0 |
| `0x00B83EA0` | `0x005EDC60(p)` on `+0x38C` and `+0x390` | |
| `0x00B84230`, `0x00B842F0`, `0x00B84400` | array reserve (n × 0x120 / 0x20 / 0x18, 32-aligned) | `+4` data, `+8` capacity, `+0xC` count, `+0x10` owned; out-of-memory log `DAT_0163CADC` |
| `0x00B84510` | cast to the class `DAT_01B352C0` | null if not |
| `0x00B847B0` | constructor | `+0x104` = −1, `+0x110..+0x118` 0 |
| `0x00B84980`, `0x00B849E0` | for each 0x50-byte entry's handle call `vtable +0x1C` / `+0x20` | |
| `0x00B84A40` | `GetMoneySlotPl0010` event | event 0xE: an item of class `DAT_01DC53D8` with `+8` → its `vtable +0x238`; Raiden `+0x3BD0` += 1, `0x00DDA360(0, 1, 1, 10)` (pad rumble, inferred) |
| `0x00B84AC0` | `SlashStartSlotPl0010` event | event 0x11 with that class → `Pl +0x41A8` = its `[1]`; event 0xE → `0x00DDA360(0, 1, 1, 2)` |
| `0x00B84B50` | `StateMachineFactoryPl0010` destructor | |
| `0x00B84B90` | registers Raiden globally | `+0x2320` = `DAT_01BEA1D0`, `DAT_01BE8E54` = Raiden, `DAT_01BE8E58` = model; from `0x00AC2180`, `0x00C02660` |
| `0x00B84BF0` | tunnelling guard | timer `+0x3B94` −= dt; when 0 and none of `DAT_01BEA060` `0x400` / `0x40000000` / `0x8000000` / `0x2000000`, and the model root (`0x00A12210(0) +0x40`) moved ≥ 1 m since `+0x3B70`: ray "Nuke " (`0x0090B130`) from the old root to the new; on a hit Raiden is moved back by (old pos `+0x3B80` − pos) and the proxy teleported (`0x008E4580`); then the roots / positions are stored |
| `0x00B85190` | Ripper Mode start | `bgm_Ripper_Enter2`, `vtable +0x3E0(100, +0x3470)`, `+0x31A4` = 20.0, `+0x3184` = 1, `+0x31A0` = 0; hit stop 45 / 0.1 unless `DAT_01BEA094 & 0x800` or `+0x3454` > 0; SE `core_se_btl_ripper_in`, voice `pl0010_vo_spl_ripper` unless `DAT_01BEA064 & 0x1000` |
| `0x00B852E0` | input of action `0xD0` (stagger) | per frame `vtable +0x320(1/60)`; in phase 3 the timer `+0x920` −= 15 × (`+0xCFC` ≠ 0) + (`+0x2600` ≠ 0): pressing buttons shortens the 300-frame stagger |
| `0x00B85350` | Chance slow request (enemy code; field names from the debug print in `0x00C064C0`: `+0x341C` m_ChanceSlowTime, `+0x3420` m_EmChanceSlowRate, `+0x3424` m_PlChanceSlowRate, `+0x3428` m_interEmChanceSlowRate, `+0x342C` m_interPlChanceSlowRate) | (time, scale a, scale b, `+0x3450`, start flag, `+0x3430`): time 0 clears (`+0x341C` 0, scales 1, `DAT_01DC08D4` 0, `+0x3458` 0); a longer time replaces the running one (old scales to `+0x342C` / `+0x3428`); `0x00B7AA00` when starting with the flag |
| `0x00B856E0` | lock-on target upkeep (from `0x00B85D20`) | lock-on `+0xE0C`, target `+0x129C`; flick bits `+0xCFC & 0x100000 / 0x200000` (pad bits right stick left / right) switch targets with `0x00C57F00(player, 15.0, current, 0x100000 set)` (ported); the lock drops past target radius + 20 m; held lock `+0xE10` takes `+0x12A8` or `+0x1290`; feeds the lock-on manager `0x00C26530` (`+0x2C` target, `+0x24` / `+0x1C` soft targets within 5 m, auto search `+0x58(pos, yaw, 30°, 5 m)`; not ported) |
| `0x00B85AE0` | input `0x4A`: pick a target | cone 46° (0.8029) / 10 m around the stick yaw (pushed) or the facing; mode 1: 6 m / 40°, 8 m / 180° when `vtable +0x1D8`; else 10 m / 180° with `+0x1D8`; `0x00C58490` |
| `0x00B85BE0` | the same search, no result | mode 1 5 m, mode 2 10 m, 46°; 180° with `+0x1D8` |
| `0x00B86010` | attack target `+0x1290`, aim copy `+0x1370` (from each attack action's start: `0x00B86B00`, `0x00B97xxx`..`0x00BA7xxx`, `0x00BF4E00`, `0x00C070A0`) | clears the aim copy (`0x00C14F90`); lock target `+0x129C` (argument 1) else forced `+0x12A8` becomes the aim copy and stays unless the stick is pushed and its part point is > 60° off → re-search 10 m / 46° (180° with `vt+0x1D8`) → attack target 30 frames and aim copy; with neither, the attack target (its owner's `+0x40/+0x48` against the stick) is kept or searched again, then the aim copy |

### Raiden's target handles (`player/targeting.rs`, 2026-10-12)

`Pl0000` keeps handles `{part, timer, keep}` to the enemies' lock-on parts: lock `+0x129C`, forced `+0x12A8` (480 frames, set by grabs / events), attack `+0x1290` (30 frames), grab `+0x1370`. `0x00B794F0` ticks one (cleared when its part is unusable, the timer −`+0x910` unless keep). `0x00B85D20` per frame: the timers; the attack target = `0x00B85BE0(0)` (46° / 10 m, 180° when `vt+0x1D8`) else the 45° / 12 m cone around the camera yaw, kept if equal to the current one or taken when none; then `0x00B856E0`. The lock-on is a **toggle**: a press of the `+0xE08` button (RB; key config entry 12 = E) flips `+0xE0C` (`0x00B93790`); the press takes the forced target, else the attack target; without a press it holds while the part is within reach + 20 m. `0x00B86010` (as an attack starts) re-searches along the pushed stick when the lock / forced / attack target is more than 60° off it. `0x00B7B180` = what attacks aim at: grab, forced, attack target. The lock button is `+0xE08` (0x2000 = RB) and sub-weapon `+0xE3C` (LB) in pad layout 0 (`0x00B79E20`); the Rust input had them swapped. Not ported: the right-stick target switch (`0x00C57F00`, comparator `0x00C152E0` undecoded), the lock-on manager's soft targets for Blade Mode, `vt+0x1F4` (the preferred test of `0x00C4DF80`).

Target switch `0x00C57F00(this = manager, player, extra = 15.0, current, next)`: the parts that are active (flag 1), enabled, on screen (`0x00C15090`: inside the viewport, depth > 1), usable and not flag 4 (`0x00C414C0`), of other owners and within part reach (`+0x18`) + extra of Raiden are projected (`0x00D9FA80`), sorted ascending by screen x (`0x00C152E0` is the less-than test of the quicksort `0x00C4C4E0`: x of the first below the second's), and the one before (`next` = 0, the `0x100000` flick) or after the entry matching `current` (same owner and bone; the last match counts) is returned. Pad bits (`0x00DDAAC0`): right stick x <= −T / >= T (T = the left stick's, 600) -> `0x100000` / `0x200000`, y -> `0x400000` / `0x800000`. Keyboard / mouse (`0x00A1D9E0`): in the normal mode W / S / A / D set `0x400000` / `0x800000` / `0x100000` / `0x200000` (the right group, with the value in the left stick; the aim mode uses the left group and is not modelled); the mouse sets `0x200000` / `0x100000` (x >= 0 / < 0) on frames where |dx*100| is larger than the previous frame's (y: `0x400000` for >= 0, `0x800000` for < 0), so a flick raises the bit while it speeds up.

Entity base vtable defaults (`Em0010`, `Em0020`, `Em0030`, `Em0200`, `Em020a`, `Pl0000` all keep them): `+0x1D4` stores `+0x68C`, `+0x1D8` reads it ("wide"), `+0x1F0` stores `+0x6B4`, `+0x1F4` reads it ("preferred", asked by `0x00C4DF80`), `+0x210` returns null (only `Em01a0` overrides it: the owner-body fallback of `0x00B7B380` / `0x00B7EBA0` finds nothing for R-00 classes). `+0x68C`: `0x00C104B0` clears it before the action's input handler; the handlers of the aerial attacks (`0x5B` / `0x5C` `0x00B8D240` / `0x00B8D2F0`, `0x5D` `0x00C09520`), `0x5E` `0x00C096E0`, `0x60` `0x00B8D3B0`, `0x69`..`0x6C` `0x00C0A340` (button 0x2B), `0x6B` / `0x6C` `0x00B9B1D0`, `0x9A` `0x00B8EEA0`, `0x9B` `0x00C0D2F0`, `0x9D` `0x00BA1840`, `0x9E` `0x00C0D8A0`, `0x9F` / `0xA3` `0x00BA1AF0`, `0xA1` `0x00C0DB60`, `0xA2` `0x00C0DD10`, `0xAD` `0x00B8EF50`, `0xB1` `0x00B90A20`, `0xB3` / `0xB4` `0x00C0E7D0` / `0x00C0E940`, `0xBD`..`0xC0` `0x00B97230`, `0xD1`..`0xD6` `0x00B942C0`..`0x00B94460`, the jump input 4 from phase 2 `0x00BBF3B0` set it to 1; the ground combos do not. `+0x6B4`: `Em0010`'s update `0x00B5F130` sets it to 1 in its ordinary state dispatch (not when `+0x1744` is 1 / 2), the state callbacks `0x00B2F6A0`.. / `0x00B3D700` / `0x00B3DA70` set it to 0 when `+0x1764` is 0; no other R-00 class sets it. The lock-on camera's aim point is `0x00DB5A00`: the object's `+0x40..+0x48` (Gekko `0x20030`: 1 m behind it), id `0x20080` the part's point with the object's y; `cLockOnMarkerDisp` (`0x00CEF720`, `hud0523`) is not Raiden's marker: its point is `cGameUIManager` (`0x01DC1430`) slot 0 = Raiden's bone 1, and it is requested only through `0x00CD53E0` (no R-00 caller). Raiden's reticle is `cEnemyTarget` (`docs/ui.md`).

### `0x00B865A0`–`0x00B88E20`: skill gates, Pl0000 virtuals, hit points, bone offsets

`0x00C13920` returns the global at `0x01BEA100` (the player manager; `vtable +0xAC(bit)` = a skill / item owned, `+0x68` / `+0x6C` / `+0x58` return mode / costume / type indices used below).

| Address | What | Notes |
|---|---|---|
| `0x00B865A0` | target off to the side | `0x00B85BE0` search (mode 1 when the arg is 0); the target counts only when ≥ 50.0° off the facing (angle² ≥ 0.7615436) |
| `0x00B866C0`, `0x00B866E0` | `Pl0000` slots 8 / 7 (shared with the DLC bodies) | `0x00A92550` / `0x00A92520`, then with `+0x7C4` the entry list's `vtable +0x20` / `+0x1C` (`0x00B849E0` / `0x00B84980`) |
| `0x00B868A0`, `0x00B868E0`, `0x00B86920`, `0x00B86980`, `0x00B86A20` | skill gates of the attack chooser `0x00C070A0` | not in mode 5 with `+0x1400`; skill bits 1 / 2; 4 (0x40 in mode 2) / 8 (0x80 in mode 2) / 0x20 (0x100 in mode 2) |
| `0x00B86A90` | skill 0x2000 gate (free run `0x00C07A90`, `0x00B86B00`) | only in modes 0 and 5 (the listing passes mode 5 whatever `+0x1400`; that test is behind a third mode read) |
| `0x00B87070` | `Pl0000` slot 138 | false with `vtable +0x1FC` / `+0x230`, or `+0x7CC` with `0x00D82980(0x20)`; else not in action `0x13` |
| `0x00B870C0` | `Pl0000` slot 139 | false in actions `0xC9`..`0xCB`, `0xD5`, `0xD6`, `0x13`, with `vtable +0x230` or `0x00B7E4C0` |
| `0x00B87120` | `Pl0000` slot 133 (vtable `+0x214`): speed set (batch 14: not a colour set; `0x00E04A00(b, a)` is a speed target) | (a, b, frames): frames > 0 stores a pending set (`+0x730` / `+0x734` / `+0x738`); else applies `0x00E04A00(b, a)` to the model and the three attached models |
| `0x00B87260` | `Pl0000` slot 134: its per-frame timers | `+0x73C` (values `+0x740` / `+0x744`), `+0x748` (`+0x74C` / `+0x750`), `+0x734` (`+0x730` / `+0x738`): when one runs out the set is applied to the model and attachments |
| `0x00B876D0` | costume 8 / 9 special | with `DAT_01BEA090` bit 24 clear and the manager's `+0x6C` = 8 or 9: true when `DAT_01BEA010 % 4` = 1, else when the item hash `0x2A5686E6` (`0x4B211EB7` for 9) is owned (`0x0094E5E0`, `0x00949770`) |
| `0x00B87840` | hit points down | with `+0x3828`: `+0x870` −= n, kept ≥ 1 with `DAT_01BEA094 & 0x4000` (no death), ≥ 0 |
| `0x00B878B0`, `0x00B87910` | Blade Mode energy cell n tests | cells at `+0x3820` (0x18 each: `+4` energy, `+0xC` capacity, `+0x14` locked; count `+0x3828`): `0x00B878B0` = partly filled (not empty, not full), `0x00B87910` = full; with `DAT_01BEA090` bit 31 the single gauge `+0x3830` / `+0x3834` |
| `0x00B87970` | voice pitch by the manager's `+0x58` | 3 → 0.9, 7 → 1.15, 5 / 6 → 1.1 on Raiden's sound object (`+0x118C`, `0x00E36720`) and the attached body's |
| `0x00B87BD0` | `Pl0000` slot 226: reset to idle | `0x00B7FA30(0)`, `+0x26E0` = 0, action 0 (1 when `0x00A8D9D0`), `vtable +0x39C` |
| `0x00B87DF0` | "target within ±angle of a yaw" | the handle's position in Raiden's frame (`+0xF0` matrix); `atan2` vs the given yaw, true when the difference² ≤ limit² |
| `0x00B87F20` | store bones `0x12`, `0x16`, `0x91`, `0xD1` world positions | `+0x2350`, `+0x2360`, `+0x2330`, `+0x2340` |
| `0x00B87FF0` | pin those bones | for each flag `+0x2378` / `+0x237C` / `+0x2370` / `+0x2374`: move the model by the bone's drift since `0x00B87F20` (through `+0xF0` / `+0xB0`); flags cleared |
| `0x00B88400` | effect on the held handle in mode 2 | `0x00A9E290(&DAT_0163B5F4, …)` |
| `0x00B88480` | cast a handle to the class `DAT_01BE9F20` | |
| `0x00B88550` | manager `+0x58` is 4 or 8 | |
| `0x00B88710` | `Pl0000` slot 231 | effect on the attached body (`0x00A9F3C0`), bone `0x710` offset (0.0366, −0.0078, −0.2008), rotation 0 |
| `0x00B887D0` | sheath / weapon bone 6 offset by costume (`+0x6C`) | 1: (−0.027, −0.003, −0.017) rot (80°, 25°, −5°); 2 / 3: (−0.009, 0, 0.01) (100°, 45°, 0); 4: (−0.01, −0.005, −0.007) (80°, 25°, 0); 7: (0.07, −0.09, 0.024) (−110°, −60°, 70°) |
| `0x00B88960` | `Pl0000` slot 146: shadow / draw list | `0x00E03080` for the model (0), the weapon (1), the attached body (2) |
| `0x00B88A80` | input: the rotation-command attack `0x77` | phase byte `+0x2C30`: 0 → timer `+0x2C2C` 0, armed; 2 → 3; then the timer −= dt, and with no lock flags (`DAT_01BEA060` bits) nor `vtable +0x1FC` nor `+0x4E4`, a press of the `+0xE24` mask or `+0x256C` within 30 → action `0x77` |
| `0x00B88B90` | timed effect `0x6F` | `+0x10C8` = 1 → spawn (`0x00A82090(&DAT_016A2250, 0x40501)`), 52.5 s (`+0x10CC`) counted by dt, then removed |
| `0x00B88C50`, `0x00B88D30` | array reserves at boot | 16 × 0x120 (`+0x2970`, `+0x2974` 0); 16 × 0x20 (`+0x2BAC` = −1, `+0x2BA0..+0x2BA8` 0) |
| `0x00B88C90` | copy constructor (`+0x100` handle, `+0x104..+0x11C`) | |
| `0x00B88E20` | the attached body's pad-driven motions (`0x00AA24B0`, `0x00BF2CC0`; purpose not identified) | phase `+0xB9C`: plays motion `+0xBA0` = the last held of buttons `0x30..0x37` (1..8) on the attached body (`0x00A9F3C0`, blend 1/30), follows changes, 10 s idle `+0xBA8`; a second machine `+0xBAC` waits 60..120 s (random; 3 s on a 1-in-4) then plays 9 unless button `0xB`; the attached body's `vtable +0x64` while active |

Port (`player/gates_b86.rs`): `0x00B865A0`, `0x00B87F20`, `0x00B88A80`, `0x00B88B90`, `0x00B88E20` are translated (engine calls come back as requests). Partial, with the parts not modelled: `0x00B866C0` / `0x00B866E0` only the `+0x7C4` test (`0x00A92550` / `0x00A92520`, `0x00B849E0` / `0x00B84980` not modelled); `0x00B87120` / `0x00B87260` return the `(b, a)` sets, `0x00E04A00` on the model and attachments not modelled; `0x00B87BD0` only the action list (`0x00B7FA30`, vt+0x39C not modelled); `0x00B87DF0` ported with the `+0xF0` matrix, but the parry caller has no such matrix and calls the angle part `within_yaw` on world deltas; `0x00B87FF0` the `+0x5C` w-term and the per-bone `0x00A12310` call not modelled; `0x00B88400` only the condition (`0x00A9E290` not modelled); `0x00B88480` the type test (`0x00DD6D80`) is an input; `0x00B88960` only the call order (`0x00E00900` / `0x00E03080` not modelled); `0x00B88C50` / `0x00B88D30` only the field clears (`0x00B84230` / `0x00B842F0` reserves not modelled); `0x00B88C90` the `0x0043E160` base and `0x00A7C960` handle copy not modelled.

Raiden 4 (batch 14): `0x00B8CED0` (attack homing) reads Raiden's own `+0x1380` / `+0x1384` (ESI = this), which only the constructor `0x00AB3590` writes (0; the other writer `0x00AF6E90` is RAY on itself); the target ref is `+0x1370` (`0x00C15010`: the part bone's point + offset); the target's `vtable +0x228` is `0x00AC4B90` on the enemy base (Em0010 / Em0030 slot `0x228`): its motion flag 0x1D clear. Turn constants: `vt+0x308(0.2, 0.1° [0x0163D824], 30°)` and `([0x0163B728] 0.1, 0.01°, 5°)`. `0x00B81BE0` / `0x00B81DF0` are byte-identical: the yaw `atan2(dx, dz)` of `M·(p+o) − M·p` (the translation cancels). `0x00B87DF0`'s `+0xF0` is the inverse up frame of `0x00B893E0`. `0x00B7A7C0` counts `+0xCFC != 0` plus `+0x2600` (the stick's fresh push).

### `0x00B893E0`–`0x00B8C730`: up vector, QTE safety casts, Blade Mode work accessors, wall-grab tests

`+0x7D0` is the Blade Mode work object (class id `DAT_01BE9EF4`, checked with `0x00DD6D80` before every access); `+0x4268` (`17000`) the free-run analyzer; `+0x40D4` the `Pl0010Constant` block (`+0x124..+0x148` the wall-edge grab constants, `+0x14C` the stick dead zone).

| Address | What | Notes |
|---|---|---|
| `0x00B893E0` | set Raiden's up vector | normalised (fallback (0, 1, 0) with a log `DAT_0163D0AC`); the rotation from +Y (`0x00DE2BC0`, identity when parallel) into the matrix `+0xB0`, its inverse `+0xF0`; with the flag also copied to `+0xD80` / `+0xDC0`; the proxy's up (`0x008E29C0`) |
| `0x00B89630` | `Pl0000` slot 224 "may start an event / pick-up" | false with `+0x4E4`, `DAT_01BEA060` `0x2000000` / `0x40000000` / `0x8000000` / `0x20000000`, `0x00416910(0x15)`, or `0x0099A2E0` ∧ `0x00D466F0`; true in actions 0 / 2 / 3 |
| `0x00B896B0` | `Pl0000` slot 225 | mode 5 with `+0x1400` → `+0xB74` = 1 (drawn); `vtable +0x388(0)` |
| `0x00B89800` | Blade Mode work: its handle's `vtable +0x70` | from `0x00BEE8D0` |
| `0x00B89850`, `0x00B89A20` | QTE safety casts ("`Pl0000::qteSafeCheckForward` / `Return`", "`qteZangekiSafeCheckForward`") | a pending move `+0x3E60` / `+0x3E70` (cleared): two rays (`0x0090B130`, layer mask `0xFFFF0006`, flags 0x60) from 1.5 m above the feet to 1.5 m above the target and back; the move is applied through `vtable +0x7C` when either cast returns non-zero (the cast's return sense not traced) |
| `0x00B89F30` | Blade Mode wanted from the air / special inputs | not with `DAT_01BEA090 & 0x8000`; button `0x17` or `1` held or the hit stop `+0x341C` > 0, and `0x00B89E20` |
| `0x00B8A1D0` | Blade Mode work reset (enemy code, `0x00BD2F70`) | clears its pose / vectors (`+0x47C..`, `+0x408..+0x4C4`), `+0x478` = 1, `_DAT_01BEA9A4` and `_DAT_01D61AB0` = 0, the proxy `0x008E6D00` |
| `0x00B8A620` | leave free-run | proxy radius 0.35 (`0x008E4780`), `+0x5074` / `+0x416C` = 0, `+0x5080` = 1, the Blade Mode work's machine reset (`0x00D82DE0`), `DAT_01BEA060 &= ~0x400000` |
| `0x00B8A670` | executable pick-up / zandatsu grab within 5 m | with the held handle's root within 5 m and `vtable +0x380`: `DAT_01DC1300` = `DAT_01DC12FC` = 1; a press of the `+0xE38` mask → `0x00A94480(3)`, `+0x1400` = 0, `+0xB74` = 0, `vtable +0x388(0)`, action `0xC4` |
| `0x00B8A740` | sheath visibility | sheath arm mesh "saya_arm" on the body and "connect" on the weapon toggled by: costume bit (`+0x4C0 & 1`), `+0x13FC`, buttons `0x26` / `0x27` / `0x29`, `+0xB74` (sheathed / drawn), `+0x1400`; hidden under `DAT_01BEA090` bit 31; the weapon model's `vtable +0x1C` / `+0x20` show / hide |
| `0x00B8AAE0` | sheath bone `+0x1424` | `0x701`; mode 2 `0x730`; mode 4 `0x50C`; button `0x15` → `0x703` |
| `0x00B8AF00` | free-run stick yaw | when the stick (`+0xD08`, `+0xD0C`) is past the dead zone: the camera rotation (`0x00DA0640` into `+0xD40`) turns it into a world yaw `+0x41B4` (`0x00A8EC30`). Ported: `player/controller/blade_exits.rs` `stick_yaw` (translated) |
| `0x00B8AFD0` | which foot leads (2 / 3) and its position | bones `0x16` / `0x12` (feet); compares the two foot normals' `+0x40F0` / `+0x4110` z and y: returns 3 with bone `0x12`'s position, else 2 with `0x16`'s; y = Raiden's |
| `0x00B8B5D0` | stick pushed and the run button held | stick² > dead zone², `+0xE48 & +0xCF8` |
| `0x00B8B840` | `0x2F` WallPop test | not with `DAT_01BEA090` bit 31; wall record valid (`+0x544`), `+0x507C` = 0, falling (`0x00B79180`: proxy vy < 0); no ground under (`+0x41E0` = 0): wall signed height `+0x550` > `kMaxHeightOfWallEdgeGrabFromOver` and distance ≤ 0.75; with ground: height > −that, ground distance `+0x41E4` ≥ 0.5, distance ≤ 0.5 |
| `0x00B8B920` | `0x2E` WallEdgeGrabFromOver test | falling (proxy vy < 0), `kMinHeightOfWallEdgeGrabFromOver` ≤ wall height `+0x54C` ≤ `kMax…`, no ground, distance ≤ `kDistanceOfWallEdgeGrabFromOver` |
| `0x00B8B9C0` | `0x2D` WallEdgeGrabFromBelow test | the same rising (vy ≥ 0) with the `…FromBelow` constants |
| `0x00B8BB10`, `0x00B8C050` | Blade Mode work `+0x2F4` / `+0x528` getters | |
| `0x00B8BCD0`, `0x00B8BD70` | park / restore the hit stop in the work | stores `+0x341C` / `+0x3424` / `+0x3420` / `+0x342C` / `+0x3428` into `+0x3C8..+0x3DC` (flag `+0x3C8`) and sets 5.0 at scale 1; restore puts them back |
| `0x00B8BE20` | work `+0x3E4` = 1 | (the `DatsuTargetCreate` flag, see `0x00B91420`) |
| `0x00B8BE50` | work `+0x3E8` = 1, `+0x510` = the given vector | (the `SlashKogekkoBall` slot) |
| `0x00B8C170` | force the death action `0xD9` | under `+0xBC0` lock: `+0x3BCC` = 0; if `0x00D82980(0x44)` (in Blade Mode) the work's machine reset, `+0x3EC` / `+0x3F0` / `+0x188` = 0, `+0x40C8` = 0; action `0xD9` |
| `0x00B8C220` | work `+0x530` ∨ `+0x52C` | |
| `0x00B8C2B0` | release a held enemy (class `DAT_01BE9CA8`) | effect `0x6F` off, `0x0093BDD0` re-parent, handle cleared, `0x00B7AA80` |
| `0x00B8C350` | `0x005EDC60` on the work's `+0x38C` / `+0x390` when `vtable +0x32C` | |
| `0x00B8C400` | nearby-enemy notice (`+0xBFC`) | for three class ids: the nearest within 5 m whose direction · Raiden's forward ≥ 0.3 → `0x00C209F0()->vtable +0x14(0xB)` — the classes are `0xD0800..2` (`sd0800`..), none in R-00: not R-00 |
| `0x00B8C600`, `0x00B8C630` | inputs of actions `0x21` / `0x22` (codec walk) | `vtable +0x320(1/60)`, `+0x3F0` |
| `0x00B8C660` | input `0x23` | not `vtable +0x34C` → `0x22`; stick pushed (unless `DAT_01BEA094 & 0x40000000`) → `0x24`; with `DAT_01BEA094 & 0x100000` the stick x `+0xD10` > 200 → `0x25`, < −200 → `0x26` |
| `0x00B8C730` | input `0x24` | not `+0x34C` → `0x22`; phases 1 / 3 with stick² < 62500 (250) → phase 6 + action `0x23`; phase 5: < 250 → same, < 850 → phase 2 |

### `0x00B8C800`–`0x00B8EEA0`: codec walk, message filters, weapon multipliers, held-stance inputs

Input handlers (called by the dispatcher `0x00C104B0` with the current action `+0x618`) start the same way: `+0xB78` = 1 unless button 0 is held, `vtable +0x320(1/60)` (the action's step), `+0x26D8` = 1, then `vtable +0x34C` (forced event) → `vtable +0x388(0)`.

| Address | What | Notes |
|---|---|---|
| `0x00B8C800` | inputs `0x25` / `0x26` (codec walk turns) | not `+0x34C` → `0x22`; `0x25` ends below stick x 190 (→ `0x23`), `0x26` above −190; past ±200 the other side `0x26` / `0x25`; pushed → `0x24` |
| `0x00B8C900` | `Pl0000` slot 83: message accept filter | none with `DAT_01BEA090 & 0x1000`; message 0: no `+0x3184` and the sender's `vtable +0x180`; 8: a live handle; 0x28 / 0x29: not in action `0x10B` and not locked on; 0x32: `+0x53F0` bit 30 clear; 0x3A: no held handle; accepted always: 0xB, 0xE, 0xF, 0x10, 0x11, 0x1A..0x1C, 0x23, 0x2A, 0x2D, 0x30, 0x31, 0x33, 0x37..0x39, 0x40, 0x42, 0x44..0x46, 0x49, 0x4A..0x4C, 0x51, 0x52, 0x57..0x64, 0x68, 0x69, 0x6B |
| `0x00B8CBD0` | `Pl0000` slot 97: grab response | with a sender and its record, not in `vtable +0x32C`: message 0x49 without `0x00B7E760` → 9; else with no `+0x3184` and record `+0x8C` bit 30 set (bits 29 / 25 clear) → 8 when record `+0x11` ≤ 5, else −1 |
| `0x00B8CC70` | `Pl0000` slot 98: grabbed | `+0x10D4` = 8.0, `+0x2568` / `+0x256C` / `+0x25A4` = 0; response 9 → `0x00B7B380` (attach to the grabber), action `0x2E`, `vtable +0x220(10)`, grabber kind `0x20070` → action `0x33` |
| `0x00B8D3B0` | input `0x60` | `+0xF50` = 0; `vtable +0x1D4(1)`; phase 4 with the step done → action `0xB` (fall); Blade Mode (`0x00B89F30`) → `0x00B7E090(0)`; past phase 2 with the target: when it accepts message 0x26 / 0x3B (Raiden snapped onto its top: `vtable +0x140` height), 0x35 / 0x3E (onto its position), within 1.2 × its height (`+0x144`): yaw copied, `DAT_01BEA060 \|= 0x2000000`, `0x00B8A040`, shake 20 (`0x00DB3E80`), both sides told (`vtable +0x150`) |
| `0x00B8DAA0` | `Pl0000` slot 160: "Pl0000 ViewRay" | cast (layer 4) between two points; ignores the given object's own bodies and bodies of kind `0x201A0` when the object is one too |
| `0x00B8DBB0`, `0x00B8DC40`, `0x00B8DCC0`, `0x00B8DD50`, `0x00B8DDD0`, `0x00B8DE40` | `Pl0000` slots 232..235, 238, 239: attack multipliers | weapon type = manager `+0x58` (8 → the fixed `+0x17EC` / `+0x17F4` / `+0x17FC`), its upgrade bytes from manager `+0x5C(type)` (or `+0x70(mode)` with `+0x68`); table `+0x142C` / `+0x1434` / `+0x19CC` / `+0x19D4` / `+0x0C..` ((level + type × 6) × 0x14), × `+0x1C9C` / `+0x1CA4` [`DAT_01BEA024`] × `+0x1DF0` / `+0x1DF8` [`DAT_01BEA010` % 4]; slot 239 returns upgrade byte 3 |
| `0x00B8DE70` | weapon mesh bits | the weapon model's `+0x280` bits 0x200 / 0x400 / 0x800 by type (default, 3, 7) |
| `0x00B8DF80`, `0x00B8E230` | inputs `0x7F` / `0x85` | common part then `0x00B8CD60` (parry) |
| `0x00B8E000` | input `0x83` (held stance A, stand) | parry first; Blade Mode; the hold mask `+0xE3C` released or `0x00416D50(8)` → `0x87`; pushed → `0x84`; phase 1 with `+0xE40` → `0x85` |
| `0x00B8E120` | input `0x84` (stance A, moving) | released or `DAT_01BEA090 & 0x800000` → `0x87`; stick < 250 → `0x83`; phase 1 with `+0xE40` → `0x85` |
| `0x00B8E2B0` | input `0x88` | parry, Blade Mode |
| `0x00B8E590`, `0x00B8E6D0` | inputs `0x8A` / `0x8B` (held stance B) | costume 9 with `+0xE48` → `0x8F`; `+0xE3C` released or `DAT_01BEA090` `0x1000000` / `0x800000` → `0x8E`; pushed: run (> 900 and not `0x00416D50(7)`) `0x8D`, else `0x8C` |
| `0x00B8E810` | input `0x8C` (stance B walk) | as above; below 250 → phase 4; past 900 → `0x8D` (sub 0, or 2 after 10 frames of phase 1) |
| `0x00B8E9B0` | input `0x8D` (stance B run) | below 250 → phase 4; ≤ 850 → `0x8C` sub 2 |
| `0x00B8EAE0` | input `0x91` (aim) | released / `+0x2794` / `DAT_01BEA090` bit 24 / `0x00416D50(8)` → `0x8E`; `+0xE48` not held → `0x90`; stick within 60.8° of the left / right side → `0x92` / `0x93` |
| `0x00B8EC80` | inputs `0x92` / `0x93` (aim strafe) | after 60 frames with button `0xB`: not `+0xE48` → `0x90`; stick released → `0x91`; switches side `0x92` ↔ `0x93` |
| `0x00B8EEA0` | input `0x9A` | `vtable +0x1D4(1)`; step done → `0xC` (landing); parry, Blade Mode; button 1 → `0x00B86B00(1,1,1,1)`; `+0x27C0` → `+0x894` = 0.3 |

### `0x00B8EF50`–`0x00B91CC0`: inputs, accessories, weapons, the state factory

| Address | What | Notes |
|---|---|---|
| `0x00B8EF50` | input `0xAD` | `vtable +0x1D4(1)`; phase 3: proxy air frames (`+0x764 → +0x120`) > 60 → action 4 (jump) with `+0x2C5C` = 20.0, the step done → next phase; hold time `+0xFDC` += dt while the `+0xE24` mask is held (else 0); parry, Blade Mode, button 1 → `0x00B86B00(1,1,1,1)` |
| `0x00B8F060` | input `0xAE` | the same hold timer; released in phase 1 → `0xAD` sub 2, in phase 3 → phase 4; phase 7 with > 120 air frames → jump; then as above |
| `0x00B8F1B0` | costume / unlock test | true when `DAT_01BEA010 % 4` = 1, costume 8 / 9, or the item `0x00B7F840` is owned with `0x00B7F940` ∨ `0x00B7F980` |
| `0x00B8F340` | costume accessory meshes (`0x00AA2060`, `0x00BF2740`) | meshes "wo1001_*" of the attached body hidden, shown while the timer `+0x27A4` (−= dt) runs or button `0x24` is held; button `0x25` spawns object `0x31002` on bone `0x700` with its "wing" mesh hidden (`+0x27A8` = 1), released → removed |
| `0x00B8FB40` | enter action `0x3D` | `+0x3F80` = 1, `+0x3EE0` = 0, up vector (0, 1, 0) for the block at `+0x3EC0` (`0x00B893E0`) |
| `0x00B8FC60` | held handle's `+0x4E4` (1 when none) | from `0x00BF6B80` |
| `0x00B8FDA0` | event lock-down (from `0x00C104B0`) | `+0x26D4` = 0, `vtable +0x220(10)`, shake 5, `+0x3F94` = 0, `DAT_01BEA090 \|= 0xC000`, `DAT_01BEA094 \|= 0x100`, the proxy disabled (`0x008E6C60(0)`, velocities 0), `0x00A6DD90()->vtable +0x44(0)` |
| `0x00B8FE40` | pick object `+0x3F94` of kind `0x20120` (list 10) | within 12 m of the chest (1 m up) and, with the flag, within 70° of (yaw − offset) → held handle |
| `0x00B8FF70` | `cPl0000SaiWeapon` slot 16 (init) | `0x00B804F0`, then id `+0xA50`, `0x00AA9080(1,0)`, `+0xA64` = 3, `+0xA6C` = 30, `+0xA68` = 150, `+0xA70` = 0xA00, flag bits `+0xAEC \|= 0x40000000`, `+0xAF0 \|= 0x800`, `+0xA60` = 0x5F, `+0xAE4` = 2 |
| `0x00B90050` | carried object follow (from `0x00BEC5A0`) | phase 0 → 1: `0x00A8D280`, motion `+0xA60`, timer `+0xDCC` = 180; then timer −= `+0xB74`; while the carrier has `+0x4C0` bit 0, not `+0x4E4`, the object not `vtable +0x1FC`, not `0x00416910(6)`: its matrix = `+0xB90` × the bone `+0xB84`; else action 1 sub 4 |
| `0x00B901D0` | throw / launch (from `0x00BDC370`) | `+0xA71` = 3 (10 with `+0xA40`, flag 0x20000); spawns a projectile (`0x00D7DEA0`) with id `+0xA60`, speeds 0.3 / 0.1, angle −90°, offset (0, 0, 0.2); `+0x760` / `+0xAE8` = its handle |
| `0x00B90310` | turn the root toward a point | rotation about (up × to-point) limited by (a, b) (× `vtable +0x24` rate with the flag) applied to the root matrix (`0x00DE2BC0`, `0x00DE28E0`); translated, batch 12: `engine_math::turn_root_toward` |
| `0x00B90770` | button-condition table (enemy QTE / `0x00BF75D0`) | 0: `+0xE50` ∧ `+0xE4C` held, both counters `+0xF5C` / `+0xF60` ≤ 14; 1 / 4 / 5: `+0xE50` held with `+0xF5C` ≤ 14; 2: `+0xE24` held; 3: `+0xE24` held and pushed; 6: the target direction known and `+0x2580` set; 7: `+0xE30` pressed; 8: (not `DAT_01BEA094` bit 31) / 9: `+0xE74` set |
| `0x00B90920` | Zandatsu / grab start from the moves | `+0xE30` pressed with the held target `+0x12B4` alive and not `DAT_01BEA094 & 0x20000000` → action `0x60`, leave free run |
| `0x00B90990` | release the attach request | `+0x111C` = 0, `0x004066F0`, handle cleared, `0x00901540(0x1F)`, `0x0112C440(1.0)`, a TLS lock counter released |
| `0x00B90A20` | input `0xB1` | `vtable +0x1D4(1)`; parry; step done → `0xC`; button 1 → `0x00B86B00(1,0,1,1)` |
| `0x00B90AB0` | input `0xB2` | the same, `0x00B86B00(1,1,1,1)`; `+0x27C0` → `+0x894` = 0.3 |
| `0x00B91560` | ZangekiCut constructor | |
| `0x00B91780` | ZangekiIdle enter | first entry: the held handle of class `DAT_01B35260` gets `0x005CA1A0(work +0x528 = 0)` |
| `0x00B91CC0` | `StateMachineFactoryPl0010` slot 0: create state by id | 1 AnyDiveRoll, 2 AnyHighOverJump, 3 AnySliding, 4 AnywayHighJump, 5 AvoidEnemy, 6 AvoidMiddleOverJump, 7 AvoidSliding, 8 Body, 9 CatLeap, 0xA Dash, 0xB Dead, 0xC DiveRoll, 0xD DownwardCliffOverJump, 0xE FreeFall, 0xF Global, 0x10 HighOverJump, 0x11 Idle, 0x12 Jump, 0x13 Landing, 0x14 LongCliffOverJump, 0x15 LowOverJump, 0x16 MiddleCatLeap, 0x17 MiddleOverJump, 0x18 MiddleWallPop, 0x19 MostHighWallPop, 0x1A..0x1C NarrowScaffold Idle / Run / Walk, 0x1D OvercomeBridge, 0x1E OvercomeContainer, 0x1F OvercomeEnemy, 0x20 OvercomeMissile, 0x21 OvercomeTrainToTrain, 0x22 QuickDash, 0x23 QuickTurn, 0x24 Run, 0x25 ShortCliffOverJump, 0x26 Sliding, 0x27 SlipFall, 0x28 SlipLanding, 0x29 Turn, 0x2A TwoStageJump, 0x2B UnevenCliffOverJump, 0x2C Walk, 0x2D / 0x2E WallEdgeGrab Below / Over, 0x2F WallPop, 0x30 ZangekiChance, 0x31 ZangekiCut, 0x32 DatsuJump, 0x33 DatsuShort, 0x34 EventQte, 0x35 Forbid, 0x36 Hold, 0x37..0x3B HugeCut Down / LeftKesa / LeftToRight / RightKesa / RightToLeft, 0x3C HugeHold, 0x3D Idle, 0x3E Intercept, 0x3F Landing, 0x40 Move, 0x41 Normal, 0x42 OnParts, 0x43 Ready, 0x44 Zangeki, 0x45 Tate, 0x46 Yoko (sizes 0x30..0x220, heap `DAT_01B7BD48`) |

### `0x00B92A30`–`0x00B949B0`: Zangeki helpers, the pad update, jump input, damage apply, sub-weapons

| Address | What | Notes |
|---|---|---|
| `0x00B92A30` | button-cut plane from an angle | the segment (0, ±1000, 0) rotated about Z by the angle (degrees); from the cut states `0x00BE32A0`.. |
| `0x00B92C60` | held handle `+0x878` ≠ 0 | |
| `0x00B92CC0` | held handle of class `DAT_01B35260`: `+0x8D0` = 0 | |
| `0x00B92D70` | Zangeki exit BGM by work `+0x4C4` | 0 `bgm_Zangeki_Exit`, 1 `bgm_Zangeki_SP_Exit`, 2 `bgm_Zangeki_SP_Ray1_Exit`, 3 `bgm_Zangeki_SP_Ray2_Exit`, 4 `bgm_Datsu_Exit`; then 5 (played) |
| `0x00B92E00` | work `+0x524` += 240 | |
| `0x00B92EA0` | work `+0x240 → vtable +8(10, 0, 0)` | |
| `0x00B92F30` | cut sound by count | 0 `0x005EE210` .. 4 `0x005EE2D0`, more `0x005EE300`; above 5 always the first unless work `+0x330` = 0x20 |
| `0x00B930D0` | work `+0xE4` getter | |
| `0x00B93110` | erase entry n of a 0x120-byte array | returns n or −1 |
| `0x00B932B0` | constructor (`0x00C02660`) | handles + zeroed fields |
| `0x00B93330` | VR wall check (`0x00BF2CC0`, `0x00AA24B0`) | "vrWallCheck": a 0.5 m sphere cast 10 m along the facing from bone 5 (not with `DAT_01BEA090` bit 31); a hit on body types 0x1A..0x1C gives the wall's yaw and `+0x26C0` = horizontal distance; the VR controller (class `DAT_01B352C0`) is told; translated, batch 12: `player/vr_wall_check.rs` |
| `0x00B93680` | area flag `+0x3BB8` | `0x00C3D9D0` at Raiden's position, bit 0x400000 |
| `0x00B93700` | per-frame resets | gravity `+0x8A8` = 0.01, `+0x2658..+0x2668` 0, timers `+0x2384` / `+0x238C` (−= dt, flags `+0x2380` / `+0x2388` cleared at 0), then `0x00B85D20` |
| `0x00B93790` | `Pl0000` slot 240: pad update | copies pad `+0x2564` (0: `DAT_01B7B910`, 1: `DAT_01B7B940`) into held `+0xCF8`, pressed `+0xCFC`, `+0xD04`, sticks `+0xD08` / `+0xD0C` (left), `+0xD10` / `+0xD14` (right); masked by `DAT_01BEA070` (0x200000 all, 0x100000 stick + button 0x10, 0x20000 right stick, 0x80000 bits 0xE0), `DAT_01BEA060 & 0x48000000`, `DAT_01BEA094` (0x20000 all, 2 the attack masks), `+0x3BCC`; camera yaw `+0xD34`; stick² `+0xD28`; stick yaw `+0xD30` through the camera (held `+0x37E8` frames); stick commands `0x00B84E50`; counts down the buffers `+0x2568..+0x25B0`, `+0xE70..+0xE7C`; presses: light `+0xE20` → `+0x2568` = 10 (14 in action `0x4E` with button 2), strong `+0xE24` → `+0x256C` = 10 (14), `+0xE60` → `+0xE78` 15, `+0xE68` → `+0x2590` 15, `+0xE5C` → `+0xE7C` 15, `+0xE64` → `+0x2594` 15, `+0xE38` → `+0x25A8` 10, `+0xE34` → `+0x25A4` 10, `+0xE3C` → `+0x25AC` 10, `+0xE30` (once per `+0x2584`) → `+0x2580` 10 with its yaw `+0x258C`; hold timers `+0xE80` (strong) / `+0xE84` (light); pushed-frames `+0x257C`; parry: `+0xE28` pressed (not `+0xE18` held) → `+0x2578` = 8, with the stick pushed 1..14 frames (or an attack press when `0x009C5600`) → `+0x2570` = 10, its yaw `+0x1070`; lock-on: `+0xE08` pressed → `+0xE10` = 1, `+0xE0C` toggled (not `DAT_01BEA094 & 0x400`); the pairs (`+0x2590` ∧ `+0x2594`, or `0x00A1D280(0x15)`) → `+0xE70` = 12 and (`+0xE78` ∧ `+0xE7C`, or `0x00A1D280(0x14)`) → `+0xE74` = 12; `+0xE14` → `+0x25B0` = 10; `+0x40CC` = `+0xE48` held ∧ pushed; `+0x53E8` toggled by button bit 8 with `+0x53EC` or `0x00416D50(0x19)` |
| `0x00B94140` | inputs `0xC9` / `0xCA` (knocked down) | parry first; sub 1: button 0 with an `+0xE48` / `+0xE18` press → `0xCC` (get up); button `0xB` with `+0x2694` → `0xCF` facing `+0x2698` + π |
| `0x00B94200` | input `0xCB` | the `0xCF` part only |
| `0x00B94280` | input `0xCF` | phase 3 → 4 when the step ends; parry |
| `0x00B942C0` | input `0xD1` (knock-flying) | after 3 frames `vtable +0x1D4(1)`; locked on → parry |
| `0x00B94320`, `0x00B94400` | inputs `0xD2` / `0xD5` | step done → `0xCC`; locked on → parry |
| `0x00B94380`, `0x00B94460` | inputs `0xD3` / `0xD6` | step done → `0xD4` / `0xD7`; parry |
| `0x00B943D0`, `0x00B944B0` | inputs `0xD4` / `0xD7` | parry |
| `0x00B944E0` | Blade Mode check only | `0x00B89E20` → `0x00B7E090(0)` |
| `0x00B94500` | jump input | not with `DAT_01BEA090 & 0x10` or the flags "breakdown_1" / "breakdown_2" (`0x00D45A70`); (free-run arg) `+0xE48` held, `vtable +0x3EC`, pushed → free run (`0x00B8A510`); jump `+0xE18` pressed with the buffers `+0x25B4` / `+0x25B8` clear and `DAT_01BEA090 & 0x400` clear, not in Blade Mode (`0x00D82980(0x1D)`) → `+0x261C` += 1, `+0x2C5C` = −1, action 4 |
| `0x00B94640` | `Pl0000` slot 195: take damage | HUD notice (`0x00C1B9A0 → +0x2C`); damage > 0 scaled (`vtable +0x3B4`, `0x00FDBC60`, ≥ 1); `0x00B87840`; `+0x31A8` = 180; when life `+0x870` ≤ 0: with the auto-use item `0x23A6F56D` (manager `+0x78` = 1, its `+0x34`) → `vtable +0x3E0(199)`, `0x00C209F0 → +0x14(0xF)`; with `DAT_01BEA090 & 0x100` or the flag: life restored (`0x00B877B0(1 − life)`), `DAT_01BEA094 & 8` → `+0xB8C` = 1 |
| `0x00B94770` | heal unless `+0x4E4` | `0x00B877B0(n, 1)` |
| `0x00B94790` | sound object bits | `+0x118C → +0x280`: bit 0 set (cleared in Ripper Mode `+0x3184` = 1), bit 1 cleared; `+0x1404` → `0x00B87970`; `0x00AA36F0` |
| `0x00B948D0` | `Pl0000` slot 246: sub-weapon 1 model | "Pl0010_SUBWEP1" attached (slot 5) at bone `+0x1424` (`0x00B8AAE0`); its owner `+0x518` = Raiden |
| `0x00B949B0` | sub-weapon 2 model | "Pl0010_SUBWEP2" at bone `0x701` (slot 6), offsets `0x00B887D0`; `+0x26DC` = −1, `+0x1420` / `+0x1424` = `0x701`, `+0x1428` = 0 |

### `0x00B94B00`–`0x00BA5D30`: queued messages, Pl0000 resets, aerial `0x5E`, custom-weapon actions

The manager's `+0x6C` reads as the equipped custom weapon (it picks the sheath bone offsets `0x00B887D0`, the weapon actions below and the pick-ups' motions); inferred: none is equipped in R-00.

| Address | What | Notes |
|---|---|---|
| `0x00B94B00` | queued event pop (`0x00BF2740`) | with entries (`+0x2970`, count `+0x2858`): timer `+0x2860` −= `_DAT_01BE942C`; at 0 the last 0x120-byte entry is copied out and erased (`0x00B93110`), `+0x2974` = 1, timer reset to `+0x2864` |
| `0x00B94C10` | `Pl0000` slot 63: hard reset | `0x00A8C110`, `0x00B7FA30(0)`, `0x00B7AA80`, `DAT_01DC08D4` / `DAT_01DC08BC` / `DAT_01DC08C8` = 0, `0x00CBC9C0(1,0)`, `vtable +0x394`, `+0x3BCC` = 0; in Blade Mode the work's machine reset; in free run (`vtable +0x3EC`) leave it (radius 0.35, `+0x5074` / `+0x416C` 0, `+0x5080` 1); `+0x26D4` = 0 |
| `0x00B94D20` | `Pl0000` slot 64 | `0x00A8C180`, release a held enemy (`0x00B8C2B0`), proxy `0x008E6D00`, `vtable +0x388(0)` unless phase `0x370` |
| `0x00B94D60` | `Pl0000` slot 107 | `0x00DDBAA0(−v.y / |w|)` of the given record (an angle) |
| `0x00B94FC0` | attack-start reset (from the attack behaviours) | `DAT_01BEA090 &= ~0x40`, weapon meshes, `vtable +0x39C`, `0x00DA9230(0)`, pitch `+0x90` = 0, `0x00B8A040`, leave free run, `vtable +0x394`, `0x00A8D280`, sheath to `0x711` under `DAT_01BEA090` bit 31, layers 2..8 faded in 1/60 (`0x00A94BC0`), `+0x392C` = 3, `+0x3858` = 0, bone `0xF00` flag `+0xA2 \|= 0x1000` |
| `0x00B95270` | input `0x45` (Blade Mode) | `+0x26D8` = 1; `0x00B89F80` (leave) → `+0x3188` = 180, `vtable +0x388(0)`, `0x00B8A040` |
| `0x00B95330` | `Pl0000` slot 203 "in Blade Mode" | false with work `+0x5D4`; true with `DAT_01BEA090 & 0x20000000` or action `0x45`; else `+0x40C8` |
| `0x00B953A0` | work `+0x528` and `vtable +0x32C` | |
| `0x00B954D0` | carried pick-up (`0x00BF2CC0`, `0x00C064C0`) | sheath meshes (`0x00B8A740`); `+0x1400` = 2: the pick-up (class `DAT_01BE9F20`) updates (`0x00C11FD0`) and `0x00B8A670`; else after a first frame: by bone `0x720`'s offset (±0.09 x / y) the carry bone becomes `0x700` / `0x701` / `0x702` / `0x703` (state 0..4 `+0x13F4`) and the object is re-attached (slot 4), `0x00C11AC0` / `0x00C11BE0` |
| `0x00B95E30` | stick past the dead zone | |
| `0x00B95E80` | wall action from the free-run button | `+0xE48` held: 3 = edge grab from over (`0x00B8B920`), 4 = from below (`0x00B8B9C0`), 1 = wall pop (`0x00B8B840`), 0 none; from the jump / fall inputs |
| `0x00B96B30` | QTE end | `+0x654` = −1, `0x00DA8810(30)`, `+0x380C` / `+0x3814` 0, `DAT_01BEA060 &= ~0x2000000`, `0x00B90990`, SE "core_se_btl_qte_out" |
| `0x00B97230` | inputs `0xBD`..`0xC0` | `+0x2644` = 0, `vtable +0x1D4(1)`; parry; step done without button `0x12` → `0xC`; Blade Mode (with `0x00DA0F50` unless `+0x27D0` bit 0) |
| `0x00B99D60` | aerial attack `0x5E` | phase 0: face the target (`vtable +0x308`), unit `0x3BD` (blend 1/6), the attack target, `+0x894` = 0.2, `0x00B94FC0`, air-attack count `+0x2620` += 1, `+0x1024` 0, `+0x2654 \|= 1`; phase 1: velocity × 0.97 / 0.994 (−0.005 a frame with button `0x12`), after frame 18 pitched toward the target (−angle, default 30°); phase 2: `0x3BE`, 30-frame timer; phase 3: no velocity, `+0x1024` −= 0.03 dt, moved by (0, 0, 0.7) in its frame, the timer runs (×3 while rising); at 0 → `vtable +0x324` (phase 4 / 8); yaw and pitch eased to the target (`0x00A8DB10`, 0.1, 0.1°..3°) when ≥ 2 m; phase 4 `0x3BF` → at the end `vtable +0x388`; phase 6 `0x3C0` / phase 8 `0x3C1` (`+0x894` = 0.15) → at the end action `0xB`; ported in `player/aerial_attack_5e.rs` (translated) |
| `0x00B9D610` | custom-weapon attack (from `0x00C070A0`) | not with `DAT_01BEA090 & 0x40000`: weapon 8 / 9 (`0x00B876D0`) → `0x8A`; with `0x00B8F1B0`: weapons 1..4, 7 → `0x80`, 5 / 6 → `0x86` |
| `0x00B9F3C0`, `0x00B9F5B0`, `0x00B9F710` | actions `0x8F`, `0x90`, `0x91` | `+0xB80` = 1, `vtable +0x314`; phase 0: the attached model's motion `0xB` / `0xF` / `0xC` (blend 1/15; weapon 8 adds `0x1C` / `0x20` / `0x1D`), `0x00B94FC0`, `+0x1408` = `0x701`; then `+0x26DC` = 3, `0x00B94790`; `0x8F` → `0x91` at the motion end and turns 2°/frame up to 90°; `0x90` → `0x8B` at the end |
| `0x00B9F850` | actions `0x92` / `0x93` | cooldown `+0x2798` (`+0x2794` / `+0x2790` set at 0); motion `0xD` / `0xE` (+0x11 for weapon 8, blend 1/30); turns 0.5°/frame toward the stick within ±60° of the front / back |
| `0x00BA1840` | input `0x9D` | `vtable +0x1D4(1)`; parry; forced event → velocities 0, action `0xB`; strong held time `+0xFDC`; the target's `+0x980` in phases 1..3 → phase 4; else Blade Mode (`0x00B80720`); button 1 with a strong press → `0xA2`; with a light press → `0x5B` (or `0xB1` in mode 5); else the jump input (`0x00B94500`) |
| `0x00BA1AF0` | inputs `0x9F` / `0xA3` | step done → `0xA0` / `0xA4`; parry, Blade Mode, light → `0x5B` / `0xB1`, else the jump input |
| `0x00BA5D30` | input `0x40` | pick object (`0x00B8FE40`, 180°); in sub 2 (or sub 1 past `+0x924`) a jump press or `+0x40CC` with the stick → message `0x80003` to it; `0x41` when it is not the list's last, else `0x43` |

### `0x00BA5E90`–`0x00BAD050`: carried objects, QTE exit, parkour state enters / exits

Parkour states keep the free-run turn parameters in `+0x417C` (max angle, rad) / `+0x4180` (rate) / `+0x4184`, saving them to `+0x4188..+0x4190` on enter and restoring them on exit; `+0x4170` = 1 marks a parkour move in progress; `proxy +0x104` = 1 turns the proxy's **gravity** off (cleared on exit; `0x008E0AF0`, read by the proxy update `0x008E9360`, which then adds no g·dt² — the proxy still collides; earlier rows that say "collision off" mean this). Units: `0x2C` `60C7`, `0x30` `60B0`, `0x52` `6800`, `0xA8` `6060`, `0xA9` `6110`, `0xAB` `6062`, `0xAD` / `0xAF` / `0xB1` `60A0` / `60A2` / `60A5`, `0xB3` `6080`, `0xCA` / `0xCB` / `0xCC` `6025` / `6020` / `6021`, `0xD6` `6611`.

| Address | What | Notes |
|---|---|---|
| `0x00BA5E90` | carried object swing (`0x00BEC5A0`) | 300-frame timer `+0xDCC`; target (0, 0.3, 2.3) in the carrier's frame, root turned toward it (`0x00B90310`, 0.1 / 4°), moved at `+0xDC4` × 0.3 per unit time; when farther than 0.3 + step: the object placed at the carry matrix `+0xB90` (`vtable +0x18C`), yaw from it; dropped (`0x00A7C950`) only when that call returns 0; arrived, timer out or carrier busy (`+0x4E4`, `+0x4C0` bit 0) → action 1 sub 4. Partial port: `player/carried_object.rs` `carry_swing` (turn and placement matrix are host calls) |
| `0x00BA65D0` | `cPl0000SaiWeapon` slot 105: grab hit | with `+0x988`: stores the hit record (`+0xD30..+0xD4C`), `+0xBD0` = 1; flag 0x8000 → action 1 sub 4 when in action 1 / 2; flag 1 → the hit enemy attached: carry matrix from the hit point, the root turned to face it, `0x00B80760`. Partial port: `carried_object.rs` `grab_hit` (turn by π and the matrix maths behind `CarryHost::attach`) |
| `0x00BA6810` | QTE exit (enemy code) | proxy re-enabled (flag), `vtable +0x388(0)`, `DAT_01BEA060 &= ~0x2000000`, `0x00B90990`, velocities 0; unless `0x00D467A0` with `+0x53F0` bit 19: the QTE safety casts `0x00B89A20` / `0x00B89850`; SE "core_se_btl_qte_out". Port: `carried_object.rs` `qte_exit` |
| `0x00BA83B0`, `0x00BA83F0` | inputs `0xD8` / `0xC4` | button 0 → jump input `0x00B94500(1,1,1)`; else parry |
| `0x00BA8700`, `0x00BA8800` | AnyDiveRoll enter / exit | unit `0x30`, collision off, layer 3 off (`0x00AA92C0`), motion speed (1, 1.25, 1) (`0x00A95FF0`), turn params saved; exit restores |
| `0x00BA88B0`, `0x00BA8A30` | AnyHighOverJump enter / exit | `0xB3`, collision off, turn params saved, proxy gravity fields `+0x1C0` / `+0x1CC` kept in `+0x5C` / `+0x60` and zeroed (`0x008E0B70` / `0x008E0BA0`); launch `0x00D83250(3 m, proxy radius + 3 m, |g|)`; scale 0.5 with the wall < 1 m; exit restores the gravity fields |
| `0x00BA8B00` | AnySliding enter | `0x2C`, layer 4 off, turn params saved |
| `0x00BA8CD0`, `0x00BA8E20` | AnywayHighJump enter / exit | as AnyHighOverJump; height = 3 m, or the record's `+0x46C` when `+0x490` (the 4 m bodies) |
| `0x00BA8EF0`, `0x00BA8FF0`, `0x00BA90B0` | AvoidEnemy enter / post / exit | `0x52`, `+0x5088` = 1, `+0x4170` = 1, collision off; at the unit's end → Idle (`0x11`) if grounded or ground within `+0x160` (`kNeedHeightFreeFall`), else FreeFall (`0xE`), priority 100; exit clears the flags and the handle |
| `0x00BA9180`, `0x00BA9290`, `0x00BA9340` | AvoidMiddleOverJump enter / slot 6 / exit | `0xA8` then `0xAB` (`+0x30`), the avoided handle kept; slot 6: with `+0x38` and a request pending, ground within 0.36 or grounded → Landing 100 |
| `0x00BA9400` | AvoidSliding enter | `0x2C`, layer 4 off, `+0x4170` = 1 |
| `0x00BA9690`, `0x00BA97C0` | CatLeap enter / post | layer unit `0xCA`, `+0x4170` = 1, launch `0x00D83250(2r + kConst+0x114, record 13 +0x5BC + r, |g|)` then fixed angle 50° speed 17; post: `0xCA` ends → `0xCB`; `0xCB` ends → `0xCC` with root flag 0x80 (`+0x44`); with `+0x40`: turn params from `+0x168` / `+0x16C`, the stick yaw, ground within 0.36 / grounded → Landing 100 |
| `0x00BA9E10` | slide / dash foot pick | `0x00B8AFD0` foot (3 / 2) × the state's `+0x4C` (2 / 3) → units `0x3B` / `0x40` / `0x3C` / `0x41` |
| `0x00BA9ED0` | dash gear change | units `0x40` / `0x41` "GearMax" else "GearMin" (`0x00A9F560`), layered `0x45` / `0x46` or `0x43` / `0x44` at ±(scaled) weight, blend 1/12; the min gear with `+0x94` also plays `0x4D` on layer 5 |
| `0x00BAA3F0` | DiveRoll enter | `0x30`, collision off, layer 3 off, `+0x4170` = 1, turn params saved |
| `0x00BAA570` | DownwardCliffOverJump slot 6 | with `+0x40`: ground within 0.36 / grounded → Landing priority 75 |
| `0x00BAAA40` | FreeFall exit | clears the node's request fields, `+0x4170` = 0 |
| `0x00BAB090`, `0x00BAB230` | HighOverJump enter / exit | `0xB3`, `+0x4170` = 1, collision off, gravity fields saved and zeroed, launch over record 9 (distance `+0x3F8`, height `+0x3FC` ≤ 3 m + radius), scale 0.5 with the wall < 1 m; exit restores |
| `0x00BAB310` | idle stop unit pick (`0x00BAB440`) | after run (10), dash (0x23) or units `0x68` / `0x69` / `0x64` (run 2+ frames): foot 3 → layer `0x20` and 8, else `0x21` and 9; from 0x25 / 10: 10 / 11 by foot; else −1 |
| `0x00BAB720` | Idle slot 6 | not grounded and no ground within `kNeedHeightFreeFall` → FreeFall 100 |
| `0x00BAC720` | MiddleCatLeap enter | `+0x4170` = 1, turn params saved, record 8 values (`+0x394`, `+0x38C`, `+0x388`); `0xAD` then `0xAF`, or with `+0x3A8` `0xB1` scaled (`0x00A95FF0`); collision off |
| `0x00BACBB0`, `0x00BACCC0`, `0x00BACE20` | MiddleWallPop enter / post / exit | `0xA9` with the motion scaled by (record 6 height `+0x31C` / `kBaseHeight… +0xD4`) and (1 − 2 × `+0x318`); collision off; at the end FreeFall (50) or Landing (50); from frame 5 the shadow scale (1, s, 1); exit resets it |
| `0x00BACEE0`, `0x00BACF50`, `0x00BACFD0` | MostHighWallPop enter / execute / exit | `+0x4170` = 1; zero velocities; exit clears it |
| `0x00BAD050` | NarrowScaffoldIdle enter | `0xD6`, `0x00A95FB0(0)`, collision off |

### `0x00BAD100`–`0x00BB0460`: narrow scaffolds, Overcome (bridge / container / enemy / missile)

| Address | What | Notes |
|---|---|---|
| `0x00BAD100` | NarrowScaffoldIdle execute | velocities 0; stick inside the dead zone → unit `0xD6` (layer); else the stick in world (`0x00B8AE90` camera, `_DAT_01B7B920` / `_DAT_01B7B924`), for each of Raiden's ±forward / ±right whose dot with it > 0.5: a ray "narrow" (`0x0090B490`, layer `0x1A`) from 0.15 m (0.25 with pad bit 0x4000) to the side, 0.2 m up, 0.4 m down; a hit faces Raiden along it (`0x00B81BE0`), steps him 0.15 / 0.25 that way and snaps y to the hit; no hit at 0.15 retries at 0.05; none → `0xD6`; a body hit plays `0xD4` (`0xD5` with pad bit 0x4000); `0x00A95FB0(0)` |
| `0x00BAE2B0` | NarrowScaffoldIdle exit | collision back |
| `0x00BAE330`, `0x00BAE3E0` | NarrowScaffoldRun enter / execute | `0xD4`, collision off, `+0x4170` = 1; execute: stick released → NarrowScaffoldIdle (`0x1A`, 100); the four 0.15 m "narrow" rays push Raiden 0.05 m along a hit side through `vtable +0x70` |
| `0x00BAEC70`, `0x00BAED20` | NarrowScaffoldWalk enter / execute | `0xD4`, collision off; the four 0.05 m rays (dot ≥ 0.5) turn (`0x00B81DF0`) and step 0.15 m; none or no stick → NarrowScaffoldIdle 100 |
| `0x00BAF730` | OvercomeBridge execute | velocities 0; yaw toward the bridge point (`+0xCC` record `+0x50`); phase 0: direction to `+0x40`, object `0xF0033` told (`vtable +200(0)`), collision back when `0x00A54A60(time)`, path follow `0x00A581B0(…, 0.3, time)` moved through `vtable +0x6C`. **Partial** (`player/parkour_narrow.rs`): the path follow `0x00A581B0` is not ported; the caller passes its x (`BridgeIn::path_x`) |
| `0x00BAF9C0` | Overcome container / missile jump set-up (`0x00BAFC00`, `0x00BCC000`) | `+0x34` = 0; unit `0xB7` when the target is not ahead (dot ≤ ε) else `0xB8`; speed 0.5 on layer 0; jump height `+0x30` = 2 × (target y − y), at least 4; `0x00A937E0` |
| `0x00BAFC00`, `0x00BAFCD0` | OvercomeContainer enter / exit | collision off, turn params saved, proxy off (`0x008E6C60(0)`), `0x00BAF9C0`; exit restores, proxy on, `0x00A93820` unless the request was 0x1E |
| `0x00BAFDA0` | OvercomeEnemy (kind `0x20010`) set-up | `+0x40` = 1, `+0x44` = 1.6 / `kBaseHeightOfMiddleObstacle`, `0xA8` then `0xAB`, collision off |
| `0x00BAFE60` | its slot 6 | with `+0x4C` and a request: ground within 0.36 / grounded → Landing 100 |
| `0x00BAFF00` | OvercomeEnemy (kind `0x20030`) set-up | collision off, proxy off, turn params saved; the enemy's bone 7 height above Raiden → `+0x58`; unit `0xB5` at speed 0.25 |
| `0x00BB0030` | its update (`0x00BCC1F0`) | yaw toward bone 7; after `0xB5` (`+0x5C` = 1): proxy on, `0x56`, the enemy accepting message 0x24 is told and Raiden attached (`0x00B7B380`); Raiden follows bone 7 (`vtable +0x6C` / `+0x88`); pad bit 0x40 steps `0x56` → `0x57` → `0x58` → `0x59`; `0x59` ends → Idle 100 |
| `0x00BB0220`, `0x00BB0340`, `0x00BB03A0` | OvercomeEnemy enter / slot 6 / exit | `+0x5088` = 1, `+0x4170` = 1, turn params saved, the enemy from record `+0xC30`; kind `0x20010` → `0x00BAFDA0`, `0x20030` → `0x00BAFF00`; exit restores, proxy on |
| `0x00BB0460` | OvercomeMissile enter | collision off, turn params saved, the missile from record `+0xB50`; target = its position + 0.5 m; `0xB7` / `0xB8` by side; launch `0x00D83250(6 m, radius + 3 m, |g|)` |

### `0x00BB0730`–`0x00BB4850`: Overcome exits, slips, TwoStageJump, Uneven, wall grabs, Zangeki exits, event-QTE set-ups

Reachability (2026-10-12, every `0x00D82510` call in `0x00900000..0x00D00000` read, and every literal / `+0x24` store of
the ids in the exe): no code requests OvercomeMissile (0x20) except its own post, OvercomeTrainToTrain (0x21), QuickDash
(0x22), SlipFall (0x27) or SlipLanding (0x28); TwoStageJump (0x2A) only comes from parkour kind 7 (`0x00BB8AE0`), which the
analyzer never fills. Event-QTE types raised by Raiden's own code or RAY (the only R-00 callers of `0x00B89C20` / `0x00B89D30`): 8 (`0x00C0B9F0`), 9 (`0x00C07A90`), 0x16 (`0x00BC78E5`, action
0x44) and 0x24 (`0x00548800`, RAY's arm); the set-ups below for types 1, 5..7, 0xB..0xE, 0x10, 0x11, 0x13, 0x17, 0x18 belong
to other chapters' callers (types 0xB / 0xC: Raiden's actions 0xFE / 0xFF `0x00B31780` / `0x00B31B10`, from the messages
0x26 / 0x27; 0xD..0xF `0x00B66xxx`; 0x10 / 0x11 `0x00467xxx`; 0x13 `0x005656B0`; 0x17..0x19 `0x004A5A60`..; 0x12 Sam
`0x0041AB90` via `0x00B89D30`): TSV `not R-00`.

| Address | What | Notes |
|---|---|---|
| `0x00BB0730` | OvercomeMissile exit | collision back, turn params restored, `0x00A93820` unless the next request is 0x20 |
| `0x00BB07F0`, `0x00BB0940`, `0x00BB0A00` | OvercomeTrainToTrain enter / post / exit | collision and proxy off, `0xB5` at speed 0.25, jump height = target y − y (`+0x30`), `0x00A937E0`; post: once `0xB7` / `0xB8` / `0xB5` ends the proxy is back and Dash (0xA, 100) is requested; exit restores |
| `0x00BB0AD0` | QuickDash enter | `+0x70` = 0, `+0x5074` = 0, turn params saved, layer unit `0x39` |
| `0x00BB17C0` | Sliding enter | `0x2C`, layer 4 off, `+0x4170` = 1 |
| `0x00BB19A0` | SlipFall execute | velocities 0; nudged 0.1 m forward each frame for the first 1/12 s, then 0.1 m along the right vector and 0.05 m forward |
| `0x00BB1B00`, `0x00BB1D40` | SlipFall / SlipLanding post | FreeFall (100) when not grounded and no ground within `kNeedHeightFreeFall`; Landing (100) when grounded or ground ≤ 0.36 |
| `0x00BB1BE0`, `0x00BB1C90` | SlipLanding enter / execute | `0x2C`, layer 4 off; execute: the stick yaw, turn params `+0x24` / `+0x20` (deg), velocities 0 |
| `0x00BB2030`, `0x00BB2140` | TwoStageJump enter / exit | `0xBA` at motion scale (record 11 `+0x4D8` / 2, 1, same), collision off; exit restores |
| `0x00BB21F0` | UnevenCliffOverJump enter | `+0x4170` = 1; record 4: scale y = `+0x1CC` / `kConst +0x9C`, z = `+0x1C8` / `kConst +0x90`, speed 1 / z (≥ 0.8); with the ledge edge `+0x4250` < 0.5: `0x9F` scaled and collision off; else `0x9E` with z from (`+0x1C8` − 0.5); next unit `0xA0`, `0xA1` when the far side is high (`+0x1D8`) and `+0x1D4` > 2 |
| `0x00BB23E0` | UnevenCliffOverJump slot 6 | in `0xA0` from frame 20 with a request pending: `0x00B7E530` or ground ≤ 0.25 → Landing 50 |
| `0x00BB2720`, `0x00BB2870` | WallEdgeGrab From Below / Over enter | `+0x38` = 0, unit `0xC5` / `0xC4` (`60E1` / `60E0`), collision off, `+0x4170` = 1 |
| `0x00BB29C0` | WallPop enter | `0xC0` (`60D0`), `0xC1` (`60D1`) when the wall is higher than 2 m; collision off; `+0x507C` = 1 (one wall pop per air time); `+0x4170` = 1; the free-run button held → layer `0x22` off |
| `0x00BB2BC0` | ZangekiCut exit | the time scales back (`0x00E35DE0`, 0.05) from `+0x34` / `+0x38`; parked hit stop restored (`+0x7C`); work `+0x2F8` / `+0x3E4` = 0; the four slot listeners (`+0x1F4` / `+0x1F8` / `+0x1FC` / `+0x200`, events 0x13 / 0x14 / 0x1D / 0x12) unregistered (`0x00D8A1D0`) and freed; the cut-plane globals `DAT_01D61850..DAT_01D6192C` reset (`_DAT_01D61928` = 10). Ported: `player/controller/blade_exits.rs` `zangeki_cut_exit` (translated) |
| `0x00BB2E30` | ZangekiDatsuJump exit | `+0x3C` = −1, `DAT_01DC08BC` / `DAT_01DC08D4` = 0, work `+0x2F4` = 0, `DAT_01BEA060 &= ~0x2000400`, `0x00DA8810(0)`, `0x00DB3E80(0, 0)` (direct-view entry blend 0); when the state's gut handle (`+0x54`) is set and the gut still held (its `+0x988`): the reward by its colour (`0x0093BDD0`) and the gut released (`0x00ACE4A0`) — the crush clears the handle (`0x00A7C950`), so only a Zandatsu left before its crush pays here; `0x00DA0D70` (R3 camera reset). Ported: `controller/datsu_exit.rs` (reward, camera reset) |
| `0x00BB3420` | ZangekiDatsuShort exit | time scale back (10), as above, `DAT_01BEA060 &= ~0x400`, proxy layer 6, proxy on, collision back, work `+0x188` = 0, proxy teleported to Raiden, `vtable +0x314`, velocities (0, 0, 0, 1), work `+0x3EC` = 0; the `+0x34` handle is the state's motion (`0x00A94CE0` ends it in `0x00BF0530`); the gut reward / release as the jump's exit (handle `+0x4C`). Ported: the reward (`controller/datsu_exit.rs`) |
| `0x00BB35C0`, `0x00BB3640`, `0x00BB37C0`, `0x00BB38D0`, `0x00BB3B50`, `0x00BB3CA0`, `0x00BB3E30`, `0x00BB3F80`, `0x00BB40F0`, `0x00BB4240`, `0x00BB4470`, `0x00BB4700`, `0x00BB4850`, `0x00BB3700`, `0x00BB39D0`, `0x00BB3A90`, `0x00BB43B0`, `0x00BB5240`, `0x00BB55E0`, `0x00BB4560`, `0x00BB4630`, `0x00BB49C0`, `0x00BB4BA0` | per-event set-ups of the event QTE (all called from `0x00BE2090`) | each takes the event's target handle into `+0x30`, velocities 0, proxy layer `0x1F` (or 4), then places Raiden through the target's `vtable +0x7C` (log `DAT_016A2428` / `2470` / `24B8` / `2500` / `2548` when missing) and plays Raiden's event unit (`0x00AA4520`): `0x348`, `0x338` (target kind `0x20170` → `0x005CA330(1.5)`), `0x194`, `0x126`, `0x128`, `0x85`, `0x7C`; camera pitch `0x00B8BB40` (0 or −20°), shakes 10 / 30; work `+0x5D4` = 1; `0x00BB3640` keeps `+0x91C`, bone `0x720`, `_DAT_01BEA9A0` = 1; `0x00BB37C0` stores Raiden's position in work `+0x360`; `0x00BB38D0` the target's id `+0x1DC`; the `0x00BB3700` group only turns the effect off, keeps the handle, zeroes the velocity, proxy layer `0x1F`; the `0x00BB4560` group also keeps the yaw in `+0x1B4`; exact for the `0x00BB3700` group (`0x00BB3700` / `3A90` / `43B0` / `5240` / `55E0`) and the `0x00BB4560` group (`4560` / `4630` / `49C0` / `4BA0`): target = the `Et000d` handle `0x01D61AB8` into `+0x30` when it resolves, work `+0x534` = the target's `+0x4F0` object `+0x2C` handle, Raiden proxy (`+0x764`) `+0x1C0` = 0 / cleared / sub-layer 0x1F; the second group also `+0x1B4` = Raiden's yaw (`vtable +0x84`, `+4`) (event_qte_setups.rs) |

### `0x00BB4C70`–`0x00BBB050`: event-QTE set-ups (cont.), Zangeki exits, parkour helpers, the Blade Mode slash blend

The class `DAT_01B35260` is **`Et0006`** (class info returned by its vtable `+4` `0x00AA6CC0`, vtable `0x0167060C`; parent `0x01BE9C20`, the same parent as `Et000d`'s `0x01B352A0`, so `Et000d` is *not* an `Et0006`): Raiden's Blade Mode effect object, created by `0x00BF1BA0` (`0x00A82090("zangekiEffect…", 0x40006)`) and held in Raiden's `+0x4BC` (pass of 2026-10-12; earlier notes called it the Blade Mode camera). Its init `0x005CA030` (`+0x8D0` / `+0x8D4` = 0, `+0x8D8` mode 1, `+0x8DC` effect scale 1, effect controller `+0x900` (`0x00EAA010`), `+0x8E0..+0x8FC` cleared), its update `0x005CA350` (vtable `+0x4C`): a countdown `+0x8D4`; step `+0x618` 0 → 1 once `+0x8D0` is set; step 1 starts one EST by the mode `+0x8D8` (0: `0xF0`, or `0xF9` when `DAT_01BEA024` is 0xE / 7 or the phase word `DAT_018B9174 & 0xF00` is 0xC00 / 0xD00; 1: `0xF1`; 2: `0xEF`; all on itself, scale `+0x8DC`, into `+0x900`; 3: EST `0x5F` on the object the camera manager `0x00C13920` returns) and goes to 2; step 2 (while `+0x8D0`) builds a placement from the frame `+0x870`, the vectors `+0x8B0` / `+0x8C0`, `+0x8E4` + 1.35 and `+0x8F0`, sets its own position / angles (`vtable +0x7C`) and copies a matrix to `DAT_01D618E0` (`DAT_01D61920` = `DAT_0163B618`); with `+0x8D0` or the countdown at 0: step 3 stops its effects (`0x00EAA6E0`), `+0x8D0` = 0, step 0. Setters: `0x005CA1A0` mode (not 2; a change stops the effects with fade 1 and restarts at step 1), `0x005CA1F0` / `0x005CA220` vec4 `+0x8E0` / `+0x8F0`, `0x005CA2A0` frame + two vec4, `0x005CA330` the effects' **size scale** (`+0x95C..+0x964` = controller `+0x900`'s `+0x5C..+0x64`, flag `+0x968` bit 0x10: `0x00EFB5E0` / `0x00EFBD40` multiply each object's size by it) — not a camera time value. The EST pack: the request's owner is `Et0006`'s model (`0x00E020F0`), so the pack would be object `0x40006`'s, but no `et0006.eff` exists in the install (`et/et0006.dat` holds no `.eff`); `core` 240 and 249 are twin ESTs (types 114, 17, 12×5) matching the `0xF0` / `0xF9` pair, 241 has six type-12 records: a lead, not traced. Not ported.

| Address | What | Notes |
|---|---|---|
| `0x00BB4C70`, `0x00BB4D80`, `0x00BB4F80`, `0x00BB50E0`, `0x00BB5300`, `0x00BB53D0`, `0x00BB5510` | more event-QTE set-ups (`0x00BE2090`; types 0x1B..0x22, 0x16: not R-00, whose events are 8 and 0x24) | the target handle, velocities 0, proxy layer `0x1F`; `Et0006` (Raiden `+0x4BC`) effect scale (`0x005CA330`) 2 / 20 (with up (0, 1, 0), pitch −5°, also kept in work `+0x3A0..+0x3BC`; Raiden drawn `+0xB74` = 1 and the target attached on bone `0x700`) / 7 (time scale and shake off, `0x00DC1270(0,0)`); facing the target through its `vtable +0x7C`; `+0x64` = 20°, or 10° with `+0x60` = −17° |
| `0x00BB56A0` | ZangekiDatsu… release (`0x00C05F10`) | sound off (`0x00E22F10(0)`); without the target or with its `+0x87C`: hit stop off, proxy layer 6 and on, radius 0.35, heights 1.5 / 1.8, teleported, Fall (0xB, 100) requested, work `+0x324` = `+0x328`, `+0x32C` = 1 |
| `0x00BB5830` | `Et0006` placement follow (cut states of event types 6 / 0x1D, not R-00) | from the root matrix's angles: a position 1.5 m along the view on work `+0x374` (halved for state 0x1D), rotated by the cut angle; `Et0006`'s `vtable +0x6C` / `+0x88` get the position / angles. **Partial** (`event_qte_exec.rs`): only the 1.5 m look-ahead and the `+0x374` distance (halved for 0x1D) are ported; missing: the matrix angle extraction (`0x00A12210`, `0x00DDBAA0`, `0x00DB6410`), the cut-angle rotation and the `Et0006` writes |
| `0x00BB5E40` | ZangekiHold exit | stops the Hold's motion slots (`0x00E35DE0` on the motion player `+0x98`; slots from the enter `0x00BE2410`: `+0x3C` = `0x00BBC680` (0, or 2 in event kinds 8 / 0x12 or event types 3..5), `+0x40` = 3, `+0x44` = 1, the slots `0x00BD6860` drives): `+0x3C` with fade 10 (in event kind 8 with event type 0xC instead `0x00808650(10)`), `+0x40` at once, `+0x44` with fade 10; all three −1. The fade is a blend-fader length (`0x00E230E0` state 5; `0x00E22FD0` takes the weight linearly to 0 over it, stepped like the cross-fades in motion frames). Ported: `MotionPlayer::fade_angle_pose(10)` (the held-blade pose eases out; the `+0x40` slot's immediate stop and the kind-8 / type-0xC `0x00808650` branch are not told apart) |
| `0x00BB60B0` (`0x00BB60C3`), `0x00BB6260` (`0x00BB6273`), `0x00BB6420` (`0x00BB6433`), `0x00BB65E0` (`0x00BB65F3`), `0x00BB67A0` (`0x00BB67B3`) | enters of five Zangeki states (vtable slots `0x016A1DF4` / `…E20` / `…E4C` / `…E78` / `…EA4`; the `+0x13` addresses are their bodies after the `0x00D82210` check) | the object `0x20600` (`0x00A7F600`; not in R-00) plays `0xF2` / `0xF4` / `0xF6` / `0xF3` / `0xF5` (`0x00AA4520`, 1/60, speed from class `DAT_01B351A0`'s `0x0059FA90` when it is one, else 1); work `+0x3F8` (cut angle) = 0 / 315 / 270 / 45 / 90 degrees, `+0x2F8` = 1 |
| `0x00BB6A70` | ZangekiIdle exit | in event kind 8 (`+0x40C8`) the motion slot `+0x34` stopped with fade 10 (`0x00E35DE0`), then −1 |
| `0x00BB6B30` | ZangekiIntercept exit | `+0x40C8` = 0, hit stop 0, work `+0x2FC` = 0, `Et0006` effect scale 1 (`0x005CA330`); with `+0x38` `0x005EDC60(3.0)` on work `+0x38C` / `+0x390` |
| `0x00BB8640`, `0x00BB88D0` | ZangekiTate / ZangekiYoko exit | the slash's motion slots `+0x30` / `+0x34` stopped with fade 0.05 (`0x00E35DE0`), work `+0x3C0` = 0, `+0x314` (Tate) / `+0x30C` (Yoko) = 1, `+0x2F8` = 0, parked hit stop restored (`+0x78` and work `+0x3C8`: `0x00B8BD70`), `+0x3E4` = 0, the four slot listeners (events 0x13 / 0x14 / 0x1D / 0x12) unregistered and freed, action 0 (`0x00A8CAF0`) for the two cutter objects |
| `0x00BB91F0` | parkour early end | collision back; no ground within 0.36 and not grounded → FreeFall (0xE, 100) with the node's velocity copied from `+0x560`; else Landing (0x13, 100) |
| `0x00BB92F0` | WallPop pre-move (from `0x00BD3620`) | collision off, velocity 0, moved (0, 0, wall distance − 0.75 (0.5 with `+0x41E0`)) along the facing (`0x00A8BDD0`, `vtable +0x70`), layer-0 root flag 0x80 |
| `0x00BB93E0` | WallEdgeGrabFromOver pre-move | moved (0, wall height − `kAbosrbHeightOfWallEdgeGrabFromOver`, distance − `kAbsorbDistance…FromOver`) |
| `0x00BB94D0` | WallEdgeGrabFromBelow pre-move | the same with the `…FromBelow` constants |
| `0x00BB9840`, `0x00BB98C0` | 16-byte ring list: drop the oldest / push with drop when full | (`+0x178` list; `vtable +8` push) |
| `0x00BB9B10` | Blade Mode slash blend (`0x00BD3AF0`) | "AirSlash" (air) or "GroundSlash" blend set (`0x00A9F560`, 0.05) of ten units at the cut angles 1°, 0°, 45°, 90°, 135°, 180°, −179°, −135°, −90°, −45°: air `0x124`, `0x11C`, `0x121`, `0x11E`, `0x11F`, `0x123`, `0x11B`, `0x122`, `0x11D`, `0x120`; ground `0xFA`, `0xF2`, `0xF7`, `0xF4`, `0xF5`, `0xF9`, `0xF1`, `0xF8`, `0xF3`, `0xF6`; the blend input = (cut angle + 90°) in degrees, wrapped, nudged off 0..1 to 1; ≥180 or ≤−179 → −179, (−179, −160) → −179.9, (160, 180) → 180. Called by `0x00BD3AF0` (set alone at 0.99 within 100 of the centre, else 1 − distance/900 beside the sector motion). Ported: `blade::slash_motion` + `MotionPlayer::slash` |
| `0x00BBB050` | `Et0006` placement (Chance `0x00BF89B0`, event executes via `0x00BD7600` unless context `+0x2F4`, e.g. event 8 `0x00BF9C40`) | Raiden's `+0x4BC` (`Et0006` check): frame = the camera's (`0x00A12210(−1)`), offset (0, Raiden's y + 1.35 × the frame's up, 0) and angles (yaw from the cut angle + 90°, distance work `+0x374`; with a stroke `+0x568` the offset is (`_DAT_01D618B4`, `_DAT_01D618B8`, 0), the last slash set-up's line middle / 900; `0x005CA350` then moves the position along the player's up by 1.35 + `+0x8E4` − `+0x8B4` − `+0x8B0` while `DAT_01D618D4` (ZangekiCut running) and `+0x568`) → `0x005CA2A0`; `+0x8D0` = 1, countdown `+0x8D4` = 10; mode 1 (`0x005CA1A0`) unless work `+0x528` (the normal slow). Not ported (see `Et0006` above) |

### `0x00BBBEF0`–`0x00BBE290`: Blade Mode slow, cut plane, model set-up, Pl0000 post-update, attack collisions

| Address | What | Notes |
|---|---|---|
| `0x00BBBEF0` | Blade Mode time slow (from the cut states) | parks the hit stop (`0x00B8BCD0`), then `0x00B85350(60 frames, 0.01, b, 0, 1, 0.3)` (50 / 0.025 with the flag); b = work `+0x5D0` on the ground outside state 0x13, else the same 0.01; `+0x3428` / `+0x342C` = 0; work `+0x5CC` = the time |
| `0x00BBC000` | wake cuttable props (`0x00BF89B0`, `0x00BF1190`) | objects of kind `0xF0086` / `0xF0087` / `0xF0089` within work `+0x574` of Raiden → `0x00C5BC40(obj, 1)`; none of these objects is placed in R-00's rooms (a no-op there) |
| `0x00BBC390` | the cut plane matrix | Raiden's root (pitch from `0x00DDBAA0`), rotated about X by work `+0x3B0` + `+0x374` and about Z, centred 1.35 + `+0x3A4` up along it; stored in `DAT_01D61860..` (16 floats) and sent to `0x005EE3D0`; the slashed target's `+0x8D8` from work `+0x38C` / `+0x390` — translated: `blade::cutter_frame` (no centre shift; the cut is made in it); `+0x3A4` / `+0x3B0` only in event set-up 0x1D (`0x00BB4D80`) |
| `0x00BBC5F0`, `0x00BBC680` | special-cut tests | 1 / 2 when `+0x40C8` is 8 or 0x12 or the work state `+0x330` is 3..5 |
| `0x00BBC710`, `0x00BBC780` | `+0x40C8` is 8 or 0x12 | |
| `0x00BBC7F0` | Zangeki state enter hook | `DAT_01DC08BC` = 0 unless the request is 0x32 / 0x33 (Datsu) — `DAT_01DC08BC` is the Zandatsu (奪) flag, read only by the UI `0x00D2DD30`; the port shows it from the act |
| `0x00BBC8F0` | with `+0x40C8` = 8 the work's `+0xE8`, else 1 | gates the Zangeki spine aim (bones 1..3 via aim controllers `+0x2EE0`.., ±10° pitch toward 2.6 m along the half-aim-pitch direction), `docs/re/camera_raiden.md` §1 |
| `0x00BBC960` | level Raiden | rotation = (0, yaw, 0) — translated: `Controller::level_rotation` (Datsu exits `0x00BCD390` / `0x00BCD870`) |
| `0x00BBCC50` | call `vtable +8` up to n times while it succeeds | |
| `0x00BBCD20` | erase from a 0x20-byte array | |
| `0x00BBCE40` | typed read (`0x00BC9930`) | a per-type id registered once (`DAT_01884314` counter), `vtable +0x10` / `0x00D83770` / `+0x14` |
| `0x00BBCEE0` | `Pl0000` slot 17: tear-down | Blade Mode work flag `+0x5DC`, `0x00B8A040(1)`; frees the casts `+0x26A8`, the listeners `+0x41A0` / `+0x41A4` (events 0xE / 0x11), `+0x5090`, the constants `+0x40D4`, the arrays (`+0x1058`, `+0x67C`, `+0x2BE0`, `+0x2C4C`, `+0x1044`, `+0x3820`, `+0x2850`, `+0x297C`, `+0xF68`), `+0x7B0`, `+0x5070`; globals `DAT_01BE8E54` / `58` cleared; light scales 1 (`0x00E03A70`); `DAT_01BEA090 &= ~0x40` |
| `0x00BBD320` | model set-up (`0x00C02660`) | from the costume table `DAT_01BEA01C` (`[0]` body, `[1]` hair, `[2]` helmet, `[3]` sheath, `[4]` face) and `DAT_01BE9FF4` (blade): "Pl0010_Hair" (slots 0 / 1, bones 4 / 5), "_dam1" / "_dam2" meshes hidden for body `0x10100` / hair `0x10101`, "Pl0010_Helmet" (slot 2, bone 5; `0x10104` mode 5, `0x110A4` bones 5 + 4 and `0x00A0B9D0(−0.1)`), "Pl0010_Sheath" (slot 3, bone `0x710`, `0x711` for `DAT_01BEA024` = 0xE, "connect" hidden), "Pl0010_Blade" on the sheath bone `0x700`, sub-weapon 2 (`0x00B949B0`), "Pl0100_FACE" (slots 8..10 bones 3..5, and 0xB..0xD for `0x10106`; hides the body's face mesh and "eye_blow"); saya_arm hidden under `DAT_01BEA090` bit 31 — translated in `mgrr_stage::costume` (`Loadout::parts`, `body_mesh_visible`, `Part::mesh_visible`; the hair `0x10101`'s `_dam` meshes fall under the default mesh rule); `0x110A4`'s `0x00A0B9D0(−0.1)` not (not R-00) |
| `0x00BBDC50` | instant-death hits (`0x00C04430`) | any hit record (0x150 each) with `+0x8C` bit 2 and no `+0x4E4`: death action `0xDA` (or, with `+0x3EE0`, life −1 and action `0x3C`); life `+0x870` = 0 — translated: `Controller::instant_death` (the `+0x3EE0` / action `0x3C` branch not) |
| `0x00BBDEC0` | `Pl0000` slot 21: post-update | with `+0x3BB8` (not locked on, not action `0x47`): a proxy sweep (`0x008EAF70`) from the last position; blocked → velocity y −0.3, teleport, a 2 m down sweep snaps y; the tunnelling guard `0x00B84BF0`; the held enemy follows Raiden (button `0x2F`) or keeps the grab points (`+0x3E24..`, `+0x3E50..`); `0x00A9D3E0`; frame displacement `+0x560` = pos − `+0x540`; Blade Mode work update (`0x00D82A20`); the free-run analyzer `0x00B95B30` unless `vtable +0x32C`; `vtable +0x5C` when buttons `0x25` / `0x1A` (debug, `0x00F96440`). Ported: `player/controller/blade_exits.rs` `post_update` (translated) |
| `0x00BBE290` | `Pl0000` slot 74: attack collisions | for each attack entry of the current motions (`0x00A96130` / `0x00A9D9A0`): bone matrix (mirrored when `0x00E3A1E0`), the entry's offset / rotation (X, Y, Z) / length (`+0x14`), shape by type (`+3`: 7..0xC capsules / boxes); creates the collision through `vtable +0x130`, ids `+0x80` / `+0x82`, yaw; type 3 entries feed the existing slash records (`+0x378`: matrix `+0xA0`, `+0xE0`..`+0xF0`, `+0x94` = 1) unless weapon 4 / 8 rules — partial: `player::attack_collision` (entry frame, mirror, `Dir` → `+0x20` / `+0x30`); the shape-3 slash-record feed not; `docs/combat.md` |

### `0x00BBED70`–`0x00BC8DE0`: idle-ish inputs, Blade Mode energy, effect zones, multipliers, paths

Blade Mode energy: cells at `+0x3820` (0x18 bytes: `+0` / `+4` energy, `+8` / `+0xC` capacity, `+0x10` / `+0x14` locked), count `+0x3828`; with `DAT_01BEA090` bit 31 a single gauge `+0x3830` (capacity `+0x3834`).

| Address | What | Notes |
|---|---|---|
| `0x00BBED70` | input of action 1 | forced event → `0x21`; Blade Mode; a light press (or its buffer) → `0x78`; else the jump input, then the stick: run (`3`) past 900 unless `0x00416D50(7 / 0x1B)`, else walk (`2`) Port: `player/raiden_bm_inputs.rs` `action1_input` (engine trait). Stick thresholds are squared lengths 300² / 900² (walk past 300, run past 900); `0x00416D50(7)` / `(0x1B)` keep the walk. |
| `0x00BC0180` | input of action 10 | `vtable +0x3F0`; Blade Mode; parry; `0x00B86B00(1,1,1,1)`; the wall action `0x00B95E80` = 5 with `+0x4194` ≤ 0 → free run Port: `player/raiden_bm_inputs.rs` `action10_input`. |
| `0x00BC15F0` | input `0xC5` | after phase 0: button 0 → jump input, else parry Port: `player/raiden_bm_inputs.rs` `input_c5`. |
| `0x00BC1D10` | input `0xDC` | no held handle → `vtable +0x388(0)`; button 0 → jump input Port: `player/raiden_bm_inputs.rs` `input_dc` (a lost handle falls through to the button test, so `+0x388` can run twice, as in the exe). |
| `0x00BC2BD0` | energy HUD (`0x00AA2060`, `0x00BF2740`, `0x00D426F0`) | with `+0x3B98`: each cell to the HUD (`0x00CB7A60`), count `0x00CB7A40`, `_DAT_01DC088C` = `+0x33E0`; the single-gauge mode sends life / energy (`0x00CB8BF0`) Port: `player/raiden_bm_helpers.rs` `energy_hud` (returns the HUD feed; the `0x00CB..` record writes are the caller's). |
| `0x00BC2E10` | refill energy | every cell's energy = its capacity (with the flag also unlocked); life `+0x870` = base `+0x874` + manager `vtable +0x98` × `+0x1E40` (max-life upgrades); `+0x3830` = `+0x3834` |
| `0x00BC2F00` | total capacity | (or only unlocked cells) |
| `0x00BC3000` | drain energy by x | not with `DAT_01BEA090 & 2`, `+0x13E4` bit 2 or `DAT_01BEA010 % 4` = 2; `+0x383C` = `+0x3398`; from the last unlocked non-empty cell backwards; regen delay `+0x3838` = 600 |
| `0x00BC3100` | set energy to x | fills the unlocked cells in order |
| `0x00BC31D0` | drain unless `DAT_01BEA090 & 2` or `+0x3854` > 0 | Port: `player/raiden_bm_helpers.rs` `gated_consume`. |
| `0x00BC3230` | energy full | sum ≥ capacity |
| `0x00BC32B0` | at most one cell in use and cell 0 partly filled | false in the single-gauge mode |
| `0x00BC3370` | `Pl0000` slot 209: special allowed | none of `DAT_01BEA060` `0x2000000` / `0x40000000` / `0x8000000` / `0x20000000`, `DAT_01BEA070 & 0x200000`; not mode 2 in Blade Mode; energy full |
| `0x00BC33F0`, `0x00BC3470` | `Pl0000` slots 247 / 248: effect at Raiden | effect id (`0x004039A0`), the model registered for it (`0x00E03080`), kind `0x10010` (`0x00A8C8B0`); 248 binds the start to a `cEspControler` of Raiden's (`0x00DFFB20` → request `+0x94`; not a colour): callers in `docs/ar_mode.md` |
| `0x00BC34F0` | effect `0x82` at Raiden (`0x00A8C930`) | from the damage handler `0x00C04430` after the relay, unless the record's `+0x8C` has `0x10000000` (`0x400000` returns first); also Pl1400 / Pl1500 / other classes. Port: `reactions::HIT_EFFECT` |
| `0x00BC3690` | effect zones and mash-out (`0x00AA2060`, `0x00BF2740`) | zones (`+0x297C`, 0x20 each: centre, radius `+0x10`, timer `+0x14` −= dt (−1 with `DAT_01BEA060` `0x40000000` / `0x8000000`), kind `+0x1C`): inside a kind-0 zone → effect `0x55` (`+0x2990`), leaving it fades (90); kind 1 → effect `0x58` (`+0x2A40`), leaving stops "wp1040_se_grenade_kirakira_stop"; with `+0x2BA8`: timer `+0x2BAC` −= dt; `+0x2BB0` −= dt + 5 per button pressed (`+0xCFC`, `+0x2600`); at 0 with no `+0x4E4` → `vtable +0x30C(1,0)` (6 more), life ≤ 0 → `vtable +0x38C`. Port: `player::effect_zones` (zones only; no adder ported, mash-out not) |
| `0x00BC39F0`, `0x00BC3B00` | add an effect zone of kind 0 / 1 (enemy / weapon code) | under the `+0xBC0` lock; capacity `+0x2980` |
| `0x00BC3C20` | point inside the zones (radius + margin) → kind 0 / kind 1 flags | |
| `0x00BC3DC0` | glow sphere machine (`0x00AA2060`, `0x00BF2740`) | phase byte `+0x39E8`: 0 → fader `+0x39F0` vtable `+0xC`, 1; 2 value `+0x39EC` = 1 + effect 7 at Raiden (colour = the fader), 3 += 3.2 × frames until > 300 → 4 = 30, 5 −= frames (no exit); 6 / 7 the same to 100 or out of Blade Mode (`+0x32C`) → 4, writing `+0x3A4C` / `+0x3A50` = value, `+0x3A54` = 0, `+0x3A58 \|= 0x10`; no writer of 6 found. Start `0x00B7D9E0` (+0x1E8, phase 2) / stop `0x00B7DA00` (+0x1EC, phase 0, fader `+8(30,0,0)`) from the AR toggle `0x00C2C1B0` and the Zangeki exit `0x00BD2F70`; inside test `0x00B89380` (phase 3 / 7, radius value / 2) read by every behaviour's `0x00A8E350`. Port: `player::glow` (not wired: no AR Mode) |
| `0x00BC3FA0` | input `0x46` | with work `+0x32C`: cleared, `0x00B95140` Port: `player/raiden_bm_inputs.rs` `input_46`. |
| `0x00BC44D0` | `Pl0000` slot 245: deflect window | hit list `+0x2BE0` (0x150 records); while `+0x2C04` > 0 (counted down, layer 3 on at start / off at the end): every record not of kind 0, 1, 2, 0x1B0, 0x147 is deflected via `vtable +0x198(attacker, record, 0x2000)`; not with `DAT_01BEA060 & 0x2000000`. Timer `+0x2C04` = 10 frames (`DAT_0163B618`) from the slash enters `0x00BE5280` / `0x00BE5C40` / `0x00BE1500` (and the DLC classes' `0x00894820` / `0x00895240` Pl1400, `0x008C97A0` / `0x008CA270` Pl1500: not R-00); flag `+0x2C08`; runs down by `+0x910` only above 0. Port: `controller::cut_deflect` (the rifle rounds read it) |
| `0x00BC4610` | handle in the list `+0x1044` | Port: `player/raiden_bm_helpers.rs` `list_holds`. |
| `0x00BC4C20` | `Pl0000` slot 236: Blade Mode drain factor (`0x00BF24F0`) | weapon upgrade byte 2 (table `+0x1438`, weapon 8 `+0x17F8`), × `+0x3410` unless energy cell 0 is full, × the difficulty / mode tables `+0x1CA8` / `+0x1DFC`; the records are `0x00B7EF20`'s column f3 (weapon `0x10E` + upgrade, costume `0x179`.., mode `0x188`..), `+0x3410` = `0x18D` (0.24 Normal). Port: `player::energy::drain_factor` |
| `0x00BC6E00` | arc path between two points (jumps onto targets) | 7 points: start, ⅙ steps, apex at the middle lifted by min(distance / 3, 2) m over the start (end not higher) or the end (the halving for an end > 5 m lower sits in the end-higher branch: dead), end; `0x00A5E090`; two cubic Bézier segments. Port: `player::arc_path` (RAY hops) |
| `0x00BC89D0` | effect helper | id at the handle, colour, kind `+0x4B0` Port: `player/raiden_bm_helpers.rs` `attached_fx` (missing: the `0x00A8C8B0` send to `+0x4B0`; no effect-attach caller in Rust yet). |
| `0x00BC8A30` | blade contact (`0x00BDC0F0`) | the cast `+0xDD4`'s first hit body (`+0xDD8` = 1): material `0x00915990(9)`; in action 1 before phase 4 sparks `0x14B` (`0x14C` on materials 8 / 0x10); then a 0.05 m cast "`DAT_016A2684`" (mask `0x3FF001B`) from Raiden to the model root Port: `player/raiden_bm_helpers.rs` `blade_contact` / `contact_cast` (missing: the physics query `0x00907640` and cast `0x0090FB00`; no shape cast in Rust, so hits come in and the cast goes out as values). |
| `0x00BC8C50` | pick-up prompt / effect by kind (`0x00C05D50`) | when free (`0x00B80840`) and `0x00C15520`: kind 1 → HUD `0x4000000`, 2 / 6 / 7 → 2, 3 → `0x102`, 4 / 5 with `+0xF54` → hit stop (`+0x33B8` or 90 frames, scales `+0x33B0` / `+0x33B4`), 8 (energy full, unless `0x00416D50(0x20)`) / 9 → 10, else `0x2800000` (`0x00CBC8F0`) Port: `player/raiden_bm_helpers.rs` `area_prompt` (`0x00B85350` here is the Chance slow request: time, `+0x33B0`, `+0x33B4`, 1, 1, 0.1). Kind 8 also passes in single-gauge mode. |
| `0x00BC8DE0` | `Pl0000` slot 228: nearby marked enemy | when free: the nearest (`0x00C4E230`, 10 m) whose `+0x814` < 4 gets effect `0xF2` (`+0x12C0`) and is kept 30 frames (`+0x12B4` / `+0x12B8`); `+0xBB4` = 3 while one is kept; else cleared, `0x00EAA6E0(10)` Port: `player/raiden_bm_helpers.rs` `dive_mark`. A kept target that is dropped (candidate gone or different) clears `+0x12B4..+0x12BC` with no new mark that frame; blocked when `DAT_01BEA094 & 0x20000000` or the `0x00B80840`-style flags/vtable gates. |

### `0x00BC93E0`–`0x00BCCDC0`: parkour post-executes (`[5]`)

`0x00BB8AE0` = request the parkour kind's state (priority), `0x00BB8D00` = request dash / idle (priority, …), `0x00BB90C0` = end check (FreeFall or Landing), `0x008E2740` = the proxy's grounded flag.

| Address | What | Notes |
|---|---|---|
| `0x00BC93E0` | AnyDiveRoll post | at the unit's end: dash / idle (25); FreeFall (100) when ungrounded with no ground within `kNeedHeightFreeFall` |
| `0x00BC94A0`, `0x00BC9690`, `0x00BCA620` | AnyHighOverJump / AnywayHighJump / HighOverJump post | `0xB3` or `0xB4` ends → `0xB5` with root flag 0x80; with may-land `+0x40` (node `+0x30` = 1): ground ≤ 0.36 or grounded → Landing 100; `0xB5` ends (with no request pending, except AnyHighOverJump) → `0x00BB90C0`, else the velocity from `+0x560` |
| `0x00BC95C0`, `0x00BC9860` | AnySliding / AvoidSliding post | end → dash / idle (25); FreeFall (100) when ungrounded, no ground near and the ledge record `+0x4260` valid |
| `0x00BC97C0` | AvoidMiddleOverJump post | with `+0x34`, the unit `+0x30` ends → `+0x38` = 1, `0x00BB90C0` or velocity |
| `0x00BCA190` | DiveRoll post | `0x30` ends: collision back; grounded / ground near → `0x32`, else `0x31` (velocity from `+0x560`); `0x32` ends → dash / idle, FreeFall when no ground; the parkour kind (`0x00B8B610`) → its state at 100 (1→0x15, 2→0x17, 3→0x18, 4→0x16, 5→0x10, 8→0x14, 9→0x25, 0xB→0x2B, 0xC→0xD, 0xD→9, 0x10→0x26); during `0x31` in the air: the jump velocity (`0x00B8AD30`) of the stored speed, scaled by `kConst +0x164` each frame (`+0x30`), set on the proxy; landing → `0x32` |
| `0x00BCA480` | DownwardCliffOverJump post | `0xCF` ends → `0xD0` (root flag 0x80), `0xD0` ends → `0xD1` once (`+0x44`); with `+0x40`: turn params `+0x168` / `+0x16C`, stick yaw, ground ≤ 0.36 / grounded → Landing 75; the `+0x54` variant: `0x33` / `0x34` ends → `0x00BB90C0` |
| `0x00BCAEE0`, `0x00BCB030` | MiddleCatLeap post / slot 6 | with `+0x6C`: the unit `+0x50` ends (`+0x70` = 1): ungrounded → `0x00BB90C0`, grounded → parkour (100) + dash / idle; while it runs (`0x00A9F7D0`): turn params `+0x170` / `+0x174`, stick yaw, parkour + dash with the run flag; slot 6: `+0x70` with a request, grounded → parkour + dash |
| `0x00BCB190` | OvercomeBridge enter | collision off, `+0x416C` = 1, turn params saved; unit `0xDA` (`+0x34`) blend 0.2 at speed 1.6; a 4-point path (`0x00A5E090`): start, 30 % and 60 % toward the bridge point 9 m up, the bridge point; `DAT_01BEA070 \|= 0x80000`; object `0xF0035` front view ("front"), object `0x40001`; motion speed matched to the path; drawn (`+0xB74` = 1); layers 2..4 off |
| `0x00BCB5B0` | OvercomeBridge post | `0xDA` ends → collision back; on the path's end (`0x00A54A60`) landed flag; `0xD8` ends: three `0x20190` objects told (`0x004FEDE0` 2 / 4 / 6), object `0xF0035`'s "_hide" meshes hidden and "_appear" shown, flags `0x11B` / `0x114`, `DAT_01BEA090 &= ~0x20000`; `+0x38` > 3 → `0xDB`, else `0xDC` with `0x00C420C0(80)`; `0xDB` frame 30 rumble (2, 2, 15); near its end: "BridgeRun" blend set, camera / object set-up (−278..−262), effect `DAT_01641BDC`, flag `0x11C`, `+0x53E0` = 1, `+0xB74` = 1, then Dash (stick pushed in free run) or Idle at 100; once landed (not in `0xD8` / `0xDB` / `0xDC`): path follow, layers 8 / 9 off, screen `0x00E01D00(10)`, flags `0x100` / `0x11C`, `0xD8` with collision off, rotation (0, 90°, 0), object `0xF0034`, `0x40001` plays `0xA102`, nearby `0xE0084..0xE0086` objects (x ≤ 280) removed; in `0xD8` from frame 90 rumble (0.6, 0.6, 90), and a pad-bit 0x80 counter `+0x38` += 60 × `0x00A93060`, `DAT_01BEA090 \|= 0x20000` **Partial** (`player/parkour_posts.rs`): the engine blocks are reported as flags, not ported: the bridge swap (objects 0x20190 / 0xF0035 meshes, flags 0x11B / 0x114), the "BridgeRun" camera / effect set-up, and the landed set-up (path follow `0x00A581B0`, layers 9 / 8, object 0xF0034, event motion 0xA102, removal of 0xE0084..0xE0086 within 280) |
| `0x00BCC000` | OvercomeContainer post | after `0xB7` / `0xB8` / `0xB5` started: the next container from `0x00C1BD10 → +4(…, 30 m)` (`+0xC4..+0xCC`); found → `0x00BAF9C0` again, none → `0x00BB91F0` |
| `0x00BCC150`, `0x00BCC1F0` | OvercomeEnemy post (kind `0x20010` / `0x20030` → `0x00BB0030`) | the unit `+0x30` ends with `+0x48` → `+0x4C` = 1, `0x00BB90C0` or velocity |
| `0x00BCC260` | OvercomeMissile post | `0xB7` / `0xB8` → `+0x74` = 1; may-land: ground near → Landing 100 (and the missile state 0x20 at 150 when the kind is 0x16); with `+0x74` the end check |
| `0x00BCC3A0`, `0x00BCC490` | QuickDash execute / post | velocities 0, turn 0.3 / 30°, stick yaw; FreeFall when no ground; parkour 100; post: stick pushed with the free-run button and `0x39` at frame 20 or ended → dash (100); `0x39` ended otherwise → `+0x5080` = 1 |
| `0x00BCC900` | Sliding post | `0x2C` ends → `0x2D` (`+0x34` = 1); `0x2F` / `0x2E` ends → dash / idle (25) or FreeFall; while sliding with the slide-room flag (activity `+0x10`, `0x00D85E10`): the end `0x2F` when airborne (`0x00B7E4F0`), else `0x2E` (`0x00AA9280`), and the parkour kind's state (0x11 → 0xC) at 100 |
| `0x00BCCB70` | TwoStageJump post | `0xBA` ends → `0xBB`; in `0xBB` parkour 100 and, with no request, the end check |
| `0x00BCCDC0` | WallEdgeGrabFromBelow post | `0xC5` ends → `0xC6` (`!+0x34 ∧ +0x38`) else `0xC7`; in `0xC6` at frame 21 with `+0x34 ∧ +0x38` → end check; `0xC6` / `0xC7` ends → end check or velocity |

### `0x00BCCEE0`–`0x00BD3340`: wall states, Zangeki inits / enters, the Blade Mode context

What earlier rows call "the Blade Mode work" (`Pl0000 +0x7D0`, class id `DAT_01BE9EF4`) is `StateMachineContextPl0010` (destructor `0x00BD3340`): the states' `param_2` is this context. Fields seen so far: `+0x188` air, `+0x2F4..+0x300` cut flags, `+0x330` the Zangeki sub-state, `+0x374` / `+0x3A0..+0x3BC` camera, `+0x38C` / `+0x390` blade effects, `+0x3C8..` parked hit stop, `+0x408` / `+0x410..+0x458` part data, `+0x4C4` the BGM played (0 normal, 1 SP, 2 / 3 RAY parts, 4 Datsu, 5 none), `+0x528` / `+0x52C` / `+0x530` special targets.

| Address | What | Notes |
|---|---|---|
| `0x00BCCEE0` | WallEdgeGrabFromOver post | `0xC4` ends → `0xC6` (`!+0x34 ∧ +0x38`) else `0xC7` (199); `0xC6` frame 21 with `+0x34 ∧ +0x38` → end check; `0xC6` / `0xC7` ends → end check or velocity. `+0x38` is only cleared (enter and init); no writer found, so `0xC7` follows in practice (inferred) |
| `0x00BCD000` | WallPop post | the unit ends → end check (FreeFall at 70 when it requests) or velocity; at frame 35 of `0xC0` / `0xC1`, ground ≤ 0.36 or grounded → Landing 100 |
| `0x00BCD120` | ZangekiChance init | `+0x30` = 0; Raiden `+0x40C8` = 2, `+0x4058` = 0; BGM "bgm_Zangeki_Enter" (or "bgm_Zangeki_SP_Enter" with a special target `+0x52C` / `+0x530`), the previous exit BGM first; child state `0x43` (ZangekiReady) |
| `0x00BCED60`, `0x00BCEF40`, `0x00BCF000`, `0x00BCF2B0` | event-QTE set-ups (`0x00BE2090`) | target handle; `0x00BCED60`: root kept (`+0x70` / `+0x80`), slow and shake 8, proxy off, layer 6; `0x00BCF000`: when the current motion is `DAT_016A27E0` the target is placed at Raiden's side (−0.5 m), camera value 2, `vtable +0x318`, collision off, layers 0x20 / 0x1F, the QTE-safety start `+0x3E60` = position, `+0x26D4` = 0, yaw `+0x1C0`, `DAT_01BEA060 \|= 8`, normal BGM; `0x00BCF2B0`: layer 0x1F, yaw `+0x1B4`, `+0x10F4` = 0; all switch to "bgm_Zangeki_SP_Enter" except `0x00BCF000` |
| `0x00BCF3E0`, `0x00BD1D40` | the event / part aim (cut states; `0x00BFFF20`, event `0x24`) | `0x00BCF3E0` (x87, traced 2026-10-13): angles `+0x60` / `+0x64` −= the aim stick (`0x00BBCB90`: `+0x3BD4`, the cut stick for control types 1 / 3; both negated for event 0xF) × `0x00DA7570` / `0x00DA7500` × 2e-5; `+0x64` within ± arg 5 (30 → the context's `+0x108`), `+0x60` within ± arg 6 (30 → `+0x104`), degrees; an axis argument 0 zeroes its angle; exactly 0 → 1e-4. Then **Raiden** (the context's `+0xC`, class `0x01BE9DB8`, not a camera) is placed from the target's bone 0 (`0x00A12210(0)`): pivot `C` = bone + 1.5 × its up; `D'` = rot(bone X, −`+0x64`)·(−1.5 up); position `C + D'` (`vtable +0x6C`); facing rot(`V`, `+0x60`)·rot(bone X, −90°)·`D'` with up `V` = normalize(−`D'`) through the look-at `0x00DB6410` → Euler (`atan2(m12, m22)`, `asin(−m02)`, `atan2(m01, m00)`; `vtable +0x88`). Ported: `player::event_aim` (event `0x24`). `0x00BD1D40` (read 2026-10-19): the same on `+0xF4` (turn) / `+0xF8` (swing), only while the context's `+0x1D0` is set; same stick, clamps, axis zeroing, 1e-4 and placement. Its one caller is `ZangekiOnParts` (`0x00BFFF20`, `0x00C00FAB`) with axes 1 / 1 and limits 50° / 50° (`0x0163BB08`) when the context's `+0x38` is 0xC, else 30° / 30° (`0x0163CF78`): `EventAim::steer_axes`, `PART_LIMITS(_C)`; not wired, `0x00BFFF20` is partial. Event 9 (`0x00BFA4F0`) calls `0x00BCF3E0` (not `0x00BD1D40`) on `Et000d`'s `6062` bone 0 (`EventAim::place_on`, `zangeki_vault.rs`) |
| `0x00BCFB70` | ZangekiIntercept init | `+0x40C8` = 0x14; SP BGM; slow `0x00BBC0E0(0.1, 180, 1, 0.1)`, `0x00BBC2A0`; child `0x43`; context `+0x2FC` = 0; `+0x34` = 0, timer `+0x30` = 300, `+0x38` = 0 |
| `0x00BCFC90` | ZangekiIntercept enter | object `0x201A0` present → `+0x38` = 1, blade effects length 5; object `0x20020` → blade length 0.9 × its distance (3 m ahead when missing); the context's `+0x190` reset; effect 1 at Raiden, models registered |
| `0x00BCFF40` | ZangekiOnParts enter | from the target's part bone (`+0x408`) frame: the part points (`+0x410..` / `+0x450..`) in world (`+0x70`, `+0xB0`), the part's facing `+0xA4` / `+0x84`, Raiden's position / angles kept, part length `+0xDC`; target `0x20200` → BGM state 2, `0x2020A` → 3 (RAY parts SP BGMs); effect 1, `+0x160` = 35 |
| `0x00BD0590` | ZangekiOnParts exit | `+0x40C8` = 0, hit stop off, `DAT_01DC08BC` / `D4` = 0, context `+0x2FC` / `+0x300` = 0, `DAT_01BEA060 &= ~0x2000400`, cut globals `_DAT_01D61A90..` reset, proxy on (layer 6), the target's part link cleared (`0x009FDDE0`), `DAT_01D61A88` = 0, context `+0x4A0` = 0 |
| `0x00BD3340` | `StateMachineContextPl0010` destructor | frees its lists (`+0x348`, `+0x594`, `+0x5A8`, `+0x5BC`, `+0x4AC`), the attached objects, back to `StateMachineContext`. Ported: `player/controller/blade_exits.rs` `context_dtor` (translated) |

### `0x00BD3620`–`0x00BD7640`: wall requests, parkour foot effects, Blade Mode targets / units / huge cuts / aim

| Address | What | Notes |
|---|---|---|
| `0x00BD3620` | wall state request (Low / MiddleOverJump executes, the high jumps at `0xB5` frame 8, the grabs, …) | with the free-run button held: `0x00B8B920` → WallEdgeGrabFromOver `0x2E`, else `0x00B8B9C0` → FromBelow `0x2D`, else `0x00B8B840` → WallPop `0x2F`, at the given priority; then, if the node's request (`+0x24`) is one of them, its pre-move (`0x00BB92F0` / `0x00BB93E0` / `0x00BB94D0`) |
| `0x00BD3730`, `0x00BD3910` | parkour foot effects while the run button is held | foot contact flags `+0x59C` / `+0x5A0` (and `+0x594` / `+0x598`): the given effects attached to the motion (`0x004039A0`, `0x00A963E0`) |
| `0x00BD37F0`, `0x00BD39D0` | the same placed at the contact points | `+0x5D0` / `+0x5E0` (and `+0x5B0` / `+0x5C0`) |
| (note, 2026-10-19) | foot contact flags | only `Pl0010::GroundTest` `0x00B95720` sets flags (via `0x00A92B10`: `+0x594` / `+0x598`, points `+0x5B0` / `+0x5C0`, bones 0x16 / 0x12, or 0x19 / 0x14 with `0x00D467A0`); `+0x59C` / `+0x5A0` are only zeroed (`0x00890CF0`, `0x00BD3340`) and copied (`0x00A3E950`), so the 0xC / 0xD effects never start. Executes: LowOverJump `0x00BDF470` and MiddleCatLeap `0x00BDF590` run the four only with the button; DiveRoll `0x00BDE500`, CatLeap `0x00BDD2F0`, UnevenCliff `0x00BE0E30`, MiddleOverJump `0x00BDF6E0` always; Sliding `0x00BB1870` and the posts `0x00BCA190` / `0x00BCC900` call none. Port: `player/foot_fx.rs` |
| `0x00BD5D10` | Blade Mode cut-target gather (`0x00BE6620`, `0x00BF0530`, `0x00BEF4C0`) | over the enemy list (`0x00C1C880`): alive, not flagged (`+0x28` bit 1), not the excluded one, of the cuttable class `DAT_01BE9CA8`, with `+0x910`, within 3 m in height (unless the flag; or above Raiden), its cut point (`vtable +0x204`) within the radius of the root and within ±limit of the yaw → added to the context list `+0x344` (`0x00878130`); `+0x350` reset first |
| `0x00BD6530` | Blade Mode idle unit (`0x00BE4C10`) | `0xED`, or `0x141` in the air (`0x00BBC850`, unless context `+0xE4`); blend 0.1 (0 with `+0x40C8` = 8, 0.1 again in sub-states 3 / 4 / 0x13); motion speed 0 unless `0x00BBB570`; shadow scale 0 |
| `0x00BD6680` | Blade Mode ready units (`0x00BE2410`) | `0xEB`, or `0x13E` in the air; with `+0x40C8` = 8 only in sub-states 3..5 (state 1 stops a sound); the layer unit `0x143`; shadow scale 0 |
| `0x00BD6F70` | huge-cut direction (`0x00BE32A0`..`0x00BE3E30`) | with the cut button (`+0xE50`) and context `+0x500` = 0: the face buttons (`+0xCFC & 0xC0`) give a vertical / horizontal stroke rotated by the cut angle `+0x3F8`, else the stick swipe (`0x00BBB5E0` / `0x00BBBC20`, points from the list `+0x178`); the stroke's angle (degrees, +90°): within 15° of ±180 → HugeCutDown `0x37`; 90° ±30 or 45° ±30 → LeftToRight `0x39`; −135° ±30 → RightKesa `0x3A`; 135° ±30 → LeftKesa `0x38`; −90° / −45° ±30 → RightToLeft `0x3B` (priority 100) |
| `0x00BD7600` | `Et0006` placement unless context `+0x2F4` | `0x00BBB050` |
| `0x00BD7640` | Blade Mode aim (`0x00BE5120`) | unless context `+0xEC`: target point `+0x550` cleared; the cut lists by reach (`+0x574` × 1.2, 45°; × 30 for the third): `0x00C4D770` → `+0x590`, `0x00C58B60` → `+0x5A4`, `0x00C58E90` → `+0x5B8`; camera pitch from `_DAT_01BEA3B0` (−40°..35°), yaw `_DAT_01BEA3B4` + π − 10°; outside `DAT_01BEA094 & 0x200000`: the target point from (in order) the held lock-on target within reach (its bone `+0x6C4` offset, the chest 1.35 m ahead, or a ray on its body `0x00A866A0`), the three lists, the nearest cuttable (`0x00C25110`, 60°); kind `0x20120` uses Raiden's root; within 4 m on the ground Raiden steps to reach × 0.8 (casts "zangekiReadyPosCheck1" / "2", layer `0xFFFF0006`) through `vtable +0x6C`; context `+0x378` = yaw to the point; camera pitch `0x00B8BB40` (− angle, +10° …); the RAY part targets `0x20200` / `0x2020A` keep the camera yaw; `0x2070A` with `0x00A8CBE0(0x20016)` lowers the pitch 20° Rust `player/blade_aim.rs` (partial: target pick, yaw/pitch and the reposition inputs; the cut-list queries, lock-on, look-at `0x00DDE510`, raycasts and camera writes stay with the caller). |

### `0x00BD9220`–`0x00BDEB40`: effects, Ripper exit, energy gain, the thrown weapon, parkour executes (`[4]`)

| Address | What | Notes |
|---|---|---|
| `0x00BD9220` | Blade Mode effect at Raiden (`0x00BF1210`) | effect 0 with a special target (context `+0x528` and `+0x530` / `+0x52C`), else 2; colour from context `+0x190` |
| `0x00BD9360` | the same from the context `+0x240` (`0x00BFFF20`) | effect 0 when context `+0x530` / `+0x52C`, else 2 |
| `0x00BD9460` | `StaticArray<FreeRunActivity::Info, 64>` constructor | filled through `0x00BBCC50` |
| `0x00BD9590` | Ripper Mode exit | with `+0x3184`: `+0x31A4` = 0, `+0x31A0` = 20, "bgm_Ripper_Exit2" (plus "bgm_Ripper_Exit1" when energy is not full), fade 0.1 (or 30 with `vtable +0x3E0(0x66)`), `+0x3184` / `+0x3194` = 0, SE "core_se_btl_ripper_out" |
| `0x00BD9E50` | auto-item effect (damage handler) | with `vtable +0x368` and the item `0x2A5686E6` (`0x4B211EB7` for costume 9): effect `0x14` on the attached body (class `DAT_01BE9DBC`); the item's `vtable +0x34` unless `DAT_01BEA010 % 4` = 1 |
| `0x00BD9F60` | add an energy cell (`0x00952130`) | when the manager allows (`vtable +0x90`): a new cell (100 / `+0x33D4`) if below the maximum `+0x3824`, HUD count, refill (`0x00BC2E10(1)`) |
| `0x00BDA170` | energy usable (enemy / weapon code) | single-gauge mode, or energy (`0x00BDA020`) above ε and not `0x00BC32B0` |
| `0x00BDA1B0` | add energy | not in Blade Mode; × `+0x3388`, × `+0x3414` unless cell 0 is full; `0x00BDA060` under the `+0xBC0` lock. `+0x3388` = `0xDB`, `+0x3414` = `0x18E`. Port: `player::energy::gain` |
| `0x00BDA230` | energy from a hit | record `+0x8C` bit 3 → × `vtable +0x3A8`; mode 5 with `+0x1400` → as is; else × `vtable +0x3AC` |
| `0x00BDA2B0` | `0x00BDA060(x, 0)` | |
| `0x00BDA2D0` | current energy | sum of unlocked cells, or `+0x3830` |
| `0x00BDA8A0` | collision-pair refresh (jump table at `0x00BE9580`) | `0x008781B0` with `+0x1058`; without `+0x3EE0` / `+0x3F80`: `+0x2BB8` / `+0x2C38` / `+0xF58` = 0, and (no `DAT_01BEA090 & 0x10`, no `DAT_01BEA060 & 0x2000000`) every flagged contact of `+0x648` → `vtable +0x354`, kept |
| `0x00BDBFD0`, `0x00BDC060` | weapon glow on / off (`0x00BE9130`) | effects `0x33` / `0x32` on the weapon (`+0x8D0`), flags `+0x8C0` / `+0x8C4` |
| `0x00BDC0F0` | `cPl0000SaiWeapon` slot 18: update | its time scale `+0xB74` (`0x00E049B0`), contact `0x00BC8A30`, `0x00A9D2F0` |
| `0x00BDC120`, `0x00BDC2A0` | weapon idle / reset (`0x00BEC5A0`, `0x00BE86F0`) | glow effect 2 at start (`+0x980` / `+0x984` = 1); after 300 frames effects 3 and 4 (`+0xA40`); reset plays 5 and 2 when idle |
| `0x00BDC370` | thrown weapon flight (`0x00BEC5A0`) | phase `+0x61C`: 0 launch (`0x00B901D0`), steps back 0.3 along `+0xB60`; 1 flies along `+0xB60` for `+0xDC8` frames; 2 / 3 homes on the target (bone `+0xB7C`, 5 frames, stops within 0.5 m); 4 / 5 returns to the holder at `+0xDC4` per frame (120 frames), `+0x980` near (2.5 steps) / `+0x984` (5.5 steps); 6 caught: action 0, flags reset; a contact (`+0xDD8`) jumps to 4 |
| `0x00BDC910`, `0x00BDE500` | AnyDiveRoll / DiveRoll execute | at frame 6 of `0x30`: turn params `kConst +0x30` / `+0x2C`, stick yaw; foot effects (`0x00BD3730` / `37F0` / `3910` / `39D0` with effects 0xC / 0xD / 0xA / 0xB) |
| `0x00BDC9E0`, `0x00BDCC40`, `0x00BDEB40` | AnyHighOverJump / AnywayHighJump / HighOverJump execute (ported: `Act::HighJump`) | velocities 0; in `0xB5`: turn params `+0x170` / `+0x174`, stick yaw, t `+0x48` += dt; gap-jump records in range → `+0x54`; at `0xB5` frame 8 the wall request `0x00BD3620(100)`; the flight (cos, sin) × speed × t × `kSpeedRateOfHighObstacle` (`kConst +0xF8`) × `+0x58`, drop += g dt² rate², through `vtable +0x70` in Raiden's frame; may-land past 1/3 s (AnyHigh / Anyway) or 1 s (High); HighOverJump: let-go `+0x50` while `0xB3` or t ≤ 1 s (stick released or a gap jump in range), falling with it → `0x00BB91F0` |
| `0x00BDCEA0` | AvoidEnemy execute | velocities 0; `0x52` faces the avoided enemy (`vtable +0x88`) until a set frame; at frame 20 a slow (hit stop 30 − 60 × the unit's rate, scale 0.05) unless one runs, `+0xBB4` = it; pad bit 0x80 in frames 20..30 → `+0x40`; then at frame 30 → `0x53` (blend from the rate − 0.5); `0x53` frame 30 with stick + run → Dash (10, 100); foot effects |
| `0x00BDD120` | AvoidMiddleOverJump execute | `0xA8` ends → `0xAA` at motion scale (1, 2, 1), the enemy accepting 0x24 is told and Raiden attached; `0xAA` ends → `+0x34` = 1, unit `+0x30`; in `0xAB` / `0xAC` turn params `+0x170` / `+0x174` and the stick yaw |
| `0x00BDD2F0` | CatLeap execute | wall request (100); velocities 0; with a request pending and `+0x44`: turn params `+0x168` / `+0x16C` / `+0x154`, the flight (50°, 17) × t; below the start height after `0x5E` → FreeFall 100; descending after 1/30 s → may land `+0x40`; t += dt |
| `0x00BDE5D0` | DownwardCliffOverJump enter | `+0x4170` = 1, turn params saved; with the edge `+0x4258` > 3.1 or the drop record `+0x158` ≤ 6: `0xCF` and the launch `0x00D83290(drop, record +0x160, |g|, 14)`; else `0x33` (edge ≤ 1.5) or `0x34`, collision off, `+0x54` = 1; start height `+0x4C` |
| `0x00BDE790` | DownwardCliffOverJump execute | wall request; `0x33` / `0x34` (from frame 17): turn params `+0x168` / `+0x16C`, stick yaw; else with `+0x44` the flight; below the start after `0xD1` → `0xD2` (root flag 0x80); descending after 1/30 s → may land |

### `0x00BDF590`–`0x00BE6E90`: more parkour executes, the Zangeki state enter, Raiden's attack records

| Address | What | Notes |
|---|---|---|
| `0x00BDF590` | MiddleCatLeap execute | velocities 0; `0xAD` ends → `0xAE` scaled by the record (`+0x68`, `+0x64`); `0xAE` ends → `+0x6C` = 1 and the next unit `+0x50`; outside `0xAE` with no request the wall request (100); foot effects while the run button is held |
| `0x00BDF960` | MiddleWallPop execute | velocities 0, foot effects; Rust `player/overcome_executes.rs` |
| `0x00BDFA10` | OvercomeBridge exit | collision back, `vtable +0xD0` / `+0xD4` / `+200` (1), turn params restored, `+0x416C` = 0, path freed (`0x00A5DCC0(0)`), `DAT_01BEA070 &= ~0x80000`, `DAT_01BEA090 &= ~0x20000`, `DAT_01BEA060 &= ~0x8000000`; Rust `player/overcome_executes.rs` |
| `0x00BDFB70` | OvercomeContainer execute | velocities 0; faces the container point (`+0xC4 → +0x50`); vertical speed `vtable +0x74`(cos(motion t / length) × jump height `+0x30` × 0.1), steps toward it (`vtable +0x70`); Rust `player/overcome_executes.rs` |
| `0x00BDFDF0`, `0x00BE0090`, `0x00BE02E0` | OvercomeEnemy execute (kinds `0x20010` / `0x20030`) | `0x20010`: `0xA8` ends → `0xAA` scaled (1, `+0x44`, 1); `0xAA` ends → `+0x48` = 1, unit `+0x30` (`0x4C` with `+0x34`), the enemy accepting 0x24 is told and Raiden attached, slow 25 frames at 0.2 (`+0xBB4` = 25); in `0xAB`: turn params `+0x170` / `+0x174`, stick yaw, with `+0x34` → `0x4C` (blend `+0x3C`, slow 25 − 60 × it); `0xAB` frame 20 wall request; `+0x54` (pad bit 0x80 in `0xAB`) at frame 15 → `+0x508C` = 1; `0x20030`: faces bone 7, vertical speed from cos(motion t) × `+0x58` × 0.1, steps toward it; Rust `player/overcome_executes.rs` |
| `0x00BE03C0` | OvercomeMissile execute | faces the target (`+0x60`); velocities 0; the missile's action ≥ 3 or gone → may land; moves toward its position + 0.5 m spread over the motion's remaining frames (`vtable +0x70`); descending → may land; Rust `player/overcome_executes.rs` |
| `0x00BE0670` | OvercomeTrainToTrain execute | as the container one toward the train point; Rust `player/overcome_executes.rs` |
| `0x00BE0D50` | TwoStageJump execute | velocities 0, turn params `+0x170` / `+0x174`, stick yaw, foot effects; Rust `player/overcome_executes.rs` |
| `0x00BE0E30` | UnevenCliffOverJump execute | `0x9E` ends → `0x9F` (speed `+0x50`, scale (1, `+0x44`, `+0x48`), collision off); `0x9F` ends → `+0x34` (`0xA2` with `+0x38`); the last unit ends → end check; in `0xA0` from frame 20 ground ≤ 0.36 / 0.25 or grounded → Landing 50; in `0xA0` frames 0..5 with `+0x4C` > 0.35 and a parkour kind (not 0xC) → `+0x38` / `+0x3C` = 1, its rate kept; in `0xA0` / `0xA1`: turn params, stick yaw, `+0x38` → `0xA2` at that rate; `+0x38` = stick released or `+0x3C`; wall request (100) outside `0x9E` / `0x9F` or at their first 5 frames |
| `0x00BE11B0`, `0x00BE1300` | WallEdgeGrab From Below / Over execute | velocities 0; `+0x3C` = 1 when a gap-jump record (`+0x94` / `+0x24` of the analyzer) is in range; during `0xC5` / `0xC4` and `0xC6` frames 0..21: `+0x34` = stick released ∨ `+0x3C`; when `0xC6` / `0xC7` ends → wall request (100); foot effects |
| `0x00BE1450` | WallPop execute | velocities 0, stick yaw, foot effects |
| `0x00BE5120` | Zangeki (Blade Mode root) enter | first entry: the aim `0x00BD7640`; context `+0x504` = 1 (also when the right stick `+0x3BD4` / `+0x3BD8` × 0.001 is past 0.1), `+0x508` = 30, `+0x48` = 30, `+0x3F4` = 1, `+0x564` / `+0x570` = 0; Raiden's velocity `+0x890..` cleared; with `+0x528` the camera mode 0; Rust `player/zangeki_root.rs (the aim 0x00BD7640 is its own row)` |
| `0x00BE6600` | `StateMachineContextPl0010` scalar destructor | frees on flag bit 0; Rust `player/context_buffer.rs` |
| `0x00BE6CC0`, `0x00BE6D80` | shared buffer release / allocate n × 0x70 (`0x00BF25D0`, `0x00BF1BA0`) | ref-counted allocator; Rust `player/context_buffer.rs` |
| `0x00BE6E90` | `Pl0000` slot 76: build an attack record (called by `0x00BBE290` through `vtable +0x130`) | a record (0x110, `0x00D73030`) for the motion's attack id: owner model, battle-parameter row (`+0x754` table: `+0x10` cut / power byte, `+0x18`, `+0x20`, `+0x28` flags, `+0x30` element), base power `0x00B7ED30(id)`; flags `+0x8C`: 0x40000000 (normal), 0x10000 when the id is an energy attack and energy is usable, flag 4 → 0x20000000 / reaction 3, 8 → 0x800000 / reaction 2, 0x80 or id 0x84 → 8 (strong); hit level `+0x11` 3 / 7 / 10 by flags 0x10 / 0x20 / 0x40; element 1..10 → `+0x90` bits; weapon rules by manager `+0x58`: 4 / 8 strong hits get 0x20000000 / 0x12000 and a 1 % chance of 0x1000; 1 → 0x801, 2 → 2 (chance), 3 / 4 / 8 double the cut byte (≤ 15), 7 → × 0.7, 6 → 0x20000 / 0x40000; mode 3 in Blade Mode with `0x00B8C050` → 0x20000; damage `+4` from `vtable +0x3A4` (or `+0x3A0` for strong / mode 5) scaled (`0x00FDBC60`); record type `+0` by attack id: 4=5, 5=6, 6=8, 7=9, 8=A, 9/A=B, B=D, C=E, D=F, E=10, F=12, 10=13, 11=14, 12=15, 13=16, 14=17, 15=18, 16=19, 17=1A, 18=1B, 19=1C, 1A=20, 1B=21, 1C=7, 1E=22, 20=23, 22/23=24, 24=27, 26=28, 28=29, 2A=25, 2C=26, 2E=2A, 2F=2B, 30=2C, 31=2D, 32=2E, 34=2F, 36=32, 38=33, 3A=34, 3C=35, 3E/72=36, 40/74=37, 42/76=39, 43=3A, 44=38, 46=3B, 47/7C=3C, 48=3D, 4A=3E, 4B/7E=3F, 4C=40, 4E/7A=41, 50/78=42, 51/79=43, 52=47, 53=48, 54=49, 56=4A, 58=4B, 59=4C, 5A=30, 5B=31, 5C=44, 5D=45, 5E/80=46, 60=4E, 62=4F, 64=4D, 66=50, 68=11, 6A=1D, 6C=1E, 6E=1F, 70=51, 82=52, 84=53, 86=5B, 88=5C, 8A=5D, 8C=5E, 8E=60, 90=61, 91=62, 92/95=63, 93=64, 94=65, 96=66, 97=66, 98=67, 9A=68, 9C=8E, 9E=8F, A0=90, A2=91, A4=92, A6=69, A8=6A, AA=6B, AC=6C, AE=6D, B0=71, B2=72, B4=73, B6=74, B8=75, BA=76, BC=77, BE=78, C0=7E, C2=7F, C4=82, C6=83, C8=84, CA=85, CC=86, CE=87, D0=88, D2=89, D4=8A, D6=8B, D8=8C, DA=8D, DC=80, DE=81, E0=6E, E2=6F, E4=70, E6=79, E8=7A, EA=7B, EC=7C, EE=7D, F0=93, F2=94; reaction `+0x84` 0x10 / 0x11 / 5 for several; mode 2 adds 0x200; `DAT_01BEA090 &= ~0x40` |

### `0x00BE7F50`–`0x00BEC070`: items, life / energy set-up and regen, resets, weapon fades, parry targets, missile run

| Address | What | Notes |
|---|---|---|
| `0x00BE7F50` | quick-item button (`0x00AA2060`, `0x00BF2740`) | not with `DAT_01BEA060 & 0x6A000000`, `DAT_01BEA070 & 0x200000`, `0x00416D50(1)` or `+0x4E4`: an `+0xE58` press uses the manager's selected item (`+0x78`): 1 when life < max (`0x00B7C980`), 2 when energy < capacity → `0x00B7C7B0(item)`, HUD `0xF` |
| `0x00BE8060` | life / energy set-up (`0x00C02660`, …) | 8 entries reserved; cells = manager `vtable +0x9C` + 1: the first with energy / capacity `+0x33D8`, the others capacity `+0x33D4` (100 ids); gauge 500 / 500; base life `+0x874` (`0x00FDBC60`), life = base + manager `+0x98` × `+0x1E40`; energy set to the full capacity; `+0x3850` = energy, `+0xAB0` = 0, `+0xB70` = 0 |
| `0x00BE8310` | set energy unless `+0x4E4` | `0x00BDA060(x, 0)` |
| `0x00BE8330` | energy regen and gauge state (from the dispatcher) | `+0x3850` = energy; delay `+0x383C` −= dt; then (not `0x00C1BD80`) until cell 0 is full: every `+0x3840` (1 s) + `+0x339C` (`0x00BDA060(x, 1)`), `+0x3844` = 0 (−1 when full); `+0xAB0` follows the game state (`0x0085C0E0`: 1 → `0x00B7C8A0`, 2 → `0x00B7C900`); the HUD gauge state `+0x3920`: 0 normal, 1 one cell (`0x00BC32B0`), 2 empty (`0x00B78F70` / `0x00B79000` / `0x00B79090`) |
| `0x00BE86F0`, `0x00BE8AA0` | return to neutral (many callers: QTE ends, events, Zandatsu ends) | `0x00B7FA30(0)`, `DAT_01BEA090 &= ~0x40`; with `DAT_01BEA094 & 0x1000` the held object of class `DAT_01B34DA0` released; `vtable +0x39C`, `0x00B88400`, `+0x26D4` = 0, fade 5; mode 3: sheath bone `0x701`, the custom weapon reset (`0x00BDC2A0`) and its action 1 sub 4; screen effects off (`0x00DA9230`, `0x00DA0F50`); pitch 0, `+0x10A4` = 1, `+0x26E0` = 0, `+0x3BCC` = 0; Blade Mode context reset; leave free run; (`0x00BE86F0`: QTE end `0x00B96B30`); `vtable +0x394`, `0x00A8D280`; `+0x2620` / `+0x2810` = 0; the held handle told `+0x16C(model, (0, 10, 0))`; effect 9 off; sheath `0x711` under bit 31; layers 2..8 faded; camera mode 3 → `0x00DC1300(0)`; `+0x3858` / `+0x2644` = 0; bone `0xF00` flag 0x1000 |
| `0x00BE8E60` | full reset (`0x00422F50`, `0x0049F1D0`, `0x00BEC620`) | `vtable +0x39C`, `0x00BE86F0`, layer 3; the attach request released; hit stop / globals off, `0x00CBC9C0(1,0)`, proxy on, `vtable +0x388(0)` |
| `0x00BE8F50` | forced Blade Mode (`0x00BF75D0`, `0x00BF5600`) | `0x00BE8AA0`, the context's pose cleared, optionally the target's bone and offset kept (`+0x408`, `+0x490`), `_DAT_01BEA9A4` = 1, proxy layer reset, `_DAT_01D61AB0` = 0; without `+0x40C8` → Blade Mode `0x00B7E090(0)` |
| `0x00BE9130` | weapon / sheath fades (`0x00BF2CC0`, `0x00C064C0`, …) | sheath bone `+0x1424` / `+0x1420` changes re-attach slot 5; mode 3: the custom weapon (class `DAT_01BE9DBC`) shown unless button `0x28`, `+0x26D8` or a lock flag; mode 2: `vtable +0x330` clears `+0x26D4`, button `0x13` fades it in (+0.125 a frame, `+0x26D4` / `+0xB74` = 1, glow `0x00BDC060`), else out (−0.2, `0x00BDBFD0`); other modes the same by button `0x13`; sub-weapon bone `+0x1408` / `+0x140C` re-attach slot 6 (`0x00B887D0`); button `0x14` fades the second model `+0x141C` |
| `0x00BE9580` | `Pl0000` slot 77 | thunk to `0x00BDA8A0` |
| `0x00BE9E40` | parry / deflect target list (`0x00ABB300`, `0x00C064C0`) | under the `+0xBC0` lock, the list `+0x1044` rebuilt: with the parry buffer `+0x2570`, the nearest cuttable within 60° / 40 m of the parry yaw `+0x1070` and every entity within 80° / 40 m; with `+0x2598` also the lock-on parts and entities within 180° / 40 m |
| `0x00BEA700` | `Pl0000` slot 161: "Pl0000 ViewRay" sphere | a 0.3 m sphere cast (layer 6, all hits) between two points; blocked unless the hit body belongs to the given object |
| `0x00BEC070` | RAY missile run: next missile (`0x00BF6B80`, `0x00BF6DA0`, `0x00BF6FB0`, the dispatcher) | lock-on parts of `+0x3EFC` within 60° / 12 m (`0x00C58840`), at least 3 m away horizontally (dist² ≥ 9) and a raw height difference `p.y − (y + 1)` ≤ 225 (the exe compares the unsquared difference against 225, not 15 m), alive (`0x00C15090`), not the current one, with a clear 0.3 m cast "Ray Missile Run" (layer 0x1D): the FIRST such candidate in collector order gets an arc path from the position (`0x00BC6E00`) and its handle kept; with the flag and none found, 88° / 45 m (dist² ≥ 4, raw height difference ≤ 900) without the cast |

Port (2026-10-18): `player::vitals` (`quick_item`, `initial_life`), `player::energy` (`setup`, wired in
`player/mod.rs`; `regen`), `player::neutral_reset` (`0x00BE86F0`, `0x00BE8AA0`, `0x00BE8E60`,
`0x00BE8F50`, `0x00BDA8A0`), `player::weapon_fades` (`0x00BE9130`), `player::parry_targets`
(`0x00BE9E40`, `0x00BEA700`), `boss::missile::missile_run_pick` (`0x00BEC070`). Partial rows, what is
missing: `0x00BE9E40` — the cone pick `0x00C25110`, the collectors `0x00A93220` / `0x00C4D5F0` and
`0x00BC4610` are inputs, not ported, and which field the pick's handle is stored in (`0x00A7C960` after
`0x00A7C930`) is not resolved; `0x00BEA700` — the Havok sphere cast `0x0090EEA0` and the body-owner
lookup `0x008F7780` are inputs; `0x00BEC070` — the collector `0x00C58840` order and the ray cast
`0x0090E820` are inputs, and the boss run still uses the older `pick_target` (nearest the goal).

### `0x00BEC5A0`–`0x00BF2CC0`: the thrown weapon's update, QTE start / push-apart, the Blade Mode context set-up, Pl0000 pre / post updates

| Address | What | Notes |
|---|---|---|
| `0x00BEC5A0` | `cPl0000SaiWeapon` slot 19: update | time scale `+0xB74`, `0x00AA9D00`, `vtable +0x64`, `+0x988` = 0; by its action: 0 idle `0x00BDC120`, 1 flight `0x00BDC370`, 2 carried `0x00B90050`, 3 swing `0x00BA5E90` Port: `player/sai_update.rs` |
| `0x00BEE830` | QTE start (enemy / event code) | `+0x90` = 0, neutral (`0x00BE8AA0`), hit stop off, `DAT_01BEA060 \|= 0x2000000`, QTE-safety start `+0x3E60` = position, pending move 0, SE "core_se_btl_qte_in", velocities `+0x890` / `+0x1020` cleared Port: `player/qte_start.rs` |
| `0x00BEE8D0` | QTE pair push-apart (`0x00ABB300`, `0x00C064C0`) | with the pair data `+0x111C` and button `0x1E` (or a request `+0x1184`): a capsule between Raiden and the partner (or the stored offset `+0x1120..+0x1130`), its radius kept as the smallest seen; every overlapping body (not type 0xB) pushes Raiden (and the partner) out along the contact normal × depth (y only with `+0x1134`, limited by 1.1 m); Blade Mode context told (`0x00B89800`) Port: `player/qte_start.rs` |
| `0x00BF0C10` | Zangeki cut execute (from `0x00C05F10`) | `+0x1E0` reset of the context's `+0x190`; target gone or `+0x87C` → camera reset, collision back, Fall (0xB, 100), context `+0x32C` = 1, camera values 1 / up 0; else: sound stop, right-stick camera (`0x00BCF3E0`, 20° / 20°), follow camera `0x00BB5830`, `+0xCC` += 1, `vtable +0x220(2)`, the cut handler `0x00BE6620(100)`, `0x00BD5F40(5, −5)`, target camera unless `+0x2F4`, the right stick → the cut angle `+0x3F8` (atan2, kept when the stick is inside 100), held within 90°..270° Port: `player/zangeki_cut_execute.rs` |
| `0x00BF1BA0` | `StateMachineContextPl0010` constructor (`0x00C02660`, …) | the free-run info array (30 entries of 0x70), lists (`+0x348` 8 × 0x20, `+0x594` / `+0x5A8` 0xE00, `+0x5BC` 0x380), two cutters "Pl001c" (`0x1001C`) into `+0x38C` / `+0x390`, "zangekiEffectDiskDummy" (`0x40006`) and "zangekiCameraDummy" (`0x4000D`, action 1); defaults `+0x18C` = 4, `+0x184` = 180, `+0x32C` = 1, `+0x33C` = 36, `+0x340` = 185, `+0x560` = 1.6, `+0x470` / `+0x474` = 30°, `+0x5CC` = −1, `+0x5D0` = 0.3 Port: `player/zangeki_context.rs` |
| `0x00BEC5A0` | `cPl0000SaiWeapon` slot 19: update | time scale `+0xB74`, `0x00AA9D00`, `vtable +0x64`, `+0x988` = 0; by its action: 0 idle `0x00BDC120`, 1 flight `0x00BDC370`, 2 carried `0x00B90050`, 3 swing `0x00BA5E90` |
| `0x00BEE830` | QTE start (enemy / event code) | `+0x90` = 0, neutral (`0x00BE8AA0`), hit stop off, `DAT_01BEA060 \|= 0x2000000`, QTE-safety start `+0x3E60` = position, pending move 0, SE "core_se_btl_qte_in", velocities `+0x890` / `+0x1020` cleared |
| `0x00BEE8D0` | QTE pair push-apart (`0x00ABB300`, `0x00C064C0`) | with the pair data `+0x111C` and button `0x1E` (or a request `+0x1184`): a capsule between Raiden and the partner (or the stored offset `+0x1120..+0x1130`), its radius kept as the smallest seen; every overlapping body (not type 0xB) pushes Raiden (and the partner) out along the contact normal × depth (y only with `+0x1134`, limited by 1.1 m); Blade Mode context told (`0x00B89800`) |
| `0x00BF0C10` | Zangeki cut execute (from `0x00C05F10`) | `+0x1E0` reset of the context's `+0x190`; target gone or `+0x87C` → camera reset, collision back, Fall (0xB, 100), context `+0x32C` = 1, camera values 1 / up 0; else: sound stop, right-stick camera (`0x00BCF3E0`, 20° / 20°), follow camera `0x00BB5830`, `+0xCC` += 1, `vtable +0x220(2)`, the cut handler `0x00BE6620(100)`, `0x00BD5F40(5, −5)`, target camera unless `+0x2F4`, the right stick → the cut angle `+0x3F8` (atan2, kept when the stick is inside 100), held within 90°..270° |
| `0x00BF1BA0` | `StateMachineContextPl0010` constructor (`0x00C02660`, …) | the free-run info array (30 entries of 0x70), lists (`+0x348` 8 × 0x20, `+0x594` / `+0x5A8` 0xE00, `+0x5BC` 0x380), two cutters "Pl001c" (`0x1001C`) into `+0x38C` / `+0x390`, "zangekiEffectDiskDummy" (`0x40006`) and "zangekiCameraDummy" (`0x4000D`, action 1); defaults `+0x18C` = 4, `+0x184` = 180, `+0x32C` = 1, `+0x33C` = 36, `+0x340` = 185, `+0x560` = 1.6, `+0x470` / `+0x474` = 30°, `+0x5CC` = −1, `+0x5D0` = 0.3 ; Port: `player/pl0000_frame.rs` `zangeki_context_defaults` (partial: scalar defaults; the arrays, cutters, dummies and Info init stay with the engine) |
| `0x00BF24F0` | Blade Mode energy drain (the cut states) | not in the single-gauge mode, Ripper Mode (`+0x3184` = 1) or `DAT_01BEA090 & 2`: drain `vtable +0x3B0` × `+0x338C` (`0x00BC3000`) |
| `0x00BF25D0` | `AllocatedArray<FreeRunActivity::Info>` destructor | Port: `player/zangeki_context.rs` |
| `0x00BF2680` | typed read (`0x00BF88F0`) | like `0x00BBCE40` with `0x00BC9930` Port: `player/zangeki_context.rs` |
| `0x00BF26F0` | `Pl0000` slot 190: instant death | not with `DAT_01BEA060 & 0x4A000400` or `+0x4E4`: neutral, action `0xDA`, `0x00B7C9C0(0)`, `vtable +0x220(10)` Port: `player/pl_pre_post.rs` |
| `0x00BF2740` | `Pl0000` slot 18: pre-update | queued events `0x00B94B00`, effect zones `0x00BC3690`; (not `DAT_01BEA094 & 0x20000`) previous velocity `+0x41B0..`, stick², GroundTest `0x00B95720`, glow `0x00BC3DC0`, `+0x27C0` / `+0x27D4` = 0, energy HUD; (not `DAT_01BEA070 & 0x40000000`) area flag, `0x00B7A090`; proxy height restore (`+0x3BA0..`) toward the proxy's `+0xF8` within 0.05; `0x00AA0C90`; frame dt `+0x910` (`0x00E049B0`), `vtable +0x3D0` / `+0x3D4`; timers −= dt (`+0x2BF0`, `+0x2BF4`, `+0x3418`, `+0x10D4`, `+0x10D8`, `+0x2C3C`, `+0x31A8`, `+0x39E4`, `+0x3854`, `+0x2C10`, `+0x31A0`, `+0x31A4`, `+0x27E4`), `+0xB90` −1; accessories `0x00B8F340`; `+0x3858` cleared without `+0xE48`; regen of 1 life every 2 s (`+0x31AC`) with `0x00416D50` once `+0x31A8` runs out; button 0 → `0x00A8D280`, `+0x392C` = 0 (3 with `0x00B7A600`); quick items `0x00BE7F50`; `vtable +0x3CC` (or `0x005912B0`); `0x00B7F530`; debug screen 0x25: the D-pad edits "ninjaRunSpeedRate" `+0x53E0` / "wallRunSpeedRate" `+0x53E4` (0.01, 0.1 with button 0x2000) Port: `player/pl_pre_post.rs` |
| `0x00BF2CC0` | `Pl0000` slot 20: post-motion update | `0x00B88E20`; with `+0x10E4`: the body capsule at bone 5 / yaw (`0x00901900`); with `+0x10F4` (no `DAT_01BEA060 & 0x4A000000`, proxy `+0x114`): every overlapping character body (flag 0x100 / 0x8000 rules) pushes Raiden out by 0.7 × normal × depth in the horizontal plane; `+0xBF0` → a 0.5 m down sweep snaps y; `0x00B93330`, `0x00B7AC20`, `0x00AA0CB0`; with `DAT_01BEA060 & 0x48000000` button `0x38` marks a target, pick-up `0x00B954D0`, fades `0x00BE9130`; bone positions 0x12 / 0x16 / 9 / 0xD stored with their previous values (`+0x40E0..+0x415C`); `vtable +0x128`, `0x008F3CB0` Port: `player/pl_pre_post.rs` |

### `0x00BF4E00`–`0x00BF8BD0`: light-attack openers, forced actions, the event / grab message table, missile-run inputs, constants

| Address | What | Notes |
|---|---|---|
| `0x00BF4E00` | light-attack opener choice (from `0x00C059E0`) | `+0x2640` target: stick released → the nearest within 10 m (`0x00C4DF80`, attached `0x00B7B380`); pushed → 46° / 5 m, then 10 m (180° locked on), kept 30 frames (`+0x12A8`); the attack target (`0x00B86010(1)`); a 0.1 m cast "Xcombo Low Check" (layer 6) toward it: blocked by something else while the target is between radius + 2 and + 6 m → `0x66` (facing it); else: more than 3 lock-on parts within 2.5 m → `0x70`; 1-in-2 within 45° at 2.5..3.5 m → `0x6F`; behind (≥ 135°) → `0x61` (`+0xBF8` = 0, turn π); right / left 45°..135° → `0x61` sides 2 / 1 (turn ∓90°); between radius + 3 and + 6 m → `0x6F`; farther and in front → `0x62`; `0x70` and the first `0x6F` do not end the call, so the later checks can start a second action; ported in `player/light_opener.rs` (translated) |
| `0x00BF54E0` | forced action (enemy code) | without the flag just the action; `0xC9` / `0xCA`: random `+0x940`, yaw = `+0x27EC` + π, neutral (`0xCA` shadow 0.7); `0xCB`: `vtable +0x220(10)`, neutral; action, phase 2 |
| `0x00BF5600` | forced Blade Mode on a target (`0x00BF75D0`) | target kind `0x2020A` (RAY's part) uses the offset (310.78, 20.41, 96.59), else 0; `0x00BE8F50` |
| `0x00BF5690` | `Pl0000` slot 84: event / grab message → action | clears the QTE-safety moves; with a sender: hit stop off, leave free run, pitch 0, layers 3..8 faded, the sender held; its lock-on part (`0x00C4E710`, or its `vtable +0x210` body) becomes the forced target for 480 frames; message 0 → `0x54` (event camera set from the relative angle: 4 presets of `0x00DB84E0` / `0x00DB8520`, 40-frame `+0x3418`), 2 → `0x54` sub 4 (60), 3 → `0x56`, 4 → `0x57`, 5 → `0x58`, 6 → `0x59`, 7 → `0x5A` (60), 0xB → `0xDC`, 0xE → `0xF8`, 0xF → `0xFC`, 0x10 → `0xDF`, 0x11 → `0xFB`, 0x1A → `0xEC`, 0x1B → `0xED`, 0x1C → `0xEE`, 0x1D → `0xF2`, 0x1E / 0x1F → `0xF0` / `0xF1`, 0x20..0x23 → `0xF4`..`0xF7`, 0x25..0x27 → `0xFD`..`0xFF`, 0x28 → `0x10B`, 0x29 → `0x10B` sub 6, 0x2A → `0x10C`, 0x2D → `0xE2`, 0x31 / 0x32 → `0xE3` / `0xE4`, 0x34..0x36 → `0x10D`..`0x10F`, 0x37..0x3F → `0x110`..`0x118`, 0x40 → `0x119`, 0x41 → `0x11A`, 0x42 → `0x11B`, 0x44..0x46 → `0x102`..`0x104`, 0x49 → `0x105`, 0x4A / 0x4B / 0x4C → `0xE6` / `0xE5` / `0xE7`, 0x51 / 0x52 → `0x100` / `0x101`, 0x57 → `0x11C`, 0x58..0x5A → `0x11D`..`0x11F`, 0x5C → `0x123`, 0x5D → `0x12A`, 0x5E → `0x125`, 0x5F → `0x12C`, 0x60 → `0x12E`, 0x61 → `0x12D`, 0x62 → `0x12F`, 0x63 → placed at (−198.5, −7.11, 494.66) facing 90°, `0x130`, 0x64 → `0x131`, 0x65 → `0x137`, 0x66..0x68 → `0x139`..`0x13B`, 0x69 → `0x13C`, 0x6A → `0x13E`, 0x6B → `0x13F` (sender told 0x6B), 0x70..0x74 → `0x106`..`0x10A`, 0x75 → `0x140`, 0x76 → `0x13D`; most of them start the QTE (`0x00BEE830`); several attach Raiden to the sender |
| `0x00BF6B80` | input `0x3D` (on a RAY missile) | the next missile (`0x00BEC070(1)`); in phase 3 after 2 frames a jump press (or `+0x40CC` with the stick) → `0x3E` toward it; the current missile gone: jump held and a next one → `0x3E`, else `0x3F` (in phase `0xA15`) or the air fall `0xD5` |
| `0x00BF6DA0` | input `0x3E` (jumping between missiles) | the next missile; the current one gone but a next alive → `0x3E` again; the cast "Ray Missile Run" to the current one blocked more than 4 frames (`+0x948`) → retarget `0x3E` |
| `0x00BF88F0` | `Pl0010Constant` constructor (`0x00AC2180`, `0x00C02660`) | defaults before reading the DAT's "constant": `+0x14C` stick dead zone 300 (300² = 90000, the "pushed" threshold), `+0x150` 300, `+0x154` / `+0x158` 7, `+0x15C` 0.12, `+0x160` 0.5 (`kNeedHeightFreeFall`), `+0x164` 0.8, `+0x168` 0.1, `+0x16C` 15, `+0x170` 0.05, `+0x174` 10 |
| `0x00BF8BD0` | Zangeki cut execute (from `0x00C05F10`) | target alive: sound stop, right-stick camera 30° / 30°, camera pitch 0, cut handler (100), energy drain × 1, target camera, `0x00C5BBB0(2)`; else time scale and shake off, end → Fall (0xB, 100), `+0x32C` = 1. Ported: `player/controller/blade_exits.rs` `zangeki_cut_execute` (translated) |

### Event-QTE types: set-ups (`0x00BE2090`) and executes (`0x00C05F10`) by the context's event type `+0x330`

| Type | Set-up | Execute |
|---|---|---|
| 1 | `0x00BB35C0` | `0x00BB56A0` |
| 3 | `0x00BCED60` | `0x00BF8BD0` |
| 4 | `0x00BCEF40` | `0x00BF8E60` |
| 5 | `0x00BB3640` | `0x00BF90C0` |
| 6 | `0x00BB37C0` | `0x00BF9460` |
| 7 | `0x00BB38D0` | `0x00BF9730` |
| 8 | `0x00BCF000` | `0x00BF9C40` |
| 9 | `0x00BB39D0` | `0x00BFA4F0` |
| 0xA | `0x00BB3A90` (event_qte_setups.rs) | `0x00BFA7C0` |
| 0xB | `0x00BB3B50` | `0x00BFAAC0` |
| 0xC | `0x00BB3CA0` | `0x00BFAE40` |
| 0xD | `0x00BB3E30` | `0x00BFB220` |
| 0xE | `0x00BB3F80` | `0x00BFB5A0` |
| 0xF | `0x00BCF2B0` | `0x00BFB920` |
| 0x10 | `0x00BB40F0` | `0x00BFBD60` |
| 0x11 | `0x00BB4240` | `0x00BFC0C0` |
| 0x12 | `0x00BB43B0` (event_qte_setups.rs) | `0x00BFC480` |
| 0x13 | `0x00BB4470` | `0x00BFC7B0` |
| 0x14 | `0x00BB4560` (event_qte_setups.rs) | `0x00BFCA80` |
| 0x15 | `0x00BB4630` (event_qte_setups.rs) | `0x00BFCE20` |
| 0x16 | `0x00BB5300` | `0x00BFF080` |
| 0x17 | `0x00BB4700` | `0x00BFD0E0` |
| 0x18 | `0x00BB4850` | `0x00BFD4B0` |
| 0x19 | `0x00BB49C0` (event_qte_setups.rs) | `0x00BFD870` |
| 0x1A | `0x00BB4BA0` (event_qte_setups.rs) | `0x00BFDF60` |
| 0x1B / 0x1C | `0x00BB4C70` | `0x00BFE2D0` |
| 0x1D | `0x00BB4D80` | `0x00BF0C10` |
| 0x1E | `0x00BB4F80` | `0x00BFE5E0` |
| 0x1F | `0x00BB50E0` | `0x00BFE970` |
| 0x20 | `0x00BB5240` (event_qte_setups.rs) | `0x00BFED00` |
| 0x21 | `0x00BB53D0` | `0x00BFF3B0` |
| 0x22 | `0x00BB5510` | (default) |
| 0x23 | `0x00BB3700` (event_qte_setups.rs) | (default) |
| 0x24 | `0x00BB4A90` | `0x00BFDBD0` |
| other | `0x00BB55E0` (event_qte_setups.rs) | `0x00BFF6B0` |

Which types R-00 uses is set by the enemies (RAY's part events use the part kinds `0x20200` / `0x2020A`); not traced here.

### `0x00BF8E60`–`0x00BFB5A0`: event-QTE executes (types 4..0xE)

Every execute: target held in `+0x30` (alive unless its `+0x87C`), `_DAT_01BEA9A0` = 1, `0x00BBC310`; while the target holds: sound stopped, the right-stick camera `0x00BCF3E0` (axes / limits per type, 30° / 30° mostly), pitch `0x00B8BB40`, Raiden `+0x378` = 0, energy drain `0x00BF24F0(1)`, the target camera unless context `+0x2F4`, a HUD prompt `0x00C5BBB0(flags)`; when it ends: `+0x500` = 0, camera / time scale reset, hit stop off, proxy on (layer 6), Fall (0xB, 100), context `+0x32C` = 1, `0x00B7AA80`.

| Address | Type | Specifics |
|---|---|---|
| `0x00BF8E60` | 4 | stick camera 30° / 30°, energy drain, target camera |
| `0x00BF90C0` | 5 | the target's bone `+0x3C` frame drives its position / angles (`vtable +0x7C`); a cut flag `0x00E3A1A0(0, 0x1000, 1)`; ends when no cut flag (context `+0x2F4..+0x304`, `+0x5D8`) is set; prompt 0x10; blade effects length 5 |
| `0x00BF9460` | 6 | sound off; follow camera `0x00BB5830`, `+0xCC` += 1, `vtable +0x220(2)`, the cut handler `0x00BE6620(100)`, target list `0x00BD5F40(35, −40)`; prompt 0x2000; ends facing `+0x1B4` |
| `0x00BF9730` | 7 | as 6 without the follow camera; a cut (`0x00BE6620`) makes the target `0x00A8CB60(4)`; on the end: shake / time scale off, proxy on; with `+0x1180` Raiden is placed at (0.4339, 0, −4.524) in the pair frame `+0x1140` unless the cast "`Pl0000::em0080Qte2SafeCheck`" hits (then −1.5 m); context `+0x360` reset |
| `0x00BF9C40` | 8 | proxy teleported each frame; the lock target (its `+0x330` set with `+0xCC` clear, `+0x4B0` not `0x20110`, projected in front and inside the screen) is moved (its `vt+0x70`) 1 % of the way to an anchor 1.5 m above and (1.5 − 0.005 × `+0xCC`) m in front of `Et000d`; `+0xCC` += 1; `vtable +0x220(10)`; no Zandatsu (`0x00BE6620(.., 100)`) → pitch 30°, target camera, energy drain (`0x00BF24F0(1)`), prompt 0x2000, blade length 5, the target's position kept `+0x1F0`; Zandatsu → Raiden placed at bone 5's x / z at his own height, facing `+0x1C0`, radius 1.9, proxy teleported, layer 6 faded, `vtable +0x314`; the end (target's `+0x87C`) puts Raiden at `+0x1F0` facing `+0x1C0`, the proxy 0.1 m above, `0x00B7AA80`, proxy layer 0x20, Fall (`0x00D82510(0xB, 100)`), `0x00A8CA50(0xE, 1, 0)` (EST 0xE stop); ported `controller/zangeki_jump.rs` (the drift's anchor / step / screen test with the target's gates, projection and move left to the caller; the Zandatsu placement without its proxy; the `+0xCC` reset not found), `0x00DA0D70`; `+0x200` = 1, `DAT_01BEA060 &= ~8` |
| `0x00BFA4F0` | 9 | as 4 with sound off and `0x00DA0D70` at the end; ported (`zangeki_vault.rs`): each frame `0x00BBC310`, the placement `0x00BCF3E0(1, 1, 30, 30)` on `Et000d`'s bone 0, aim pitch 0 (`0x00B8BB40(0)`), drain `0x00BF24F0`, `0x00BBB050` while `+0x2F4` = 0, prompt 2; on `+0x87C`: context `+0x500` = 0, rotation (0, y, 0), `0x00B7AA80`, `0x008E6D00`, layer 6, gravity on, `0xB` at 100, context `+0x32C` = 1, `0x00DA0D70` |
| `0x00BFA7C0` | 0xA | as 4 with the cut handler; time scale / shake off at the end |
| `0x00BFAAC0`, `0x00BFAE40`, `0x00BFB220`, `0x00BFB5A0` | 0xB, 0xC, 0xD, 0xE | first phase `+0x40`: wait for the motion's end, then slow `0x00BBC0E0(0.3, 180, 1, 0.1)`, `0x00BBC2A0`, child state `0x36` (Hold; `0x3D` Idle for 0xC), context `+0x5D4` = 0; then as 0xA (0xC with the follow camera, list (35, −40) and blade length 4 for target kind `0x20170`); the end faces Raiden forward and clears the hit stop (`0x00B85350(0, 1, 1, 0, 0, 0.1)`) |

### `0x00BFB920`–`0x00BFE5E0`: event-QTE executes (types 0xF..0x1E)

Same frame as above; the per-type differences:

| Address | Type | Specifics |
|---|---|---|
| `0x00BFB920` | 0xF | a cut (`0x00BE6620`) sets context `+0x2F4` and places Raiden 1.5 m up along his up vector facing his yaw; at the end Raiden is put 0.5 m in front of the target facing it, hit stop cleared, time scale / shake off, the Blade Mode camera's `+0x8D0` = 0, `+0x10F4` = 1 |
| `0x00BFBD60` | 0x10 | waits for the motion's end, slow (0.3, 180), child 0x36; target camera `0x00BD7600`, prompt 2; `0x00DA0D70` at the end |
| `0x00BFC0C0` | 0x11 | first phase: button `0xB` starts the slow and child 0x36 (`0x00E25500(0)`); until the motion ends the target follows Raiden (`vtable +0x7C`); then the follow camera, cut handler, list (35, −40), prompt 2 |
| `0x00BFC480` | 0x12 | the HUD button set `+0x3DF4` / `+0x3DF8` from context `+0xF4` / `+0xF8` (or `+0xFC` / `+0x100` while object `0x20020` holds button `0xB`); runs while the target's motion is before frame 28, its action is not 5 and that button is not held: `0x00546E40`, follow camera, cut handler, list (35, −40), `0x00B8BBB0(0)`, prompt 0x10; the end faces Raiden backwards (yaw + π) |
| `0x00BFC7B0` | 0x13 | follow camera, cut handler, list (35, −40), `+0x378` = −10°, prompts 2 and 0x10 |
| `0x00BFCA80` | 0x14 | with context `+0x334`: `+0x500` = 1 and, once (`+0x1E0`), `+0x341C` = 1 with a hit stop (10, 0.05, 0.05, 0.3); ends when the target is idle (`0x00B83E50`) or gone: the HUD buttons from `+0xFC` / `+0x100` (else `+0xF4` / `+0xF8`), slow / shake off; prompt 0x10 |
| `0x00BFCE20` | 0x15 | plain; ends facing `+0x1B4` with slow / shake off |
| `0x00BFD0E0`, `0x00BFD4B0` | 0x17, 0x18 | the first phase keeps the target on Raiden until the motion ends, then slow (0.3, 180), child 0x36, `0x00E25500(0)`; target camera, prompt 2; the end clears the hit stop and `0x00DA0D70` |
| `0x00BFD870`, `0x00BFDF60` | 0x19, 0x1A | proxy teleported each frame; prompt (default flags); 0x1A: blade length 5; at the end the target is placed on Raiden (0x1A: and its proxy teleported), slow / shake off, the Blade Mode camera's `+0x8D0` = 0, `0x00DA0D70` |
| `0x00BFE2D0` | 0x1B / 0x1C | plain with blade length 5; the end sets the Blade Mode camera value 1 |
| `0x00BFE5E0` | 0x1E | ends when the target is gone / `+0x87C` / `0x005AD6C0` (HUD buttons `+0xFC` / `+0x100`, slow / shake off) or `0x005AD690` (buttons `+0xF4` / `+0xF8`); else follow camera, cut handler, list (35, −40), prompt 0x10; the end `0x00B92CC0` |

### `0x00BFE970`–`0x00C02660`: last event-QTE executes, ZangekiIntercept execute, Raiden's init

| Address | What | Notes |
|---|---|---|
| `0x00BFE970` | event type 0x1F execute | as type 0x1E |
| `0x00BFED00` | type 0x20 | ends when the target goes, or `DAT_01DC08B8` with a `+0xE38` press (HUD buttons from context `+0xF4` / `+0xF8`, else `+0xFC` / `+0x100`); follow camera, cut handler, list (35, −40), prompt 0x10; slow / shake off and `0x00B92CC0` at the end |
| `0x00BFF080` | type 0x16 | plain; the end places Raiden at (72.5, 117, −39) facing −90° and teleports the proxy |
| `0x00BFF3B0` | type 0x21 | bones −1 and 0 flagged 0x1000; plain; the end sets the Blade Mode camera value 1 |
| `0x00BFF6B0` | default type | plain |
| `0x00BFF980` | ZangekiIntercept execute | no energy → leave (`0x00B92BE0(100, 1)`); a right-stick push past 100 → manual (`+0x34`); auto-aim (not manual): pitch toward the held target (its position kept in context `+0x580`), else the list `0x00C58E90` (reach × 1.2 × 30, 45°), else the kept point; with nothing, pitch −10° and (with `DAT_01D61924` = 0) the 300-frame timer `+0x30` ends the intercept (context `+0x2FC` = 0); the Blade Mode camera's value 3.96 with object `0x2070A`, else distance to the target × 0.33; prompt 0x10, target camera, list (35, −60), the time handler `0x00BBC310`, energy drain |
| `0x00C02660` | `Pl0000` slot 16: Raiden's init | costume `0x11060` loads `DAT_016A2C68` (`0x00E2C500`) and hides its "`DAT_016A2C5C`" meshes; flags (`+0x4C0 \|= 0x10`, `+0x364 \|= 0x100000`), `+0x460` = 0.1, collision shape settings; motion set-up (`0x00AA3EB0`, `0x00AA9080(0x10, 3)`, `0x00AC2010`); three cloth / physics bodies (`0x00D7DEA0` types 0x10 / 3 / 1 with 1.1 / 0.7, 1.9 / 0.9, 1.3 / 0.3); lists (`0x00410540` 0x40 / 0x20 / 0x40, `0x00B88C50`, `0x00B88D30`, `0x008609B0`); pad index `+0x2564` = `+0x4A0`; registers globally (`0x00B84B90`); the proxy `0x008EC660(height 1.8, radius 0.35, 15, 20, 0xC8, 6)` into `+0x764`, layers 4, gravity fields, its gravity × 0.75; first unit 4 (`0x460` with `DAT_01BEA090 & 0x10`, `0x46D` with `0x00416D50(0x1B)`); bones `0xF00` / `0x710` flagged; sound bits, action 0, the model set-up `0x00BBD320`, button masks `0x00B79E20`, `vtable +0x314`, `0x00A8EDF0(500)`; resets many fields (`+0x37E4` = 300, `+0x2318` = 500, `+0xE00` / `+0xE04` = 1, `+0x894` = −0.01, `+0x8A8` = 0.01, `+0x3190` = 180, `+0xF44` = 500, …); a block of battle-parameter values (`0x00B7EDD0(id)`, ids 0xD6..0xF9 into `+0x3374..+0x340C`; defaults 90, 20, 0.25, 1, 3, 0.16, 0.24, 0.25, 100, 360, 2, 0.01, 45, …, 0.6, 0.4°, 0.4°, 12, 0.05, 1°, 0.02, 0.5) and more (ids 0x18C..0x19D: `+0x1E40` max-life step, `+0x3410` / `+0x3414` multipliers, `+0x3198` / `+0x319C`, `+0x279C` = s × 60, `+0x27A0`, `+0x26C4..+0x26D0`, `+0x3BB4`; 0x192 / 0x193 squared → `+0x27B8` / `+0x27BC`; 0xCF / 0xF7 / 0xFB..0x104 table values → `+0x3E04..+0x40B4`); life / energy `0x00BE8060`; look-at controllers (bone 7 limits ±90° / ±180°, 60°; bone 5 ±20° / ±60°); the state machine factory and context (0x5E0) into `+0x7D4` / `+0x7D0`; motion layers (`+0x3CE0` = 0xB..0xD, `+0x3DE0` = 7..9); the free-run analyzer (0x1C10) into `+0x4268`; `Pl0010Constant` (0x178) into `+0x40D4` (turn params from `+0x16C` / `+0x168` / `+0x154`); `+0x1424` / `+0x1420` sheath bones; the slot listeners `SlashStartSlotPl0010` (events 0x11, 0xE) and `GetMoneySlotPl0010` (0xE); `vtable +0x3E0(200)`; the ground-check shape (radius 0.3); `+0x53E0` / `+0x53E4` = 0.9 / 0.8 (ninja-run / wall-run speed rates); "headHitCheck" and "qteCheck" (5 m) shapes; "vrWallCheck" object `0x44000` |

### `0x00C05D50`–`0x00C096E0`: QTE areas, the main update, action inputs

| Address | What | Notes |
|---|---|---|
| `0x00C05D50` | QTE-area scan (`0x00C064C0`, `0x00C063C0`) | `0x00C15320`; with life, not in action `0x77`, not locked, not `DAT_01BEA090 & 0x10`: the `cQteArea`s within 2 m (`0x00C66140`): one accepted by `0x00BF75D0` starts (`DAT_018B56B4` = 1, `0x005F5330`), else any in reach sets `+0xF4C` (rising edge `+0xF54`); the nearest's prompt `0x00BC8C50` unless it is kind 2 during action `0x76`; `+0xF50` = 1 |
| `0x00C063C0` | `Pl0000` slot 65 | `0x00A93130`, the attached body's `vtable +0x104`, face meshes (names containing `DAT_0163EF94` = "face" or "eye_blow": bit 0 of `+0x38` cleared) hidden, QTE areas |
| `0x00C064C0` | `Pl0000` slot 19: main update | `vtable +0x3C0`, `0x00A8B7F0`; under `DAT_01BEA090` bit 31 the "cut-L-arm" mesh shown / hidden with `DAT_01BEA090 & 0x10` (and `vtable +0x3E0(0x1BD)`); ChanceSlow timers; `+0x405C` cleared on the ground; proxy contacts: a wall behind (> 135°, not a character) sets `+0x2694` and its yaw `+0x2698` (used by the knock-down get-ups), character contacts `+0x269C` / `+0x26A0` (within 45°), contact material bits 0x30000000 → `+0x3B64`; debug buttons set hit stops (2 frames at 0.01 / 0.05 / 0.1); QTE areas; `vtable +0x354` → HUD prompt 0x4000; `vtable +0x134`; previous position `+0x900`, dt; timers `+0x2C5C`, `+0xBB4` (sets `DAT_01DC1300` / `DAT_01DC12FC`), `+0xBB8` prompt `+0xBBC`; bones `0x00B87F20`; resets `0x00B93700`; `vtable +0x3C4` / `+0x3C8`; with `+0x3B64` / `+0x3B68` a proxy sweep from the last position (blocked → teleport and a 0.2 m drop snap); parry targets `0x00BE9E40`; slow update `0x00BC27A0`; extra velocity `+0x1020` added and decayed (`0x00FDC1F0`), knock-back push `+0x10B0` in the windows 11..13, 7..9 and 0..5 of `+0x10C0`; pick-ups, fades, the deflect machine `0x00B7D1B0`, timed effect `0x00B88B90`; previous velocity `+0x1030`; `vtable +0x31C`; QTE push-apart `0x00BEE8D0`, bone pins `0x00B87FF0`; `+0x2328` = life; `0x00B798A0`; debug overlay "m_ChanceSlowTime" / "m_EmChanceSlowRate" / "m_PlChanceSlowRate" / "m_interEmChanceSlowRate" / "m_interPlChanceSlowRate" = `+0x341C..+0x342C` |
| `0x00C07980` | idle-type input helper (`0x00B2B5F0`) | button 0 (or the flag): the chooser, free run; pushed: run past 900 (not `DAT_01BEA090` bit 24 / 0x10), else walk |
| `0x00C07A90` | input `0x47` (free run) | `+0x2660` = 1; not with "breakdown_1" / "breakdown_2"; a QTE area (`0x00C4FD00`) → leave free run, `0x00B7A710`, action 6; Zandatsu grab `0x00B90920`; jump input (not `+0x4170`) → leave free run, `+0x4198` = 0.25, action 5 from 4; a strong press with `+0x40CC` → `0x7A` (not mode 5); a light press (no `+0x41E0`, `+0x5088`, `+0x2688`) → `0x5B` (`0xB1` in mode 5), leave free run; `0x00B7E410` with skill 0x2000 → `0x5E`; `+0x508C` → `0x5D`; run button released: the chooser leaves free run; run held and not `0x00D82980(8)` → free run again; outside unit `0xAB` Blade Mode; in `0xAB` with button 0x17, `+0xE50` held, energy (not one cell, not `0x00BDA140`), `0x00416DB0`, not `0x00416D50(0)` → `0x00B7DF20(0x52A, DAT_01643514)` and the Zangeki jump `0x00B89C20(0, 0, 9, model, 0, 30, 30)` (event 9, ported: `zangeki_vault.rs`); the avoided enemy (context `+0x90`) with object id `0x20140` accepting 0x24, at the motion's flag 0x20 (`Flag1` bit 0, absent from `6062`: unreachable in R-00) → Chance slow (`+0x33D0`, 0.01); not in a parkour state or `+0x5080` → leave free run, `vtable +0x388(0)` |
| `0x00C07EE0` | input `0x33` | `+0x654` = 6; the chooser / jump input / free run / walk-run each end the QTE (`0x00B96B30`) |
| `0x00C08080` | input `0x4A` | with `+0x10D4` running: a strong press → `0x5A`; stick ≥ 60° away from the target with another target (`0x00B85AE0(1)`) → the chooser or jump; a strong press → `0x51` then `0x71` (`+0x256C`, `+0x2628`, `+0x2630` = 0, `+0x263C` = −1, `+0x345C` = 0 between); a light press → `0x4E` (the target accepting message 2 is told); else the jump input |
| `0x00C082C0` | input `0x4D` | parry, chooser, jump, free run, walk / run |
| `0x00C08430` | inputs `0xB7`..`0xBC` (parry stance / parried) | in phase 1 before frame 8 with the pair buffer `+0xE70` and skill 0x800 → `0x63` (a counter skill); Blade Mode (screen effect off unless `+0x27D0` bit 0); the chooser; else jump, free run, walk / run (resetting the screen effect) |
| `0x00C08750` | inputs `0xC1`..`0xC3` | `+0x27E8` → attack reset `0x00B94FC0`; Blade Mode; phase 1 parry; jump; chooser; walk / run (not `0x00416D50(7 / 0x1B)` for run) |
| `0x00C09270` | input `0x53` (hold attack) | parry → `vtable +0x39C`; Blade Mode; before sub 4: without button 0x16 and the light button released → jump / chooser / free run / walk-run; with 0x16 released light → phase 4 (8 with button 0xB); then jump, chooser, free run, walk / run |
| `0x00C096E0` | input `0x5E` (aerial `0x5E`) | `vtable +0x1D4(1)`; parry; phase 3: a forced event → velocities 0, action `0xB`; `+0x27D0` bit 0 → phase 6; step done → next; Blade Mode from the air; phase 5: chooser, jump, walk / run; phase 7: `0x00B86B00(1,1,1,1)` |

`0x00C064C0` is **partial** in Rust (`player/raiden_main_update.rs`): ported are the cut-arm toggle, the early timers (`+0x41A8`, `+0x405C`, `+0x4194`, `+0x4198`), contact classification (floor below pos.y + 0.5 or ny² ≥ 0.25; wall yaw `+0x2698`, `+0x2694` past 5.5516524 rad², `+0x269C` / `+0x26A0` under 0.6168503 rad² on objects with byte `+0x4C0` bit 5; material `0x30000000` → `+0x3B64`), the late timers (`+0x2C5C`, `+0xBB4`, `+0xBB8`), the decaying extra velocity `+0x1020` and the knockback `+0x10B0` in timer windows [11,13), [7,9), (0,5). Missing: the engine calls (`0x00A8B7F0`, `0x00B87F20`, `0x00B93700`, `0x00BE9E40`, `0x00BC27A0`, `0x00B954D0`, `0x00BE9130`, `0x00B7D1B0`, `0x00B88B90`, `0x00BEE8D0`, `0x00B87FF0`, `0x00B798A0`, `0x00C60300`, …), the push-out sweep (`0x008EAF70` / `0x008E4580`, −0.2), the operand of the contact yaw delta (not shown in the decompile; an input), the decay factor (`0x00FDC1F0`; an input), the debug hit-stop flag arguments (`0x00B7AB80`) and the debug overlay prints.

### `0x00C09930`–`0x00C0D120`: action inputs (attacks, sub-weapon / custom-weapon actions)

The common tail ("the usual cancels") is: the attack chooser `0x00C070A0`, the jump input `0x00B94500`, button 0 → chooser / free run (`vtable +0x3EC` → `0x00B8A510`), stick pushed → run (`3`, past 900 unless `DAT_01BEA090` bit 24 / 0x10) or walk (`2`).

| Address | What | Notes |
|---|---|---|
| `0x00C09930` | input `0x61` (directional attack) | parry; Blade Mode; phase 1 with button 1 and a light press → phase 2 (the follow-up); button `0x19` with a light press → `0x6C`, and after more than 15 frames of light hold (`+0xE84`) `0x53`; else the usual cancels |
| `0x00C09BC0` | input `0x62` | parry, Blade Mode (both checks); the chooser (with flags); jump; usual cancels; with no stick: no target (`0x00B7B200`) → `vtable +0x388(0)`; a target within 3 m → face it, `0x6F`, then the "Xcombo" cast (layer 6, from 0.3 m up): blocked by something else than the target → `0x66` |
| `0x00C09F10` | chooser with flags (from `0x00C10120`) | success → `+0x2680` = 1 |
| `0x00C0A140` | input `0x68` | `+0xF50` = 0; phases ≤ 5: parry; before phase 2 Blade Mode from the air and the chooser; from phase 2 Blade Mode, `0x00708E60`, chooser; usual cancels |
| `0x00C0A340` | inputs `0x69`..`0x6C` (skill attacks) | phases ≤ 5; parry; without button `0x2B` as `0x68`; with it: `vtable +0x1D4(1)`, Blade Mode, button 1 → `0x00B86B00(1,0,1,1)`; usual cancels |
| `0x00C0A740` | input `0x6D` | parry, Blade Mode; button 1 with a strong press → `0x74` (yaw kept `+0x25FC`, buffers cleared); chooser; jump (button 0 or 0x11); usual cancels |
| `0x00C0A9A0` | input `0x6E` | parry; forced event → `vtable +0x388(0)`; before phase 4 Blade Mode and chooser; usual cancels |
| `0x00C0B9F0` | input `0x7A` (free-run strong) | after phase 0: parry; forced event; with `+0x27D0` bit 0, `Flag0` bit 11 and an attack press → `0x79`; Blade Mode wanted (`0x00B89F30`): outside flag 11 → Blade Mode, inside it (not `0x00BC32B0`, i.e. more than one cell holding energy or cell 0 empty / full; not `0x00BDA140`; not `0x00416D50(0)`) (energy, not `0x00BDA140`, not `0x00416D50(0)`) → `0x00B7DF20(0x2AA, motion name)` and the Zangeki jump `0x00B89C20(0x79, 0, 8, model, 0, 30, 30)`; usual cancels |
| `0x00B7DF20` | the free-run strong's Zangeki jump start (`Et000d`) | `+0x10A8` = the unit (`0x2AA`); `Et000d` (`0x4000D`) found / made; unless Raiden's motion is `7500` (`DAT_0164351C`) the slow reset (timer 5, rates 1, 斬 off, `+0x3458` = 0); `Et000d` takes Raiden's position and yaw (`vtable +0x7C`) and `0x005CBB20(motion name)`. Then `0x00B89C20(0x79, 0, 8, ..)` → action 0x46 → `ZangekiEventQte` event 8 (enter `0x00BCDBC0` case 8: slow ease 0.3, `0x00A92F90(0, 1)`, unit `0x2AB` from frame 6 with flag 0x10, the Blade Mode camera `0x005CA330(0.65)`; set-up `0x00BCF000`; execute `0x00BF9C40`). Ported: `Controller::start_zangeki_jump` (`docs/player.md`, free-run strong) |
| `0x005CBB20` | `Et000d`: action by Raiden's motion name | copies 4 chars of the name to `+0x898`; `7500` → action 4, others (`DAT_01643514`, `DAT_0163E1D8`, `DAT_0163E1D0`, `DAT_0163CFB0`, ..) → 9, 5, 6, .. |
| `0x005CC060` | `Et000d` action 9 (`et000d::Et000d::action9_tick`) | step 0: its motion `+0x898` (`6062`) at rate 1, 0 into `+0x894`, no proxy; step 1: while Raiden is not in kind 8 or holds Blade Mode the motion runs and stays until it ends (no energy test, no `0x00A96030`); else 15 (`0x005CBEF0`) and step 2 (`0x005CBF20`), step 3 action 0x37. `Et000d`'s action switch is `0x005CF880` (4 `0x005CCB80`, 5 `0x005CD890`, 6 `0x005CD9A0`, 7 `0x005CC5A0`, 9 `0x005CC060`, 10 `0x005CCEB0`; 0xB / 0x37: a wait of 30 (actions 2 / 7), 60 (0x37) or 15 frames, `+0x87C` = 1, then `0x009FDDE0`); `0x005CBB20` names: `7500` 4, `6062` 9, then 5, 6, 0x10, 0x12 by other names |
| `0x005CCB80` | `Et000d` action 4 (`et000d::Et000d::action4_tick`) | step 0: plays its motion named `+0x898`, flag 8 into `+0x894`, a proxy (`0x008EC660(1.2, 0.5, 20, 20, 0x78, 6)`, its `+0xF4` halved, layer 0x40); step 1: its frame rate follows the world (`0x00A96030`); while Raiden is not in kind 8 or holds Blade Mode (`+0xCF8 & +0xE50`), unless `DAT_01BEA090` bit 15: its motion runs, and while the energy (`0x00BDA020`) is at least 10 and the motion has not ended it stays (`0x005CC6B0(-1)`); otherwise step 2 (`0x005CBF20`: count −1 a frame, below 0 step 3, the motion keeps running; `0x005CC6B0(-1)`: the motion's end also sets 15 and step 2): `0x005CBEF0` = 15 frames, then step 3 action 0x37 (`+0x87C` = 1, the end of event 8). `0x00BC32B0`: refuses with at most one cell holding energy and cell 0 partly filled; `0x00BDA140`: energy ≤ `PTR_0163B564` (0.0); `0x00416D50(n)`: `DAT_01BEA090` bit (31 − n) |
| `0x00C0BE20`, `0x00C0C050` | inputs `0x7D` / `0x7E` (custom-weapon stance) | `+0x26D8` / `+0xB94` = 1; forced event; parry; Blade Mode; chooser; held `+0xE3C` (not `0x00416D50(8)`): `0x7D` pushed → `0x7E` / `0x7E` released below 250 → `0x7D`; usual cancels; phase 1 with `+0xE40` → `0x7F`; released → `0x81` |
| `0x00C0C8F0` | input `0x87` | forced event, parry, Blade Mode, button 0 → chooser / free run, walk / run |
| `0x00C0CA50` | input `0x8E` | forced event; parry; Blade Mode; chooser; jump (button 0x11 / 0x1C); usual cancels |
| `0x00C0CC20` | strong-hold inputs (from `0x00C10120`, `0x00C10320`) | strong hold time `+0xFDC`; chooser (flags) first; by `+0x263C`: 0 → button 1 and a strong press → `0x97` (`+0x2630` = 0) or a light press → `0x97` (`+0x2630` = 1); 1 / 3 → strong → `0x97` / `0x98` resp. or light → `0x97`; 2 → strong → `0x98`; 5 / 10 → strong (or its buffer) → `0x98` |
| `0x00C0CF10` | input `0x98` | forced event; parry; before phase 5 each strong press counts `+0x944`; phase 4 with `+0x263C` = 4 and the stick pushed → `0x00B7CF60(dt × 0.07, stick yaw)` (steering); Blade Mode; chooser; jump (1 / 0x11 / 0x1C); usual cancels |
| `0x00C0D120` | input `0x99` | as `0x98` without the steering |

### `0x00C0D2F0`–`0x00C0FBA0`: more action inputs

| Address | What | Notes |
|---|---|---|
| `0x00C0D2F0` | input `0x9B` | `vtable +0x1D4(1)`; parry; phase 3: more than 60 proxy air frames → jump (`+0x2C5C` = 20), step done → next phase; Blade Mode; chooser, `0x00B86B00(1,1,1,1)`, jump, walk / run |
| `0x00C0D4A0` | input `0x9C` | forced event; parry; after phase 0: strong hold `+0xFDC`; the target's `+0x980` in phase 1 with button 0x16, or in phase 3 → phase 4; `+0x27CC` with `+0x27F0` = 0x5F → `0x9D`; Blade Mode; chooser; jump; usual cancels; with a target `0x00B80720` |
| `0x00C0D6F0` | inputs `0xA0` / `0xA4` / `0xA5` | parry; Blade Mode (`0x00B80720` with a target); chooser; jump, free run, walk / run (then `0x00B80720`); a jump taken with `0x00B7D0C0` → `0x00B80720` |
| `0x00C0D8A0` | input `0x9E` | `vtable +0x1D4(1)`; step (from phase 4, or with `+0x948`: done → `0xC`); parry; strong hold; the target's `+0x984` / `+0x980` in phase 3 → phase 4 (`+0x2654 &= ~4`); in phase 1 with `+0x944` and `0x00B80700` → that phase; `+0x27CC` with 0x5F → `0x9D`; Blade Mode; chooser, `0x00B86B00`, jump (`+0x2654 \|= 0x40`), free run, walk / run |
| `0x00C0DB60` | input `0xA1` | `vtable +0x1D4(1)`; step; parry; before phase 4 with `+0x27C8` → phase 4; strong hold; Blade Mode; from phase 4 button 1 → `0x00B86B00`; jump (`+0x2654 \|= 0x40`), free run, walk / run |
| `0x00C0DD10` | input `0xA2` | `vtable +0x1D4(1)`; before phase 4 with `+0x27C4` → phase 4; phases 3 / 7 step done → sheath bone `0x701`, `0xA5`; parry; strong hold; Blade Mode; button 1 from phase 4 → `0x00B86B00`; jump / free run / walk / run; every exit sets the sheath bone `+0x1424` = `0x701` |
| `0x00C0DF40` | input `0xA8` | parry; strong hold; Blade Mode; chooser; usual cancels; button `0xB` with more than 15 frames of strong hold → `0xA9` |
| `0x00C0E140` | inputs `0xA9` / `0xAA` | parry; strong hold; released before phase 4 → phase 4 (6 with button `0xB`); Blade Mode; from phase 4 the chooser; usual cancels |
| `0x00C0E350` | inputs `0xAB` / `0xAC` | parry; strong hold; Blade Mode; jump; usual cancels |
| `0x00C0E4D0`, `0x00C0E650` | inputs `0xAF` / `0xB0` | parry; chooser; jump; usual cancels |
| `0x00C0E7D0` | input `0xB3` | as `0x9B` |
| `0x00C0E940` | input `0xB4` | as the aerial `0x5E` input (`0x00C096E0`) |
| `0x00C0F0D0` | input `0x16` | Blade Mode; parry; chooser; jump; without button 0x2000 pushed past 250 → `vtable +0x388(0)` |
| `0x00C0F330` | inputs `0xF` / `0x10` | `vtable +0x3F0`; with the Chance slow running Blade Mode; parry; jump; without button `0xB`: chooser, jump, free run, walk / run; with it a light buffer → `0x14` |
| `0x00C0F520` | inputs `0x11` / `0x12` | step, `vtable +0x3F0`; Blade Mode in the Chance slow; parry; jump; chooser; usual cancels |
| `0x00C0F6D0` | input `0x13` | as `0x11` without `+0x3F0` |
| `0x00C0F880` | input `0x14` | as `0x61` (phase 1 + button 1 + light → phase 2); usual cancels |
| `0x00C0FAA0` | input `0x17` | parry; jump; chooser; pushed → run / walk (`0x00416D50(7 / 0x1B)` limits run) |
| `0x00C0FBA0` | input `0xC6` | after phase 0: chooser, jump, else parry |

### `0x00C0FC40`–`0x00C1CB90`: last inputs, pick-up meshes, lock-on part helpers, target manager, lists, a segment–capsule test

| Address | What | Notes |
|---|---|---|
| `0x00C0FC40`, `0x00C0FCF0` | inputs `0xC7` (199) / `0xC8` (200) | after phase 0: chooser, jump; then (199 with button 0) parry |
| `0x00C10120` | inputs `0x63`..`0x65` | Blade Mode; parry; by the manager's mode `+0x68`: 0 → the strong-tree input `0x00C08CA0`, 1 / 3 / 4 → chooser with flags `0x00C09F10`, 2 → strong-hold inputs `0x00C0CC20`, 5 → `0x00C09F10` with `+0x1400` else as 0; nothing taken → jump, chooser, free run, walk / run |
| `0x00C10320` | input `0x97` | forced event; parry; Blade Mode; strong-hold inputs; jump (1 / 0x11 / 0x1C); usual cancels |
| `0x00C11AC0`, `0x00C11BE0`, `0x00C11FD0` | carried pick-up mesh states (`0x00B954D0`, …) | three mesh name sets `DAT_016A2D1C` / `2D18` / `2D14` of the object: stowed (hide 1C, show 18, hide 14), held (hide 1C, show 18 and 14), placed (show 1C, hide 18 and 14) with its effect `+0x880` reset (effect 5 when placed, `+0x930`) |
| `0x00C12530`, `0x00C157A0` | `TargetManager` destructors | |
| `0x00C12690` | camera-ish object reset (`0x00A52F10`) | `vtable +8`, three `0x00DA8390`, `0x00DB1DB0`, `+0x16F8` = −1, `+0x16F4` = −1 |
| `0x00C12740` | sub-block n of an object (+0x960 / +0xCC0 / +0x1020 / +0x1380) | |
| `0x00C13030` | read "soFlag", "soLinkId", "soModeNo", "soActionNo", "soParentPartsNo", "soDir" (+ one more) from a layout record | |
| `0x00C13980`, `0x00C139A0`, `0x00C139F0`, `0x00C13A30`, `0x00C13A70`, `0x00C13A90`, `0x00C13AB0`, `0x00C13AF0`, `0x00C13B10` | id-in-table tests (tables at `0x018A9784`..`0x018A9A68`) | used by `0x00A008C0`, `0x00A17C30`, `0x009F9A00`, `0x009F9370` |
| `0x00C14F90` | lock-on part reset | handle, part −1, flags 0 |
| `0x00C15090` | lock-on part on screen | its world point projected (`0x00D9FA80`) in front of the camera and inside the centre half of the screen |
| `0x00C152B0` | part flag bit 4 | |
| `0x00C15320` | `cQteArea` reset | radius 0.5, angle π, kind −1 |
| `0x00C15370` | lock-on part world point | owner's bone (or root) transform of the offset `+0x20`; without an owner the stored point |
| `0x00C15420` | lock-on part set | owner, bone, offset, radius, flags, kind (`+0x58`) |
| `0x00C15520`, `0x00C15530` | area kind < 0x1000 / in 0x1000..0x100B | |
| `0x00C15760`, `0x00C15770`, `0x00C157C0`, `0x00C157F0`, `0x00C15800` | `TargetManagerImplement` slots 0 / 1 / 16 / 18 / 19 | clear; free the global `DAT_01BEA108`; set the current target (`+4` = 1); get `+4`; handle check |
| `0x00C15850`, `0x00C158C0` | "may act" tests (enemy code) | none of `DAT_01BEA060` `0x400` / `0x40000000` / `0x8000000` / `0x20000000` and the object's `+0x44` / `+0x48` timer ≤ 0 |
| `0x00C15BB0` | record (kind 3, vector, two values) | |
| `0x00C16430` | first free slot of 32 (`+0x68`) | |
| `0x00C17700`, `0x00C17720` | game-mode tests on `DAT_01BE9F9C` | not 0 / 1; the second also with flags `0x1000` / bit 7 of `DAT_01BEA060`, `DAT_01BEA084 & 0x1000`, mode 9 with `DAT_01BEA124` in 3..7, `DAT_01BEA17C` = 0 |
| `0x00C19640` | count over the 32 entity lists | |
| `0x00C19C00`, `0x00C19CC0`, `0x00C1A300`, `0x00C1A4B0`, `0x00C1A530` | entity list n accessors (n < 32, 0x7170 each) | |
| `0x00C1AE60` | best record ≥ a level containing a point | 0x1C-byte records with 0x60 / 0x80-byte shapes (`0x00D900C0`) |
| `0x00C1BD80` | low nibble set | |
| `0x00C1C780` | lock-on part copy | |
| `0x00C1C880` | the enemy list `+0x11C` | |
| `0x00C1C890` | lock-on part equality | owner, kind, bone (kinds 2 / 4 ignore it), offsets |
| `0x00C1CB90` | segment vs. capsule (`0x00C44940`, `0x0085F9D0`) | moving point p→q against the segment a–b of radius r: returns hit and the parameter t |

### `0x00C1CEE0`–`0x00C1E240`: small shared helpers

| Address | What | Notes |
|---|---|---|
| `0x00C1CEE0` | set `+0xE8` | used by `0x008782B0`, `0x00AC2180`, `0x00C02660`, … |
| `0x00C1CFD0` | handle valid or unset | −1 → true, else `0x00A00CA0(handle, 0)` |
| `0x00C1D1C0` | clear a listener by id and mark the list dirty | walks the chain at `+0x5C` for the entry whose `+4` is the id, zeroes it, atomically sets `+0x58` = 1 |
| `0x00C1D6C0`, `0x00C1D6D0`, `0x00C1D710` | tests on `DAT_01BE9F94` | ≠ −1; in 3..6; in 1..7 |
| `0x00C1D9B0` | record copy (0x3C bytes, base part by `0x00A7C960`) | |
| `0x00C1DD20` | compact → full shape record | kind `+6`: 0 radius only, 1 / 4 radius and height, 2 a box half-size (three values) |
| `0x00C1E240` | layer mask allowed | empty mask, or `DAT_01BEA060 & 0x10`, or no overlap of the four mask words with `DAT_01D64178`..`0x01D64184` |
<!-- raiden-pass:end -->

<!-- ray-dc begin -->

## Blade Mode engine side, decompile-first (2026-10-07)

Read from the exe (Ghidra `K:` + `tools/re/gd.py`), not ported yet unless a row says so.
Offsets are on the object (`this`) unless named. Status `documented` in the TSV;
Havok internals `replaced` (the port uses Rapier).

### Blade effect helpers (`0x00B93330`)

| Address | Status | What it does |
|---|---|---|
| `0x005D75A0` | documented | blade effects stop (caller `0x00B93330`): stops core EST 0x10D, 0x10C, 0x107 (`0x00A8C9B0`; and 0x2B2 when `0x00D467A0` is set), clears `+0x870` |
| `0x005D7710` | documented | blade effect start (caller `0x00B93330`): vfuncs +0x6C / +0x88 with the args; once per latch `+0x870`: kind 0x1A → EST 0x10D, 0x1B → 0x10C, 0x1C → 0x107 (0x10D / 0x10C become 0x2B2 when `0x00D467A0`), played at the object via `0x004039A0` |

### Debris objects (`BehaviorDebrisBase` / `Object` / `Bullet` / `Explode` / `Slider`)

| Address | Status | What it does |
|---|---|---|
| `0x005D8170` | documented | `BehaviorDebrisBase::ExplosionSlot` +0x10: empty |
| `0x005D8180` | documented | `ExplosionSlot` +0x14: empty |
| `0x005D81C0` | documented | `DiscreateSlot` +0x10: empty |
| `0x005D81D0` | documented | `DiscreateSlot` +0x14: empty |
| `0x005D8280` | documented | debris vfunc +0x114 (all debris classes): base `0x00A8B6D0(arg)`, then vfunc +0x118 with `arg[1]` |
| `0x005D82F0` | documented | `BehaviorDebrisBase` +0x44 cleanup: job `+0x93C` cancelled (`0x00D8B4A0`); the explosion slot `+0x904` (signal 0x1E) and the discreate slot `+0x908` (signal 0x1F) disconnected and deleted; phantom released (`0x00900CA0`); rigid body `+0x7B4` removed and freed (`0x0091F210`); base cleanup `0x00A9D130` |
| `0x005D83B0` | translated | `BehaviorDebrisBase` +0x50 post-update: while `+0x888` (waiting on its motion) and the motion's frame reaches its last frame: body motion type 4 (`0x0091C6C0`, becomes dynamic), `+0x888` = 0, `+0x88C` = 1 (life clock starts); while body and in world (`+0x880`) the model follows the body (`0x0091EA00`) |
| `0x005D8490` | documented | debris +0xC8: body `+0x7B4` → `0x0091ACF0` (activate) |
| `0x005D84B0` | documented | debris +0x20 (hide): base `0x00A92550`, then vfunc +0xC8(0) |
| `0x005D84D0` | documented | debris +0x1C (show): base `0x00A92520`, then vfunc +0xC8(1) |
| `0x005D84F0` | translated | debris set life: `+0x88C` / `+0x894` set if 0, `+0x89C` = 1 (override), life `+0x924` = arg, `+0x928` = 0 (callers: debris spawners `0x0093E740`, `0x009408B0`..) |
| `0x005D8530` | documented | as `0x005D84F0` plus `+0x938` = 1 (the clock then runs at 1 per frame, not the world rate) |
| `0x005D85A0` | documented | body mass (`0x00916DE0`), 0 without a body |
| `0x005D85C0` | documented | set the model matrix (`0x009F8AE0`) and the body's transform (`0x0091C760`) |
| `0x005D8650` | documented | removal score term: 1 − min(1, 0.2 × `0x00A13390()`) |
| `0x005D8680` | documented | removal score term: 0 when `0x0093DBD0(+0x83C)` is set, else 1 |
| `0x005D8EC0` | documented | `BehaviorDebrisBullet` +0x44: copy of `0x005D82F0` |
| `0x005D8ED0` | documented | `BehaviorDebrisBullet` +0x50: copy of `0x005D83B0` |
| `0x005D8EE0` | documented | `BehaviorDebrisBullet` +0x1B8: fills N 12-byte entries with object id 0x4200B |
| `0x005D9170` | documented | shared work refcount +1 (`+8`, critical section `+0x138` when `+0x150`) |
| `0x005D9270` | documented | `ExplosionSlot` destructor (`Slot::vftable`) |
| `0x005D9290` | documented | `DiscreateSlot` callback: signal 0x1F whose sender's id equals the owner's model work (`+0x588` → `+0xB0`) → delete the debris (`0x009FDDE0`) |
| `0x005D92F0` | documented | `DiscreateSlot` destructor |
| `0x005D9340` | replaced | `DebrisPhantomListener` +4: empty (Havok listener) |
| `0x005D93C0` | replaced | `DebrisPhantomListener` destructor (`hkpPhantomOverlapListener`, Havok) |
| `0x005D93F0` | ported | spot-clear test (caller `0x005DF3A0`): `EffectAttr` call 0x400 lookup for the piece's object through `0x009EC6B0`; true unless the entry's `Flag` (entry `+8`) bit 30 is set, true when there is no entry (`AttrTable::flag_bit30`) |
| `0x005D9490` | ported | explode: `+0x8FC` = 1; the explosion at the body (or `+0x40`) position, layer 0x400 (`0x009EC4B0`); hide (vfunc +0x20); shadow off (`+0x364` bit 22), `*(+0x370)` = 1 |
| `0x005D97E0` | partial | debris +0x1BC copy from the cut source: base `0x00A964F0`; source id 0x20140 → scale 1.1, 0x20150 → 1.2, 0x20160 → 1.1, 0x20170 → 1.3, else 1 (vfunc +0x90); except ids 0x2022F / 0x30370 / 0x20112 / 0x20220, meshes named as `DAT_0163D9A8` get flag bit 0; copies the collision flags `+0x840` / `+0x844`; model matrix from the source |
| `0x005D9950` | documented | debris +0x48 add to world: when the body is pending (`+0x898`): free heap under 1 MiB → warn, `+0x944` = 1, life 0.4 s (world rate < 1) or 1 s (`0x005D8530`), body freed; else added to the world `DAT_01885D20` (`0x00912890`), `+0x880` = 1 |
| `0x005D9A30` | documented | debris +0x30 draw params to the model work `+0x588`: `+0x8E4` → work `+0x90` / `+0x94` (alpha), colours `+0x694`..`+0x6B0` → `+0xC4`..`+0xE0`, work refcount +1 |
| `0x005D9B40` | documented | mean of the mesh parts' world translations (bone matrix × part offset), the debris centre |
| `0x005D9D00` | documented | removal score term: 1 when the player (RTTI `0x01BE9DB8`) is more than 5 m from the debris centre |
| `0x005DBB10` | partial | `BehaviorDebrisBullet` +0x1BC: `0x005D97E0`, then body transform from the model |
| `0x005DBB40` | documented | `BehaviorDebrisBullet` +0x48: `0x005D9950`, then vfunc +0x300 |
| `0x005DBB60` | documented | `BehaviorDebrisBullet` +0x300 launch (once, `+0x970`): impulses −0.3·m·n (n mean cut normal), −4·m along the cut plane's x axis (`DAT_01D61860`), 2·m toward the point `DAT_01BEA380` (normalised; (0,1,0) when too close), a point impulse −0.2·m; unless id 0x3C001: life 5 s, age 1, vfunc +0xC8(0) |
| `0x005DBE60` | documented | `BehaviorDebrisBullet` +0x30: copy of `0x005D9A30` |
| `0x005DBEC0` | documented | `BehaviorDebrisBullet` +4: class info `DAT_01B35320` |
| `0x005DBEE0` | documented | `BehaviorDebrisBullet` destructor |
| `0x005DC230` | documented | `ExplosionSlot` callback: signal 0x1E from the owner's model work → explode (`0x005D9490`) |
| `0x005DC290` | replaced | `DebrisPhantomListener` overlap filter (Havok callback): counts an overlap only for a type-5 collidable on a layer other than 1 not owned by object 0x700000 |
| `0x005DC340` | translated | removal score `+0x954` (and `+0x524`): −1 when kept (`+0x950`, flagged, dead `+0x928`, life override, not in world), else the sum of `0x005D9D00` + `0x005D8650` + `0x005D8680`; re-scored every (rand + 1) × 5 frames (`+0x958`) |
| `0x005DE320` | documented | `BehaviorDebrisBullet` +0x4C: copy of `0x005DDA00` (life: `+0x920` → 6 s; ids `0x009F9400` → 3 s; `0x009F93B0` ids: 0x20030 / 0x20180 / 0x20190 → 180 s, 0x2022F → 10 s, else 3 s; `+0x89C` override; explode branch `+0x890`: explodes at `+0x900`, removed 7 s later; `_DEB0` meshes fade by 1/90 per frame while `+0x8E4`; `DAT_01B372F8` deletes all) |
| `0x005E1730` | translated | `BehaviorDebrisBullet` +0x40 startup: `0x005DF3A0`, clears `+0x364` bit 1, `+0x970` = 1 (launch pending), `0x009FD240`, every mesh colour (1,1,1,1) |
| `0x005E1820` | replaced | `hkpAllCdBodyPairCollector` destructor (Havok) |
| `0x005E2C20` | documented | `BehaviorDebrisBullet` +0x54: copy of `0x005E1870` (also: id 0xE00A7 never pushed; ids of `0x009F9460` / `0x009F94A0` / `0x009F9480` nudged −0.01·n and 0.02 along n turned 90° about z; collision layers 1 / 2 off unless `+0x840` / `+0x844`) |
| `0x005E2DD0` | documented | body collision flag 1 off (`0x0091ADF0(1)`), caller `0x009484D0` |
| `0x005E3F70` | documented | `Em0010DebrisActor::ExplosionSlot` +0x10: empty |
| `0x005E3F80` | documented | `Em0010DebrisActor::ExplosionSlot` +0x14: empty |

### Enemy debris (`Em0010DebrisActor`, `Em0010DebrisTest`, `BehaviorDebrisEm*`)

| Address | Status | What it does |
|---|---|---|
| `0x005E3FC0` | replaced | `Em0010DebrisActor` +0x114: as `0x005D8280` |
| `0x005E4070` | replaced | `Em0010DebrisActor` +0xC8: body activate (as `0x005D8490`) |
| `0x005E4090` | replaced | `Em0010DebrisActor` +0x20 hide: as `0x005D84B0` |
| `0x005E40B0` | replaced | `Em0010DebrisActor` +0x1C show: as `0x005D84D0` |
| `0x005E41A0` | replaced | `Em0010DebrisTest` +4: class info `DAT_01B35364` |
| `0x005E41B0` | partial | `Em0010DebrisTest` +0x40 startup: base `0x00AA94C0`; sets bit 31 of `+0xA78`, `+0xA70` = 0 |
| `0x005E41E0` | replaced | `Em0010DebrisTest` +0x44 cleanup (thunk of `0x00AA12D0`, the set-object cleanup): stops the loop SE `+0x89C` (3-frame fade), plays `<name>_se_setobj_stop` at the position when `+0x898`; releases `+0x7B8`, `+0x7B0`, the body `+0x7B4`, the effect `+0x888` (fade 1.0), `+0x884` (`0x0092B460`), `+0x9F4` (`0x00983FD0`), the lock-on entries `+0xA58` / `+0xA5C`, `0x009841C0`, the child object; base `0x00A9D130` |
| `0x005E45D0` | replaced | RTTI test: returns the object when it is the class `0x01BE9C58`, else 0 (caller `0x005E6080`) |
| `0x005E4600` | replaced | `Em0010DebrisActor::ExplosionSlot` destructor |
| `0x005E4650` | replaced | `Em0010DebrisActor::DebrisPhantomListener` +4: empty (Havok listener) |
| `0x005E46A0` | replaced | `Em0010DebrisActor::DebrisPhantomListener` destructor (Havok) |
| `0x005E46D0` | translated | mean cut-face normal of an enemy piece: averages the cut faces' normals (`+0x330` → `+0xC0`, 0x70-byte entries), normalised; (0,1,0) when degenerate (callers `0x005E6620`, `0x005E7680`) |
| `0x005E4AB0` | replaced | `Em0010DebrisActor` +0x44 cleanup: explosion slot `+0x8F4` (signal 0x1E) disconnected and deleted; phantom `+0x870`; body `+0x7B4` freed; buffer `+0x788` freed; base `0x00A9D130` |
| `0x005E4B60` | partial | `Em0010DebrisActor` +0x30 model work update: keeps the work `+0x588`'s motion name (5 chars), frame (current + rate / 60) and blend values across a motion reset (`0x00A8B6E0`, vfunc +0x118(0)); id 0x20010 copies colours `+0x694`..; colours `+0x6A0`..`+0x6B0` → work `+0xD0`..`+0xE0`; work kind 2 when it was 1, else 1; phantom released when `+0x870` |
| `0x005E4E40` | replaced | `Em0010DebrisTest` destructor |
| `0x005E4E90` | partial | `Em0010DebrisTest` +0x4C update: base `0x00A99040`; with `+0xA78` bit 26 its timer `+0xA70` counts down by the world rate and the object is deleted at 0 |
| `0x005E4EE0` | partial | `Em0010DebrisTest` +0x50: `0x00A93170`; once `+0xA84` (unless `+0xB28`): sets the process flag `+0x4F0`→`+0x54`; then `0x00AA15C0` |
| `0x005E56B0` | replaced | `Em0010DebrisActor::DebrisPhantomListener` overlap filter: as `0x005DC290` |
| `0x005E5760` | partial | `Em0010DebrisActor` +0x50 post-update. A piece riding its motion (`+0x8F8`): motion step only. Else, for the soldier's main piece (id 0x20010) once free (`+0x880` = 0, body): kind `+0x8E0` = −1 → picks a fall motion from the player's direction against the piece's axes (front / back by the sign along x, `DAT_01644B9C` with mirror flag 0x40 when sideways, or `DAT_01644BA4` / `DAT_01644BAC`; checks the body's parts' material ids 0x10..0x16), then frees the body, `+0x8C4` = 1; kind 1 → the stand-up motion `DAT_01644278` once the motion is past 0.5, adds the body to the world, else nudges ±0.01 along the cut normal; kind 2 → adds the body, impulse m × n (cut source kind 2: × rand(−1, 1), else 2·m·n + up) and an angular impulse m × n × that factor (10 otherwise, `0x0091AC60`). Kind 3 + a shared work used by more than one piece: `+0x8E4` = 1 once the motion is within 4.17 frames of its end and the mass < 0.5. Then as `0x005D83B0` (motion end → dynamic, model follows body) |
| `0x005E6080` | partial | `Em0010DebrisTest` +0x48: base `0x00AA14B0`; on break (flag `+0xA78` bit 27 → 26): child hidden, effect 10 stopped (4 s fade 240), `Play_HAKO_bhb00N_se_Break00` for ids 0x110EB000..4; with bit 29 a debris burst at the model (`0x00A82090`); id 0x110E0110 spawns object 0x110F0127 within 1000 and links it (`0x005E45D0`) |
| `0x005E6290` | partial | `Em0010DebrisTest` +0x34 break: effect 10 at the model; a 0x110 request (`0x00D73030`: kind 0x18A, 50 / 100 / 500, flags) spawns object 5 (`0x00602CB0`) at the model with 1.667 rate and a 0.1 / 4 / 0.25 burst (`0x00D77580`); then hides itself, `+0xA84` = 1 |
| `0x005E6520` | partial | enemy debris explode: `+0x8EC` = 1; Gekko core (0x20030) → `em0030_se_dmg_exp_s` and effect 3, id 0x40050 → effect 11, else 10 (`0x004039A0`); the class's explosion (`0x00E00B40` → `0x00A8C930`) at the body or `+0x40` position; hide, shadow off |
| `0x005E6620` | partial | `Em0010DebrisActor` +0x4C life: base `0x00A8B7F0`; explosive ids (0x40050, 0x20030, 0xD006F, 0xD0080 / 82 / 84 / 85): the clock `+0x884` (world rate × motion rate) explodes at `+0x8F0` (3 + rand(0..10) × 0.1 s) and removes 7 s later; others once loose (`+0x88C`): alpha 1 − (age − 2), at alpha ≤ 0.3 hidden (vfunc +0xC8(0)) and body made inactive (`0x00917560`), removed after 3 s; also removed when `+0x890` and the model flags say off-screen; meshes named `DAT_0164425C` fade by 1/90 a frame (`+0x8D0`); a piece riding a motion (`+0x8F8`) nudged −0.000625·n per frame for its first 60 frames |
| `0x005E69D0` | translated | `Em0010DebrisActor::ExplosionSlot` callback: signal 0x1E from the owner's model work → explode (`0x005E6520`) |
| `0x005E6A30` | partial | `Em0010DebrisActor` +0x40 startup: model / motion set-up (`0x00A91E90`, `0x00AA3EB0`, `0x00AA4980`), clears the state words, reads ride flags from the shared work (`+0x48` / `+0x4C`); the explosion slot on signal 0x1E; mesh colours (1,1,1,1); the soldier piece (0x20010) gets 8 hit-part ids (0xA0006, 0xB0007, 0xC0008, 0xD0009, 0x13000F..0x160012); without a world (`0x009F8D30`) only the `DAT_0164425C` mesh alpha from the work (`+0x90` / `+0x94`) and hides; else builds the body (`0x00923FF0`; zero mass → delete): motion type 6, flags 4 / 1 / 2 / 0x20 / 0x200000 off, 0x80 on, mass from the work `+0x30` or the class, transform from the work, damping 0x21 / 0x22 from work `+0x9C`; copies colours; a phantom with `Em0010DebrisActor::DebrisPhantomListener` when free; explosive ids: life 3 + rand(0..10) × 0.1 s |
| `0x005E7680` | partial | `Em0010DebrisActor` +0x54 activation (the enemy twin of `0x005E1870`): body contact queries (point / pair collectors); the soldier piece: no contact → kind 0..2 by \/n.y\/ of the mean cut normal (> 0.8 → 0, < 0.3 → 2, else 1; 2 when the work's kind is set), restarts its motion; contact → added to the world, kind 3, the motion restarted 5..15 frames later when the work is shared, nudge −0.075·n; ids of `0x009F9460` / `94A0` / `9480`: −0.01·n and 0.02 along n turned 90°; added to the world; the push −m·(n.x, 0.2 n.y, n.z) when it touches nothing |
| `0x00AB84C0` | replaced | `Em0010DebrisActor` destructor |

### Cutter `Pl001c` and the blade object

| Address | Status | What it does |
|---|---|---|
| `0x005EDC60` | documented | blade object: when the arg ≥ 3, `+0x980` = arg and the motion rate = arg / 3 (`0x00A8E720`); callers: Raiden's Zangeki states (`0x00BF1210`, `0x00BCFC90`, ..) |
| `0x005EE210` | documented | blade object: copy the cut matrix `+0x880` into the world matrix `+0x10`, play unit 1 (`0x00A8CAF0`); callers `0x00B92F30`, .. |
| `0x005EE240` | documented | as `0x005EE210` with unit 2 |
| `0x005EE270` | documented | as `0x005EE210` with unit 3 (also referenced from the Zangeki tables at `0x00BE3B2E`..) |
| `0x005EE2A0` | documented | as `0x005EE210` with unit 4 |
| `0x005EE2D0` | documented | as `0x005EE210` with unit 5 |
| `0x005EE300` | documented | as `0x005EE210` with unit 6 (Zangeki tables `0x00BE3B8B`..) |
| `0x005EE3D0` | documented | blade object: cut matrix `+0x880` = the given matrix turned 90° about Y (`0x00BBC390`, `0x00877520`, `0x008B8720`) |
| `0x005EFA10` | documented | `Pl001c` +0x1A4 hit callback: the player (RTTI `0x01BE9DB8`) notified (`0x00B8C3C0`); a hit with flag 0x100 on an object with hit parts: when it has a datsu target (`0x00C5F540`) signal 0x14; the first hit (`+0x8D0`) with flag 0x100 signals 0x13 |

### Object base (`BehaviorAppBase`, `Behavior`, model / motion work)

| Address | Status | What it does |
|---|---|---|
| `0x005D8210` | translated (`obj_base_a8.rs`) | object delete request (thunk of `0x009FDDE0`, ~12 callers): with a process `+0x4F0` → `0x00A805F0`; else once (bit 2 of `+0x4C8`) vfunc +0x20 (hide) and +0x0C (end) |
| `0x005F1330` | documented | vfunc +0x320 with 1/60 (caller `0x00C104B0`) |
| `0x005F4370` | documented | the object's linked child's behaviour, or 0 (`0x00A81330` → `0x00A7C8A0`) |
| `0x005F4730` | documented | enemy state `+0x618` is 0x11 or 0x12 |
| `0x005F4750` | documented | enemy state `+0x618` is 0xE |
| `0x005F5330` | documented | copy of a 0x60-byte object handle record (two handle refs via `0x00A7C960`, then fields +8..+0x5C) |
| `0x005F5510` | documented | load `<a>_<b>.mot` (`0x00DE4550`) only when the language table id `DAT_018B9174` is 0x230 |
| `0x005F5570` | documented | load `<a>_<b>_0_seq.bxm` only when `DAT_018B9174` is 0x230 |
| `0x005F5610` | documented | empty (Em0010 callers `0x00B5CA10`..) |
| `0x005F5620` | documented | empty |
| `0x005F5630` | documented | empty |
| `0x005F57D0` | documented | RTTI test: the object if of class `0x01B35420`, else 0 |
| `0x005F5800` | documented | copy of a 0x60-byte handle record (handle refs via `0x00A7C940`) |
| `0x005F5AC0` | documented | load `<a>_<b>_0_seq.bxm` |
| `0x005F5B30` | documented | load `<a>_<b>.mot` |
| `0x005FA060` | translated (`obj_base_a8.rs`) | `Em0010` scripted step (caller `0x00B5F290`): plays `Em0010_<DAT_0163F42C>` (step 0) or `<DAT_016457D4>` (step 2) with the motions from the player class (`0x01B35420`) when present, else only for language 0x230; then motion at rate 1 until done (`0x00A94CE0`), step back to 0; sets `+0x168C`, `+0xDD8` bit 21 |
| `0x005FA210` | translated (`obj_base_a8.rs`) | `Em0010` scripted step: `Em0010_<DAT_016457D4>` once, `0x00B345B0(+0x1748, 2.0)`, then the motion at rate 1 |
| `0x005FB330` | partial (`obj_base_a8.rs`) | `Em0010` scripted sequence (caller `0x00B5F290`): steps 0–1 `Em0010_<DAT_01645814>` (the partner object follows the soldier's frame while flag 0x1C is off; `0x00A5C570` once after frame 0x115 when `DAT_01BEA060` bit 6), at the end → action 0xA0020; steps 2–3 `<DAT_0163F42C>` looping with a 1-in-5 chance to go on; steps 4–5 `<DAT_016457D4>`; `+0x824` = 4, `+0x828` = 120 |
| `0x005FF620` | documented | `+0x870` = 0 (callers `0x0064FA80`, `0x007435C0`, `0x00B66A90`) |
| `0x00A18BE0` | documented | add an object to the work's list `+0xAC` (under the lock) |
| `0x00A18C30` | documented | remove an object from the list `+0xAC` |
| `0x00A18D70` | documented | find a listed object by `+0x4EC` (set id) and `+0x4B0` (object id), returns its process `+0x4F0` (~50 callers) |
| `0x00A1F620` | documented | `cObject` +0: class name |
| `0x00A1F630` | documented | `cObject` destructor |
| `0x00A802E0` | documented | handle table: allocate a handle for an object (8-byte slots, generation byte in the high bits, never 0) |
| `0x00A803A0` | documented | handle table: free a handle (checks index and generation; three warnings) |
| `0x00A805F0` | translated (`obj_base_a8.rs`) | process end (~320 callers): once (bit 1 of `+0x28`): the behaviour's vfunc +0xC; the object hidden and ended (vfuncs +0x20 / +0xC); its sound object `+0x40` released; without an object the process is marked done |
| `0x00A80900` | documented | create the handle table (4096 slots) |
| `0x00A80CF0` | translated (`obj_base_a8.rs`) | allocate a 12-byte-element work array (32-aligned) |
| `0x00A80E70` | translated (`obj_base_a8.rs`) | process create: name, id, handle; the object's DAT / model resources (`0x00A01170`); a behaviour (`0x00AA4D20`) built from the class id or from an existing object (`+0x494`), its model (`0x00A008C0` / `0x009FD5E0`), sound bank (`0x00E3FB10`) and motions, then the behaviour's init (vfunc +0x40); custom processes call their factory (vfunc +4) |
| `0x00A81290` | translated (`obj_base_a8.rs`) | process destroy: behaviour freed (`0x00AA12A0`), bank released, sound object, handle freed |
| `0x00A81330` | documented | handle → process (generation checked; ~2100 callers) |
| `0x00A81410` | documented | remove an object from a locked list (`+0xFC`) |
| `0x00A814D0` | documented | collect the live processes of an object id into an array (callers incl. the gut watch `0x0095F260`) |
| `0x00A81540` | translated (`obj_base_a8.rs`) | collect processes of a kind (`0x009F94A0`) within a horizontal radius of a point (caller `0x00948180`) |
| `0x00A816F0` | translated (`obj_base_a8.rs`) | fixed list insert ("cFixedList<tC>::insert list max over!") |
| `0x00A81B80` | translated (`obj_base_a8.rs`) | object create (~11 callers incl. `CutModel` creation `0x00A1BAF0`): a process record (0x60 bytes), `0x00A80E70`; ids 0x42000..0x42FFF register with the cut-model manager (`0x00C1C650`, which also limits its count over 90); `0x00A7D000` |
| `0x00A82090` | documented | create an object by name / id at a position (~200 callers) |
| `0x00A8B0F0` | partial (`obj_base_a8b.rs`) | attach record: kind, two handles (owner, target), bone, mode; with "lock" the target bone gets flag 4 |
| `0x00A8B210` | translated (`obj_base_a8b.rs`) | motion blend work defaults (rate 0.5, angle π, 0.8 / 0.4, ids −1) |
| `0x00A8B590` | documented | resolve a handle (result unused) |
| `0x00A8B6D0` | documented | `Behavior` +0x114: empty (~100 classes) |
| `0x00A8B6E0` | translated (`obj_base_a8b.rs`) | release the model work `+0x584` / `+0x588` (`DAT_01BE9BF4` vfunc +0x10) |
| `0x00A8B740` | translated (`obj_base_a8b.rs`) | attach the model's parts when it has some (`+0x490`, `0x009FEB00`) |
| `0x00A8B760` | translated (`obj_base_a8b.rs`) | `Behavior` +0x240: show / hide the two attached weapons `+0x76C` / `+0x770` (`0x009FD040` test; `+0xBD4` = 1 when hidden) |
| `0x00A8B7F0` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0x4C update head (~120 callers): vfunc +0x218, the hit-stop counter `+0x730` down while `+0x734` < 1, the effect-attr work `+0x7D0` |
| `0x00A8B840` | translated (`obj_base_a8b.rs`) | `Behavior` +0x58: empty |
| `0x00A8B850` | translated (`obj_base_a8b.rs`) | `Behavior` +0x5C: empty |
| `0x00A8B8A0` | documented | forward (Z) direction of the object's rotation `+0x90` (Euler order 5) in the parent frame `+0xB0`, plus `+0xE0`, × a scale (~130 callers) |
| `0x00A8B9B0` | documented | right (X) direction, as `0x00A8B8A0` |
| `0x00A8BAC0` | documented | up (Y) direction, as `0x00A8B8A0` |
| `0x00A8BDD0` | documented | rotate a vector by the object's rotation and parent frame (plus `+0xE0`) |
| `0x00A8BF30` | translated (`obj_base_a8b.rs`) | `Behavior` +0xA4: empty |
| `0x00A8BF40` | translated (`obj_base_a8b.rs`) | `Behavior` +0xA8: returns 0 |
| `0x00A8BF50` | translated (`obj_base_a8b.rs`) | `Behavior` +0xAC: returns 0 |
| `0x00A8BF60` | translated (`obj_base_a8b.rs`) | `Behavior` +0xB0: returns 0 |
| `0x00A8BF70` | translated (`obj_base_a8b.rs`) | `Behavior` +0xC4: set the character proxy `+0x7B0` (`0x008F0F00`) and the body `+0x7B4` (`0x00917600`) transform |
| `0x00A8BFA0` | translated (`obj_base_a8b.rs`) | `Behavior` +0xC8 enable / disable physics: the collision work `+0x764`, the proxy (vfunc +0xDC), the body (`0x0091ACF0`) |
| `0x00A8BFF0` | translated (`obj_base_a8b.rs`) | `Behavior` +0xCC: proxy vfunc +0xE4 (set velocity) |
| `0x00A8C020` | translated (`obj_base_a8b.rs`) | `Behavior` +0xD0: collision work `0x008E0AE0` |
| `0x00A8C040` | translated (`obj_base_a8b.rs`) | `Behavior` +0xD4: collision work `0x008E0AF0` |
| `0x00A8C060` | translated (`obj_base_a8b.rs`) | `Behavior` +0xD8: returns 0 |
| `0x00A8C090` | translated (`obj_base_a8b.rs`) | `Behavior` +0xB4: transform the position `+0x50` by a matrix |
| `0x00A8C0C0` | translated (`obj_base_a8b.rs`) | `Behavior` +0xB8: multiply the parent frame `+0xB0` by a matrix, clear `+0xE0`, store its inverse `+0xF0` |
| `0x00A8C100` | translated (`obj_base_a8b.rs`) | `Behavior` +0xBC: returns 0 |
| `0x00A8C110` | translated (`obj_base_a8b.rs`) | `Behavior` +0xFC save state: `+0x570` = 1 and the collision work's flags (`+0x114`, `+0x104`, `+0x10C`) or 1 |
| `0x00A8C180` | translated (`obj_base_a8b.rs`) | `Behavior` +0x100 restore state: when vfunc +0xEC, re-apply the saved flags through vfuncs +0xC8 / +0xD4 / +0xD0 / +0xD8; `+0x570` = 0 |
| `0x00A8C1F0` | translated (`obj_base_a8b.rs`) | `Behavior` +0xEC: returns 0 |
| `0x00A8C200` | translated (`obj_base_a8b.rs`) | `Behavior` +0xDC: returns 0 |
| `0x00A8C210` | translated (`obj_base_a8b.rs`) | `Behavior` +0xE0: returns 0 |
| `0x00A8C220` | translated (`obj_base_a8b.rs`) | `Behavior` +0xE4: returns 0 |
| `0x00A8C230` | translated (`obj_base_a8b.rs`) | `Behavior` +0xE8: returns 0 |
| `0x00A8C240` | translated (`obj_base_a8b.rs`) | saved-state flag `+0x570` |
| `0x00A8C250` | translated (`obj_base_a8b.rs`) | `Behavior` +0x108: empty |
| `0x00A8C260` | translated (`obj_base_a8b.rs`) | `Behavior` +0x10C: returns 0 |
| `0x00A8C270` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2D8: empty |
| `0x00A8C280` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2DC: empty |
| `0x00A8C2E0` | translated (`obj_base_a8b.rs`) | create the sound work `+0x7CC` (`0x00D82640`) |
| `0x00A8C370` | partial (`obj_base_a8b.rs`) | effect-attr call on the object: list `+0x7A4` vfunc +8, `+0x374` = the result, registered with `0x00D773C0` |
| `0x00A8C420` | translated (`obj_base_a8b.rs`) | proxy vfunc +0xE0 (move) when the object has a proxy (~26 callers) |
| `0x00A8C480` | translated (`obj_base_a8b.rs`) | proxy `0x008F3C70` (enable) |
| `0x00A8C4B0` | translated (`obj_base_a8b.rs`) | proxy `0x008F2B00` |
| `0x00A8C500` | translated (`obj_base_a8b.rs`) | proxy `0x008F30E0` |
| `0x00A8C5F0` | translated (`obj_base_a8b.rs`) | attach request (~70 callers): an attach record to the object's attach list `+0x7C4` |
| `0x00A8C640` | translated (`obj_base_a8b.rs`) | attach request at a bone (by id, `0x00A07310`) |
| `0x00A8C6B0` | translated (`obj_base_a8b.rs`) | forward to `0x008D7D70` |
| `0x00A8C720` | translated (`obj_base_a8b.rs`) | append a (u16, u16) pair to the hit-part list `+0x788` (~20 callers) |
| `0x00A8C760` | translated (`obj_base_a8b.rs`) | motion flag test: bit n of the `FlagsTrack` words `+0x790` (n < 64; ~2000 callers) |
| `0x00A8C7B0` | translated (`obj_base_a8b.rs`) | `cEspControler` destructor (array form too) |
| `0x00A8C820` | translated (`obj_base_a8b.rs`) | free the effect controllers (`+0x798`, `+0x79C` array, `+0x7A0`) |
| `0x00A8C890` | translated (`obj_base_a8b.rs`) | effect controller slot n (`+0x79C` + n × 0xB0) |
| `0x00A8C8B0` | translated (`obj_base_a8b.rs`) | start an effect attached to the object (~210 callers): the attach notification (`+0x7A0` vfunc +8) and the effect start `0x00E00FB0` |
| `0x00A8C930` | translated (`obj_base_a8b.rs`) | start an effect at a point (~160 callers): notification, then `0x00E010C0` with position / rotation |
| `0x00A8C9B0` | translated (`obj_base_a8b.rs`) | stop effects by EST id on the object's controller (`0x00EAA5B0`; ~260 callers) |
| `0x00A8C9F0` | documented | stop an effect by record: id −1 → `0x00DFFD60`, else by EST id |
| `0x00A8CA50` | translated (`obj_base_a8b.rs`) | stop effects by id (second entry) |
| `0x00A8CAB0` | documented | action getter `+0x618` (~1050 callers) |
| `0x00A8CAC0` | documented | step getter `+0x61C` (~650 callers) |
| `0x00A8CAD0` | documented | sub-step getter `+0x620` |
| `0x00A8CAE0` | documented | `+0x624` getter |
| `0x00A8CAF0` | documented | set action (action, step, sub-step, extra) keeping the previous four at `+0x628`.. (~2000 callers) |
| `0x00A8CB50` | documented | set action word only |
| `0x00A8CB60` | documented | set step |
| `0x00A8CBE0` | documented | action == n |
| `0x00A8CCA0` | documented | action += n |
| `0x00A8CCB0` | documented | step += n |
| `0x00A8CCC0` | documented | sub-step += n |
| `0x00A8CD20` | translated (`obj_base_a8b.rs`) | `Behavior` +0x1B8: fill N 12-byte entries with object id 0x42000 (the cut-model class) |
| `0x00A8CD60` | translated (`obj_base_a8b.rs`) | is the material kind (`0x00A10040`) 1 or 2 |
| `0x00A8CDA0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x12C: returns 0 |
| `0x00A8CDB0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x130: new 0x110-byte effect-attr request (`0x00D73030`) |
| `0x00A8CE60` | translated (`obj_base_a8b.rs`) | `Behavior` +0x19C: empty |
| `0x00A8CE70` | translated (`obj_base_a8b.rs`) | `Behavior` +0x1A4: empty |
| `0x00A8CE80` | translated (`obj_base_a8b.rs`) | `Behavior` +0x134: returns 0 |
| `0x00A8CE90` | documented | root-motion bone 0xF00: its position `+0x50` and rotation `+0x90` (zeros without it) (~95 callers) |
| `0x00A8CF00` | translated (`obj_base_a8b.rs`) | `Behavior` +0x164: `+0x658` set and `+0x65C` clear |
| `0x00A8CF20` | translated (`obj_base_a8b.rs`) | `Behavior` +0x248: empty |
| `0x00A8D230` | translated (`obj_base_a8b.rs`) | the object's target position: `+0x40`, or the bone `+0x6E0` (~60 callers) |
| `0x00A8D280` | translated (`obj_base_a8b.rs`) | `+0x760` = the time-group 5 value (`0x00A4AED0`; ~450 callers) |
| `0x00A8D2A0` | translated (`obj_base_a8b.rs`) | time group 5 refresh (`0x00A4AF30`) |
| `0x00A8D330` | translated (`obj_base_a8b.rs`) | path / navigation move request (`+0x7D8`, `0x00C6C950`), goal `+0x7F0` |
| `0x00A8D380` | translated (`obj_base_a8b.rs`) | navigation: arrived flag (`+0x83C`) |
| `0x00A8D3D0` | translated (`obj_base_a8b.rs`) | navigation: point reachable (`0x00C68A70`) |
| `0x00A8D400` | translated (`obj_base_a8b.rs`) | navigation: next point when a route exists (`0x00C6B9B0`) |
| `0x00A8D560` | translated (`obj_base_a8b.rs`) | navigation: `+0x840` = arg |
| `0x00A8D580` | translated (`obj_base_a8b.rs`) | navigation speed `+0x800` (and the path work's `+0x864`) |
| `0x00A8D640` | translated (`obj_base_a8b.rs`) | navigation step (`0x00C68B80`), re-plan every 10 calls (`0x00C70CA0`) |
| `0x00A8D6C0` | translated (`obj_base_a8b.rs`) | set work `+0x808`: request (`0x00CA02E0` / `0x00C9DA60`) |
| `0x00A8D710` | translated (`obj_base_a8b.rs`) | set work `+0x808`: `0x00CA3140(arg, 1)` |
| `0x00A8D790` | translated (`obj_base_a8b.rs`) | set work `+0x808`: its point (`+0xC` when fixed, else `0x00CA03B0`) |
| `0x00A8D980` | partial (`obj_base_a8b.rs`) | `Behavior` +0x21C: forward a hit to itself and its rider (vfunc +0x214) |
| `0x00A8D9D0` | translated (`obj_base_a8b.rs`) | collision work grounded (`0x008E29F0`) |
| `0x00A8DA30` | translated (`obj_base_a8b.rs`) | `Behavior` +0xF4: empty |
| `0x00A8DE10` | translated (`obj_base_a8b.rs`) | move the object by a local offset rotated by the given yaw / pitch through its parent frame (vfunc +0x70) (~23 callers) |
| `0x00A8E2B0` | translated (`obj_base_a8b.rs`) | the player's `+0x39E0` flag |
| `0x00A8E4D0` | translated (`obj_base_a8b.rs`) | set two vectors `+0x694` / `+0x6A4` and the flag `+0x6B0` = 1 (~46 callers: the enemy class startups, e.g. `Em0010_startup` `0x00B53390`, `Em0030` `0x00B722B0`; meaning of the pair not traced) |
| `0x00A8E520` | translated (`obj_base_a8b.rs`) | the player's `+0x341C` timer is running (~80 callers) |
| `0x00A8E5D0` | translated (`obj_base_a8b.rs`) | cut request from an attack record (~50 callers): `0x00D8C550` with the record's plane `+0xA0`, `+0xE0` / `+0xE4` / `+0xEC` / `+0xF0` (the cutter's radius / angle / mode words), whether the attacker is the player |
| `0x00A8E640` | translated (`obj_base_a8b.rs`) | full cut request: `0x00D8C550` with radius 6.2832 (2π) and angle 300 (clamped to 2π by `0x00D8B880`), mode 1, 0xF0 |
| `0x00A8E680` | translated (`obj_base_a8b.rs`) | cut request fallback (~10 callers): when the model's cut boxes miss the cutter (`0x00A1B0B0`), the cutter centre is moved to the given bone and its angle opened to 2π |
| `0x00A8E700` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2E4: `+0x848` = 1 |
| `0x00A8E710` | translated (`obj_base_a8b.rs`) | `Behavior` +0x110: `+0x310` = arg |
| `0x00A8E720` | translated (`obj_base_a8b.rs`) | `+0x784` = arg (motion rate; callers: the blade object `0x005EDC60`) |
| `0x00A8E730` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2F0: returns 0 |
| `0x00A8E790` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0xFC: thunk of `0x00A8C110` |
| `0x00A8E7A0` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0x100: thunk of `0x00A8C180` |
| `0x00A8E7B0` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0xDC: collision work `+0x114` |
| `0x00A8E7D0` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0xE0: collision work `+0x10C` |
| `0x00A8E7F0` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0xE4: collision work `+0x104` == 0 |
| `0x00A8E830` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0x114: vfunc +0x118 |
| `0x00A8E880` | translated (`obj_base_a8b.rs`) | look-at point: store the point `+0x8E0` and its yaw from the object in the parent frame `+0x8F4` (~575 callers) |
| `0x00A8E960` | translated (`obj_base_a8b.rs`) | look-at yaw `+0x8F4` = arg |
| `0x00A8E9B0` | translated (`obj_base_a8b.rs`) | look-at work address `+0x8F0` |
| `0x00A8E9C0` | translated (`obj_base_a8b.rs`) | yaw toward the stored look-at point (0 when within 1 mm) |
| `0x00A8EB50` | partial (`obj_base_a8b.rs`) | pitch / yaw / roll toward a point (caller `0x00BDCEA0`) |
| `0x00A8ED10` | translated (`obj_base_a8b.rs`) | yaw from a point toward another in the parent frame |
| `0x00A8EDF0` | documented | hit points: current `+0x870` and max `+0x874` = n (~57 callers) |
| `0x00A8EE20` | documented | current hit points = n |
| `0x00A8EE30` | documented | `BehaviorAppBase` +0x30C damage: hit points − n (min 0; 1 when "keep alive") |
| `0x00A8EE70` | documented | `BehaviorAppBase` +0x310 heal: + n up to the max |
| `0x00A8EEA0` | documented | current hit points (~125 callers) |
| `0x00A8EEB0` | documented | max hit points |
| `0x00A8EED0` | documented | `BehaviorAppBase` +0x220: invincibility timer `+0x8D8` = n |
| `0x00A8EEE0` | documented | `BehaviorAppBase` +0x328: invincibility timer − dt |
| `0x00A8EF10` | documented | invincible (timer > 0) |
| `0x00A8EF30` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0x320 ground move: velocity `+0x890` × dt × 60; rising → 0; else the collision work steps it (`0x008E2740` / `0x008EB310`), `0x008E2760`; 1 when moved |
| `0x00A8F030` | translated (`obj_base_a8b.rs`) | `BehaviorAppBase` +0x15C: clear a handle (`0x00A7C950`) |
| `0x00A8F040` | documented | hit history: is the attack id (`+0x88`) among the last 8 (`+0x8B8`..), then push it (~46 callers) |
| `0x00A8F0E0` | translated (`obj_base_a8b.rs`) | hit info defaults (ids −1, scale 1, 100, −1 timers) |
| `0x00A8F420` | translated (`obj_base_a8b.rs`) | class info by object id: the range table `DAT_018A4F30` (2 × 0x18 entries), else the id table `DAT_018A1D70` (0x317 entries), else the class (id & 0xF0000) table `DAT_018A4EE0`, else the default `DAT_018A4F20` |
| `0x00A8F590` | translated (`obj_base_a8b.rs`) | queue a time-group change (object, group) into the 128-entry list (warning when full) unless it is the current group |
| `0x00A8F620` | translated (`obj_base_a8b.rs`) | `Behavior` +0x308: `0x00C31470(1, arg)` |
| `0x00A8F690` | documented | `Behavior` +0xC8 (set objects): physics on / off for the collision work, proxy and body (twice) |
| `0x00A8F710` | translated (`obj_base_a8b.rs`) | `Behavior` +0xDC: proxy flags (vfunc +0xEC) or'ed with the body's (`0x00916970`) |
| `0x00A8F760` | translated (`obj_base_a8b.rs`) | `Behavior` +0xEC: returns 0 |
| `0x00A8F770` | translated (`obj_base_a8b.rs`) | `Behavior` +0x1B4: empty |
| `0x00A8F780` | translated | `Behavior` +0x1D0 receive cut: unless `+0x8AC` (no cut) without the record's force flag `+0xEC`, the cut request `0x00A8E5D0` |
| `0x00A8F7C0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x114: vfunc +0x118 |
| `0x00A8F7E0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x304: proxy move (vfunc +0xE0) |
| `0x00A8F810` | translated (`obj_base_a8b.rs`) | `Behavior` +0x300: proxy set velocity (vfunc +0xE4) |
| `0x00A8F9A0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x14C: returns 0 |
| `0x00A8F9B0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x154: vfunc +0x16C(arg2, arg3) |
| `0x00A8FAB0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x314: the record's `+0x18` = 0x42000 (cut-model class) |
| `0x00A8FAC0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2F4: `+0xA68` = 1 |
| `0x00A8FAD0` | translated (`obj_base_a8b.rs`) | `Behavior` +0x2F0: with a DRInfo work `+0x884` whose hit points are spent (≤ `PTR_0163B564`), returns `+0xA68` |
| `0x00A8FB00` | translated (`obj_base_a8b.rs`) | `Behavior` +0xA4: empty |
| `0x00A8FB10` | translated (`obj_base_a8b.rs`) | `BehaviorWeapon` +0xC8: physics on / off, the proxy re-applied |
| `0x00A8FE70` | documented | difficulty value: by the difficulty (`0x00B7EC80`) the data work `+0x754` vfunc +0x5C / +0x64 / +0x6C / +0x74 (0 for 1) |
| `0x00A90970` | translated | `vsprintf_s` into a 256-byte buffer |
| `0x00A90A70` | translated | copy an attack record (two handles + fields) |
| `0x00A90D80` | translated | lock-free push (next at `+0x10`) |
| `0x00A90DD0` | translated | lock-free pop (tagged) |
| `0x00A91A00` | translated | end every attached object (0x50-byte records) and free the list |
| `0x00A91B20` | translated | hide every attached object (flag 4 of `+0x4C0`) |
| `0x00A91B80` | translated | show every attached object |
| `0x00A91BE0` | translated | find the attach record of an object |
| `0x00A91C40` | translated | navigation release `+0x81C` (`0x00C6FCB0`) |
| `0x00A91C60` | translated | navigation release `+0x820` |
| `0x00A91CA0` | translated | small record constructor (handles, ids −1, scale 1) |
| `0x00A91E10` | translated | `Behavior` +0x118: get the model work `+0x584` (new from `DAT_01BE9BF4`, or a shared one with a refcount) and its motion work `+0x588` |
| `0x00A91E90` | partial | `Behavior` +0x40 base init (~75 callers): clears the motion / hit / effect state (`+0x600` = 0.1), cloth: `_0_0_clp.bxm` (or `_0_1_` for ids 0x60330 / 0x60332; 0x20110 loads both) → a 0xBE0-byte cloth work (`0x009FAD80`, `0x00A04230` at 0.5) with `_clw` / `_clh` (wind, hit), `+0x768` = 1; vfuncs +0x1F0(1), +0x1EC; `+0x83C` = `+0x51C`, `+0x840` = `+0x844` = 1 (missing: +0x6DC value (uninitialised stack word in the decompile)) |
| `0x00A924A0` | translated | `BehaviorAppBase` +0x3C set room (`0x009F8AB0`): every effect-attr entry `+0x370`, the collision work, the proxy (vfunc +0x114) |
| `0x00A92520` | documented | `Behavior` +0x1C show: `+0x4C0` bit 0 |
| `0x00A92550` | documented | `Behavior` +0x20 hide: clear `+0x4C0` bit 0 |
| `0x00A92640` | translated | right (X) direction (no scale) |
| `0x00A92780` | translated | `Behavior` +0x68 position: the process's (or `DAT_01BE9C00`) |
| `0x00A927A0` | translated | `Behavior` +0x6C set position |
| `0x00A927C0` | translated | `Behavior` +0x70 move by |
| `0x00A927E0` | translated | `Behavior` +0x74 move up by a height |
| `0x00A928B0` | translated | `BehaviorAppBase` +0x78 warp (position, rotation, scale): the collision work teleported (physics off / on), the proxy, the two weapons |
| `0x00A92950` | translated | `Behavior` +0x84 rotation |
| `0x00A92970` | translated | `Behavior` +0x88 set rotation |
| `0x00A92990` | translated | `Behavior` +0x8C scale (or `DAT_018A4F80`) |
| `0x00A929B0` | translated | `Behavior` +0x90 set scale |
| `0x00A929D0` | translated | get the class's data work `+0x754` (`0x00D72970` vfunc +4 by id `+0x4B4`) |
| `0x00A92A00` | translated | release the class's data work |
| `0x00A92A90` | translated | release the item rate table `+0x758` (id 0x20071 → 0x20070, 0x20081 → 0x20080) |
| `0x00A92AE0` | translated | `Behavior` +0xC0 add physics: proxy (`0x008F0EA0`), body to the world |
| `0x00A92B10` | partial | ground support for parts (`Behavior::updateGroundSupportForParts`): a 0.15 m sphere cast down from 0.1 / 0.15 above to 0.35 × 1.1 below along the object's up; on a hit: the ground point, its body, the surface attribute (`0x00915990(9)` → `+0x590`), and the contact state 0 → 1 → 2 while within `+0x600` (missing: the cast start/end composition (stack-mangled decompile)) |
| `0x00A92EF0` | translated | free the lock `+0x638` and the work `+0x63C` |
| `0x00A92F90` | documented | the process's motion player (0 without a process; ~885 callers) |
| `0x00A92FB0` | documented | the process's time group (or `DAT_01BE939C`) |
| `0x00A92FF0` | documented | the object's time scale (`0x00E049B0` of its group) |
| `0x00A93020` | documented | time-group call `0x00E04A00` |
| `0x00A93060` | documented | world delta time: the group's scale / 60 |
| `0x00A93090` | documented | change the time group (queued) |
| `0x00A930C0` | documented | restore the previous time group |
| `0x00A930F0` | documented | `Behavior` +0xF8 pause: `+0x4C0` bit 2 and every attached object |
| `0x00A93130` | translated | `Behavior` +0x104: vfunc +0x64 when the motion is playing |
| `0x00A93170` | translated | pose update (~100 callers): plain models `0x00A17AA0`, objects with collision / proxy / weapons / riders the full one (`switchD_0080dbae::default` = `0x00A17A40`) |
| `0x00A931B0` | translated | free the sound works (`+0x7D4`, `+0x7CC`, `+0x7D0`) |
| `0x00A93220` | partial | collect the object's hit volumes (`+0x7B8`) that are attacks of kind 0, owned by another, not of ids 0 / 1 / 2 / 0x1B0 / 0x147, matching a flag bit, within a radius and within an angle of a direction (callers: Raiden `0x00BE9E40`, `0x00AA9120`) (missing: distance base taken as the model position (inferred)) |
| `0x00A933E0` | translated | free the effect-attr list `+0x7A4` (unregister each) |
| `0x00A93450` | translated | free the list `+0x7AC` |
| `0x00A934C0` | translated | free the hit-volume list `+0x7A8` |
| `0x00A93530` | translated | effect-attr entry by id (`+0x380`) |
| `0x00A93660` | translated | collect hit volumes by name |
| `0x00A936D0` | translated | collect hit volumes by id |
| `0x00A93730` | translated | set a value on every hit volume (`0x00D771D0`) |
| `0x00A93780` | translated | disable hit volumes by name (`0x00D7ACC0`) |
| `0x00A937E0` | translated | disable every hit volume |
| `0x00A93820` | translated | enable every hit volume (`0x00D7B890`) |
| `0x00A938C0` | translated | disable hit volumes by id |
| `0x00A93910` | translated | enable hit volumes by id |
| `0x00A93A00` | translated | add a hit volume (~75 callers): to the list, bound to the object's id / set, unnamed ones named `DefenseCol`, registered (`0x00D773C0` vfunc +0xC) |
| `0x00A93B70` | translated | add hit volumes from a list (each `0x00D7E080` in the object's room, surface attribute, group 5 time, `0x00A93A00`; warning on failure) |
| `0x00A93C80` | documented | collision filter bits from `_param.bxm`: 16 flags (`DAT_01665228`.. `DAT_016651B8`), each missing or non-zero → its bit (1, 2, 4, 8, 0x10, 0x10000..0x2000000); all set → 0 |
| `0x00A93FC0` | documented | apply the `_param.bxm` filter bits `+0x7BC` to the proxy (`0x008F0FA0`) and the body (`0x0091E520`) |
| `0x00A94010` | documented | spawn an effect-attr object (`0x00602CB0` kind / id) with its hit volume set up (time rate, attribute, burst `0x00D77580` with the record's three values, id 0x187) (~18 callers) |
| `0x00A94360` | documented | attached object count |
| `0x00A94380` | documented | attached record n (0x50 bytes) |
| `0x00A943E0` | documented | attached record by id |
| `0x00A94480` | documented | attached object by id (process) |
| `0x00A944D0` | documented | end and free the attached objects |
| `0x00A94510` | translated | `Behavior` +0x25C: notify the rider / ridden (vfuncs +0x260 / +0x258) |
| `0x00A945C0` | translated | motion map entry by id (`+0x774`, 0x30-byte entries) |
| `0x00A94600` | translated | motion map entry by id (second copy) |
| `0x00A94640` | translated | play a motion by name (~4 callers): `0x00E3FEA0`; in phases 0xC00 / 0xD00 also its `<obj>_<name>` seq BXM |
| `0x00A947E0` | translated | set a blend parameter on the motion player (`0x00E36510`; ~220 callers) |
| `0x00A94BC0` | translated | motion player `0x00E35DE0` (blend nodes; ~150 callers) |
| `0x00A94C20` | translated | current motion id (`0x00E33270`) |
| `0x00A94C70` | translated | motion slot of a map id (`0x008D7D70` → `0x00E33270`) |
| `0x00A94CE0` | documented | motion finished (no layer playing, or `0x00E36060`; ~2700 callers) |
| `0x00A94D60` | translated | motion of slot finished |
| `0x00A94DB0` | translated | motion of map id finished |
| `0x00A94E10` | documented | frame crossed: the motion's frame (`0x00E36970`) went past t1..t2 (frames given in 60ths) |
| `0x00A94EE0` | documented | frame crossed with integer frames |
| `0x00A94F00` | documented | frame crossed for a slot |
| `0x00A95030` | documented | frame crossed for a map id |
| `0x00A950A0` | documented | frame passed: the motion's frame > t |
| `0x00A95120` | documented | frame passed (integer) |
| `0x00A95140` | documented | frame passed for a slot |
| `0x00A95200` | documented | frame passed for a map id |
| `0x00A95270` | translated | frame passed for a map id (integer) |
| `0x00A952E0` | translated | frame reached this tick: compares the previous frame (`+0x28` of the map entry) and the current one, honouring the play direction (`0x00E36840`) and loops (`0x0043F390`; ~120 callers) |
| `0x00A95540` | translated | frame reached (integer) |
| `0x00A955E0` | translated | frame reached for a map id |
| `0x00A95630` | translated | frame reached for a map id (integer) |
| `0x00A95680` | translated | motion length in frames (`0x00E36A50`, −1 without) |
| `0x00A957B0` | translated | motion length rounded |
| `0x00A95840` | translated | motion length of a map id rounded |
| `0x00A958C0` | translated | current motion frame (`0x00E36970`, −1 without; ~70 callers) |
| `0x00A95980` | translated | current frame of a map id |
| `0x00A959F0` | translated | current frame rounded (~107 callers) |
| `0x00A95CA0` | translated | motion map: slot of an id (−1) |
| `0x00A95CE0` | translated | motion map: id present |
| `0x00A95D20` | translated | seq flag bits of a motion: 32 tests (`0x00E3A1E0`) |
| `0x00A95DF0` | translated | current motion name (`0x00E366B0`) |
| `0x00A95E60` | translated | set the motion frame (`0x00E368B0`) |
| `0x00A95EE0` | translated | copy another object's motion frame |
| `0x00A95F70` | translated | motion player blend vfunc +0x1C |
| `0x00A95FB0` | translated | motion player scale `+0xE4..+0xEC` = s |
| `0x00A95FF0` | translated | motion player scale vector |
| `0x00A96030` | translated | motion rate (`0x00E36720`; ~150 callers) |
| `0x00A96070` | translated | stop the motion (`0x00E3A1A0`; ~260 callers) |
| `0x00A96090` | translated | stop a slot's motion |
| `0x00A96130` | translated | motion bone lookup (`0x00E33870`; callers incl. `Pl001c` `0x005EFBF0`) |
| `0x00A96170` | documented | mirrored bone id from the motion player's mirror table (`+0xD8`, `+0xDC` pairs) |
| `0x00A96270` | translated | read the motion's `FlagsTrack` words into `+0x790` / `+0x794` |
| `0x00A962D0` | translated | motion root-motion flags (`+0x280` bits 0 / 1) (~540 callers) |
| `0x00A96360` | translated | load `<name>_<variant>_seq.bxm` |
| `0x00A963E0` | translated | start an effect on the object's id (notification + `0x00E00FB0`; ~226 callers) |
| `0x00A96470` | translated | `BehaviorAppBase` +0x34: the process flag `+0x54` = 1 |
| `0x00A96490` | translated | `Behavior` +0x30: `+0x674` = 1; the model work `+0x588` gets its room (`+0x3C` / `+0x40`) |
| `0x00A964E0` | translated | `BehaviorAppBase` +0x2C: empty |
| `0x00A964F0` | translated | `Behavior` +0x1BC copy from the cut source: `+0x83C` owner id; the source's debris handle registered with the debris manager (`0x00942E00`) for `BehaviorEmBody` (class `0x01BE9CA0`) sources, and some ids per difficulty (0x2C08E / F, 0x2808E / F, 0x20133); collision flags `+0x840` / `+0x844` |
| `0x00A96660` | translated | `Behavior` +0x1D0: cut request (`0x00A8E5D0`) |
| `0x00A96670` | partial | bone aim angles: target in the bone's frame → pitch / yaw deltas (`0x00DDE510`), pitch negated (missing: the bone frame build (stack-mangled decompile)) |
| `0x00A96830` | documented | bone aim angles with a reference bone |
| `0x00A96A40` | documented | bone aim angles in the bone's own frame |
| `0x00A96C00` | partial | `Behavior` +0x1AC: hit effect by the hit's flags (`+0x8C`: 0x20000000 → 3, 0x800000 → 2, else 1; none for 0x10100000) via `0x009EC4B0` (missing: the effect record build 0x009DBCF0/0x009D18F0/0x009EC4B0) |
| `0x00A96C90` | translated | `Behavior` +0x168 ride / attach to another object's bone: physics off, time group after the parent's, room, `+0x670` bone, `+0x65C` = 1 |
| `0x00A96D80` | translated | `Behavior` +0x16C detach: physics back on, time group restored, root bone free |
| `0x00A96E10` | translated | `Behavior` +0x174 detach and fall: proxy limits (160°, 200°, 140°), velocity, gravity 1, 0.6, 120, 200 |
| `0x00A96F60` | partial | riding: world matrix = the parent bone × the local rotation / offset, bone flag 4 (missing: the +0x50 translation of the local matrix is inferred) |
| `0x00A97030` | translated | `Behavior` +0x204 lock-on point: the player's chosen part (`0x00A86B20` in the screen centre) or the target bone `+0x6C4` offset `+0x6D0`, else `+0x40` |
| `0x00A97190` | translated | `Behavior` +0x208 lock-on point (second form): the chosen part or the bone `+0x6E4`'s position, else `+0x40` |
| `0x00A974F0` | translated | nearest bone to a point (its id; −1 without bones) (caller `0x00BA65D0`) |
| `0x00A979D0` | translated | navigation: route exists (`+0x82C`) |
| `0x00A979F0` | translated | navigation: the route's next point, or the goal `+0x7F0` |
| `0x00A97B30` | translated | navigation: next node unless a wall ("findnode" ray from 0.1 m up to the node; walls steeper than n.y 0.86 make it re-route `0x00C6BAA0`) |
| `0x00A97E60` | translated | set work `+0x808`: within a radius (horizontal only when asked) of its point → `0x00C9DA70`, 1 |
| `0x00A97EF0` | documented | `Behavior` +0x214 hit stop: with frames, store (rate `+0x730`, length `+0x734`, kind `+0x738`); else apply now through the time group (`0x00E04A00`) |
| `0x00A97F80` | documented | `Behavior` +0x218 hit-stop timers: three countdowns (`+0x73C`, `+0x748`, `+0x734`) each applying its time-group rate at 0 |
| `0x00A98280` | documented | damage blink: with `+0x4C0` bit 17: bit 18 counts 6 frames toggling bit 16 every two, then clears bits 16..18 |
| `0x00A982F0` | translated | `BehaviorAppBase` +0x30: `+0x674` = 1, model work room, vfunc +0x300 |
| `0x00A98340` | partial | `BehaviorAppBase` +0x40 init: base init (`0x00A91E90`), vfunc +0x304, rate 2.0, motion slots, ids 0x16 / 0x12, time group 3, identity matrix `+0x990`, 8 colour words 0xFEFEFEFE (missing: +0x6DC value (uninitialised stack word in the decompile)) |
| `0x00A984B0` | documented | `BehaviorAppBase` +0x308 turn: yaw toward `+0x8F4` + offset; inside a dead zone nothing, else a speed scaled by the excess (×`DAT_0163D9D0` capped at 1), stepped at speed × time (or snapped) |
| `0x00A98630` | documented | `BehaviorAppBase` +0x200: alive (process and hit points > 0) |
| `0x00A98940` | translated | behaviour factory: class info by id (`0x00A8F420`), its constructor (vfunc +4), ids `+0x604` / `+0x608`, init (vfunc +0x40, deleted on failure) (caller `0x00AA4D20`) |
| `0x00A98E10` | translated | `BehaviorBgBase` +0x7C: move, then sync the body (`0x0091EA00`) |
| `0x00A98E40` | translated | `BehaviorBgBase` +0x78: warp, then sync the body |
| `0x00A98E70` | translated | `BehaviorBgBase` +0x28: `+0x4E0` = arg, proxy vfunc +0x124 |
| `0x00A98EA0` | translated | `BehaviorBgBase` +0x3C set room: base, body transform, proxy |
| `0x00A98EE0` | translated | `BehaviorBgBase` +0x2C break: the item drop (`0x00957480`) and the model work's collision flags `+0x2C` / `+0x30` and `+0x9C` / `+0x98` |
| `0x00A98F50` | translated | `BehaviorBgBase` collision: `_col.hkx` → a character proxy (`0x008F4670`, `0x008F6410`), static or keyframed with flag 0x200000 for fixed objects, its mass `+0x7C0` |
| `0x00A99040` | translated | `BehaviorBgBase` +0x4C update: hit-stop timers, the delete countdown `+0x8B4` (deleted at 0), `+0x818` = 1 when shown with `+0x9F4` |
| `0x00A990D0` | translated | `BehaviorBgBase` +0x30: model work room; unless the player is busy (`0x00B8C050`), the radar / map marker (`0x00C206D0` vfunc +4, kind 5) |
| `0x00A99170` | documented | `BehaviorBgBase` +0x1C show: flag, physics on, proxy refresh |
| `0x00A99210` | documented | `BehaviorBgBase` +0x20 hide |
| `0x00A99270` | translated | `BehaviorBgBase` +0x168: `+0x8A4` = 1, then ride (`0x00A96C90`) |
| `0x00A99280` | partial | `BehaviorBgBase` effect-attr volume from the proxy's first body (id 0x18A, 50, flags 7) (missing: volume creation from the proxy body (0x00D7E080 path) not modelled, descriptor only) |
| `0x00A993C0` | translated | proxy bodies: keyframed (`0x008F3030`) for filter bits 0x60000, else dynamic (`0x008F2A60`) when `+0x658` |
| `0x00A99500` | translated | RTTI test for class `0x01BE9C34` on a handle |
| `0x00A99600` | translated | `BehaviorBgBase` +0x30C: copy the handle and room |
| `0x00A99640` | partial | `BehaviorBgBase` +0x1B8 piece classes after a cut: without a source → every piece 0x42000; else per piece the class vfuncs +0x314 / +0x310 fill 0x24-byte records; the piece keeping the most of the source's DRInfo bits (or the lowest order) stays the source class (`+0x4B4`, flag 1), the others become cut models; none kept → the source is deleted (missing: second loop's object pointer is stack-mangled (unaff_EDI); choice + output ported) |
| `0x00A999C0` | translated | `BehaviorWeapon` +0x40 init: `_col.hkx` proxy (layers 1 / 2 / 0x20 off) unless id 100; weapon SE states (`core_se_set_state_wep2_wp2000`.., `wep3_wp1000`.. for ids 0x31000..0x32040) |
| `0x00A99CA0` | translated | `BehaviorWeapon` +0xD8: physics on (proxy dynamic) or off |
| `0x00A99D80` | translated | `BehaviorWeapon` +0x20 hide |
| `0x00A99DA0` | translated | `BehaviorWeapon` +0x1C show |
| `0x00A99DC0` | partial | weapon drop body (caller `0x00AA1D30`): once: a rigid body (friction 0.4 / 0.4, restitution 0.8, damping 20 / 120 inferred field meaning) at the weapon with the given velocity / angular velocity, layers 1 / 2 off (missing: meaning of the body descriptor words (0x0118F7B0 layout)) |
| `0x00A9BBC0` | not R-00 | `BulletBaseDLC` +0x304: kind 0x11 → action 2 (DLC class) |
| `0x00A9BE00` | translated | erase a 0x1C-byte entry from an array |
| `0x00A9C0B0` | translated | copy a 0x34-byte record |
| `0x00A9C200` | translated | return a 0x14-byte record to its pool |
| `0x00A9C270` | translated | rebuild a pointer array from a range |
| `0x00A9CBA0` | translated | attach record by id: set two words `+0xC` / `+0x10` |
| `0x00A9CC10` | translated | attach record by id: set `+0x40` |
| `0x00A9CCB0` | partial | attached objects (pre-motion pass): each follows its parent bone with the record's rotation (Z·Y·X) and offset, then its pose update (missing: rotation multiplication order inferred (stack-mangled decompile)) |
| `0x00A9CEF0` | partial | attached objects (post-motion pass): the same for records with the late flag (missing: rotation multiplication order inferred (stack-mangled decompile)) |
| `0x00A9D130` | translated | `BehaviorAppBase` +0x44 base cleanup (~108 callers): motion map, motion data `+0x75C`, class data `+0x754`, model work, set work `+0x808`, navigation `+0x7D8`, effect controllers, locks, attached objects, the two weapons, hit-part list |
| `0x00A9D2F0` | translated | `Behavior` +0x48 pre-update (~86 callers): sound work step (time 1/60 × rate), navigation (`0x00C73380`), clear the move vector `+0x860` |
| `0x00A9D380` | translated | `Behavior` +0x50 post-update: sound work, pose for objects with weapons and cloth, riding (`0x00A96F60`) |
| `0x00A9D3D0` | documented | `BehaviorAppBase` +0x60: damage blink (thunk of `0x00A98280`) |
| `0x00A9D3E0` | translated | `BehaviorAppBase` +0x54 late update: motion player blend steps (`0x00E30490` / `0x00E304B0`), attached objects pre / post, cloth step(s) (`0x00A01350`) when vfunc +0x244 |
| `0x00A9D8A0` | translated | free the hit volumes, effect-attr and `+0x7AC` lists and the hit work `+0x7B8` (~106 callers) |
| `0x00A9D9A0` | translated | rebuild the effect-attr list |
| `0x00A9DAC0` | translated | remove effect-attr entries of a group (`+0x354`) that are not active kinds |
| `0x00A9DD90` | translated | remove effect-attr entries by id |
| `0x00A9E060` | translated | attach list helper `0x004BDF70` |
| `0x00A9E0D0` | translated | detach an object from the attach list (`0x004B53D0`, `0x004BDE80`) |
| `0x00A9E120` | translated | attach record words (`0x00A9CBA0`) |
| `0x00A9E140` | translated | attach record word (`0x00A9CC10`) |
| `0x00A9E160` | translated | attach record of an object (0 when absent) |
| `0x00A9E1E0` | translated | motion map: set an entry's name (or add one) |
| `0x00A9E290` | translated | play a motion by name (~247 callers): `0x00E3FF90`, its seq BXM under `0x00D466F0`, map entry, scale 1, root flag off, vfunc +0x24C, `+0x778` = 1 |
| `0x00A9E440` | translated | play another object's motion by name (`<obj>_<name>`, 0x10100 as 0x10010) with its seq BXM |
| `0x00A9E6A0` | translated | play a motion of a given object id by name |
| `0x00A9EFB0` | translated | play a loaded motion as "Direct" (with its seq) (~57 callers) |
| `0x00A9F0E0` | translated | play `<name>.mot` + `<name>_<v>_seq.bxm` directly |
| `0x00A9F2B0` | translated | play a motion by name with flag 0x8000000 |
| `0x00A9F2F0` | translated | play unless already playing (or when the current one finished) |
| `0x00A9F3C0` | translated | play the motion of a looked-up name (`DAT_01665404` table) directly |
| `0x00A9F4C0` | translated | blend node: add a 1-D blend child (`0x00E36390`; ~120 callers) |
| `0x00A9F560` | translated | blend node: add another node kind (`0x00E36450`) |
| `0x00A9F600` | translated | play a mapped motion by id (`0x008D7D70` → `0x00A94640`; ~126 callers) |
| `0x00A9F6B0` | translated | motion slot playing and not finished |
| `0x00A9F710` | translated | motion playing by id |
| `0x00A9F760` | documented | motion playing by map id |
| `0x00A9F7D0` | documented | motion data window test: the entry's start / length (`0x008D7EB0` / `0x008D7F00`) in 60ths → frame passed / crossed |
| `0x00AA0920` | translated | create the navigation work `+0x7D8` (0x8A0 bytes) for a route (or the default `DAT_01D64500`) |
| `0x00AA09C0` | translated | navigation update toward a goal: re-path every 10 calls when blocked (`0x00A97B30`), arrival radius (or the node's), next node (`0x00C70730`) |
| `0x00AA0BA0` | translated | create the set work `+0x808` for a set / route |
| `0x00AA0C30` | translated | `BehaviorAppBase` +0xF4 ground info: the contact body's material (`+0x2C`) and its owner id (or 0x700000 for the stage) |
| `0x00AA0C90` | translated | `BehaviorAppBase` +0x48: pre-update, invincibility timer −1 frame (vfunc +0x328) |
| `0x00AA0CB0` | translated | `BehaviorAppBase` +0x50 post-update: sound, weapons, riding, the collision work's time `+0x170`, the motion frame into `+0x8B4`, pose when moved |
| `0x00AA0DE0` | translated | `BehaviorAppBase` +0x19C hit dispatch: with no hit bone (`+0x84` = −1) vfunc +0x1AC (hit effect), else vfunc +0x1A8 |
| `0x00AA0F30` | documented | add an object to its update group list (18 groups by `+0x604`; warning out of range) |
| `0x00AA1040` | documented | remove an object from its update group list |
| `0x00AA1290` | documented | register (thunk of `0x00AA0F30`) |
| `0x00AA12A0` | documented | unregister, vfunc +0x44, delete |
| `0x00AA12D0` | translated | `BehaviorBgBase` +0x44 cleanup (stage objects): loop SE stop and `<name>_se_setobj_stop`; hit volumes, proxy, body, effect `+0x888`, effect controllers, DRInfo work `+0x884`, `+0x9F4`, lock-on entries, child process; base cleanup |
| `0x00AA14B0` | translated | `BehaviorBgBase` +0x48 pre-update: when shown with a DRInfo work: its update and damage (`0x0092BCD0` / `0x0092B680`); destroyed → stop the loop SE and `<name>_se_setobj_stop` |
| `0x00AA15C0` | documented | `BehaviorBgBase` +0x50 post-update: riding; shown and moved: the body / proxy follow the model, or the keyframed proxy (`0x008F5990`) |
| `0x00AA1660` | documented | `BehaviorBgBase` +0x54 late update: the model follows the body / proxy, pose |
| `0x00AA16C0` | documented | `BehaviorBgBase` +0x60: flag 8 of `+0x4C0` from `0x00C1E240`, blink |
| `0x00AA16F0` | documented | `BehaviorBgBase` +0x16C detach (bodies back to dynamic / keyframed) |
| `0x00AA1760` | documented | `BehaviorBgBase` +0x174 detach and fall: proxy limits and velocity, state 3, effect-attr volume, 180-frame timer `+0x9F0` |
| `0x00AA18A0` | documented | `BehaviorBgBase` +0x178 detach and throw: as +0x174 with a stored velocity `+0x8C0` |
| `0x00AA1C50` | translated | `BehaviorWeapon` +0x44 cleanup: proxy, bodies `+0x8A0` / `+0x8A8`, base |
| `0x00AA1CE0` | translated | `BehaviorWeapon` +0x50 post-update |
| `0x00AA1D30` | translated | `BehaviorWeapon` +0x25C drop: notify rider / owner; else physics on, or a drop body with random velocity ±10 and spin ±1 (`0x00A99DC0`, 180) |
| `0x00AA2970` | translated | damage scale from the player's skill data (`0x96`, `0x00A8FE70`) when `+0xE80` |
| `0x00AA2A50` | documented | erase a 0x30-byte entry |
| `0x00AA3170` | documented | copy a 0x34-byte record |
| `0x00AA3680` | documented | `Behavior` +4: class info `DAT_01BE9C20` |
| `0x00AA3690` | documented | `Behavior` destructor body (caution / lock-on lists, buffer `+0x67C`, base `0x009F88E0`) |
| `0x00AA36F0` | translated | `Behavior` +0x64 motion bookkeeping (~200 callers): each map entry's frame `+0x28`, entries whose name no longer plays get `+0x2C` = 1 (the erase `0x00AA2A50` is unreachable: `+0x2C` is cleared right before the test); motion player passes (`0x00E3E620`, `0x00E22E40`, `0x00E3F050`); effect records bound to finished motions are stopped (`0x00A8C9F0`); effect-attr entries whose motion window ended are unregistered; the `FlagsTrack` words (`0x00A96270`) |
| `0x00AA3920` | documented | create the effect-attr list (250 entries) |
| `0x00AA39C0` | documented | create the hit-volume list (64 entries) |
| `0x00AA3A10` | translated | set the id `+0x380` of hit volumes by name |
| `0x00AA3A90` | translated | rebuild the hit-volume list |
| `0x00AA3CE0` | translated | set a value on hit volumes by name (`0x00D771D0`) |
| `0x00AA3EB0` | documented | create the constraint list `+0x7C4` (32 attach records; "Behavior::initializeConstraint failed.") |
| `0x00AA3F60` | documented | play a mapped motion with its map flags: `YTranslateEaseOff` (`+0x2C`, `0x008D7FD0`) → 0x10000, `ZTranslateEaseOff` (`+0x30`, `0x008D8010`) → 0x20000, 0x8000000 unless `+0x10` (`0x008D7DB0`), `mirror` (`+0x34`, `0x008D8050`) → 0x40 (the node keeps the flags at `+0x64`, `0x00E339B0`; bit 0x40 is the mirror test `0x00E3A1E0`); blend / start from `0x008D7E50` / `0x008D7DF0`; likewise `0x00AA41C0` / `0x00AA42D0` / `0x00AA43E0` ("not found AnimationMap.") |
| `0x00AA4080` | documented | play a mapped motion by map id (~2570 callers) |
| `0x00AA4120` | documented | play a mapped motion unless already playing (~260 callers) |
| `0x00AA41C0` | documented | play a mapped motion with its flags and a given blend |
| `0x00AA42D0` | documented | play a mapped motion with its flags and a given start |
| `0x00AA4520` | documented | make another object play a mapped motion of this one (paired motions; ~190 callers) |
| `0x00AA45F0` | documented | make another object play a mapped motion of a given object id |
| `0x00AA4940` | documented | play unless playing, with flag 0x8000000 (callers: the debris `0x005E5760`, ..) |
| `0x00AA4980` | documented | create the effect works: the effect-integration list (32), the effect controller array `+0x79C`, the custom controller `+0x798` (`EspCtrlCustomImpl`) |
| `0x00AA4AC0` | translated | `BehaviorAppBase` +0x64: thunk of `0x00AA36F0` |
| `0x00AA4D20` | documented | create the behaviour for a process (`0x00A98940`) |
| `0x00AA51D0` | translated | `BehaviorWeapon` +0x54 late update: id 100 → pose; with a drop body: the weapon follows it (or its bone 0), pose; deleted when hidden off-screen with `+0x87C` |
| `0x00AA52C0` | documented | weapon drop fade: state 1 → 2, the meshes fade 1/30 a frame, then 3 → body removed and the weapon deleted; the model follows the body |
| `0x00AA5700` | translated | bullet object init (caller `0x00ABBB30`): `_col.hkx` proxy, effect 0 at the object, kind 0x11 effect (`0x00ACB220`, 4.0, 0.5), a 0.7 m phantom (layer 6) on the bullet's room |
| `0x00AA5A70` | documented | copy a bullet description (two handle refs) |
| `0x00AA5B30` | documented | copy a bullet description (handle refs, second form) |
| `0x00AA6170` | documented | `BehaviorDatsu` +4: class info `DAT_01BE9CA8` |
| `0x00AA68C0` | documented | `cPl0000Weapon` +4: class info `DAT_01BE9DBC` |
| `0x00AA7000` | translated | behaviour destructor body (a class with nav / effect members) |
| `0x00AA7180` | documented | behaviour destructor body (one effect member) |
| `0x00AA78A0` | documented | `BehaviorDatsu` destructor body |
| `0x00AA8F60` | documented | reset a free-list pool of 16-byte nodes |
| `0x00AA9010` | documented | `Behavior` destructor |
| `0x00AA9080` | documented | create both hit lists (250 effect-attr, 64 hit volumes) |
| `0x00AA9120` | documented | is an object among the attacks touching this one (`0x00A93220`, 32 max) |
| `0x00AA91C0` | documented | create the motion slots (16) and load the animation map `+0x75C` (`0x008D7570` by id) |
| `0x00AA9280` | documented | play a mapped motion with its own blend |
| `0x00AA92C0` | documented | start an effect by id on the object (`0x004039A0`, `0x00A963E0`; ~100 callers) |
| `0x00AA94C0` | partial | `BehaviorBgBase` +0x40 stage object init: base init; keyframed flag from `InstallationFixed`; collision `_col.hkx` (also ids 0x71000..0x71005); `_DRInfo.bxm` → the DRInfo work `+0x884` (`0x0092B4E0`) and an effect work `+0x888`; `_param.bxm`: `Carry` (carriable, hit lists), `CutZanMode` (`+0x8AC`: cut only by forced requests), `NeedlessApplyRigidBody`, `InstallationKeyframed` (bodies keyframed with their mass), `RideCheckActivate`, `AutoSePlay` (`<name>_se_setobj_play` loop), `ZanTargetDisp` with `ZanTargetRad` (10), `ZanTargetEnableRange` (3.0), `ZanTargetHomingRange` (1.0) → a Zandatsu target marker and its lock-on entry, `EnemyNoBreak`; per-id tweaks (0xE0056, 0xE0047 mass 50, 0xD0700 hides `Monitor_On`, flag 0x800000 for a list of ids, 0xD0300 no shadow); `_sco.bxm` scouting data; `0x009880B0` for stage id ranges |
| `0x00AA9D00` | documented | `BehaviorWeapon` +0x4C update: hit-stop timers, the drop fade (`0x00AA52C0`) or vfunc +0x64 for id 100 |
| `0x00AABB70` | documented | `Em0010` +0x140: 4.8 when `0x00B34D30` / `0x00B34D50`, else 4.0 |
| `0x00AABBA0` | documented | `Em0010` +0x144: 4.92 or 4.1 (same tests) |
| `0x00AABBE0` | documented | `Em0010` +0x1E0: shadow work `+0x370` words 0 / 1 |
| `0x00AABC10` | documented | `Em0010` +0x278: action 0xA0001 (heavy hit) |
| `0x00AABC30` | documented | `Em0010` +0x1E8: effect controller `+0x12F0` fade 10 |
| `0x00AABC60` | documented | `Em0010` +0x1EC: effect controller `+0x12F0` fade 10 |
| `0x00AABC90` | documented | `Em0010` +0x1E4: shadow work words 0 / 0 when alive |
| `0x00AABCC0` | translated | `Em0010` destructor body (members) |
| `0x00AAC060` | documented | `Em0020` +4: class info `DAT_01B34C30` |
| `0x00AAC070` | translated | `Em0020` destructor body |
| `0x00AAC1C0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x138: returns 0 |
| `0x00AAC1D0` | documented | bullet +0x24: `+0xF20` |
| `0x00AAC700` | translated | bullet class destructor body |
| `0x00AAE1A0` | documented | `Em0200` +4: class info `DAT_01BE9CC0` |
| `0x00AAE1B0` | documented | `Em0200` +0x20C: 5.0 |
| `0x00AAE1C0` | documented | `Em0200` +0x17C: returns 0 |
| `0x00AAE1D0` | documented | `Em0200` +0x1DC: returns 0 |
| `0x00AAE1E0` | translated | `Em0200` destructor body |
| `0x00AAE620` | documented | `Em020a` +4: class info `DAT_01B34F80` |
| `0x00AAE630` | documented | `Em020a` +0x20C: 5.0 |
| `0x00AAE640` | documented | `Em020a` +0x17C: returns 0 |
| `0x00AAE650` | documented | `Em020a` +0x1DC: returns 0 |
| `0x00AAE660` | translated | `Em020a` destructor body |
| `0x00AAEFD0` | documented | `Em0030Wire` +4: class info |
| `0x00AAF310` | documented | `cPl0000SaiWeapon` +4: class info |
| `0x00AAFF30` | translated | `Ba0012` constructor (six handles, an effect controller) |
| `0x00AAFF90` | documented | `Ba0012` +4: class info `DAT_01B34B04` |
| `0x00AB61B0` | not R-00 | `BulletBaseDLC` +4: class info (DLC) |
| `0x00AB66E0` | documented | `BehaviorDatsu` destructor |
| `0x00AB6990` | documented | `Em0020` destructor |
| `0x00AB6BE0` | documented | `cRayArmor` +4: class info `DAT_01BE9CD8` |
| `0x00AB74E0` | documented | `Em0200` destructor |
| `0x00AB7570` | documented | `Em020a` destructor |
| `0x00AB7970` | documented | `Em0030Wire` destructor |
| `0x00AB7BA0` | documented | `cEm0010Weapon` destructor |
| `0x00AB7C10` | documented | `cEm0010Magazine` destructor |
| `0x00AB7C80` | documented | `Em0010WeaponShield` destructor |
| `0x00AB7CF0` | documented | `cPl0000Weapon` destructor |
| `0x00AB7D10` | documented | `Em0010RPGBullet` destructor |
| `0x00AB7D80` | translated | `cPl0000SaiWeapon` destructor |
| `0x00AB8D90` | translated | `Ba0012` destructor |
| `0x00ABA990` | not R-00 | `BulletBaseDLC` destructor (DLC) |
| `0x00ABABD0` | documented | `cRayArmor` destructor |
| `0x00ABAD90` | translated | create the attack work `+0x644` (0x3C bytes, scale 1, ids −1) and the 16-entry hit pool `+0x648` (caller `0x00AC2180`, `0x00C02660`) |
| `0x00ABAEC0` | partial | collect the attacks of hit volumes with an id (~5 callers): for each active attack of each volume: an attack record (power 0.01 default, layer 0xB, the volume's two points and radius, the attacker, its direction to the target → yaw; the player's skill damage scale for class `0x01BE9C3C` with `+0xE80`) appended to the list (0x150 bytes each) |
| `0x00ABBB30` | not R-00 | `BulletBaseDLC` kind 0x11 update (thrown projectile: spin, 120-frame life, contact → explode) (DLC class, caller `0x00AC31B0`) |
| `0x00ABC750` | documented | instruction array release |
| `0x00ABC7C0` | documented | collision pointer array release |
| `0x00ABC930` | documented | instruction array allocate (n × 0x40) |
| `0x00ABCA20` | documented | collision pointer array allocate (n × 4) |
| `0x00AC0A70` | translated | `Pl0000` +4: class info `DAT_01BE9DB8` (the player class) |
| `0x00AC0A80` | documented | `Pl0000` +0x338: action 0 or 1 (idle) |
| `0x00AC0AA0` | documented | `Pl0000` +0x1FC: `+0x2668` |
| `0x00AC0AB0` | documented | `Pl0000` +0x350: action 0x5E with step < 4 |
| `0x00AC0AD0` | documented | `Pl0000` +0x354: action 0xD0 |
| `0x00AC0AE0` | documented | `Pl0000` +0x358: action 0xB7 or 0xBD |
| `0x00AC0B00` | documented | `Pl0000` +0x35C: action 0xC9, 0xCB or 0xD1 |
| `0x00AC0B30` | documented | `Pl0000` +0x360: actions 0xB7..0xBA / 0xBD..0xBF with step ≤ 1 |
| `0x00AC0B80` | documented | `Pl0000` +0x364: returns 0 |
| `0x00AC0B90` | documented | `Pl0000` +0x36C: action in 0x7C..0x88 |
| `0x00AC0BB0` | documented | `Pl0000` +0x370: falling (velocity y < 0) and the proxy airborne test (`0x008E2740`) |
| `0x00AC0BE0` | documented | `Pl0000` +0x374: no `+0x1410` and action in 0x82..0x88 |
| `0x00AC0C10` | documented | `Pl0000` +0x378: no `+0x1410` and action in 0x7C..0x81 |
| `0x00AC0C40` | documented | `Pl0000` +0x37C: action 0x60 |
| `0x00AC0C50` | documented | `Pl0000` +0x17C: returns 0 |
| `0x00AC0C60` | documented | `Pl0000` +0x27C: target point = position + 1.4 m up |
| `0x00AC0C90` | documented | `Pl0000` +0x314: gravity off (`+0x884` = 0, proxy `+0x104` = 0) |
| `0x00AC0CC0` | documented | `Pl0000` +0x318: gravity on (proxy `+0x104` = 1, its vertical speed reset) |
| `0x00AC0D00` | documented | `Pl0000` +0x3E4: surface 8 → `+0x2BAC` = −1 |
| `0x00AC0D20` | documented | `Pl0000` +0x224: `+0x3444` = 1, `+0x3448` / `+0x344C` |
| `0x00AC0D60` | documented | `Pl0000` +0x270: `+0x392C` |
| `0x00AC0D70` | documented | `Pl0000` +0x3E8: returns 0 |
| `0x00AC0D80` | documented | `Pl0000` +0x3F0: `+0x53EC` = 1 |
| `0x00AC13C0` | replaced | `Pl0000` destructor body (Havok collectors, members) |
| `0x00AC1EE0` | translated | create the instruction list (32) and the signal work `+0x638` |
| `0x00AC1F70` | translated | free the attack work and the hit pool |
| `0x00AC2010` | translated | create the collision list `+0x7B8` (128 pointers) |
| `0x00AC2080` | translated | collect attacks into the object's list `+0x678` (~105 callers) |
| `0x00AC31B0` | not R-00 | `BulletBaseDLC` +0x300: kind 0x11 update (DLC) |
| `0x00AC3220` | translated | instruction array destructor |
| `0x00AC3280` | translated | collision pointer array destructor |
| `0x00AC35D0` | translated | `Pl0000` destructor |
| `0x00AC4140` | translated | `BehaviorEmBase` +0x30: base +0x30, the model work's id `+0xB0` = `+0xAB8` |
| `0x00AC4160` | translated | report to the HUD manager (`0x00C1B9A0` vfunc +0x34 with 0) |
| `0x00AC4190` | translated | `BehaviorEmBase` +0x50: base post-update, vfunc +0x128 |
| `0x00AC41B0` | documented | `BehaviorEmBase` +0x31C enemy gravity: proxy gravity on; unless `+0x884`: rising: speed −= g × 0.9 × dt (landing clears the jump flag `+0xA20`, timer `+0xA28`); falling: × 0.05 while the hang timer runs, else 1.1, times the decay; grounded → velocity y 0, `+0x8A0` = 1; horizontal velocity × 0.7 on the ground; moved through the proxy (`0x008E0C00`) |
| `0x00AC4490` | documented | distance / angle to the target `+0xA84`: squared distance, horizontal, height delta, yaw delta and their absolutes |
| `0x00AC45B0` | translated | the player (process from `0x00C13920`; ~100 callers) |
| `0x00AC46D0` | documented | `+0x4A8` bit 31 |
| `0x00AC4710` | translated | set a route on the set work (by the object's route set `+0xB9C` or the default) |
| `0x00AC4770` | documented | `DAT_01BEA074` bit 15 |
| `0x00AC4780` | translated | difficulty (`0x009C4BF0`; ~310 callers) |
| `0x00AC4790` | translated | difficulty value from the class data (`+0x754` vfuncs by difficulty 0 / 2 / 3 / 4) |
| `0x00AC4820` | translated | difficulty value from the class data, second set (`+0x754` vfuncs +0x60 / +0x68 / +0x70 / +0x78 by difficulty) |
| `0x00AC48E0` | documented | HUD manager vfunc +0x4C |
| `0x00AC48F0` | translated | bone on screen within the centre half of the viewport |
| `0x00AC4B50` | translated | `BehaviorEmBase` +0x248: vfunc +0x360 |
| `0x00AC4B90` | translated | `BehaviorEmBase` +0x228: not flag 0x1D |
| `0x00AC4BA0` | documented | `BehaviorEmBase` +0x33C: cut piece class 0x42000 |
| `0x00AC4BB0` | documented | `BehaviorEmBase` +0x340: `+0xA48` = 0 (cut request done) |
| `0x00AC4BD0` | translated | end the child process |
| `0x00AC4C70` | translated | material-swap texture by mode 0 / 1 / 2 |
| `0x00AC4D60` | documented | test a bit of the `+0xD94` bitset |
| `0x00AC4F70` | documented | `+0xA34` = −1 |
| `0x00AC5020` | documented | `+0xA1C` = 1 with two values |
| `0x00AC5490` | translated | `BehaviorPartsModel` +0x4C: resolve the parent object |
| `0x00AC54E0` | translated | `BehaviorPartsModel` / `cRayLeftHand` +0x50 post-update |
| `0x00AC5540` | translated | `BehaviorPartsModel` +0x54: sync the bodies to the model |
| `0x00AC55A0` | translated | proxy vfunc +0x114 |
| `0x00AC55C0` | translated | thunk: proxy enable |
| `0x00AC5700` | documented | attach to a bone with an offset |
| `0x00AC5790` | translated | `Wpc001` / `Wpb004` +0x118: the model work |
| `0x00AC57B0` | translated | `BehaviorBalkan` / `Pl1500Knife` +0x50: follow the owner's bone |
| `0x00AC5880` | translated | `BehaviorBalkan` / `Pl1500Knife` +0x54 late update |
| `0x00AC58F0` | translated | `Wpc001` / `Wpb004` +0x310: path ray (`0x00C770C0`) |
| `0x00AC59C0` | translated (`ObjAc::wp_effect_attr_post`) | `Wpc001` / `Wpb004` +0x318 |
| `0x00AC59F0` | translated | `Wpc001` / `Wpb004` +0x31C |
| `0x00AC5AA0` | documented | bullet kind 0x36 second step: request action 100 |
| `0x00AC5BA0` | documented | bullet kind 0x3A update (dispatch `0x00AE8970`) |
| `0x00AC5C10` | translated | `Wpc001` / `Wpb004` +0x324: empty |
| `0x00AC5C40` | translated | the player (caller the bullet kind 4 `0x00AD97E0`) |
| `0x00AC5C60` | translated | `Wpc001` / `Wpb004` +0xC8 |
| `0x00AC5CE0` | documented | `Wpc001` / `Wpb004` +0x1B8: piece class 0x4200B |
| `0x00AC5E20` | translated | player test (`0x00B7E570`) |
| `0x00AC5EA0` | translated | path ray toward a point (caller `0x00AE0640`) |
| `0x00AC66D0` | translated | `BehaviorDatsu` +0x48: empty |
| `0x00AC6F30` | translated | request action 1 |
| `0x00AC6FC0` | documented | stop an effect by kind |
| `0x00AC7150` | translated | RTTI test for class `0x01DC526C` |
| `0x00AC7700` | translated | `BehaviorEmBase` +0x64: `0x00A99040`, then the motion bookkeeping `0x00AA36F0` unless culled with `+0xB28` (`obj_base_ac4::em_64`) |
| `0x00AC7740` | translated | `BehaviorEmBase` +0x50: with `+0xB24` and no `+0xB08` the `+0xB20` attr is unregistered and (unless `0x009FD880`) the model `+0x54` = 1; `0x00A93170`, `0x00AA15C0` (`obj_base_ac4::em_b24`) |
| `0x00AC7C10` | partial | `BehaviorEmBase` +0x40 enemy init: base init (`0x00A98340`); flags `+0x364` bit 0x100000; the collision list; time group 2; locator `0xF00` flag 0x1000; hit points 100 (`0x00A8EDF0`); effect-attr list (8); `+0x894` −0.01 / `+0x8A8` 0.01; vfunc +0x314 (gravity off); `+0xA28` −1; effect works; the attack work and hit pool (`0x00A8D280`), lock-on parts (`0x00A7C950`); the caution work (`0x009FD240`) unless flag 2 of `+0x4C0`; datsu ids −1 |
| `0x00AC7E90` | translated | `BehaviorEmBase` +0x48 pre-update: the player (as `BehaviorAppBase`, class `0x01BE9C24`) into `+0xA84` / `+0xA88`; time scale `+0x910`; flag 0x15 → hit pool; vfunc +0x32C; the hit work's time; flag 0x18 off → the two neck / eye aim angles (`0x00A92B10`); the caution update (`0x00C3DAC0`); base pre-update |
| `0x00AC8050` | translated | `BehaviorEmBase` +0x128: copy the position into the shadow work `+0x900` and update it (`0x00A9F960`) |
| `0x00AC80A0` | documented | motion step with a root-motion scale: scale the motion player `+0xE4..+0xEC` by the first argument, motion bookkeeping, then the yaw change scaled by the second (~2600 callers) |
| `0x00AC8120` | translated | the player as `Pl0000` (class `DAT_01BE9DB8`) or 0 |
| `0x00AC8170` | documented | `+0x4C0` bit 4 of an object |
| `0x00AC8190` | translated | player vfunc +0x354 (action 0xD0) |
| `0x00AC81F0` | translated | player screen position of a point (`0x00BC3C20`, offset 0) |
| `0x00AC8270` | translated | player screen position of a point (offset 2.0) |
| `0x00AC82F0` | translated | player vfunc +0x32C (busy) |
| `0x00AC8350` | translated | player busy test `0x00B8C050` |
| `0x00AC8410` | translated | player test `0x00B8BB10` |
| `0x00AC84D0` | translated | class data int vfunc +4, overridden by the difficulty value |
| `0x00AC8520` | translated | class data int vfunc +8, overridden by the second difficulty set |
| `0x00AC8570` | translated | class data float vfunc +0x34, overridden by the difficulty value |
| `0x00AC85C0` | translated | class data float by kind 5..8 (vfuncs +0x34 / +0x3C / +0x44 / +0x4C), overridden by the difficulty value |
| `0x00AC8660` | translated | class data int by kind 0..4 (vfuncs +0x24 / +0x2C / +0x7C / +0x84 / +0x8C), overridden by the difficulty value |
| `0x00AC8930` | translated | `BehaviorEmBase` +0x360: room of the parent (or `+0x4F0`) |
| `0x00AC89D0` | documented | the `BehaviorEmBody` (class `0x01BE9CA0`) this object stands for (parent handle), else 0 (~160 callers) |
| `0x00AC8A30` | translated | model work `+0x330` of the body object or this one |
| `0x00AC8A50` | translated | model work word `+0xCC` (body object or this one) |
| `0x00AC8A80` | translated | attach-list helper `0x009F8AE0` on this object and its `BehaviorEmBody` |
| `0x00AC8AB0` | translated | attach-list helper `0x009F8B10` on this object and its `BehaviorEmBody` |
| `0x00AC8AD0` | translated | effect start `0x00A8C640` on the body object or this one |
| `0x00AC8B20` | translated | attach list `0x00A9E060` on the body object or this one |
| `0x00AC8B80` | translated | detach `0x00A9E0D0` on the body object or this one |
| `0x00AC8BB0` | translated | attached object by id on the body object or this one |
| `0x00AC8BE0` | translated | attach record word on the body object or this one |
| `0x00AC8C70` | translated | attach record of an object on the body object or this one |
| `0x00AC8D00` | documented | cut request (`0x00A8E5D0`) with `+0xA48` = 1, through the body object when there is one |
| `0x00AC8D40` | translated | shadow work `+0x370` value (`0x00A1ABE0`), body object or this one |
| `0x00AC8D80` | documented | shadow work entry n (0xC bytes) word 0 = value |
| `0x00AC8DD0` | translated | shadow work value (`0x00A1BD80`) |
| `0x00AC8E10` | translated | cut on / off (was noted as shadow on / off; 2026-10-19): writes the cut control's (`+0x370`, owner's when `0x00AC89D0`) cut-off word 0 = arg; arg 0 sets `+0x364` 0x400000, non-zero clears it. Word 0 ≠ 0 makes `0x00A1B020` refuse every unforced cut; 0x400000 is read only by the mesh pass selection `0x00A18040` (draw pass 0x40 / 0x1B). `mgrr_cut::permit`, `obj_base_ac` |
| `0x00AC8EB0` | documented | shadow work words 1 / 2 |
| `0x00AC95D0` | documented | after a 3-frame wait, pass a frame counter `+0xBF4` (wraps at 10000) to `0x00C45FD0` each frame |
| `0x00AC9720` | translated | store the set position (`+0x494` / `+0x498`) and up to two route handles (`+0xA6C`, `+0xA74`) (callers `Em0010_startup` `0x00B53390`, `Em0030` `0x00B722B0`) → `obj_base_ad3::set_route` |
| `0x00AC9900` | translated | `BehaviorEmBase` +0x2F8: debug print of the object id, `+0x6BC` = 1, end (`0x009FDDE0`) → `obj_base_ad3::debug_delete` |
| `0x00AC9CF0` | translated | `BridgeRun` blend node with three motions at −1 / 0 / +1 (caller `0x00BCB5B0`) → `obj_base_ad3::bridge_run` |
| `0x00AC9D90` | translated | play an event motion `%s_%04x.mot` (seq `0x0165BFBC`) at a start frame (frames / 60); the player also plays `ET0002_%04x.mot` on his event object; warning for ids ≥ 0xD00 not found (callers `0x00BCB5B0`, `0x00BEC620`, `0x00C7E8A0`) → `obj_base_ad3::play_event_motion` |
| `0x00ACA490` | translated | `BehaviorPartsModel` +0x40 init: base, effect works, a `_col.hkx` proxy (keyframed), the default motion (blend 0.2), vfunc +0x64 → `obj_base_ad3::parts_model_init` |
| `0x00ACA650` | translated | `BehaviorPartsModel` +0x44 cleanup: 16 bodies `+0xA0C`, the proxy, effects, base cleanup → `obj_base_ac2::parts_model_cleanup` |
| `0x00ACA6B0` | translated | `BehaviorPartsModel` / `cRayLeftHand` / `cEm0010Magazine` +0x32C pose: follow the parent (or its bone `+0xA50`) when `+0xA4C` bit 0; copy each bone's matrix from the parent's same bone (bit 1 off), with `+0xA54` also the local transforms; sync the proxy and bodies → `obj_base_ac2::PartsModel::pose_follow` |
| `0x00ACA930` | translated | `BehaviorPartsModel` +0x1B4: resolve the parent and call its vfunc +0x1B4 with this id → `obj_base_ac2::parts_model_parent_pose` |
| `0x00ACABD0` | translated | `BehaviorBulletBase` / `Pl1500Knife` +0x40 bullet init: base init, caution work, lock-on parts, 4-entry collision list, hit pool, time group 3, effect works, kind `+0x930` = 0x3A, `+0x120C` = 100; HUD for ids 0x310A1 / 0x31011 / 0x31013 → `obj_base_ac2::Bullet::init` |
| `0x00ACAD60` | translated | `BehaviorBulletBase` +0x4C update: base, the kind's vfunc +0x304 unless kind −1, a target handle copy → `obj_base_ac2::Bullet::update_4c` |
| `0x00ACADB0` | translated | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x320: hit volume kind 8 (radius 0.1, angle π/2) on the bullet → `obj_base_ac2::Bullet::hit_volume_kind8` |
| `0x00ACAE60` | documented | bullet ended (`+0xF10`, or deleted) |
| `0x00ACAE80` | documented | copy a bullet description record |
| `0x00ACAF30` | translated | bullet attach to a bone of a carrier: id, carrier `+0x1208`, world matrix from the bone, vfunc +0x31C, kind 0x37 → `obj_base_ad3::attach_to_carrier` |
| `0x00ACB020` | documented | bullet hit volume: kind 0x1E on the room, length 1.5 × size, radius, a capsule along −Z of half the size (callers the bullet kinds) |
| `0x00ACB110` | translated | bullet hit volume (sphere form) with a radius → `obj_base_ac2::Bullet::sphere_volume` |
| `0x00ACB190` | translated | bullet sound / tracking marker: `+0x6EC` = 1, a marker (`0x00C151F0` kind 4) at the bullet, kept in `+0xF30` (mode 2) → `obj_base_ac2::Bullet::marker` |
| `0x00ACB220` | documented | bullet attack record `+0xF40`: attacker, kind, flags 0x10100000 / 0x2000000, power, scale (1 when power > 1), hit pool 10, attack id 5, room |
| `0x00ACB360` | translated | bullet off-screen ray ("BulletOutscreen", `0x0090FA30`) → `obj_base_ac2::Bullet::outscreen` |
| `0x00ACB3A0` | translated | bullet kind setup: sphere hit 0.5, an effect-attr volume, `0x20040`'s motion played, marker 400 (caller `0x00AD0F70`) → `obj_base_ad::Shot::setup_sphere_motion` |
| `0x00ACB5C0` | documented | bullet kind setup: capsule 0.2 / 0.05, marker 400, attack by kind (0xE: power 3, scale 0.5, flag 0x800; 0xF: power 2, 0.5, flag 0x10; else 3, 2), position 0.3 m back (caller `0x00AD7100`) |
| `0x00ACB750` | documented | bullet kinds 0x11 / 0x29 second step: action 2 when alive and `+0xC00` |
| `0x00ACB780` | translated | bullet kind setup: random `+0xA34`, effect-attr kind 0xE, size 20 (kind 0xBD, `+0x111C` = 1) or 2.2, scale 3 for parent class 0x20600 else 1 (caller `0x00AD1950`) → `obj_base_ac2::Bullet::setup_carried_laser` |
| `0x00ACB910` | translated | rocket setup: capsule 2.0 / 0.3, effect-attr volume (2.0, 0.5), `_col.hkx` proxy (layer 7, filter bits 0x20 / 8), marker 400, attack power 2 / 0.1, a 0.7 m phantom from −2.3 to 2.3 m (caller `0x00AE5AD0`) → `obj_base_ad::Shot::setup_rocket` |
| `0x00ACBBE0` | translated | bullet setup: capsule 1.0 / 0.1 (caller `0x00AD8570`) → `obj_base_ac2::Bullet::setup_capsule_1` |
| `0x00ACBC40` | translated | bullet setup unless kind 3: capsule 2.0 / 0.3, effect-attr volume, marker 400 → `obj_base_ac2::Bullet::setup_capsule_attr` |
| `0x00ACBD90` | translated | bullet setup: effect-attr volume (2.0, 0.5), marker 400 (callers `0x00ADA800`, `0x00AD97E0` kind 4) → `obj_base_ac2::Bullet::setup_attr` |
| `0x00ACBE80` | translated | bullet setup: capsule 2.0 / 0.3, effect-attr volume, marker 400 (caller `0x00ADAA00` pod bullet) → `obj_base_ac2::Bullet::setup_pod` |
| `0x00ACBFC0` | translated | bullet setup: hit volume kind 1 with 0.1 (caller `0x00AD1980`) → `obj_base_ac2::Bullet::setup_kind1` |
| `0x00ACC070` | documented | bullet kinds 0x2D / 0x2E / 0x31 / 0x32 second step: action 2 when `+0xC00`, alive |
| `0x00ACC0A0` | translated | bullet end (~40 callers): HUD off, off-screen ray released, effects stopped (`0x00EAA6E0`), its two loop sounds stopped with their fade (3.0 default), hit lists, proxy, body, phantom, marker → `obj_base_ac2::Bullet::end` |
| `0x00ACC200` | translated | bullet silence: `+0xF24` = 0, HUD off, effects and loop sounds stopped, marker → `obj_base_ac2::Bullet::silence` |
| `0x00ACC2F0` | translated | bullet fade out: effects and the sound stopped, hit lists freed, `+0xD98` frames with step 1/n (≥ 0.01), hidden unless kept; proxy / body / phantom freed → `obj_base_ac2::Bullet::fade_out` |
| `0x00ACC6E0` | translated | bullet attached to its carrier (`+0x1200`): an "esp103" ray from the carrier's bone; a hit makes an effect-attr call (every 3 frames); the matrix from the carrier bone; aims the yaw / direction at the target (`+0x870`, 1.2 × beyond, 2 m lift when close), vfunc +0x24 counts down `+0xD80` → `obj_base_ac2::Bullet::follow_carrier` |
| `0x00ACCBC0` | translated | bullet +0xD8 physics on / off: proxy dynamic, filter bit 0x20, the body handle → `obj_base_ad3::bullet_physics` |
| `0x00ACCCC0` | partial | bullet physics on / off with the `_hvk_hontai` / `_hvk_smoke` bodies (layer 0x18) → `obj_base_ad3::bullet_physics_bodies` (open: pairing of the hvk_smoke / 0 stack words with vfunc +0x10C(0x18) inferred) |
| `0x00ACCEF0` | documented | `BehaviorBulletBase` +4: class info `DAT_01BE9C94` |
| `0x00ACCF00` | translated | `BehaviorBulletBase` destructor → `obj_base_ac2::bullet_destroy` |
| `0x00ACCF70` | translated | bullet explosion attack volume: 1.25 × 1.25, 0.5, flags 0x400000 / 0x1000C0, ids 0x141, 100 / 100, 0x14, 0x500 (`0x00A94010`) → `obj_base_ad::explosion` |
| `0x00ACD060` | translated | bullet kind setup: random `+0xA34`, effect-attr kind 0xE capsule of the model scale (caller `0x00AD23E0`) → `obj_base_ac2::Bullet::setup_kind_e` |
| `0x00ACD0D0` | translated | bullet kind 0x3D second step: contact: the pending hit (`+0xC00`) or a ray from the last to the current position (`0x00907560`): an effect at the point, the hit record (yaw / pitch of the normal), vfunc +0x318, effect 0x65, bullet end → `obj_base_ad::Shot::second_3d` |
| `0x00ACD520` | documented | copy a bullet launch record (description, matrices, attack record `0x00ACAE80`) |
| `0x00ACDC90` | documented | create a `BehaviorEmBody` (class `0x01BE9CA0`) for a process: owner handle, room, collision flags `+0x840` / `+0x844` copied (caller `0x00ACF600`) |
| `0x00ACDEA0` | documented | the parent as `BehaviorEmBase` (class `0x01BE9C78`) or 0 (~45 callers) |
| `0x00ACE300` | documented | delete once (`+0x61C`), warning when the process is gone (1 of 4 copies, caller `0x00AD3010`) |
| `0x00ACE350` | documented | delete once (2 of 4) |
| `0x00ACE3A0` | documented | delete once (3 of 4) |
| `0x00ACE3F0` | documented | delete once (4 of 4) |
| `0x00ACE6C0` | documented | `BehaviorEmBase` +0x20 hide: base, vfuncs +0xC8 / +0xD0 off, the body object too |
| `0x00ACE700` | documented | `BehaviorEmBase` +0x1C show: base, vfuncs +0xC8 / +0xD0 on, the body object too |
| `0x00ACE740` | partial | `BehaviorEmBase` +0x1C0 cut piece from a source: process ids, the body object; per class the motion data of the parent (0x20010 / 0x20050 / 0x20140.. → `0x20012` + `0x2014F` / `0x2015F`, 0x20030.. → `0x2003F`, 0x20071 / 0x20081 their parent's); the model work flag; copies from the source enemy (`+0x4E4`, its vfunc +0x1D8 → +0x1D4, flag 31 of `+0xD44` → lock-on, the hit lists, the datsu ids `+0xA30`.., `+0x4A8`, `+0xA58`); vfunc +0x334 → `obj_base_ad3::cut_piece` (open: process-id moves, vfunc +0x1D8/+0x1D4, flag-31 detach, +0xAB0 copy and vfunc +0x334 left to the host; hidden source arg) |
| `0x00ACEC90` | documented | `BehaviorEmBase` +0x44 cleanup: aim angles, the child process, the buffer `+0x67C`, hit lists, attached objects, proxy, effects, two rays `+0xA5C` / `+0xA60`, `+0xD80`, base cleanup |
| `0x00ACED80` | documented | `BehaviorEmBase` +0x4C update: deleted when its body object is gone; unless paused (`DAT_01BEA070` bit 29): frame time, distance to the target, hit-stop timers, the push velocity `+0x980` added to the position and decayed (`0x00FDC1F0`), vfunc +0x31C (gravity), flag 7 → hit pool, flag 0x27 → HUD |
| `0x00ACEE90` | translated | `BehaviorEmBase` +0x54 late update: flag 0x25 → warp by the root bone's offset `+0x860`; flag 0x24 → move by the root motion (`0x00A8CE90`) through the proxy (`0x00A12310`) unless the player is busy; base late update → `obj_base_ad3::em_late_update` |
| `0x00ACF0B0` | documented | bit 4 of `+0x4C0` of a process |
| `0x00ACF150` | documented | `BehaviorEmBase` +0x1AC hit effect on the body object or this one (`0x00A96C00`) |
| `0x00ACF190` | documented | `BehaviorEmBase` +0x1A8 hit effect by attribute on the body object or this one (`0x00AA07C0`) |
| `0x00ACF600` | documented | split into a `BehaviorEmBody` when `+0x4C0` bit 1 and no shadow model: create it (`0x00ACDC90`), `+0xA58` = 1, caution work, room, `+0xA50` = 1, owner ids |
| `0x00ACFB40` | documented | `BehaviorBulletBase` / `Pl1500Knife` +0x44 cleanup: the effect controller fades, two rays, the sound work, the buffer, the second effect controller, hit lists, proxy, body, phantom, marker, two phantom lists, effects, the child process, HUD (`0x00CD4630`), base |
| `0x00ACFCB0` | documented | `BehaviorBulletBase` +0x48 update: frame time, base pre-update; alive: vfunc +0x300 (the kind's update) or silence once when stopped; fading (`+0xDA4`): count down `+0xD98`, mesh alpha down by the step, ended → bullet end; the phantom's overlap update |
| `0x00ACFE20` | translated | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x314: start the bullet's loop sound (`0x00C771B0`) at its bone or stored point, sound id `+0x90C`, emitter flag 0x40 and position → `obj_base_ad3::bullet_loop_sound` |
| `0x00AD0020` | translated | create a "bullet" object (`0x00A82090`), attach to a bone with an offset, kind 0x3A (~6 callers) → `obj_base_ad3::spawn_bullet` |
| `0x00AD09E0` | partial | (port: RAY's lasers play the bullet's `ShotEstId` em0200 EST 5) create a bullet carried by an object (`0x00ACAF30`) at a launch point (`+0x120`) (callers RAY / `Em0200` `0x005515F0`, `0x0054C680`, ..) |
| `0x00AD0A90` | documented | bullet stop: effect controller fade 30, loop sounds stopped (fade 3), fade out over 30 frames (~30 callers) |
| `0x00AD0B70` | partial | bullet kinds 0 / 8 / 0x1D / 0x1E / 0x3E second step (`0x00AE2910`): contact (with an explosion attack for kind 0x1E): the pending hit or a ray from the last position: effect at the point, hit record, vfunc +0x318, effect 0x65, end → `obj_base_ad::Shot::second_contact` (open: kind 0x1E ray branch: +0x1050 store word order unverified (Ghidra shows it shifted by one word)) |
| `0x00AD0F70` | partial | bullet kind 0x33 update (dispatch `0x00AE8970`): target = the target object's bone + offset; steps 0 setup (10 frames, `0x00ACB3A0`), 1 / 2 wait the launch motion then `0x20040`'s motion, 3 fly (speed `+0xB90` decayed + 0.01 × dt, homing below 15 frames left, trail), 4 fly with spin (0.03 × dt, roll 3° a frame, homing after 5 frames), 5 end → `obj_base_ad2::update_33` (open: cruise homing test word (local target z) and its angle inferred) |
| `0x00AD15E0` | translated | bullet kind 0x1C second step: contact (plain form) → `obj_base_ad::Shot::second_1c` |
| `0x00AD1950` | partial | bullet kind 0x37 second step (carried, `0x00ACAF30`): setup once (`0x00ACB780`), then follow the carrier (`0x00ACC6E0`) |
| `0x00AD1AD0` | translated | bullet kind 0xC second step: pending hit → effect at the point, effect 0x65, end, `+0xF10` / `+0x4E4` = 1 → `obj_base_ad::Shot::second_c` |
| `0x00AD1C80` | translated | bullet kind 0x2A second step: vfunc +0x128, end when a hit is pending → `obj_base_ad::Shot::second_2a` |
| `0x00AD1CE0` | translated | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x1A4 hit by: store the hit point / normal (`+0xC10` / `+0xC20`), pending; kind 0x27 stops its effect; with flag 0x2000 (kind ≠ 0x1D): deflected — warp to the point and a full cut request `0x00A8E640`; else vfunc +0x324 → `obj_base_ad::Shot::hit_by` |
| `0x00AD1E00` | documented | bullet ray step (~12 callers): from the last to the current position (`0x00907640`); rigid bodies along the way pushed (`0x0092FD20` by distance × `+0xBF8` or `0x00930150` by velocity, `+0xBF4` mode); first contact not flagged 0x100 (or with 0x400000, or while the player is busy): hit point / normal out, the hit record with the target and its bone, vfunc +0x318, explosion attack, radar event 4 |
| `0x00AD22A0` | translated | bullet kind 0x23 second step: alive and the ray step hits (or a pending hit) → fade out over 180 frames, ended, explosion volume (`0x00ACCF70`) on a ray hit → `obj_base_ad::Shot::second_23` |
| `0x00AD2300` | translated | bullet kinds 0x21 / 0x22 second step: as kind 0x23 → `obj_base_ad::Shot::second_21` |
| `0x00AD2360` | translated | bullet kind 0x24 second step: as kind 0x23 without the alive test → `obj_base_ad::Shot::second_24` |
| `0x00AD23B0` | translated | bullet kind 0x3C second step: ray hit (or pending) → action 4 while below 3 → `obj_base_ad::Shot::second_to_step4` |
| `0x00AD23E0` | translated | bullet kind 0x3D update: step 0 setup (`0x00ACD060`); step 1 velocity `+0x920` + gravity `+0xB94` on y, decayed (`0x00FDC1F0`), moved, life `+0xBF0` counted down with a "Bullet" ray (filter 0x15) each frame; life out → step 2: effect controller fade, end → `obj_base_ad2::update_3d` |
| `0x00AD2980` | translated | start a launch record's loop sound at its bone or stored point (as `0x00ACFE20` for a launch record) (caller `0x00AE0640`) → `obj_base_ad3::record_loop_sound` |
| `0x00AD3A20` | translated | `BehaviorEmBase` +0x358: start an effect (`0x004039A0`) at the room (vfunc +0x360), with a colour, owned by the object id → `obj_base_ad3::effect_room_owned` |
| `0x00AD3A80` | translated | `BehaviorEmBase` +0x354: start an effect at a point with a colour, owned by the object id → `obj_base_ad3::effect_at_owned` |
| `0x00AD3B00` | translated | `BehaviorEmBase` +0x35C: start an effect at the room with a colour, no owner (`0x00A8C930`) → `obj_base_ad3::effect_room_unowned` |
| `0x00AD3C90` | documented | rifle round setup (kinds 0 / 8 / 0x3E, caller `0x00AD3E80`): random `+0xA34`; capsule kind 0xB (or 2 for kind 8, 0xC with flag 0x200000), radius 0.1 (0.75 for sound 0x73) of the model scale; kind 0x1E / id 0x30321 start effect 0; with a model, an effect-attr volume (1.1, 0.5) and the marker 400 |
| `0x00AD4130` | translated | homing bullet setup (kinds 0x1D / 0x1E): capsule 0.1 of the scale; kind 0x1E / id 0x30321: effect 0, attack power 10 / 0.5 / 0.1 with scales 0.1 / 0.2; effect-attr volume and marker → `obj_base_ad::Shot::setup_homing` |
| `0x00AD4300` | partial | bullet kinds 0x1D / 0x1E update: speed × 0.3 while the player is busy (× 0.1 more in `0x00B7E570`); target = the target's bone + offset; step 0 setup (homing angle `+0x1100` 30); step 1 fly along +Z at `+0xB90`; kind 0x1D steers by a lead point (`0x00A8CF30`) up to 0.1°·frame × angle (capped 30) until within 1.0, else turns toward the target 1.2°·frame while an "Em0080 Main" ray is clear and farther than 5; life out → step 2 end; a "Bullet" ray (filter 0x15) each frame → `obj_base_ad2::update_1d` (open: homing-rate operands of 0x00FDC1F0 and the local-z test word inferred (x87)) |
| `0x00AD4930` | translated | missile setup (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): capsule 2.0 / 0.3, effect-attr volume (4.0, 0.8); kinds 0xD / 0x25 / 0x26 start effect 0 with the colour `+0xDB0`; kind 0x26 the marker 400 → `obj_base_ad::Shot::setup_missile` |
| `0x00AD4AD0` | partial | missile update (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): ended by vfunc +0x308; target = the target's bone + offset; kind 0xD × 0.3 / × 0.1 while the player is busy; kind 0x26 under flag `DAT_01BEA090` bit 25 drops `+0x6EC`; step 0 setup (10 frames) → step 1 launch: speed `+0xB90` decayed + 0.01·dt, homing below 15 frames (0.01·(15−t), 10°·dt) except kinds 0x1A / 0x26 (kind 0x26 sinks 0.025·dt); step 2 cruise: speed decayed + 0.03·dt (kind 0x26 max 0.5), roll 3°·dt, homing after 5 frames (kind 0x1A 1°, kind 0x26 after 25 frames and beyond 6.5 m at 2.25°, else the stored angle), trail (`0x00ACB320`), at life out a 2 m spot effect (`0x00C630C0`, 0.6, 3.0) → step 3 end → `obj_base_ad2::update_missile` (open: local-z homing test word and default homing angle inferred (x87)) |
| `0x00AD5210` | translated | missile second step (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): ray hit or pending → fade out 180, ended → `obj_base_ad::Shot::second_missile` |
| `0x00AD5260` | translated | bullet kind 0x33 second step: vfunc +0x64, pose, end on a ray hit → `obj_base_ad::Shot::second_33` |
| `0x00AD5290` | partial | bomb setup (kinds 0x34..0x36): id 0x20046 → sphere hit, a 0.2 effect-attr volume and effect 2 with the colour; else capsule 0.8 / 0.3 0.6 m forward and a matching effect-attr volume; marker 400 → `obj_base_ad::Shot::setup_bomb` (open: id 0x20046 sphere radius is Ghidra's string word at 0x0163CD88 read as float (unverified)) |
| `0x00AD5570` | partial | bomb update (kinds 0x34 / 0x35): step 0 setup (10 frames); step 1 fly forward at `+0xB90` decayed, at 0 → the attack's radius 0.2 and hit flag 0x100, trail; step 2 fall: forward + 0.005·dt down-pull, life out → step 3 hit record at the position, step 4 fade out → `obj_base_ad2::update_bomb` (open: step 2 life counter and spot-effect args inferred (x87)) |
| `0x00AD5A30` | translated | bomb second step (kinds 0x34 / 0x35): ray hit or pending → action 4 while below 3 → `obj_base_ad::Shot::second_to_step4` |
| `0x00AD5A60` | partial | bouncing bomb update (kind 0x36, "kogecko_pinball" rays): step 1 fly 10 frames; step 2 fall: on ground (normal y ≈ 1) → bounce: 0.2 up, life 300, speed × 0.7, yaw from the velocity, effect 3; other contact → step 99; steps 3 / 4 roll: on a wall (normal y ≈ 0) after 15 frames reflect the yaw; life out → 99 hit record, 100 fade out → `obj_base_ad2::update_pinball` (open: bounce yaw operands inferred (x87)) |
| `0x00AD61E0` | translated | start effect 0 with the colour `+0xDB0` on the bullet (kind 0x1B) → `obj_base_ad::Shot::effect_kind_1b` |
| `0x00AD6230` | translated | bullet kind 0x1B update: target = the target's bone + offset; step 0 setup (effect, 10 frames); step 1 fly with homing 0.05 at 60°·dt (kind 0x26 sinks); step 2 cruise + 0.03·dt, roll 3°·dt, homing 0.3 at 30°·dt, trail; life out → step 3 end → `obj_base_ad2::update_1b` |
| `0x00AD6730` | translated | bullet kind 0x1B second step: end on a ray hit → `obj_base_ad::Shot::second_end_on_ray` |
| `0x00AD67A0` | translated | bullet kind 0x1C update: ballistic (velocity `+0x920` + gravity `+0xB94`, decayed), life `+0xBF0` with a "Bullet" ray (filter 5) each frame, then the effect controller fade and end; kind 0x1E starts effect 0 at setup → `obj_base_ad2::update_1c` |
| `0x00AD6A90` | translated | missile setup (kind 0x1A): capsule 2.0 / 0.3, effect-attr volume (2.0, 0.5), effect 0 → `obj_base_ad::Shot::setup_kind_1a` |
| `0x00AD6BE0` | partial | bullet kind 0x1A update: target = the target's bone + offset; step 1 launch 60 frames (speed decayed + 0.01·dt, homing below 10 frames left at 10°·dt); step 2 cruise + 0.03·dt, roll 3°·dt, homing 0.1 beyond 5; trail; life out → end → `obj_base_ad2::update_1a` (open: cruise homing test word / angle inferred) |
| `0x00AD70E0` | translated | bullet kind 0x1A second step: end on a ray hit → `obj_base_ad::Shot::second_end_on_ray` |
| `0x00AD76D0` | documented | bullet kinds 0xE / 0xF second step: ray hit or pending → action 3 |
| `0x00AD7700` | translated | bullet kinds 0x11 / 0x29 setup (caller `0x00AE4E70`): `_col.hkx` proxy (filter bits 0x100 / 0x80), effect 0 with the colour; kind 0x11: attack power 8 / 1 (sound 0x51, flags 0x20000 / 0x10000000 / 0x800) or 4 / 0.5; kind 0x29: attack 0x188, power 4.5, 1/12 scale; a 0.7 m phantom (layer 6) at the position → `obj_base_ad::Shot::setup_kind_11` |
| `0x00AD79E0` | translated | bullet kind 0x10 setup (caller `0x00AD7B40`): `_col.hkx` proxy, effect 0, `hologram_` meshes shown → `obj_base_ad::Shot::setup_kind_10` |
| `0x00AD80D0` | translated | bullet kinds 0x12 / 0x13 setup: effect 0, attack 0x96 power 5 / 2 → `obj_base_ad::Shot::setup_kind_12` |
| `0x00AD9760` | translated | bullet kinds 2..5 / 0xA / 0xB / 0x27 second step: kind 0x27 in actions 4 / 5 with a live hit volume only refreshes it; else a ray hit → fade out 180, ended → `obj_base_ad::Shot::second_27` |
| `0x00ADB1F0` | translated | bullet kind 0x1F setup: capsule 0.1 / 0.03, effect-attr volume (0.2, 0.08), effect 0, marker 400 → `obj_base_ad::Shot::setup_kind_1f` |
| `0x00ADB360` | partial | bullet kind 0x1F update: × 0.5 / × 0.1 while the player is busy; step 1 10 frames straight (+0.01·dt); step 2 random drift ±0.0375 a frame on x / y (decayed), speed + 0.026·dt, roll 3°·dt, homing 3.2°·dt beyond 1, trail; life out → end → `obj_base_ad2::update_1f` (open: homing-rate operands and test word inferred (x87)) |
| `0x00ADB940` | translated | bullet kind 0x1F second step: end on a ray hit / pending hit or vfunc +0x308 → `obj_base_ad::Shot::second_1f` |
| `0x00ADB990` | translated | bullet kind 0x20 setup: capsule 0.5 / 0.2, effect-attr volume kind 0 (0.5, 0.2, 0.25 forward), effect 1, marker 400 → `obj_base_ad::Shot::setup_kind_20` |
| `0x00ADBB10` | translated | bullet kind 0x20 second step: fade out 180 on a hit or vfunc +0x308 → `obj_base_ad::Shot::second_20` |
| `0x00ADBB90` | translated | bullet kind 0x2A setup: effect-attr capsule 3.8 (phase `DAT_018B9174` 0x610: 1.6 forward, 0.6; else 0.4 rotated −90° about z, at (−2, 0, −0.5)); with a carrier: effect 5 (0x14 in 0x610) on it, its yaw (+90° in 0x610), the default motion → `obj_base_ad::Shot::setup_kind_2a` |
| `0x00ADBDC0` | translated | bullet kind 0x2A update: ended → the carrier's effect 5 stopped; follow the carrier; step 0 setup (speed 0.2 in 0x610 else 1); step 1 move with a "Bullet" ray; at life out step 2 trail-only move; step 3 end → `obj_base_ad2::update_2a` |
| `0x00ADC230` | translated | bullet kind 0x2C setup: capsule 2.0 / 0.3, effect 0, attack 100 power 0.4 / 0.05 → `obj_base_ad::Shot::setup_kind_2c` |
| `0x00ADC300` | partial | bullet kind 0x2C update: as the missile `0x00AD4AD0` with 5 launch frames and homing 0.01 after 5, spot effect at life out → `obj_base_ad2::update_2c` (open: compared word (local target z) inferred; >= 5.0 test from listing) |
| `0x00ADC900` | translated | bullet kind 0x2C second step: hit → effect controller off, fade out 180 → `obj_base_ad::Shot::second_2c` |
| `0x00ADC970` | partial | bullet setup (kind dispatch `0x00AE8970`): effect-attr capsule 0.3 / 0.6, a volume (1.0, 0.5), effect 0, marker 400, phantoms 2.3 m (layer 0x1D) and 1.0 m (layer 0xE), one mesh set shown → `obj_base_ad::Shot::setup_capsule_phantoms` (open: effect-attr volume axis words come from an unwritten stack area (unknown)) |
| `0x00ADCC30` | translated | bullet kind 0x3B setup: sphere hit 2.5, effect 0, the effect controller's light `+0xE60` at `+0xB50`, attack power 4 / 0.05 → `obj_base_ad::Shot::setup_kind_3b` |
| `0x00ADCD60` | partial | bullet kind 0x3B update (falling): speed + 0.0000163·dt (max 0.45) straight down until its life ends or it reaches the target's height `+0xB54`; trail and a 1.5 m spot effect; → hit record, both effect controllers off, fade out 120 → `obj_base_ad2::update_3b` (open: sweep delta and 0x00C62FE0 offset args inferred) |
| `0x00ADD050` | translated | bullet kind 0x3B second step: within 5 m of the target height and a ray hit (or pending) → action 3 → `obj_base_ad::Shot::second_3b` |
| `0x00ADD0A0` | translated | bullet kind 0x40 setup (caller `0x00ADD200`): capsule kind 5 2.5 / 0.3, effect 0, effect-attr volume (10, 0.4, 9 forward) → `obj_base_ad::Shot::setup_kind_40` |
| `0x00ADD200` | translated | bullet kind 0x40 update: step 1 launch 10 frames (+0.01·dt, homing below 15 frames, kind 0x26 sinks); step 2 cruise +0.03·dt with homing 0.1 at 3°·dt until within 5 m horizontally, then aim 1000 m up and turn 0.5 at 15°·dt (climb away); trail; life out → end → `obj_base_ad2::update_40` |
| `0x00ADD6D0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x308 touched by an attack: collect the attacks (`0x00AC2080`); unless the player is busy, the first attack not of ids 0 / 1 / 2 / 0x1B0 / 0x147 (with the second argument: not flag 0x40000000 and no `+0x94`) → warp to its point, vfunc +0x198 (hit by), a hit record, vfunc +0x318; returns its id |
| `0x00ADD8D0` | translated | `Wpc001` .. +0x30C: touched by such an attack (optionally warping to it) → `obj_base_ad3::touched` |
| `0x00ADD9D0` | documented | bullet path from a point list (`NEWTOWER` paths, callers `Em020a` `0x00551D10` / `0x00552BE0`): a cubic Bézier per segment with control points along each end's tangent × the given length, into the curve at `+0x8D8` (`0x00A5E090`) |
| `0x00ADDD40` | partial | arc path between two points (caller `0x00AE2C30`): a two-segment Bézier through a peak above the midpoint (height = ⅓ of the distance clamped to [min, max]; half when the target is more than 5 m below), tangents a sixth of the span → `obj_base_ad3::arc_path` (open: start / end control points inferred (stores garbled in Ghidra)) |
| `0x00ADE250` | translated | `Wpc001` .. +0x1D0 cut: copy the cut plane into the model work; id 0x31013 → effect 1, action 3, fade out 300, HUD off; else the cut request (0.5) on itself; id 0x30314 → Raiden's effect 0xC5 at the cut point with its plane angles → `obj_base_ad3::wpc_cut` |
| `0x00ADE4B0` | partial | `Wpc001` .. +0x128 kind 0x2A attack volumes: the motion's attack records (`0x00A96130`, mirrored by the seq flag), each on its bone (or mirrored bone) with offset / rotation Z·Y·X, a hit volume per record (vfunc +0x130) with its kind / group, yaw; records of type 3 pass the collisions' owners (the player or this object) and a 5 m / 30° cone with 3 / 1 to them → `obj_base_ad3::kind_2a_volumes` (open: volume field writes, owner loop and the bone-less Rz*Rx(pi) matrix left to the host) |
| `0x00ADED90` | translated | bullet kind 0x23 setup: capsule 0.8 / 0.3; for a carrier of class 0x20120 an effect-attr volume (0.5, 0.2, 0.25 forward); effect 0; flags `+0x1110`: 0x20 → random offset `+0xBC0` in a range, 0x80 → random ring offset 5 + [0, `+0xBB0`] at a random angle, else none → `obj_base_ad::Shot::setup_kind_23` |
| `0x00ADF0A0` | translated | bullet kinds 0x21 / 0x22 setup: capsule 0.8 / 0.3, effect 0, marker 400 → `obj_base_ad::Shot::setup_kind_21` |
| `0x00ADF160` | partial | bullet kinds 0x21 / 0x22 update: deleted under `DAT_01BEA060` bit 16; target = the target's bone + offset (+ random offsets by `+0x1110` 0x40 / 0x20 / 0x80, fixed after launch with 0x10); × 0.5 while the player is busy, × 0.1 in `0x00B7E570`; step 1 accelerate 0.02·dt (max 0.3, × 1.5 off-screen), roll 8°·dt for 7 frames; step 2 speed + 0.04·dt decayed, roll, optional scale with distance (`+0x1114`: (d + 1)/7 in [0.2, 2]), homing 1.6°·dt beyond 2 m; trail (or the off-screen ray); in mode 0xE within 0.5 m or below the target → fade out 180, hit record, explosion volume, end → `obj_base_ad2::update_21` (open: off-screen flag, 0x40 random range and homing gate inferred (x87)) |
| `0x00ADFB70` | translated | bullet kind 0x24 setup: capsule 0.8 / 0.3, effect 0, speed `+0xB90` × 1.3 → `obj_base_ad::Shot::setup_kind_24` |
| `0x00ADFC30` | partial | bullet kind 0x24 update: × 0.5 / × 0.1 while the player is busy; step 1 speed + 0.015·dt (max 0.4), roll 8°·dt, "Bullet" ray (radius 0.15); step 3 end → `obj_base_ad2::update_24` (open: local step vector inferred (x87)) |
| `0x00ADFEE0` | partial | bullet kind 0x3C setup: capsule 0.8 / 0.3 and an effect-attr volume, effect 0, marker 400, model scale 1.5 turned 90° about z (the world scale kept in `+0x70..+0x78`, `+0x78` inverted) → `obj_base_ad::Shot::setup_kind_3c` (open: hit / effect-attr volume axis words unwritten in Ghidra's view (0 used)) |
| `0x00AE0150` | partial | bullet kind 0x3C update: step 1 fly 10 frames scaled by `+0x78`, speed decayed, roll 30°·dt, at the end the attack radius 0.2; step 2 fly on until its life ends, trail, spot effect 2 m (0.6, 3.0); step 3 hit record; step 4 fade out → `obj_base_ad2::update_3c` (open: move vector / spot-effect args inferred (x87)) |
| `0x00AE4860` | replaced | one rigid body for bone list n (the bones' `+0x7B0` shapes as parts with parent links, `0x00923500` / `0x00923FF0`) into slot `+0xA0C`, layer 0xB, filter 0x80 (caller `0x00B00540`; `docs/re/ray_followups.md` §1) |
| `0x00AE4B80` | translated | bullet kinds 0x2F / 0x30 setup (caller `0x00AE78B0`): effect-attr volume (1.1, 0.5), effects 4 and 6, marker 400, phantoms 1.0 m (layer 0xE) and 1.5 m (layer 0x1D), a keyframed body from the model, one mesh set shown → `obj_base_ad::Shot::setup_kind_2f` |

### Behaviour utilities (`BehaviorUtility`, signals, slots)

| Address | Status | What it does |
|---|---|---|
| `0x00A82610` | documented | link holder: handle of an object + two words |
| `0x00A82640` | documented | resolve a held object and clear its bone `+0xA4` (~15 callers) |
| `0x00A826C0` | replaced | forward to `0x009FE6B0` |
| `0x00A826E0` | translated | look-at controller defaults (~40 callers): yaw / pitch limits ±π/2, rates 0.1, dead zone 30°, epsilon 0.1°, identity matrices |
| `0x00A82790` | documented | bone controller bind: object, bone ids, reset (~50 callers) |
| `0x00A82840` | documented | bone controller: enable flag 4 with five words `+0x10`..`+0x30` (~50 callers) |
| `0x00A82870` | documented | bone controller: enable flag 8 with five words `+0x14`..`+0x34` (~60 callers) |
| `0x00A828A0` | translated | store three words at `+0x20` / `+0x28` / `+0x30` |
| `0x00A828E0` | documented | angle step: when within the limit of the current angle return 1, else step toward the target (`0x00DDE210`) clamped to ±limit |
| `0x00A829B0` | translated | bone controller reset |
| `0x00A82A50` | replaced | free a small array |
| `0x00A82AC0` | translated | enemy set-info binding (~18 callers): flags `+0x134` (0x1000000, 0x100000 with a set index `+0x44`, 0x80000000; bit 31 cleared under `0x00D466F0`), the object handle, kind `+0x3C`, `0x00C54F40` |
| `0x00A82D10` | translated | release: `+0x10` object, `0x00905E50(+0x48)`, `0x00C49590` |
| `0x00A82D50` | translated | getter `+0x3C` (~190 callers) |
| `0x00A82DD0` | translated | flag `+0x134` bit 28 on / off |
| `0x00A82E00` | translated | flag `+0x134` bit 29 on / off |
| `0x00A82E30` | translated | flag `+0x134` bit 27 on / off |
| `0x00A82E70` | translated | `+0x3C` == 2 |
| `0x00A831E0` | documented | aim controller defaults: limits ±π/2, rate 0.1, 30° |
| `0x00A83270` | translated | aim controller target: point, current angles 0, yaw / pitch limits ±a / ±b |
| `0x00A832D0` | documented | aim controller target with four explicit limits (callers incl. Zangeki enter `0x00BF1210`) |
| `0x00A83330` | documented | aim controller update (~18 callers): the bone and its parent, base rotation from `+0x20..+0x28` and the bone's rest (`+0x90..+0x98`), the target in the parent frame → pitch (−atan2(y, horizontal)) and yaw (atan2(x, z)) clamped to the limits, each eased toward the target at rate `+0xD0` × the time step (`0x00DDE210`, the object's rate `+0xD4`); half the angles on the child bone when chained; the result matrix `+0x80` → the bone's extra matrix `+0xA4` (`0x00DE2BC0`) |
| `0x00A83990` | documented | aim controller release: angles 0, the bone's extra matrix cleared (~12 callers incl. Blade Mode states) |
| `0x00A83FD0` | replaced | store a body's filter (`0x00917CD0`) into `+0x30` and reset it |
| `0x00A84000` | translated | is the bone in front of the camera (depth > 1) and inside the screen (centre ± half size, exclusive) (`0x00D9FA80`, screen size `0x00F98A90` / `0x00F98AA0`) |
| `0x00A84140` | replaced | debug draw of a capsule / segment with its end positions (`%s %7.2f %7.2f %7.2f`) |
| `0x00A84420` | replaced | debug draw of a ray probe and its hits (distance and height) |
| `0x00A84720` | documented | bone controller release: bone flag 0x40 on (off when the controller has flag 0x40), extra matrix cleared (~60 callers) |
| `0x00A84780` | documented | bone controller update (~60 callers): target angles from the bone (`0x00A96670` / `0x00A96830` / `0x00A96A40` by flags 0x20 / 2), pitch (flag 4) and yaw (flag 8) stepped with `0x00A828E0` at rate × the scale (`+0x28` / `+0x30`, `+0x2C` / `+0x34`), clamped to `+0x10`..`+0x1C` (±π for yaw), deltas `+0x50..+0x5C`, the rotation matrix `+0x60` (Z·Y·X, or about the axis `+0xC0` with flag 0x10) set as the bone's extra matrix; `+0xA0` / `+0xA4` report "reached" |
| `0x00A84D60` | translated | bone chain: collect a bone and its parents up to the root (array of bone pointers), `+8` the model's bone block (caller `0x00C02660`) |
| `0x00A8A710` | replaced | ray probe result word (`0x00A8A0A0`) (callers in the camera code `0x00D85250`..) |
| `0x00A8CF30` | translated | lead aim: intercept time of a projectile of speed s toward a target moving with velocity v (quadratic, positive root, max 9000), returns the predicted point × the factor |
| `0x00A8DB10` | translated | angle step (same as `0x00A828E0`) |
| `0x00A980D0` | translated | horizontal step toward a point: arrive within a radius, else move by speed × dir, clamped to a max step and at least the radius |
| `0x00AC7060` | translated | store a point |
| `0x00AC70A0` | translated | stored point |
| `0x00AC70B0` | translated | store a point (second form) |
| `0x00AC7100` | replaced | vsprintf into a 0x30-byte buffer |

### Physics wrappers (rigid bodies, phantoms, shapes)

| Address | Status | What it does |
|---|---|---|
| `0x005EC620` | replaced | `hkpAllRayHitCollector` constructor (8 inline hits, early-out 1.0; Havok) |
| `0x005EC760` | replaced | `hkpAllRayHitCollector` destructor (Havok) |
| `0x00920C60` | replaced | rigid body set from a matrix (scale stripped, Z·Y·X angles → quaternion, Havok `0x008FA520`, 1 / `DAT_01885D24` timestep); ~10 callers |
| `0x009211C0` | replaced | free two Havok arrays (16-byte elements) |
| `0x00921280` | replaced | Havok call `0x0091F260` under the world lock |
| `0x009234E0` | replaced | `0x00921280(*this, arg, 1)` |
| `0x00923500` | replaced | compound body from the parts list (`+8`, 0x18-byte entries: shape, bone): with `DAT_01BEA060` bit 5 clear, per-part cinfos (`0x0118F7B0`) in the first part's bone frame; else a convex hull from the parts' 8 box corners (welded at 0.001) with radius 0.01 (`0x01130D10`); the inverse of the reference bone's frame into `+0x3030`; caller `0x00AE4860` |
| `0x00925920` | replaced | scaled copy of a Havok shape (sphere 0, capsule 1 (warns on non-uniform), triangle 2, box 3, cylinder 4, convex vertices 5, convex translate 10, convex transform 11, mesh 13 returned as-is; others warn) |
| `0x009262F0` | replaced | allocate the `ContactPointCollector` (`+0x2C`) |
| `0x009277E0` | replaced | create the contact collector when the world says so (vtable +0x30 on `DAT_01B35F9C`) |
| `0x00927840` | replaced | rebuild a body's shape scaled by (x, y, z) (same shape kinds as `0x00925920`, lists 8 / 9 / 0x16 as MOPP lists with 0.1 tolerance, mesh 13 rebuilt) |
| `0x0092C060` | replaced | returns the Havok data manager singleton `DAT_01B35FA0` (empty body in the listing) |
| `0x0092C070` | replaced | delete the Havok data manager `DAT_01B35FA0` |
| `0x0092C170` | replaced | returns the Havok remove manager `DAT_01B35FA4` |
| `0x0092C180` | replaced | delete the Havok remove manager `DAT_01B35FA4` |
| `0x0092C290` | replaced | Havok memory lock init (`0x00DD7240`) |
| `0x0092C2A0` | replaced | Havok memory lock release (`0x00DD7270`) |
| `0x0092C800` | replaced | `HkDataManager` entry free (under the world lock) |
| `0x0092CAF0` | replaced | `HkRemoveManager` queue: run each remover (vfunc +4); else when the world is not stepping (vfunc +0x28) remove now, otherwise warn when the queue is full |
| `0x0092CD40` | replaced | erase one 0x8C-byte reserve unit from an array |
| `0x0092D040` | replaced | `HkDataManager` release by name: drop reserve units, find the entry and free it |
| `0x0092D240` | replaced | `HkDataManager` load one HKX (`0x010DB460`; "HkDataManager %s Can't Load"), root object, name (64 chars) |
| `0x0092D710` | replaced | `HkDataManager::setData`: load an HKX once by name into the factory map ("Factory alloc error") |
| `0x0092DAC0` | replaced | allocate a 4-byte-element work array (32-aligned) |
| `0x0092DEB0` | replaced | new `HkRemoveEntityBatch` |
| `0x0092E090` | replaced | `HkRemoveManager`: run and delete one queued remover, compact the queue |
| `0x0092E170` | replaced | queue an `HkRemoveEntity` |
| `0x0092E200` | replaced | queue an `HkRemovePhantom` |
| `0x0092E290` | replaced | queue an `HkRemovePhysicsSystem` |
| `0x0092E380` | replaced | queue an `HkRemoveRagdoll` |
| `0x0092E490` | replaced | create `HkRemoveManagerImplement` (`DAT_01B35FA4`) |
| `0x0092E610` | replaced | thunk of `0x0092E490` |
| `0x0092E620` | replaced | `HkDataManager` map clear (free nodes) |
| `0x0092E790` | replaced | reserve-unit array release |
| `0x0092E800` | replaced | reserve-unit array allocate (n × 0x8C) |
| `0x0092E970` | replaced | `HkDataManagerImplement` constructor (`HkxFactory` pool 0x48 × 0x200, 0x200 reserve units) |
| `0x0092EB00` | replaced | `HkDataManager` map free |
| `0x0092EB50` | replaced | `HkDataManagerImplement` destructor |
| `0x0092ED00` | replaced | reserve-unit array destructor |
| `0x0092EE30` | replaced | create `HkDataManagerImplement` (`DAT_01B35FA0`) |
| `0x0092F1C0` | partial | contact callback (caller `0x00919470`): unless either body is flagged 0x100 / 0x10 or the contact is a TOI: the two owning objects (`0x008F7780`, skipped when the same id) and their materials go to the collision sound / effect table (`0x009CC2E0`); when the owner hits a static body and `0x00416910(0x19)` is clear, a once-per-body (`+0x88`) material effect (`0x008FE990` lookup by the owner's id) is played at the contact point (`0x00E01020`) |
| `0x0092F750` | replaced | Havok world lock (vfunc +4 of `0x008FD620`) |
| `0x0092F760` | replaced | Havok world unlock and clear the handle |
| `0x0092F970` | translated | look up a key in a 16-byte-entry table (`+8` count, `+0xC` data), output the second word |
| `0x0092FC40` | replaced | Havok class registration (`0x0100F210`) |
| `0x0092FC90` | replaced | reset every entity's collision filter info in the loaded data (Havok `0x0118FE70`) |
| `0x0092FD20` | translated | radial impulse (caller `0x00AD1E00`, a bullet / blast): for every dynamic body (world lists `+0x28` / `+0x34`) within the radius of the point: impulse of the given strength along the point → body direction (normalised; (0,1,0) fallback) at the point (`0x009190D0`) |
| `0x00930150` | translated | same loop as `0x0092FD20` with one given impulse for every body within the radius |
| `0x00930340` | replaced | `cHavok::startupBaseSystem`: memory (2 MiB solver), class registration, the remove / data managers, world (`0x008FE850`, `0x00905D10`, `0x008FD480`) |
| `0x009303D0` | replaced | Havok shutdown |
| `0x00930610` | translated | rigid attribute lookup: for key k copies a 0x30-byte record into the body cinfo (`+0x90` = value × scale, `+0x9C` = 1, `+0xA0`, `+0xA8`, `+0x94`, `+0x98`, `+0xAC`, `+0xB0`) (caller `0x009FDB60`) |
| `0x00A89310` | replaced | ray-probe work constructor (Havok ray / point collectors) |
| `0x00A89390` | replaced | ray-probe work destructor (Havok collectors) |

### `MeshCut_*` mesh cutting

| Address | Status | What it does |
|---|---|---|
| `0x0096FD00` | documented | `MeshCut` work reset (buffers `+0x58` / `+0x60` freed, two sub-arrays, bone 0xFFF) |
| `0x00971230` | documented | `MeshCut` mesh-part work clear |
| `0x009712C0` | documented | `MeshCut` part buffers: n × 16-byte vertices `+0x38`, n flags `+0x48`, two m × 8 index buffers `+0x4C` / `+0x50` (on the given heap) |
| `0x00971CB0` | documented | box corner k: centre + Σ axis_i × half-extent_i × sign table `DAT_01651B88` (8 × 3 signs) |
| `0x00971ED0` | documented | part bind: bone `+0x38` (−1 → none) → its matrix block `+0x34` and the bone's world matrix (`0x00A06EC0`) into `+0x10`; for a skinned part (`+0x24`) state 2 and a 0x24-byte bone record (bone 0xFFF default) |
| `0x00972E10` | documented | free a cut mesh's buffers and its 0x70-byte part entries |
| `0x00973570` | translated | world OBB of a mesh box: centre / axes through the bone matrix, axis lengths × the box's half extents (`+0x30..+0x38`), axes normalised ((0,1,0) fallback) |
| `0x00973720` | translated | closest point on a box face (corner + two edges, clamped to the edge lengths) to a point; 0 for a degenerate face |
| `0x00973A70` | translated | cutter reach on a box: the 8 corners (`0x00971CB0`), then for each of the 6 faces (index table `DAT_01887C14`) the face point nearest the cutter's centre (`+0x80`), taken into the cutter's frame (`+0x40`) — inside when within the radius `+0xD0` |
| `0x00973B50` | translated | box vs cutter: the box's OBB against the cut plane (`0x00D91DC0`, `+0xB0`) and the cutter's sphere (centre `+0x80`, radius `+0xD0`, `0x00D91D90`), then the face test `0x00973A70` → 2 (cut), 1 (the plane crosses it but the cutter misses), 0 |
| `0x00973C00` | documented | same tests as `0x00973B50`, returns 1 when cut |
| `0x00973FF0` | documented | free a cut mesh part (vertex / flag / index buffers, bone record, sub-meshes) |
| `0x009740F0` | documented | bind a WMB batch to a cut part: vertex group `+0x20`, vertices from `+0x28`, indices from `+0x30`, counts `+0x2C` / `+0x34`; checks every index is within the batch ("index out of range" `DAT_01651BEC`); skinned → buffers (`0x009712C0`) |
| `0x009745B0` | documented | free a cut result (vertex / index buffers, the two pieces' work) |
| `0x00974720` | documented | cut box record clear (bone 0xFFF, id −1) |
| `0x009748A0` | documented | box test (`0x00973C00`) against the box's bone (`+0x38`, −1 = the model) |
| `0x00974900` | translated | box cut state (caller `0x00A1C430`): no cutter → state 3; else `0x00973B50` into `+0x20` / `+0x24` with the box's bone; true when state 2 |
| `0x009749C0` | documented | box test when the cutter is set (caller `0x00A1A480`) |
| `0x009749E0` | documented | free a box record's work |
| `0x00974A40` | documented | reset a cut box (record freed) |
| `0x00974AA0` | translated | init a cut box from the `CutInfo` box (index, vertex / index ranges by `+0x3C`, bone) |
| `0x00974AE0` | documented | reset a cut box and its owner |
| `0x009793A0` | documented | `MeshCut` piece record clear |
| `0x00979550` | documented | `MeshCut` loop record clear |
| `0x00979970` | documented | `MeshCut` cap work free |
| `0x0097CFE0` | documented | `MeshCut` piece work free (two sides of three sub-arrays) |
| `0x00A19BE0` | documented | 5-word array header clear |
| `0x00A19C00` | documented | 5-word array header free |
| `0x00A1AC70` | documented | array header free |

### `ModelCutCtrl` / `CutModel` / `CutParts`

| Address | Status | What it does |
|---|---|---|
| `0x00A1A050` | documented | `ModelCutCtrl` cut work free: job `+0x10` (`0x00D8B330`), the piece handles `+0xB0`, cut mesh parts `+0x40`, pieces `+0x30` (`0x009809A0`), cap work `+0x28` (`0x009817E0`), boxes `+0x38`, buffers; ids −1 |
| `0x00A1A1F0` | translated | `ModelCutCtrl` boxes: one cut box per `CutInfo` cluster member (`0x00974AA0`: 0x60-byte boxes, the cluster's bone) |
| `0x00A1A330` | documented | `ModelCutCtrl` cut groups (0x14-byte records → 0x1C-byte work, `0x00981860`) |
| `0x00A1A400` | documented | `ModelCutCtrl` per-mesh work (n × 4) |
| `0x00A1A480` | documented | "would the cutter reach any box" test: cutter from the plane / centre / radius (`0x00D8B880`), each box `0x009749C0` (caller `0x00A9F890`) |
| `0x00A1ABE0` | documented | set every cut group's state word (~24 callers: the enemies' cut permissions) |
| `0x00A1AD60` | documented | `ModelCutCtrl` constructor (ids −1) |
| `0x00A1AF00` | documented | `ModelCutCtrl` cut groups from the cut data `+0x74`: 0x0C records (state 1, name, two u16 ids) and the 8-byte result array |
| `0x00A1B0B0` | documented | "would the cutter reach any box" (bone-relative `0x009748A0`; caller `0x00A8E680`) |
| `0x00A1BD80` | documented | set the state of the cut groups whose name matches (~9 callers) |
| `0x00A1BDD0` | documented | `ModelCutCtrl` free |
| `0x00A1BEF0` | documented | `ModelCutCtrl` init from a model and its cut data (groups, boxes, cut groups, mesh work) (caller `0x009FD240`) |
| `0x00A1BF60` | documented | copy the bone matrices (with the inverse bind offsets) into the cut work and each bone set's palette |
| `0x00A1C110` | documented | cut work skeleton: bone matrices (n × 0x40), per bone set palettes, the root (bone `+0x38` of the WMB or the model) matrix `+0x50` / `+0x90` |
| `0x00A1C2F0` | translated | prepare the cut: skeleton (`0x00A1C110`), bind each box's part (`0x00971ED0`), the batch parts (0x80 each, `0x009740F0`) ("prepare failed" warnings) |
| `0x00A1C430` | translated | `ModelCutCtrl` cut request (caller `0x00D8C550`): unless already cutting, the plane / cutter test on the model (`0x00A1B020`); groups → state 3; each box's cut state (`0x00974900`); any box cut → queue the cut job (`0x00D8CBF0`) and prepare it, signal 0x12; else clear, and for an enemy (class 0x2xxxx except 0x20180) with the "count" flag a miss is reported (`0x00C1B9A0` vfunc +0x34), owner vfunc +0x1C8 |
| `0x00A1C5B0` | partial | `ModelCutCtrl_callCutFaceEffect`: for each cut face of a piece (`+0xC0`, 0x70-byte faces): its bone (−1 → the cut root) and bone id, the face point and normal (face `+0` / `+0x10`), two words from face `+0x60` / `+0x64`, flag 0x100 → the effect call `0x009F26B0` ("normal vec is zero" warning) |
| `0x00A1C790` | partial | after a cut: per piece pair: the new piece's model matched to its source (`0x009F8A10`), cut-face effects (`0x00A1C5B0`), then the pieces' vfunc +0x1BC (one) or +0x1C0 (two, with the other) |
| `0x00A1D230` | documented | thunk of `0x00A1BDD0` |

### Debris manager (12 owner slots of 0xB0 bytes, `DebrisHandleList` nodes of 0x28), `DebrisExplodeParameter`

| Address | Status | What it does |
|---|---|---|
| `0x0093DB80` | documented | `+0x898` = 1 (debris: body pending; ~20 callers) |
| `0x0093DB90` | documented | debris manager: the owner's slot (12 × 0xB0, owner id at `+0x54`), returns its `+0xB0` word |
| `0x0093DBD0` | documented | debris manager: 1 when the owner's slot has a positive `+0xC0` timer |
| `0x0093DC20` | documented | `+0x89C` = 1.0 and `+0x8A0` = max(`+0x8A0`, n) unless `DAT_01BEA060` bit 25 |
| `0x0093DC50` | documented | `+0x8A4` = 5.0, `DAT_01DC5560` = `DAT_01DC5568` = 0x80 (~12 enemy callers) |
| `0x0093DCD0` | documented | is the handle a cut-model object (ids 0x42000, 0x42005, 0x42070, 0x42300, 0x42380, 0x42220, 0x423A0; 0x42131 under `0x00D467A0`) |
| `0x0093E110` | documented | RTTI test for class `0x01B35324` |
| `0x0093E2B0` | documented | mark the owner's slot `+0xBC` = 1 |
| `0x0093E330` | documented | 1 when the owner's slot has `+0xBC` set |
| `0x0093E370` | documented | the object's slot flag `+0xBC` (by `+0x51C`), 1 without an object |
| `0x0093E3A0` | documented | the owner's slot `+0xA4` word |
| `0x0093E3F0` | documented | mark the owner's slot `+0xB8` = 1 |
| `0x0093E4F0` | ported | slot setup for an owner id (`debris::param_class`): enemy ids (`0x009F93B0`, `(id & 0xF0000) == 0x20000`) swap the name's third character (`(id >> 12) & 0xF`) c/d → 0/1 in group C and 8/9 → 0/1 in group D; Gekko 0x20080 / 0x20081 → 0x20030 under `0x00D466F0`; 0x30370..2 → 0x20220; 0xD6036 → 0xD0226 under `0x00D467A0`; then that id's `DebrisExplodeParameter` (`DAT_01B36A50`): `+0x24` waitFrame, `+0x28` addFrame, `+0x2C` / `+0x30` slowZangeki / waitZangeki, `+0x60` searchRange, `+0x34` selfExplode, `+0x38` weightThreshold, `+0x3C` / `+0x40` selfExplodeInterval / AddInterval |
| `0x0093E740` | documented | slot flush: each handle not yet done: non cut-model → mark `+0x1C`; cut models → deleted when not debris (`0x01B35300`) or `+0x928`, else deleted now (`+0x78` = 0) or given a 5 s life |
| `0x0093F1B0` | documented | every cut-model debris of the slot gets the life (`0x005D84F0`, or `0x005D8530` when the flag is set) |
| `0x0093F7A0` | documented | every debris of the slot: set transform (`0x005D85C0`) |
| `0x009403A0` | documented | all 12 slots: delete debris whose model flag `+0x470` is set (callers `0x0089B510`, `0x008CD170`, Zangeki enter `0x00BF1210`) |
| `0x00940450` | documented | flush the owner's slot (`+0xA4` = 1, `0x0093E740`); ~70 callers (every class's death / cut) |
| `0x00940590` | documented | all slots: cut-model debris get the life (`0x005D84F0` / `0x005D8530`) (callers: Zangeki execute `0x00BD2570`, `0x004858F0`) |
| `0x009406A0` | documented | all slots: cut-model debris vfunc +0xC8(arg) (activate) (caller `0x00BD2570`) |
| `0x009408B0` | translated | Blade Mode end (caller `0x00BD2570`): every debris of every slot: a slot without parameters (`+0xC`, no `DebrisExplodeParameter` for its class) or without `selfExplode` → explode now; else by mass: ≤ `weightThreshold` → life 5 s and queued (`+0x14`), heavier → queued to explode (`+0x18`); each gets an order number and a delay rand × `selfExplodeAddInterval` + `selfExplodeInterval` |
| `0x00940A60` | documented | all slots: `+0xA0` and each debris `+0x928` = arg |
| `0x00940B10` | documented | all slots: explode every debris (`0x005D9490`) of slots not held (`+0x24` held → clear the handle's done flag) (callers: Zangeki execute `0x00BD2570`, `0x00535800`, ..) |
| `0x00940C10` | documented | Blade Mode exit: every slot: debris transforms from the player's `+0x20` frame (`0x0093F7A0`) and a 2 s life (`0x0093F1B0`) |
| `0x00941450` | documented | the owner's slot: set every debris's transform (`0x005D85C0`) (callers in `0x00870F80`..) |
| `0x00941570` | documented | the owner's slot: each object of class `0x01BE9C78` gets `+0xBFC` = arg (callers: the gut `0x00C5F540`, `0x00AE11F0`) |
| `0x00941600` | documented | the owner's slot: each object of class `0x01BE9C78` gets `+0xC00` = arg (caller `0x00C5ABE0`) |
| `0x00941A90` | partial | (ported: the centre at add, taken from the piece's own position instead of the owner's; not: the room) `DebrisHandleList::addHandle`: the first handle sets the slot up from the object (`+0x83C` owner id, class `+0x4BC`, `0x0093E4F0` parameters, timers, the room, the centre (`0x005D9B40` for debris, else `+0x40`)); later ones add `addFrame` to the wait up to `waitFrame`, and a new class resets it; the handle (with its room and the cut-request flag) is appended (vfunc +8, "no blank, failure" when full); then `+0x80` = 30 frames and every debris's age `+0x884` reset unless faded / overridden; `+8` = 300 under `0x00D466F0` |
| `0x00942E00` | partial | add a debris handle to the manager (~14 callers, the cut code `0x00ACEB90`, `0x00A964F0`, ..): its owner id `+0x83C` picks the slot with that id not closed (`+0xA4`), else the first empty slot; marks the slot's id in the 12-entry list |
| `0x009432A0` | documented | collect the handles of the owner's slot into an array (caller `0x00AE11F0`) |
| `0x00ACEB90` | translated (`obj_base_ac2::EmBase::debris_child_init`) | `BehaviorEmBase` +0x334: room, the owner id `+0x51C` → `+0x83C`, the debris handle registered (`0x00942E00`), the parent enemy's `+0xBFC` / `+0xC00` / `+0xC04` (debris kinds); `+0xC04` → `0x0093E3F0` |

### DRInfo damage levels (`DamageRigidList`: `Lv0`..`Lv4`, `ColList`, `MeshList`, `Command`)

| Address | Status | What it does |
|---|---|---|
| `0x009287C0` | translated | DRInfo level hit points: default 500, then `Lv<n>` / `DAT_0164D470` (the hp node) read as a float into the entry `+0` |
| `0x00928830` | translated | DRInfo `Lv<n>` / `EffKt`: the level's effect value (float, 0 when absent) |
| `0x009288B0` | translated | DRInfo `Lv<n>` / `Command` string into a buffer; 1 when found |
| `0x00928930` | translated | upper-case a string in place |
| `0x00928A20` | translated | allocate the level entries: count × 0xA0 bytes, 32-aligned (warns when out of memory); `+8` capacity, `+0x10` = 1 |
| `0x00928DE0` | translated | sum of the entries' hit points (`+0`, stride 0xA0) over `+0x20` entries |
| `0x00928FF0` | partial | switch an entry to level n (< 5): every level's collisions removed (`0x00912DD0`) and meshes hidden (flag bit 0 off); level n's collisions added (`0x009182D0`) and meshes shown |
| `0x00929100` | partial | all levels' collisions removed and meshes hidden |
| `0x009291C0` | translated | DRInfo `Lv<n>` / `DAT_0164D4A4` (the sound node): plays the named SE at the object when non-empty |
| `0x00929290` | partial | `CommandList` command word (upper-cased): `ALF` (`DAT_0164D4C8`) + 2 hex digits → fade rate 1 / n with the level byte; `RECONST` → collisions rebuilt (`0x008F2630`) when the owner has the world flag `+0x48`; `HITDYNA` → each body dynamic (motion 1 / 2, quality 0xB), velocity kept, shadow flag bit 1 off; `DYNA` (`DAT_0164D4B0`) → as HITDYNA with the object's layer in the high word; `GR` (`DAT_0164D4AC`) + 2 hex digits → each body's `+0x1FE` short = n × 0.5 (as a float's high half) |
| `0x009295C0` | partial | fade step: every current-level mesh's alpha `+0x2C` decreases by the rate `+0x18`; 1 when one reached 0 |
| `0x00929840` | translated | entry init: level −1, all lists empty, the BXM node `+0x1C`, its index byte `+6`, reads `DAT_0164A424` (a u16) into `+4` |
| `0x009298F0` | partial | copy the transforms of level n's new bodies from the old bodies with the same layer (Havok `0x011A0140`, set linear / angular velocity), under the world lock |
| `0x00929A50` | translated | clear `+0xC` bit 27; level n's `Command` split on spaces and upper-cased (parsing only) |
| `0x00929D00` | translated | for `Lv0`..`Lv4`: each `ColList` entry's name (`DAT_0164D4CC`) looked up in the collision set (vfunc +0x2C) and appended to the level's body list |
| `0x00929E60` | translated | for `Lv0`..`Lv4`: each `MeshList` name matched against the model's mesh names and appended to the level's mesh list |
| `0x0092A0A0` | partial | level effect: `Lv<n>` effect string (`DAT_016416FA` = none): with `CORE` (`DAT_0164D4E8`) in it, the number after it is an EST played on the object attached to its effect controller at the hit point with flag 4; else its first 3 digits are an EST played at the object, then moved to the point |
| `0x0092A530` | translated | entry clear (all lists empty, level −1, `+7` = 0xFF) |
| `0x0092A5D0` | translated | entry free: the five levels' body / mesh lists and the two command lists freed |
| `0x0092A6D0` | partial | level effect with the direction from the object (`+0x40`) to the hit point (normalised; (0,1,0) fallback), then `0x0092A0A0` |
| `0x0092A7D0` | partial | `CommandList`: for the entry whose index byte (`DAT_0164A424`) matches: `ColList` bodies rebuilt (`0x008F2630` when `+0x48`), `MeshList` meshes collected, `Command` words run through `0x00929290` |
| `0x0092AC10` | translated | `CommandList` fade: meshes of the matching entry lose alpha by the rate `+0x18` (min 0); answers 1 when a mesh went below 0 (byte `[esp+0xE]`, set beside the clamp; exactly 0 does not count), and `0x0092BCD0` then ends the group fade (`+7` = 0xFF) |
| `0x0092AE50` | translated | free every entry (`0x0092A5D0`), count 0 |
| `0x0092AEB0` | translated | DRInfo command word for the whole object: `RECONST` (rebuild the level's bodies), `MDEL` (`DAT_0164D564`; 4 chars → all levels off; 6 → hex seconds × 60 into `+0x10`, flag bit 30), `DELAL` + hex seconds → fade over that time (rate 1 / frames, flag bit 30, owner `+0x364` 0x100000 off; 0 s only warns), `DEL` (`DAT_0164D530`) + 2 hex seconds (5 chars, else 0) → `+4` = n × 60 frames, all bodies motion 4, bit 31; `COM` (`DAT_0164D52C`) + decimal n → `CommandList` n; `RTIME` + hex → `+0x14` = `0x00DDE300(0, n)` frames, bit 28; `TIME` (`DAT_0164D51C`) + hex → `+0x14` = n × 60, bit 28; `CUTOFF` → the owner's cut control (`+0x370`) word 0 = 1 and `+0x364` 0x400000 off (not "shadow": `0x009FD240` sets that pair up when it creates the cut control); `BULLET` → bit 25; `PL` (`DAT_0164D508`) → bit 23; `EM` (`DAT_0164D504`) → bit 24 (all substring tests) |
| `0x0092B2C0` | translated | resize the entry array (init new 0xA0 entries, free removed ones; warns past the capacity) |
| `0x0092B350` | translated | run level n's `Command` words (`0x0092AEB0`) when the owner has the world flag `+0x48` |
| `0x0092B420` | translated | DRInfo work constructor (BXM reader `+0x24`, handle, counters) |
| `0x0092B460` | translated | DRInfo work destructor (entries freed, the `cXmlBinary` reader released) |
| `0x0092B4E0` | partial | DRInfo load (callers `0x00AA94C0`, `0x0040F570`, `0x00412AE0`): reads `DamageRigidList` (at most 0x1400 / 0xA0 = 32 entries, "ScrDamageList ListNumOver!!"), per entry its index, hit points, `ColList`, `MeshList`, level 0's commands; every entry starts at level 0; `+0x4C` = 1 when any |
| `0x0092B680` | translated | DRInfo damage (callers `0x00AA14B0`, `0x00412320`, `0x0040EBA0`): for each live entry not locked (`+0xC` bits 31 / 28, the object's bit 30): reads each current-level body's hit (`0x00915860`: attack id, flags, damage); a hit opens a 20-frame lock (bit 29, counts down by the world rate); damage 99999 when the entry has flag 8 and the hit flag 0x400000, or flag 2; id 0x146 without those does nothing; flag 1 ignores all but ids 0x56 / 0x57; flag 4 only id 0x18E; damage carries over levels: each level's hit points absorb it, at 0 the owner's vfunc +0x2F4(level), the level effect / sound, `EffKt` max into `+8`, the next level's commands and body transforms, then the next level (if it has bodies or meshes) or the entry ends (level 0xFF); returns 1 when hit. Ported: the filter and carry-over in `objects::DamageWork::damage` (lock set before the flag checks); body hit reading not (no `ColList` bodies) |
| `0x0092BCD0` | translated | DRInfo update (callers `0x00AA14B0`, `0x0040EBA0`, `0x00412320`): effect timer `+8` counts down by the world rate; with bit 31 the `+4` timer hides the object at 0 and deletes it once both ran out; per entry: bit 30 timer `+0x10` → all levels off; bit 28 timer `+0x14` → the next level as a hit would (effect, sound, commands, bodies, level or end); object bit 30 → the `+0x10` fade (`0x009295C0`) then delete; `CommandList` fades (`0x0092AC10`) until done |

### `DatsuSetTable` (the Zandatsu reward colour table, `datsuSetTable.bxm`)

| Address | Status | What it does |
|---|---|---|
| `0x0093BCB0` | documented | `DatsuSetTable` destructor |
| `0x0093BD60` | documented | `DatsuSetTableManager` destructor |
| `0x0093BDD0` | documented | give Raiden a Zandatsu reward by colour (callers: Zandatsu / item code `0x00BF0530`, `0x00B8C2B0`, ..): `+0x13E0` = 0; 0 → full refill (`0x00B94770` of `0x00B7C980(0)`, energy `0x00BE8310`); 1 → `+0x13E0` = 1, `+0x13E8` = 480 frames, gain 100 (`0x00BDA2B0`); 2 → kind 4, `+0x13F0` = 480; 3 → +1000 BP (`0x00C1B9A0` vfunc +0x3C); 4 → kind 2, `+0x13EC` = 480; then gain 50 |
| `0x0093BED0` | documented | `DatsuSetTableImplement` +0x1C: empty |
| `0x0093C000` | documented | `DatsuSetTableManager` +0xC → the implementation `DAT_01B36A20` vfunc +0xC |
| `0x0093C010` | documented | `DatsuSetTableManager` +0x10 → `DAT_01B36A20` vfunc +0x10 (the table of an id) |
| `0x0093C1F0` | documented | roll the Zandatsu colour (~26 enemy callers): only for set kinds 2 / 4 and when the slot is not already rolled (`0x0093E370`): rand 0..99 against the cumulative rates of the class's table (six colours, vfuncs +4 / +8 / +0x10 / +0xC / +0x14 / +0x18); colour 5 or no hit → −1; else the gut is requested with that colour (`0x00405140`, `0x00C5ABE0`) |
| `0x0093C3A0` | documented | `DatsuSetTableManagerImplement` +8 release: refcount −1, marked free at 0 |
| `0x0093C410` | documented | free every loaded table |
| `0x0093C7E0` | documented | purge freed tables (under the lock) |
| `0x0093C8A0` | documented | `DatsuSetTableManagerImplement` +0: thunk of `0x0093C7E0` |
| `0x0093C9F0` | documented | unit array release |
| `0x0093CA60` | documented | resource array release |
| `0x0093CAD0` | documented | unit array allocate (n × 0x1C) |
| `0x0093CD40` | documented | unit array destructor |
| `0x0093CDA0` | documented | resource array destructor |
| `0x0093CE40` | documented | read one `datsuSetTable` unit: the id (`DAT_0164A424`), two rates (`DAT_0164F2E0`, `DAT_0164F2DC`), `white`, `yellow`, `rainbow`, `DAT_0164F2BC` (7 ints) |
| `0x0093D040` | documented | `DatsuSetTableManagerImplement` +0xC: vfunc +4 for the seven ids 0..6 |
| `0x0093D070` | documented | `DatsuSetTableManagerImplement` +0x10: the table loaded for an id |
| `0x0093D0D0` | documented | `DatsuSetTableManagerImplement` destructor |
| `0x0093D220` | documented | read `countOf` units into the table |
| `0x0093D370` | documented | open the named BXM node and read the table |
| `0x0093D3E0` | documented | `DatsuSetTableImplement` constructor: parses the `datsuSetTable` node |
| `0x0093D480` | documented | `DatsuSetTableImplement` destructor |
| `0x0093D500` | documented | `DatsuSetTableImplement` +0: the unit's id for a key (first unit when absent) |
| `0x0093D550` | documented | `DatsuSetTableImplement` +4: column 1 of the unit |
| `0x0093D5A0` | documented | `DatsuSetTableImplement` +8: column 2 |
| `0x0093D5F0` | documented | `DatsuSetTableImplement` +0xC: column 3 |
| `0x0093D640` | documented | `DatsuSetTableImplement` +0x10: column 4 |
| `0x0093D690` | documented | `DatsuSetTableImplement` +0x14: column 5 |
| `0x0093D6E0` | documented | `DatsuSetTableImplement` +0x18: column 6 |
| `0x0093D760` | documented | `DatsuSetTableManagerImplement` +4 get: refcount +1, or load `datsuSetTable.bxm` from the class's DAT |
| `0x00AC66E0` | documented | gut rise sequence, kind 1 (thresholds 214, 250 frames) (`BehaviorDatsu` update `0x00AE8B50`) |
| `0x00AC67C0` | documented | gut rise sequence, kind 2 (`BehaviorDatsu` update `0x00AE8B50`) |
| `0x00AC68A0` | documented | gut rise sequence, kind 3 (`BehaviorDatsu` update `0x00AE8B50`) |
| `0x00AC6980` | documented | gut rise sequence, kind 4 (6000 threshold) (`BehaviorDatsu` update `0x00AE8B50`) |
| `0x00AC6A70` | translated (`datsu_gut::glow_apply`; +0x884 = 0 also sets bit 0 of mesh +0x38 on exact "naizou_dai" (DAT_0169F640) / "blue_dai") | gut glow colours by kind: `blue_dai` / `blue_tyu` / `light_mesh` meshes, a 30-frame rainbow cycle (caller `0x00AE8B50`) |
| `0x00ACDF10` | partial | `BehaviorDatsu` +0x40 gut init (`blade::datsu_gut_ops::gut_init`; missing: the 0x9B4..0x9BC effect-work words): base inits, timers (30, −1), effect works, kind `+0x870` by id (0x40520 → 3, the first → 1 test is overwritten; 0x40521 → 2), colour `+0x87C` = random 0..5, life 120, random tilt 0..30° on x / y, three 100 values, 20 / 20, ids −1 |
| `0x00ACE260` | translated | (`gut_cleanup`) `BehaviorDatsu` +0x44 cleanup: its phantom, effects by kind (`0x00AC6FC0`), attached objects, base cleanup |
| `0x00ACE2A0` | documented | gut rise sequence by kind `+0x870` (`0x00AC66E0` .. `0x00AC6980`) |
| `0x00ACE440` | documented | gut lifetime: count frames `+0x904`, deleted after 5940 (99 s) when `+0x910` |
| `0x00ACE4A0` | translated | (`gut_release`) release the held gut (`+0x988`): detach from Raiden, his hand motion slot cleared, hide, end effect 2 on him and his weapon, HUD vfuncs +0x3C (100) / +0x48, stop its effects (~15 callers incl. the player `0x00B8C2B0`) |
| `0x00AD2EA0` | translated | (`gut_update_k2`) gut of a destroyed machine: once create a "mechanicalDatsu" (0x40520) at the object with its ids / colour words (`+0x96C`..`+0x978`, `+0x8F0`), vfunc +0x1C, play the default motion; when `+0x874` reaches 3 delete itself (caller `0x00AE4E30`) |
| `0x00AD3010` | documented | `BehaviorDatsu` delete by kind `+0x870` (`0x00ACE300`..`0x00ACE3F0`), else delete once |
| `0x00AE4000` | translated | (`gut_follow`, `root_pose`) `BehaviorDatsu` follow (kind `+0x870`): kinds 0 / 3 ride the cut half (`0x00AE11F0`) while not held; kind 2 rides it and, when not held, moves its parent to its root bone's position and angles (vfunc +0x7C) |
| `0x00AE4390` | translated | (`gut_update_k1`) `BehaviorDatsu` kind 1 update: once show and play the default motion (blend 0.2); show once more and set up (`0x00AE2430`); when `+0x874` reaches 3 delete itself |
| `0x00AE45B0` | translated | (`gut_take`) gut taken by Raiden (caller `0x00B88B90`): motion slot rate 1, attach to his bone 0x700 with the gut's attach id `+0x97C` (`0x00A8C5F0`), rise timer 214, frame, show, set up, cloth on, held `+0x988` = 1; kind 0 → step 1 |
| `0x00AE4660` | documented | gut taken (second form, ~6 callers incl. `0x00BF0530`): attach to the holder's bone 0x700 (0x730 in phases 0xCxx), through a kind-2 machine gut's carrier; kinds 1..3 turn the attach record 90° about x; rise timer 214, show; kind 0 loads its `_0_0_clp.bxm` cloth (0.5); cloth on; held; kinds 0 / 1 → step 1 |
| `0x00AE4E30` | documented | `BehaviorDatsu` update by kind `+0x870`: 0 `0x00AE4160`, 1 `0x00AE4390`, 2 `0x00AD2EA0` (machine gut), 3 `0x00AE4460` |

### Game control flags (`DAT_01BEA090` / `DAT_01BEA094`) and their request work

| Address | Status | What it does |
|---|---|---|
| `0x009360C0` | translated | append to a fixed array, returns the new slot (or the first when full) (caller `0x00A81540`) |
| `0x00936750` | translated | `+0x40` = arg and the global `DAT_0188DD78` (or `DAT_0188DD7C` for the second instance `+0x14`) |
| `0x009367E0` | translated | `+0x3BC` = 1 (caller `0x00C29A50`, the game over) |
| `0x00936BC0` | translated | is (object, a, b, c) already in the 16-entry request list (`+0x100` count) |
| `0x00937370` | translated | find a 0x24-byte record by its `+0x10` id over the six tables, returns the table index |
| `0x009373D0` | translated | address of a record in one of six tables (table found by pointer when `+0x48` = 0) |
| `0x00937530` | partial | work reset (fields, timers, SE `+0x3C` stopped, `DAT_0188DD78` / `7C` cleared; `0x00CAE000` / `0x00CAE0A0`, `0x009846C0` / `0x00984A00`) |
| `0x00937770` | translated | add (object, a, b, c) to the request list (max 16, no duplicates) |
| `0x009378B0` | translated | control lock set A: on → `DAT_01BEA094` bit 30, `DAT_01BEA090` or 0x4080C400; off clears them |
| `0x00937920` | translated | control lock set B: `DAT_01BEA090` 0x4180C400 |
| `0x00937980` | translated | control lock set C: `DAT_01BEA094` bit 30, `DAT_01BEA090` 0x40804400 |
| `0x009379E0` | translated | control lock set D: `DAT_01BEA090` 0x0180C400 |
| `0x00937A30` | translated | control lock set E: `DAT_01BEA094` bit 30, `DAT_01BEA090` 0x0080C400 |
| `0x00937A90` | translated | `DAT_01BEA094` bit 20 off for 0; on unless a record of kind 5 is listed |
| `0x00938050` | translated | is the id in the list, else ask vfunc +8 |
| `0x009398E0` | partial | end of the current request (callers: the game over `0x00C29A50`, `0x00593860`, `0x009AF8A0`, `0x009B4730`): by its kind clears the lock set it took (10 / 0x32 / 0x14 / 0x3C → A, 11 / 0x33 / 0x15 / 0x3D → B, 12 / 0x34 / 0x16 / 0x3E → C, 0x17 / 0x3F → D, 0x18 → A + D bits, 2 / 0x1E..0x22 / 0x46..0x48 → bit 20 plus A..D, 5 → E; kinds other than 4 / 5 also clear `DAT_01BEA060` bit 18); stores the request id / kind, then resets the work and the 16 requests |

### Model drawing helpers (LOD, visibility, shadow cascades, camera-occlusion fade, bone palettes)

| Address | Status | What it does |
|---|---|---|
| `0x00A10850` | documented | LOD pick: when the screen size > 30° and the model's LOD-off distance `+0xC` (× `+0x14` first time) is passed → −1 (hidden), unless `DAT_01B7B39C` bit 11; else the first of the three thresholds (`+0`..`+8`) the screen size is under, with 10 % hysteresis around the current LOD, capped at `+0x1C` |
| `0x00A10920` | documented | screen size of a model: radius / (tan(fov/2) × distance) × 100 from the camera (`+0x1B0`), then the LOD (`0x00A10850`, 0.872); forced to the camera's level when given |
| `0x00A10A00` | documented | visibility: in the view frustum (sphere `0x00DE5710` or box `0x00DE58E0` by flag 4 of `+0x364`), and far (≥ 40 m) flag; skipped with `DAT_01B7B39C` bit 29 |
| `0x00A10AE0` | documented | shadow-cascade mask: for models that cast (`+0x364` bit 1): cascades whose volume the bounds touch are cleared from the mask; small far models skipped (radius ≤ 1 beyond 40 m, ≤ 10 beyond 120 m) |
| `0x00A10CF0` | documented | world bounds: centre through the matrix, half extents as \/axis\/ sums (box) or the transformed radius |
| `0x00A10ED0` | documented | player occlusion box: around the target position ±0.35, +0.9 / −0.85 (camera mode 1) or around the player root ±0.42, +0.45 / −0.85 |
| `0x00A10F90` | documented | see-through test: the camera → player segment against the model's visible meshes' boxes (flag bit 0) under the sphere test; 1 when it passes through one |
| `0x00A11250` | documented | camera-occlusion fade: target alpha `+4` when the player is hidden by the model (box or mesh tests), else 1; the current `+0` steps 0.05 a frame toward it, clamped 0..1 |
| `0x00A11350` | documented | upload a bone's matrix to the palette (`0x00F91FC0`, and the previous one `0x00F92020`) |
| `0x00A113F0` | documented | VS constant c24 (4 regs) = the bone matrix (`+0x8E` × 0x40) × the matrix `DAT_01F6C830`, written only when changed (`0x00F994A0` / `0x00F995E0`) |
| `0x00A11460` | documented | VS constant c20 = the bone matrix × `DAT_01F6C7F0` (as `0x00A113F0`) |
| `0x00A114D0` | documented | per-draw matrices by flags: 4 → c16 the world matrix, 2 → c20, 1 → c24 |
| `0x00A11540` | documented | per-draw light index: when the model's light slot (`+0xB0` → `+0xC8`) changes: c195 / c199 (VS) from the light table `DAT_01B85D00` / `DAT_01B85D80`, or c189 / c190 (VS and PS) when `DAT_01BE5550`; zeros for none; then sampler states reset and the draw list (`0x00A07EB0`) |
| `0x00A118E0` | documented | `cMeshBase` batch free (texture refs `+0x4FC`, `+0x4F4`) |
| `0x00A11970` | documented | `cMeshBase` batch init from a WMB batch: material (`0x00FAB380`), vertex / index setup (`0x00A08100`, `0x00A082C0`); flags `+0x51C`: 0x10 when more than 2 bone sets, 1 for skinned formats, 0x2000 / 0x1000 from the batch flags, 0x8000, 0x20; draw state `+0x518` |
| `0x00A11B90` | documented | `cMeshBase` destructor body (colours to 1, buffers freed) |
| `0x00A11BE0` | documented | set every batch's alpha `+0x504` (0 when hidden, 1) |
| `0x00A11C60` | documented | attach a model to a parent bone: the bone by id (`0x00A06DE0`; 0xFFF without a skeleton) → `+0x334` (warns `DAT_0165C8A8` for a missing bone), stores the id `+0x368` (~18 callers) |
| `0x00A11D20` | documented | create the model's batches (0x560 bytes each) from the WMB's batch list |
| `0x00A11E20` | documented | create the model's meshes (`cMesh`, 0x70 bytes: colours 1) from the WMB's mesh list, link to the batches |
| `0x00A11F50` | documented | `cMesh` destructor (array form too) |
| `0x00A12010` | documented | copy another model's pose (bone count must match): matrices `+0xB0` / `+0xF0`, every bone (`0x00A074D0`), flag 0x10000 |
| `0x00A12110` | documented | share another model's skeleton (`+0x360`) and re-attach |
| `0x00A12210` | documented | bone by id: index from the id table (`0x00A06DE0`) → the 0xB0-byte bone record (`+0x350`), or 0 (~1100 callers) |
| `0x00A12290` | documented | bone by id (second copy, ~40 callers) |
| `0x00A12310` | documented | forward to `0x00A07870` (set bone pose; callers: the cut code `0x00ACEE90`, Raiden) |
| `0x00A12750` | documented | allocate the model's draw records: max(LOD counts) + shadow count × 0x44 bytes (`+0x474`), `+0x364` bit 0 when it has shadow meshes |
| `0x00A12890` | documented | copy draw state from another model (the cut source → a piece): pose (`0x00A12010`), materials (`0x00A0A770`), camera alpha `+0x45C` / rate `+0x460`, anisotropy `+0x340`, matching meshes' flags / colours, the 0xD8-byte block `+0x374`, LOD bytes, flags 0x1000000 / 0x400000, the per-mesh timers `+0x450` |
| `0x00A12B20` | documented | read the model's `param` BXM: `DistRate0`..`2` (`+0x180`..`+0x188`), `LostDistRate` (`+0x18C`), `ShadowLOD` (`+0x473`), `HemisphereNo` (`+0x43C`), `ShadowCast` (`0x00A0BA60`), `CamAlpha` (flag 0x100000), `CamAlphaRate` (default 0.3, `+0x460`), `InstallationFixed` (flag 0x2000000), `UseCullAABB` (flag 4), `EventLight` (`+0x444`), `AnisotropicType` 0 / 1 / 2 → 1 / 2 / 4 |
| `0x00A13040` | documented | model draw update: lights (`0x00A2DEE0` / `0x00A2DC20`), draw constants (LOD-off distance default 1000), shadow light slot, light-buffer (`0x00FAC700` / `7D0`), each batch's time (`0x00A08810`, double speed with `DAT_01BEA064` bit 14 + `DAT_01BEA060` bit 30) and texture swap 0xC, per-mesh timers +0.1 (or +0.01) a frame |
| `0x00A13340` | documented | set every batch's alpha (1, or 0 when hidden) (~12 callers) |
| `0x00A13390` | translated | model radius: the largest axis length of its matrix (min `DAT_01651B14`) × the WMB radius `+0x30`; −1 without a WMB (callers incl. the debris score `0x005D8650`) |
| `0x00A134E0` | documented | model visibility pass: bounds (`0x00A10CF0`), LOD (`0x00A10920`), frustum (`0x00A10A00`), shadow cascades unless flags; flag 0x40000 when hidden by the object's own flags |
| `0x00A135C0` | documented | camera-occlusion fade pass: copies a parent's alpha, or runs `0x00A11250` when `CamAlpha` (rate from the camera `+0x74`, or 2.0) |
| `0x00A13F90` | documented | draw permission by object id class: 0x1xxxx / 0x2xxxx / 0x5xxxx by `DAT_01BEA09C` bits 30 / 29 / 27; 0x300xx by option 11, 0x30100.. by option 2; 0xDxxxx bit 19; 0xFxxxx option 13; others options 5 / 3 (`0x009CEF70`) |
| `0x00A14100` | documented | move finished objects (no owner or flag 2 of `+0x4C8`) to the free list (lock-free push, counters) |
| `0x00A14200` | documented | red-black tree insert with a compare callback (node: colour, parent, left, right) |
| `0x00A14400` | documented | red-black tree erase |
| `0x00A14650` | documented | build the free list of 0x1F0-byte draw records (lock-free push) |
| `0x00A147A0` | documented | free the WMB's bone / vertex-group work |
| `0x00A14870` | documented | allocate the skeleton work: n bones × 0xB0 (constructed by `0x00A047A0`), m × 0x14 id-table entries, the id table (`0x00A0D7F0`) |
| `0x00A14990` | documented | 0x24-byte material-ref record destructor (array form too) |
| `0x00A14A50` | documented | read the WMB bones (0x1C-byte records → bone records) and the bone id translate table (0x14-byte entries) |
| `0x00A14B80` | documented | read the WMB vertex groups (0x18-byte records: vertex / extra / index buffers, counts, format; layout via `0x00FAB3F0`) |
| `0x00A14D00` | documented | create the WMB's material work (`0x00A105C0`) and bind it (`0x00A0FD00`) |
| `0x00A15310` | documented | bone world matrix: local rotation (quaternion) + translation × the parent; scale × the parent's scale; flag 1 (no inherited scale: rotations Z·Y·X from `+0x90..+0x98`), flag 0x2000 (parent's translation only), `+0xA4` extra matrix (pre / post by flag 0x40) (~12 callers) |
| `0x00A15760` | documented | bone-set palette: each bone's matrix × its inverse bind offset → 3×4 rows |
| `0x00A158B0` | documented | `cMeshBase` destructor |
| `0x00A159C0` | documented | free the bone-set palettes (0xA8-byte entries) |
| `0x00A15AC0` | documented | allocate the bone-set palettes (n × 0x30 rows, m × 0xA8 sets), the root bone index `+0x8C` |
| `0x00A15BC0` | documented | double-buffered palette update: flip `+0x8E`, rebuild rows (`0x00A15760`, `0x00A0C1A0`), the root matrix transposed into the current slot |
| `0x00A15CF0` | documented | job: per object: finished → free list; else bone update (`0x009FD6A0`), skinning (`0x00A0AB30` when visible meshes), draw request when permitted (`0x00A13F90`) |
| `0x00A15E10` | documented | schedule the model update jobs (`0x00A15CF0` / `0x00A14100` / `0x00A0C900`) on the job system |
| `0x00A15E90` | documented | schedule them threaded unless paused / a cutscene / one core (`DAT_01BE8E50` < 2) |
| `0x00A15F50` | documented | allocate the draw record pool (n × 0x1F0, 32-aligned) |
| `0x00A16210` | documented | free a WMB's model data (bones, groups, materials, meshes, batches, shadow lists; warns while referenced) |
| `0x00A163B0` | documented | create a WMB's model data (bones, vertex groups, batches, meshes, materials, bounding box, LOD tables) (caller `0x00A19920`) |
| `0x00A165B0` | documented | update dirty bones (flag 0x10 or a dirty parent): world matrices unless flags 0x8004, mark 0x20 |
| `0x00A16680` | documented | update every bone from its local transform (quaternion from euler `0x00DDB590` unless flags 0x4002), root through the model matrix |
| `0x00A16800` | documented | draw one batch: bone palette or the single-bone matrix (`0x00FA01F0`), then the draw (`0x00A0D720`) |
| `0x00A168F0` | documented | draw a batch with its LOD distance (`+0x368` = 100 or the table value) |
| `0x00A16F10` | documented | per-draw light constants then draw (`0x00A11540`, `0x00A16950`) |
| `0x00A176F0` | documented | model release (`0x00A07600`, palettes, meshes, batches, material work, WMB refcount) |
| `0x00A177C0` | documented | create the batch draw records from the WMB's batch list (`0x00A0C110`) |
| `0x00A17860` | documented | bind a WMB to the model: model data (`0x00A0A680`), shared or own (`0x00FA25D0` / `0x00FA4D00`), batches, meshes, draw records; bounding box `+0x150..+0x16C`; attach to bone 0 (or the first bone); flags 0x10000, 2 |
| `0x00A17A40` | documented | update the pose from the motion (`0x00A16680`) unless the model is a static one-bone child; flag 0x10000 (~410 callers) |
| `0x00A17AA0` | documented | same as `0x00A17A40` (second copy) |
| `0x00A17B00` | documented | update dirty bones (`0x00A165B0`) for a model with its own skeleton |
| `0x00A17B70` | documented | model free: draw records (`0x00F9A1D0`), the cut work `+0x370` (`0x00A1BDD0`), mesh timers, `0x00D8BC00`, release |
| `0x00A17C30` | documented | `cModel` init (caller `0x009FD350`): bind the WMB (`0x00A17860`), draw records, flags from the create info (cull AABB 4, fixed 0x2000000, 0x1000000, 0x80), anisotropy 4, the `param` BXM (`0x00A12B20`), per-mesh timers, per-batch cull mode from the scale signs, bones of meshes with flag 2, shadow-type per batch by object id (0 / 2 / 4 by class ranges and the tables `DAT_0165C564` / `DAT_0165C57C`); flag 0x20 for classes 0x1xxxx / 0x2xxxx / 0x3xxxx / 0x6xxxx |
| `0x00A18040` | documented | queue one batch's draws (pass ids 0x51 / 0x40 / 0x1B / 0x42 / 0x4B / 0x4C / 0x15 / 0x1A / 0x1C / 0x49) by its blend, camera alpha (`+0x45C` < 1 → pass 0x51 with the alpha key), water / reflection flags and `DAT_01BEA084` bits (`0x00A212C0`) |
| `0x00A183C0` | documented | queue the shadow-cascade draws (cascades 3..0 not masked in `+0x472`) |
| `0x00A184C0` | documented | queue a model's draws: depth key from the camera (`DAT_01BEB8C0` `+0x2D0` plane, 0..0xFFF), the shadow key (0..0x7F), per draw record: the cut-face flag (`0x00BC3C20`) then `0x00A18040` / `0x00A183C0` |
| `0x00A18770` | documented | model draw entry (caller `0x009F8A80`): hidden → `0x00A0AAD0`; else update (`0x00A13040`), then the normal path (`0x00A184C0`) or the fixed passes (2 / 3, 4 / 5, 0x66) by `+0x44E` / flags |
| `0x00A18940` | documented | model system init: draw record pool, lock, model data list cleared |
| `0x00A18980` | documented | model system shutdown (pool freed) |
| `0x00A19070` | documented | per-model visibility then (unless hidden by flags) camera alpha, the palette flip (`0x00A15BC0`) when dirty, and the draw-record update |
| `0x00A19180` | documented | visibility for a `CamAlpha` model: flag 0x1000 under `0x00D467A0`, else 0x200000, then `0x00A19070` |
| `0x00A193C0` | documented | `cParts` / `cModelBase` destructor body (distances −1, `+0x194` = 0.85) |
| `0x00A19540` | documented | `cModel` destructor body (model freed, LOD bytes reset, camera alpha 1 / rate 0.3) |
| `0x00A19620` | documented | model data record constructor |
| `0x00A196D0` | documented | `cModelBase` destructor |
| `0x00A196F0` | documented | `cModel` destructor |
| `0x00A19870` | documented | model data record destructor |
| `0x00A198D0` | documented | return a model data record to the pool when it belongs to it |
| `0x00A19920` | documented | model data by WMB pointer: look up the cache tree (`DAT_01B7B398`), else build one (`0x00A163B0`) and insert it ("model data alloc error" `DAT_0165CAD0`) |
| `0x00A19A90` | documented | release the model data of every WMB inside a freed memory range |
| `0x00AC8F80` | documented | first mesh's alpha (`+0x320` mesh `+0x1C`) |
| `0x00AC8FD0` | documented | set every mesh's alpha (`+0x1C` of each 0x70-byte mesh) |
| `0x00AC9210` | documented | hide meshes by name (flag 1 of mesh `+0x38`) on the body object or this one |
| `0x00AC9300` | documented | show meshes by name (clear flag 1 of mesh `+0x38`) on the body object or this one |
| `0x00AC9420` | documented | hide meshes whose name matches a pattern (`0x00FDBBD0`) |
| `0x00AC94E0` | documented | show meshes whose name matches a pattern |
| `0x00AC95A0` | documented | show / hide meshes by pattern (`0x00AC9420` / `0x00AC94E0`) |

### Enemy caution / lock-on helpers (`cEnemyCautionStateManager` side, `cLockonPartsList`)

| Address | Status | What it does |
|---|---|---|
| `0x00A85150` | translated | lock-on part list: set the enable word of the entry with the given bone (callers: RAY `0x0054F6A0`, `0x00AF9EB0`, `0x00B016A0`) |
| `0x00A852E0` | translated | lock-on part list: give an entry a priority bonus (flag 1, `+0x2A` bonus, `+0x2C` radius) |
| `0x00A85390` | translated | the caution owner's object (`0x00A7C8A0` of the handle), when alive and not `+0x4E4` (else level 0) |
| `0x00A866A0` | translated | lock-on target pick (callers: Raiden `0x008892A0`, `0x00BD7640`, ..): marks the enabled parts on screen within ±(w, h) of the centre (flag 1) and those whose height range contains the player's (flag 2); then the on-screen part with the highest priority (+ bonus when within its radius), ties by distance, optionally within an angle of a direction; outputs the owner, the part's position and offset |
| `0x00A86B20` | translated | lock-on target pick without the angle filter (callers `0x00A97030`, `0x00A97190`) |
| `0x00A87500` | translated | caution level exit callback (owner vfunc +0x29C) unless the owner is dead (`+0x4E4`) |
| `0x00A87680` | translated | level entry callback (vfunc +0x2A4); unless `+0x134` bit 27 the owner's wait `+0x824` = 0, `+0x828` = 120 |
| `0x00A87700` | translated | level entry callback (vfunc +0x2A8) |
| `0x00A87760` | translated | level exit callback (vfunc +0x2AC) |
| `0x00A87940` | translated | level 1 callback (vfunc +0x2C4) |
| `0x00A87990` | translated | level 2 callback (vfunc +0x2C8) |
| `0x00A879E0` | translated | level 3 callback (vfunc +0x2CC) |
| `0x00A87A30` | translated | level 4 callback (vfunc +0x2D0) |
| `0x00A87A80` | translated | can the caution manager react: active (`+0x134` bit 31), a level, not in a cutscene / event (`DAT_01BEA060` bits 30 / 27), enabled `+0x118`, not locked (bit 24); option 6 vs the owner's class test; owner vfunc +0x2D4 |
| `0x00A87B80` | translated | clear the sub-state array and the timer `+0x108` = −1 |
| `0x00A881B0` | translated | drop to level 3 (`0x00A85340(3)`) with the level's callback, then exit callbacks (`0x00A87500` below 3, else `0x00A87760`) |
| `0x00A88250` | translated | notice at a point (~27 callers): when able, battle (`0x00A88080(1)`) and the point `+0x120` (or the given object's position) |
| `0x00A884F0` | documented | battle unless locked |
| `0x00A885D0` | translated | to level 2 (`0x00A87EA0(2)`) unless locked or already at 1 / 2 |
| `0x00A88880` | translated | `cLockonPartsList` destructor |
| `0x00A889E0` | translated | add a lock-on part (bone, owner, offset, priority, flags) unless listed |
| `0x00A88BE0` | translated | caution message: at level 1 → `0x00A881B0`, at 3 / 4 → `0x00A885D0` |
| `0x00A891A0` | translated | sub-state array release |
| `0x00A89210` | translated | sub-state array allocate (n × 8) |
| `0x00A89480` | partial | caution manager init (~29 callers): 8 sub-states, the owner, the kind `+0x44`, timer 30 frames `+0x138`; with a table: `0x00A82B40`, active bit 31, `0x00C54F40` |
| `0x00A89F40` | translated | sub-state array destructor (`cEnemySubState`) |
| `0x00AC87B0` | translated | `BehaviorEmBase` +0x348 off-screen timer: true in debug / event flags of `DAT_01BEA060`; false while the player is busy; locator `0` within the middle of the screen and in front → timer `+0xBD0` = 0; else it adds the frame time, true at the limit |

### Items (`cItem*` possessions and stage drops, the item objects `It*`)

| Address | Status | What it does |
|---|---|---|
| `0x005E86C0` | documented | item: `+0x910` = arg (setter; callers in the item code `0x00954A90`..) |
| `0x005E88C0` | documented | item wander init (caller `0x0094D0D0`): timers `+0x8C8` = rand(param[3], param[2]), `+0x8D0` = rand(param[1], param[0]) unless `+0x90C`; heading `+0x8C0` = the yaw toward the player (rand ±180° without one); `+0x908` = 0x100, turn rate = param `+8` in radians |
| `0x005E8A00` | documented | item: motion flag 2 (`0x00A8CB50`), stores the position in `+0x930` |
| `0x005E8A40` | documented | item: `+0x965` = 1, `+0x968` = arg |
| `0x005E8F90` | documented | caller `0x00C104B0`: vfunc +0x320 with 1/60, `+0x26D8` = 1, `+0x26D4` = 0 |
| `0x005E9460` | documented | item getter `+0x938` |
| `0x005E9780` | documented | item 0x70200 colour by kind: looks the kind up in the 23-entry table `DAT_01645190` (kind, RGBA8) and sets the mesh-1 colour `+0x80`..`+0x8C` |
| `0x005E9F50` | documented | item set data `+0x874`: hashes 0x0D92BB0F / 0x4CBFDA41 tint the mesh named at `0x01645164` (0.392, 1, 0.914), 0x23A6F56D / 0x3855170F (0.98, 0.667, 0.235); item 0x70200: hash 0x263B6DAE → mesh-1 colour white, 0x513C5D38 → (0.4, 0.267, 0.2) |
| `0x005EA350` | documented | item 0x70200 mesh-1 colour: white when `0x00D46780`, (0.4, 0.267, 0.2) when `0x00D467A0` |
| `0x00944D60` | documented | item: `+0x26D8` = 1, `+0x26D4` = 0, vfunc +0x320(1/60), vfunc +0x220(1.0) (caller `0x00C104B0`) |
| `0x00944DA0` | documented | same as `0x00944D60` |
| `0x00944DE0` | documented | same as `0x00944D60` |
| `0x009452B0` | documented | first listed item with flag 0x200 and a value: its value, or 0 when flag 0x10 (then `0x00938DB0` on its `+0x4C`) (caller `0x00B7C5B0`) |
| `0x00948180` | documented | hide and delete every object of a kind within a radius of a point (`0x00A81540`), then mark the debris pending (`0x0093DB80`) |
| `0x009484D0` | documented | use the first item with flag 0x1000 (caller `0x00B7C5B0`, ..): its object's vfunc +0x324, body flag 1 off (`0x005E2DD0`), clears objects within 3 m of the player (`0x00948180`), the vfunc +0x114 of the object at the item's `+0x7B0` (word index 0x1EC) |
| `0x009491E0` | documented | `cItemBase` +0: name "cItemBase" |
| `0x009491F0` | documented | `cItemBase` +8: empty |
| `0x00949200` | documented | `cItemBase` +0xC: empty |
| `0x00949290` | documented | copy the 0x48-byte item description into `+8`, then vfunc +8 |
| `0x00949590` | documented | `cItemStageDrop` +0x18: with an object, set its position (`0x00A7CE90`) |
| `0x00949650` | documented | `cItemStageDropChip` +0x20: empty |
| `0x00949660` | documented | `cItemStageDropChip` +0x18: store a 16-byte vector at `+0xA0` |
| `0x009496E0` | documented | `cItemPossessionBase` +0: name |
| `0x009496F0` | documented | `cItemPossessionBase` +0x10: base name "cItemBase" |
| `0x00949700` | documented | `cItemPossessionBase` +0x48: returns 0 |
| `0x00949710` | documented | `cItemPossessionBase` +0x4C: returns 0 |
| `0x00949720` | documented | `cItemPossessionBase` +0x50: returns 0 |
| `0x00949770` | documented | count getter `+0x54` (caller `0x00B876D0`) |
| `0x00949780` | documented | `cItemPossessionBase` +8: max `+0x58` = description `+0x10` |
| `0x00949790` | documented | `cItemPossessionBase` +0x14: max `+0x58` |
| `0x009497A0` | documented | `cItemPossessionBase` +0x30: use: if vfunc +0x44 (empty) is false, consume (vfunc +0x24) |
| `0x009497D0` | documented | `cItemPossessionBase` +0x34: same as +0x30 |
| `0x00949800` | documented | `cItemPossessionBase` +0x38: same as +0x30 |
| `0x00949830` | documented | `cItemPossessionBase` +0x3C: returns 0 |
| `0x00949840` | documented | `cItemPossessionBase` +0x40: returns 0 |
| `0x00949850` | documented | `cItemPossessionBase` +0x2C: full (max ≤ count) |
| `0x00949870` | documented | `cItemPossessionBase` +0x44: empty (flag 0x10000) |
| `0x009498B0` | documented | `cItemPossessionBase` +0x54: add to the count, clamped to the max |
| `0x00949910` | documented | `cItemPossessionWeaponGun` +0: name |
| `0x00949920` | documented | `cItemPossessionWeaponGun` +0x10: base name |
| `0x00949970` | documented | `cItemPossessionWeaponGun` +8: from the description: max `+0x58` (`+0x10`), magazine `+0x60` (`+0x40`), reload `+0x6C` (`+0x3C`), hard-mode magazine `+0x64` (`+0x44`); loaded / reserve 0 |
| `0x009499A0` | documented | `cItemPossessionWeaponGun` +0x30 fire: reload when the magazine `+0x68` is empty, then −1 (0 → fail) |
| `0x009499E0` | documented | `cItemPossessionWeaponGun` +0x40 reload: moves min(reload amount, reserve `+0x5C`) into the magazine |
| `0x00949A20` | documented | `cItemPossessionWeaponGun` +0x48: magazine |
| `0x00949A30` | documented | `cItemPossessionWeaponGun` +0x4C: magazine + reserve |
| `0x00949A40` | documented | `cItemPossessionWeaponGun` +0x50: max (`+0x64` when `DAT_01BEA024` = 12, else `+0x60`) |
| `0x00949A60` | documented | `cItemPossessionWeaponGun` +0x20: reserve − n (min 0) |
| `0x00949A80` | documented | `cItemPossessionWeaponGun` +0x28: reserve = n (clamped to +0x50), magazine 0 |
| `0x00949AB0` | documented | `cItemPossessionWeaponGun` +0x3C: has reserve |
| `0x00949AC0` | documented | `cItemPossessionWeaponGun` +0x54: reserve + n (clamped), reload when empty |
| `0x00949B00` | documented | `cItemPossessionWeaponGun` +0x2C: full (max ≤ magazine + reserve) |
| `0x00949B40` | documented | `cItemPossessionWeaponGranade` +0: name |
| `0x00949B50` | documented | `cItemPossessionWeaponGranade` +0x10: base name |
| `0x00949BA0` | documented | `cItemPossessionWeaponGranade` +8: max `+0x58` (`+0x10`), hard max `+0x5C` (`+0x44`) |
| `0x00949BC0` | documented | `cItemPossessionWeaponGranade` +0x14: max (`+0x5C` when `DAT_01BEA024` = 11) |
| `0x00949BE0` | documented | `DAT_01DC08B0` = not `DAT_01BEA094` bit 18 (caller `0x0094DB50`) |
| `0x00949C40` | documented | `cItemPossessionCure` +0x14: max (`+0x60` when `DAT_01BEA024` = 10) |
| `0x00949C60` | documented | `cItemPossessionCure` +8: max `+0x58` (`+0x10`), cure `+0x5C` (`+0x38`), hard max `+0x60` (`+0x44`) |
| `0x0094A8E0` | documented | kind 8 → 11, 9 → 20, else 0 |
| `0x0094AA20` | documented | item hash → message id for the get display (0x3855170F 0x7D, 0x4CBFDA41 0x7E, 0x0D92BB0F 0x73, 0x23A6F56D 0x74, 0x5E77DF51 0x78, 0x6F2396E8 0x7F, 0x2A5686E6 0x70, 0x4B211EB7 0x71, 0x3800CB76..0x2250063D 0x69..0x6F, 0x1E2EEB96 0x96, 0x18BA9938 0x97, 0x53E64A9D 0x98, 0x154B4AAB 0x99, 0x6929DB00 0x9A, 0x36F036E1 / 0x75D75FE5 / 0x2C88CE8D / 0x49096F56 / 0x263B6DAE / 0x513C5D38 0x90, else 0x76) |
| `0x0094BB80` | documented | is the id in the 11-entry table `DAT_0164FA8C` |
| `0x0094BBD0` | documented | collectible bit n set: hashes 0x15E901D6 (`DAT_01B6F3A0`), 0x6F2396E8 (`DAT_01B6F3B4`), 0x75D75FE5 (`DAT_01B6F3B0`), 0xDEADBEEF (`DAT_01B6F3B8`), 0x3855170F (`DAT_01B758A8`) |
| `0x0094BC80` | documented | count of collected bits for those hashes (20 / 30 / 20 / 5 / 32 bits) |
| `0x0094BDE0` | documented | unlock message on count: 0xDEADBEEF (MIB) 1 / 3 / 5 → `MIB_01` / `03` / `05`; 0x6F2396E8 (left arms) 1 / 2 / 3 / 10 / 20 / 30 → `LEFT_ARM_NN` (`0x0093B4A0`) |
| `0x0094BFE0` | documented | find a key in a 16-pair table (returns the pair) |
| `0x0094C150` | documented | count of set bits in the save words of an item kind (by difficulty flags `0x00D46780` / `0x00D467A0`) |
| `0x0094C290` | documented | `cItemPossessionWeaponHeatKnife` +0: name |
| `0x0094C2A0` | documented | `cItemPossessionWeaponHeatKnife` +0x10: base name |
| `0x0094C2F0` | documented | `cItemPossessionWeaponHeatKnife` +0x1C: +3 (clamped); the get message with the gained count and `core_se_sys_item_get` |
| `0x0094C360` | documented | `cItemPossessionWeaponHeatKnife` +0x18: same as +0x1C |
| `0x0094C820` | documented | RTTI test for class `0x01B35390` (item object) |
| `0x0094C8B0` | documented | RTTI test for class `0x01B353C0` (viscera item) |
| `0x0094C9A0` | documented | new `cItemPossessionWeaponHeatKnife` (0x5C bytes) |
| `0x0094C9D0` | documented | new `cItemPossessionWeaponGranade` (0x60 bytes) |
| `0x0094CD30` | documented | `cItemBase` destructor (deletes its object `+0x50`) |
| `0x0094CDE0` | documented | `cItemStageDrop` +0: name |
| `0x0094CDF0` | documented | `cItemStageDrop` +0x10: base name |
| `0x0094CE00` | documented | `cItemStageDrop` +0x20: empty |
| `0x0094CE10` | documented | `cItemStageDrop` +0x2C: empty |
| `0x0094CE50` | documented | `cItemStageDrop` +0xC update: the object follows its room; state from the object (vfunc +0x300: 1 = lying) sets flag 0x100; the attached effect `+0x60` follows at the offset `+0x70`; below y = −1000 → gone (flag 1); the life `+0x58` counts down at the world rate unless flag 0x4000 / `DAT_01BEA094` bit 9 / not lying, else reset from the description `+0x10` |
| `0x0094D060` | documented | `cItemStageDrop` +0x14: flag 0x100 unless the object (by RTTI cast) reports state 1 |
| `0x0094D0D0` | documented | `cItemStageDrop` +0x24: start the item object's wander (`0x005E88C0`) for class `0x01B35398` |
| `0x0094D120` | documented | `cItemStageDrop` +8: set the item data on its object (`0x005E9F50`) |
| `0x0094D160` | documented | `cItemStageDropInstant` constructor (flags 0x1100, life from `DAT_01B37448`) |
| `0x0094D1B0` | documented | `cItemStageDropInstant` +0: name |
| `0x0094D1C0` | documented | `cItemStageDropInstant` +0x10: base name |
| `0x0094D200` | documented | `cItemStageDropInstant` +0x2C: with the source flag bit 29, `+0x94` = 1 and `+0x90` = source `+0x54` |
| `0x0094D230` | documented | `cItemStageDropCollectable` constructor |
| `0x0094D280` | documented | `cItemStageDropCollectable` +0: name |
| `0x0094D290` | documented | `cItemStageDropCollectable` +0x10: base name |
| `0x0094D2D0` | documented | `cItemStageDropCollectable` set kind `+0x90` and colour (`0x005E9780`) |
| `0x0094D320` | documented | `cItemStageDropCollectable` +0x2C: kind from the source `+0x5C`, colour |
| `0x0094D380` | documented | `cItemStageDropChip` +0x1C: `0x005E8A00` on its object |
| `0x0094D3C0` | documented | `cItemStageDropViscera` constructor (`+0xA0` = −1) |
| `0x0094D420` | documented | `cItemStageDropViscera` +0: name |
| `0x0094D430` | documented | `cItemStageDropViscera` +0x10: base name |
| `0x0094D440` | documented | `cItemStageDropViscera` +0x2C: empty |
| `0x0094D480` | documented | `cItemStageDropViscera` +0xC: the object follows its room, flag 0x100 unless lying, gone below y = −1000 |
| `0x0094D510` | documented | `cItemStageDropViscera` +0x24: the viscera splash (`0x005EB860`) on its object |
| `0x0094D560` | documented | `cItemStageDropViscera` +0x28: when not touched (`0x005E9460`), the item get display (`0x00CBB410`) with the message of `0x0094AA20` |
| `0x0094D7D0` | documented | `cItemPossessionBase` destructor |
| `0x0094D820` | documented | `cItemPossessionBase` +0x1C: +1 (clamped); get message and `core_se_sys_item_get` |
| `0x0094D870` | documented | `cItemPossessionBase` +0x18: +n (clamped); get message and SE |
| `0x0094D8D0` | documented | possession +0x24: −1, empty flag at 0 |
| `0x0094D8F0` | documented | possession +0x20: −n, empty flag at 0 |
| `0x0094D910` | documented | possession +0x28: count = n (clamped), empty flag when 0 |
| `0x0094D950` | documented | `cItemPossessionWeaponGun` destructor |
| `0x0094D9A0` | documented | `cItemPossessionWeaponGun` +0x44: magazine empty |
| `0x0094D9B0` | documented | `cItemPossessionWeaponGun` +0x1C: reserve +1 (clamped); get message and SE |
| `0x0094DA00` | documented | `cItemPossessionWeaponGun` +0x18: reserve + n (clamped); get message and SE |
| `0x0094DA60` | documented | `cItemPossessionWeaponGranade` destructor |
| `0x0094DAE0` | documented | `cItemPossessionCure` +0: name |
| `0x0094DAF0` | documented | `cItemPossessionCure` +0x10: base name |
| `0x0094DB00` | documented | `cItemPossessionCure` destructor |
| `0x0094DB50` | documented | `cItemPossessionCure` +0x30 use: with a count and the player: 0x0D92BB0F (electrolyte) → energy +table[difficulty] at `+0x3C` (`0x00BE8310`, `core_se_sys_item_electro_repair`); 0x23A6F56D (repair) → life +table[difficulty] (`0x00B94770`, `core_se_sys_item_repair`, `DAT_01DC08B0`, the HUD vfunc +0x70); consumes one (difficulty index `DAT_01B76230`, or `0x009C4BF0` in phases 0xE00..0xE20 / `0x00D46710`) |
| `0x0094DCB0` | documented | `cItemPossessionCure` +0x34 use (auto): repair → life + table `+0x14`; electrolyte → energy + `+0x3C`; consumes one |
| `0x0094DE20` | documented | `cItemPossessionCure` +0x38 use: repair → life + table `+0x28` |
| `0x0094E140` | documented | roll a drop from a rate table (by set slot or by key): rand 0..99 over the entries' (rate u16, item u16, variant) list; the item (`0x0094DF20`) unless that collectible is already taken |
| `0x0094E250` | documented | free a rate table's entries |
| `0x0094E3E0` | documented | mark a set item taken (`+0x4C` bit 0); with bit 31 record its id in the first free save slot (`DAT_01B7592C`, 16 slots) |
| `0x0094E550` | documented | clear a set item's pending flags; mark it bit 4 when it had none |
| `0x0094E5E0` | documented | find a possession by its id `+0x10` (~27 callers) |
| `0x0094EA60` | documented | collectible bit test (`0x0094BBD0`) |
| `0x0094EA80` | documented | collectible count (`0x0094BC80`) |
| `0x0094EA90` | documented | collectible count and unlock messages under the item lock |
| `0x0094EC70` | documented | set a collectible bit (the save words of `0x0094BBD0`), save dirty (`0x009C8C00`) |
| `0x0094F090` | documented | item get display slot: refresh the 30-frame timer of the item's slot or take a free one (8 slots) |
| `0x0094F1B0` | documented | `cItemStageDropCollectableDlc` constructor (flags 0x5100) |
| `0x0094F460` | documented | set a collectible bit per difficulty (hashes 0x15E901D6, 0x263B6DAE, 0x513C5D38, 0x3855170F, 0x4CBFDA41), save dirty |
| `0x0094F600` | documented | `cItemPossessionWeaponHeatKnife` destructor |
| `0x0094FB10` | documented | erase one entry from a pointer array |
| `0x0094FC20` | documented | erase one entry from a pointer array |
| `0x00950090` | documented | `cItemStageDrop` destructor |
| `0x009500F0` | documented | `cItemStageDrop` +0x28: the get display (`0x00CBB410`, 0xF00) unless a hard-difficulty set item flag 0x40000 says shown |
| `0x00950190` | documented | `cItemStageDropInstant` destructor |
| `0x009501D0` | documented | `cItemStageDropInstant` +0x1C pick-up: the possession of the same id, if not full: kind 7 → +count `+0x44`, else +1; `core_se_sys_item_get`, display slot, object hidden, gone; set items marked taken |
| `0x00950280` | documented | `cItemStageDropCollectable` destructor |
| `0x009502C0` | documented | `cItemStageDropChip` +0xC update: spawns its `InfoChip` object at `+0xA0` once (with a flag `+0xB4` for class `0x01B3539C`), then flag 0x100 unless lying; gone when the object is |
| `0x009503E0` | documented | `cItemStageDropViscera` destructor |
| `0x00950640` | documented | release a rate table by id (refcount; freed at 0) |
| `0x00950A70` | documented | register a stage drop in the item manager (at 64 drops the oldest taken one is deleted first) |
| `0x009517C0` | documented | save the possessions' counts into the 11 / 9 / 7-entry table (`DAT_01BEA030` 8 / 9 / other: VR / DLC / story), −1 for none |
| `0x00951C80` | documented | new possession from a description: kind 0 gun (0x70), 2 cure (0x68, table `DAT_01B37458`), 14 heat knife (0x154B4AAB) or grenade, else base (0x5C) |
| `0x00951D60` | documented | set a collectible bit under the item lock |
| `0x00951DA0` | documented | item ground filter: accepts a body without a phantom unless its owner is of the classes `0x009F9480` / `94A0` / `9460` / `94C0` |
| `0x00952A10` | documented | spawn a viscera drop: the object (`0x00A82090`) and its `cItemStageDropViscera` |
| `0x00952B90` | documented | spawn a collectable drop: object and `cItemStageDropCollectable` |
| `0x00952C50` | documented | spawn an instant drop |
| `0x00952D00` | documented | spawn a collectable drop (no position) |
| `0x00952E60` | documented | spawn a DLC collectable drop |
| `0x00952F10` | documented | spawn a plain `cItemStageDrop` |
| `0x00953180` | documented | `cItemStageDropCollectable` +0x1C pick-up: SE; 0x3855170F (left arm?) → player `0x00B7CA60` and display 4, 0x4CBFDA41 → display 5; sets its collectible bit, display slot; 0x75D75FE5 shows the count (display 3); gone; set items marked taken |
| `0x00953290` | documented | `cItemStageDropChip` constructor (10-entity array, flags 0x1100) |
| `0x00953340` | documented | `cItemStageDropChip` +0: name |
| `0x00953350` | documented | `cItemStageDropChip` +0x10: base name |
| `0x00953360` | documented | `cItemStageDropChip` +0x28: empty |
| `0x00953370` | documented | `cItemStageDropChip` +0x14: empty |
| `0x00953AA0` | documented | load one rate table BXM and add it |
| `0x00953D30` | documented | save the possessions (`0x009517C0` into `DAT_01B758AC`) |
| `0x00953D50` | translated | rebuild the possessions from the saved counts; nothing at all unless `0x00DD3290()` answers non-zero, then the list is always emptied |
| `0x00953E30` | documented | add one of an item to the possessions (creating it), under the lock |
| `0x009544A0` | documented | new `cItemStageDropChip` |
| `0x009544C0` | documented | `cItemStageDrop` +0x1C pick-up: the possession: if not full +1, else (outside phase lists `0x00A4A350`) BP for its value; display, SE, hidden, gone; set items marked taken; phase 0x220's 0x2A5686E6 sets flag 0x57 and `P220_DANBO` |
| `0x009546D0` | documented | `cItemStageDropChip` destructor |
| `0x00954780` | documented | load a rate table by id (refcount) |
| `0x00954980` | documented | rebuild the possessions and copy the 32 saved words to `DAT_018869D0` |
| `0x00955810` | documented | spawn item 0x7F9878C5 (below 20 drops; not when `DAT_01BEA094` bit 25) (caller `0x00AC5D00`) |
| `0x00957480` | documented | drop an item from a rate table at a point (caller `0x00A98EE0`): ground found within 2..10 m (`0x009568F0`, "ItemDropCheck") + 0.5 m; rolled item → `core_se_sys_item_drop`, the drop object, its room / owner, kind 8 / 5 variants |
| `0x00957930` | documented | drop viscera at a point (callers `0x00AC9650`, `0x00AC5D00`): "VisceraCheck" ground; kind 1 → 0x5E77DF51, else 0x36F036E1; SE, the drop, the object's splash vfunc +0x30C |
| `0x00957BD0` | documented | drop a collectable (caller `0x00ACF6E0`) unless its bit is taken: "CollectableCheck", SE, the drop with its variant |
| `0x00AC5D00` | documented | drop items by kind 0..5: viscera, item `0x7F9878C5` ×1, ×1–2, ×1–5, ×10–20 (caller `0x00ACCB40`) |
| `0x00ACCB40` | translated | `Wpb004` / `Wpb005` / `BehaviorBalkan` / `Pl1500Knife` +0x30: base, model scale `+0xB90`, the drop items (`0x00AC5D00`) unless phase 0xF14 / 0xF10, HUD vfunc +0x3C → `enemy::item_manager::enemy_death` |

### Other functions in these ranges

| Address | Status | What it does |
|---|---|---|
| `0x009312F0` | replaced | `EspCtrlCustom` +8: returns 0 |
| `0x00931300` | replaced | `EspCtrlCustom` +0xC: empty |
| `0x00931310` | replaced | `EspCtrlCustom` +0x10: empty |
| `0x00931320` | replaced | `EspCtrlCustom` +0x14: empty |
| `0x00931330` | replaced | `EspCtrlCustom` +0x18: empty |
| `0x00931340` | replaced | `Animation::EspCtrlCustom` destructor |
| `0x009313F0` | translated | the time group's `+0x7C` / 60 (callers in the motion code `0x00E2E390`..) |
| `0x00931400` | replaced | motion event effect: the object's vfunc +0x248 then the effect start `0x00E01020` |
| `0x00931460` | replaced | returns 0 (stub) |
| `0x009315F0` | replaced | forwards to `0x00DDA360(0, ..)` |
| `0x009316E0` | replaced | thunk: `0x00A06520` when the object has `+0xF8` |
| `0x009317C0` | replaced | forwards to `0x00DA4FE0` (camera shake request) |
| `0x00932660` | replaced | on `DAT` files: register the file's HKX data (data manager vfunc +0xC) |
| `0x009326B0` | replaced | on `DAT` files: release the file's HKX data (vfunc +0x10), then `0x00A27FE0` |
| `0x00932710` | replaced | returns 0 (stub) |
| `0x00932720` | replaced | returns 0 (stub, ~100 callers) |
| `0x00932730` | replaced | returns 0 (stub) |
| `0x009327A0` | replaced | forwards to `0x00A308F0`, returns 1 |
| `0x009327D0` | replaced | lookup `0x009F9D60` with a flag (1 when the mode is 1) |
| `0x00932810` | replaced | empty |
| `0x00932820` | replaced | empty |
| `0x00932860` | replaced | returns 0 (stub) |
| `0x00932870` | replaced | empty |
| `0x00932C20` | replaced | returns 0 (stub) |
| `0x00932CC0` | replaced | call the singleton `0x00C209F0`'s first vfunc with the arg |
| `0x00932E50` | translated | `EspCtrlCustomImpl` constructor (8 effect slots) |
| `0x00932EC0` | translated | `EspCtrlCustomImpl` +4: slot pointer `+0x10` for an index above 8, else 0 |
| `0x00932EE0` | replaced | `EspCtrlCustomImpl` destructor |
| `0x00932F40` | partial | motion `SeTrack` sound: the object resolves the event (vfunc +0xBC); flag 0x80 → stop; else post at the bone with the surface switch `RigidAttrTypes` from the foot's ground contact (vfunc +0xF4) |
| `0x009330F0` | documented | camera shake request with a default length `DAT_01BEA264` when negative |
| `0x009335E0` | translated | effect attach work constructor (bone 0xFFF, id 0xFFFF, identity matrix) |
| `0x0095C6A0` | replaced | `vsprintf_s` into an 8-byte buffer |
| `0x0095CAC0` | partial | the player's `0x00BDA140` value (0 without a player) |
| `0x0095CC20` | partial | the player's `0x00BDA140` value (0 without a player) (caller `0x0095FC60`) |
| `0x0095DF90` | translated | erase a 12-byte (handle, timer, flag) entry from the list at `+0x1B4`, returns the next |
| `0x0095E0D0` | translated | erase a 12-byte entry from the list at `+0x1C0` |
| `0x0095E1B0` | translated | append a 0x40-byte record (two keys, two vectors) to a fixed array |
| `0x0095E440` | translated | add an object handle to the watch list `+0x1B4` (timer 0: the −1 default is overwritten before the store) unless listed |
| `0x0095E530` | translated | watch list `+0x1B4` step: drops dead handles, counts each live one up by the world rate; 0 once one reached 1500 frames |
| `0x0095E690` | translated | add an object handle to the watch list `+0x1C0` |
| `0x0095E780` | translated | watch list `+0x1C0` step (as `0x0095E530`) |
| `0x0095E950` | translated | store (a, b, vector, vector) in the 0x40-byte table `+0x864`, replacing the same (a, b) |
| `0x0095EA40` | translated | for each of three listeners of kind 0x13: store the record (`0x0095E950`) |
| `0x0095F000` | translated | forward a record to the listeners when the manager `DAT_01B37560` is active (caller `0x00A5C570`) |
| `0x0095F140` | translated | watch every gut object (ids 0x40501, 0x40520) in list `+0x1B4`; 1 when any |
| `0x0095F260` | translated | watch every gut object in list `+0x1C0` |
| `0x0095F380` | translated | count the objects of ids 0x2C300, 0x2C330, 0x21010, 0x2C310 (from the 128-entity query `0x00C50000`) into `+0x34` |
| `0x00A1D280` | partial | pad button held (`0x00DD93A0`, or the virtual bits `DAT_01B7B798`) by the 23-entry map `DAT_01B77E60` |
| `0x00A1D2D0` | partial | pad button pressed (`0x00DD9400`, or `DAT_01B7B79C`) |
| `0x00A1D370` | replaced | window shutdown (`0x00DF8CE0(1)`, `0x00DDB230`) |
| `0x00A1D390` | replaced | lock init |
| `0x00A1D3A0` | replaced | lock release |
| `0x00A1D3F0` | replaced | empty |
| `0x00A1D400` | replaced | free the boot heaps (13 × `0x00DD3A90`, 26 × `0x00DD4B60`) |
| `0x00A1D5C0` | replaced | the current thread's heap context (`DAT_01B7BEA8` + thread × 0x58) (~50 callers) |
| `0x00A1D670` | translated | window creation: resolution by `DAT_01B6EFB0` (800×600, 1024×768, 1280×720, 1366×768, 1680×1050, 1920×1080), fullscreen `DAT_01B6EFC8`, title "METAL GEAR RISING: REVENGEANCE" |
| `0x00A1D720` | replaced | window message pump step (frame counter `DAT_01DD4F28`) |
| `0x00A1D730` | replaced | window cleanup (`[HW::OsWindow] Warning cleanup.`, `DestroyWindow`, `UnregisterClassA`, `timeEndPeriod(1)`) |
| `0x00A1D740` | replaced | returns 0 (stub) |
| `0x00A1D790` | replaced | clear the 10 × 16-byte table `DAT_01B7B6F0` |
| `0x00A1D7B0` | replaced | warn for every entry of `DAT_01B7B6F0` still in use, then clear it |
| `0x00A1D830` | replaced | the global heap root (`DAT_01B83AF0`, constructed once) |
| `0x00A1D860` | partial | input init: pad dead zones / repeat (1000 / 200 / 600 ms for pads 0, 1; 1000 / 50 / 100 for 2, 3), clear the 14 pad states, the keyboard and mouse states |
| `0x00A1D9E0` | partial | keyboard / mouse → pad mapping per frame: menus or cutscenes (`DAT_01BEA060` bits 12 / 7, `0x00E6B910`) release the cursor; camera from the mouse (×100, or ×2 accumulated with a 200-unit clamp while aiming, key `DAT_01B77E80`; aim held by key 9 or the player's vfunc +0x32C); movement keys → stick ±1000 (±500 walking, `DAT_01B77E70`); buttons 5..22 through the player's map (`0x00B79F30`); stick values keep the larger of pad and keys; cursor clipped to the window |
| `0x00A1E1E0` | replaced | memory heaps at boot: `CORE_V`, `PL_SKIN_V`, `PL_WEP1..3_V`, `PL_BULLET_V`, `ENEMY_BG_V` (0x5500000), `EFFECT_V`, `UI_CODEC_V`, `UI_MESSAGE_V`, `GLOBAL`, `HAVOK` (0x1400000), `HAVOKUD`, `HAVOKSMALL`, `SOUND`, `SIGNAL`, `MODELRESOURCE`, 5 × `THREADWORK`, the file heaps (`CORE FILE`, `PL FILE`, .., `SHADER FILE`), `CUT DATA` (0x1E00000), `SAVE DATA` |
| `0x00A1E8A0` | partial | pad update (main loop): the four pads read (`0x00DDAAC0`) or cleared, copies for the logic / menu, merged state, keyboard / mouse (`0x00A1D9E0`) |
| `0x00A1EBC0` | translated | fog / DOF parameter block defaults (magic 0x464F44 "DOF", near 0.1 / far 20 / 100 for three sets) |
| `0x00A1EF10` | translated | light-buffer entry slot: the light record (`DAT_01BB1E00` + i × 0xB0) or the default `DAT_01BDDE00` |
| `0x00A1EF40` | translated | light-buffer entry scale (1 without a light) |
| `0x00A1FCC0` | translated | light table pass: 256 × 4 lights: lights out of their room (`+0x5A19C` the current room) get flag 0x20 (and lose flag 1 when flag 4), others clear it; the 0xF000+ ids are global |
| `0x00A1FFE0` | translated | address of the current entry (`+0xBF0` × 12 + 0x1E90) |

<!-- ray-dc end -->

<!-- engine-pass:begin -->

## Engine runtime decompile-first pass (`0x00E80000`–`0x00FE0000`, 2026-10-07)

Status `documented`: read and described here, not ported. `replaced`: a container / string / CRT / D3D9 / middleware wrapper
whose job the port does with Rust std, wgpu / Bevy or its own loaders (listed so the count is complete). Addresses are
functions unless named `DAT_`; `+0xNN` are fields of `this` unless named. "(inferred)" marks names or purposes not proven
by the exe.

### `0x00E86520`–`0x00E9D2C0`: text / BXM archives, ObjReadSystem, FileReadWork

| Address | What | Notes |
|---|---|---|
| `0x00E86520` | index of a `(kind, id)` pair in a table (records of 100 bytes at `+4 → +0x50`, count `+0x58`) | kind `0x7F0000` returns the id itself (low 16 bits); not found → −1 |
| `0x00E91360`, `0x00E913A0`, `0x00E913D0`, `0x00E91810` | the `sys::String` heap (0x4CC20 bytes, flag `DAT_01DDA6A0`): create, alloc (align 4), free, destroy | replaced |
| `0x00E91420` | `sys::InputBxmArchive` open: bind the data, push the root element on the element stack (`+0x5C`), current child −1 | |
| `0x00E916F0`, `0x00E91740`, `0x00E98A40` | `sys::InputBxmArchive` ctor / dtor / deleting dtor (with an `InputTextArchive<char const*,32>` at `+8`, a `cXmlBinary` at `+0x3C`, a `DynamicArray<cXml::ELEM>` stack at `+0x5C`) | replaced (the port's BXM reader `mgrr-formats`) |
| `0x00E91830` | archive slot 4 "enter child by name": scans the current element's children (resuming after the remembered one `+0x70`) for a tag name equal to the requested name, pushes it and loads its text into the text reader | replaced |
| `0x00E919B0` | archive slot 5 "leave": pops the element stack, remembers the child left, reloads the parent's text | replaced |
| `0x00E92D60` | text cursor has more (pos ≠ end and no error) | replaced |
| `0x00E96830` | read a token from a text stream into a sink: when it starts with the quote char, copy up to the matching quote (Shift-JIS lead bytes `0x81..0x9F` / `0xE0..0xEF` copy their trail byte, `\` escapes the next byte); otherwise copy to the end | replaced |
| `0x00E97CB0`, `0x00E97CC0` | archive slots 1 / 3: return 0 | replaced |
| `0x00E97D60`, `0x00E97D70`, `0x00E97D80`, `0x00E97D90`, `0x00E97DA0`, `0x00E97DB0`, `0x00E97DC0`, `0x00E97DD0`, `0x00E97DE0`, `0x00E97E50`, `0x00E97E80`, `0x00E91320` | archive slots 6..16 / 29: forward to the text reader at `+8` (slots 14 / 15 write `0xFC` on success) | replaced |
| `0x00E97EF0` | `std::string::assign(ptr, len)` (handles self-assign; "string too long") | replaced |
| `0x00E98BB0`, `0x00E98C40`, `0x00E98CD0` | text reader: skip spaces, parse a number (`0x00EA36D0` int / `0x00EA3A20` float), require a space or the end after it | replaced |
| `0x00E9C100`, `0x00E9C110` | set / clear bits of `+0x80` (the ObjReadSystem pause mask) | |
| `0x00E9C120` | copy a name lower-cased into a 32-byte zero-padded key | |
| `0x00E9C170` | 32-byte key equality | |
| `0x00E9C520`, `0x00E9CDC0` | ObjReadSystem work: unregister / register the loaded data with the resource system (`0x00DE3530`, `0x00932820` / `0x00932810`, the 0x1C-byte `+8/+0x14/+0x18` record), bit 31 of `+4` = registered | warnings `DAT_016D1C20` / `016D1BDC` / `016D1DD0` / `016D1D90` when the work's flags are wrong |
| `0x00E9C5E0`, `0x00E9CE80` | `ObjReadSystem::Work` slots 3 / 2: a file of the work finished / was released: clear the matching handle (`+0xC` or `+0x10`, flags `4` / `8`, `0x00DE3570(0, 0 or 1)`); slot 3 deletes the work when both are gone | |
| `0x00E9C7B0` | load watchdog: while any work in state 1 has flag 4 (allocation failed), count frames `+0x84` (reset when no live work has idle frames `+0x48`); at 90 the live work with the most idle frames gets bit 8 (evict: state 6 → 8 → 9 drops its data and goes back to state 1, which waits while bit 8 is set), subtract 30 and log once (`DAT_016D1CAC`); nothing starved → counters and every bit 8 cleared | |
| `0x00E9C8F0`, `0x00E9C940` | find a live work (state `+0x4C` ≠ 0) by name key / by id `+0x28` | |
| `0x00E9CBC0`, `0x00E9CC50` | file work "attach" / "detach" (bit 2 of `+0x3C`): for kinds 1..3 load / release the data (`0x00DE4420` / `0x00DE48A0` + `0x00F4B4E0` effect release), notify the listener `+0x58` (slot 1 / 2), register with `0x00932660` / `0x009326B0` | |
| `0x00E9CD30`, `0x00E9CEE0` | pools: 0x200 `ObjReadSystemWork` (0x24 bytes), 0x400 `FileReadWork` (0x5C bytes) + 0x400 list; clears the counters `+0x7C..+0x9C` | |
| `0x00E9CF60` | "id not loading": false while the work of that id is in state 1..5, 8 or 9 | used by the stage / enemy loaders |
| `0x00E9D0B0` | data of a loaded work (state 6) by id, else 0 | |
| `0x00E9D120` | per frame: the watchdog while the mask `+0x80` is set (`0x00A01170` sets bit 1); mask 0 → clear bit 8 and the counters | |
| `0x00E9D1E0` | file work finish: with data (`+0x40` / `+0x44` > 0 and not flag 1) attach and go to state 6 once `0x00DEBC80` reports ready; else state 4 | |
| `0x00E9D2C0` | ObjReadSystem work ready: its file (`+0xC`) is not loading and, with flag 1, its second id `+0x10` neither | |

#### ObjReadSystem file works (`0x00E9D3C0`–`0x00E9FBD0`)

A file work (0x5C bytes, `0x00E9F7A0`) has `+4` kind (3 = object data, 5 / 7 others), `+8` the 32-byte lower-case name key,
`+0x28` id (a running counter `+0x7C` of the system, never 0), `+0x30` data, `+0x34` size, `+0x38` archive, `+0x3C` flags
(1 = released, 2 = attached, 4 = alloc failed, 8 = forced reload, 0x10 = keep, 0x20 = second heap), `+0x40` / `+0x44` the
two reference counts, `+0x48` frames idle, `+0x4C` state, `+0x50` wait frames, `+0x54` priority (+1 for kind 5, −1 for 7),
`+0x58` listener. The system singleton keeps the works at `+0x6C` (count `+0x74`; also `DAT_01DDA8AC` / `DAT_01DDA8B4`).

| Address | What | Notes |
|---|---|---|
| `0x00E9D3C0` | `ObjReadSystem::Work` slot 1 "file loaded": store the data of the matching handle (`+0x1C` / `+0x20`, flag 4 / 8) and register (`0x00E9CDC0`) | |
| `0x00E9D660`, `0x00E9D6A0` | add / drop a reference (`+0x40`) by id (state 0 → 1 on add); warnings on unknown ids / underflow | |
| `0x00E9D710`, `0x00E9D7A0` | add / drop the second reference (`+0x44`) | |
| `0x00E9D860` | clear the listener of a work when it is the given one | |
| `0x00E9D9A0` | free a work's data (detach first), reset counts and state 0 | |
| `0x00E9DA20`, `0x00E9FAC0`, `0x00E9F380` | `ObjReadSystem::Work` dtor / deleting dtor; `FileRead::Listener` deleting dtor | |
| `0x00E9DAA0`, `0x00E9DBC0` | release an object work's file (and its second file with flag 1) / a file by name | |
| `0x00E9DF40` | request a file: a live work of the same name must have the same kind / archive / listener (else a warning); else a new work (kind 6 → 7) with a new id | |
| `0x00E9E0A0` | state 1 "allocate": nothing referenced → free; after the wait, look the size up (`0x00DEB980`, missing → state 7 with a warning) and allocate it (alignment 0x1000); out of memory → flag 4, retry in 60 frames | |
| `0x00E9E170` | state 2 "start read": after the wait, `0x00DEC420(data, size, name, priority)`; failure → retry in 60 frames | |
| `0x00E9E260` | state 9 "re-check": forced reload (flag 8) → free and back to state 1; referenced → state 6; else free | |
| `0x00E9E570` | request + add a reference, returns the id | used by the stage / object loaders |
| `0x00E9E630` | work state machine: 1 allocate, 2 start, 3 finish (`0x00E9D1E0`), 4 cancel (`0x00DEBC30`) → 5 wait for the cancel, 6 loaded (stays while referenced; flag 8 → 8), 7 failed (free once unreferenced), 8 → 9 re-check | |
| `0x00E9E750`, `0x00E9F150`, `0x00E9FA60`, `0x00E9FBD0` | system teardown: delete every object work; free every file work (listener slot 3 told) | |
| `0x00E9E780`, `0x00E9E7C0`, `0x00E9E810`, `0x00E9E8F0`, `0x00E9E9D0`, `0x00E9EA80` | by object id (a list of object works in the `DAT_01DDA8E8` pool): release; ready (`0x00E9D2C0`); loaded (flag 4, and 8 when it has two files); its data pair `+0x14` / `+0x18`; add / drop the second reference of its files | |
| `0x00E9EB50`, `0x00E9EEB0`, `0x00E9EBB0` | find or create the object work of an object id, then request its files: the main file (`0x009FE180` name, `0x009327D0` archive) and, unless flag 2, the second file of the same object if it exists (`0x00DEC390`; flag 1 when it does) | |
| `0x00E9EFB0`, `0x00E9F140` | per frame: step every file work (drop the forced-reload flag while the second count is held; count idle frames of loaded unreferenced kind-3 works), delete works back in state 0; then the watchdog | |
| `0x00E9F4A0` | pointer array allocation (n × 4 bytes, align 0x20) | replaced |
| `0x00E9F5E0`, `0x00E9F7A0` | `ObjReadSystem::Work` / file work constructors | |
| `0x00E9FD40` | start the sound streaming file system (`"sound_stream"`, 2 slots) | |
| `0x00E9FD70` | file system shutdown thunk (`0x00DEBB00` + CRT cleanup) | |

Port (2026-10-19): `mgrr-game` `obj_read/` (file works `file_work.rs`, object works
`object_work.rs`, registry `registry.rs`, `VfsHooks` = the file system over `mgrr-vfs`),
object resources `obj_res.rs`, DAT member lookups `mgrr-formats` `dat_query.rs`. Replaced:
`0x00E91420` (BXM reader: `mgrr_formats::bxm`), `0x00E9F380` (listener dtor), `0x00E9FD40` /
`0x00E9FD70` (CRI file system start / stop: `mgrr-vfs`), `0x00E9FE60`–`0x00E9FF50` (the port
passes the camera to the effect code). File work flag 1 is never set by these functions.

#### Current camera matrices, CRC, number parsing (`0x00E9FE60`–`0x00EA1CD0`)

| Address | What | Notes |
|---|---|---|
| `0x00E9FE60` | the current camera's (`DAT_01BEB8C0`) plane `+0x2D0` | |
| `0x00E9FE70`, `0x00E9FEB0`, `0x00E9FED0`, `0x00E9FEF0`, `0x00E9FF30`, `0x00E9FF50` | the current camera's matrices `+0x1B0` / `+0x1C0` / `+0x1D0` / `+0x1E0` (rows of one matrix, inferred) / `+0x130` / `+0xF0`; without a camera they return small constant addresses (a compiled-in null-object offset) | used by the effect renderer (`0x00F416F0`, `0x00F43BB0`, …) |
| `0x00EA0A50`, `0x00EA0A60` | empty | |
| `0x00EA10E0`, `0x00EA1210` | CRC-32 (table `DAT_016D23B8`, init / final inversion) of a buffer; null → 0 | replaced (name hashes in `mgrr-formats`) |
| `0x00EA1CD0` | decimal digits → 64-bit integer | replaced |

#### Number parsing, effect controller, DOF / filter blends, exposure, clipping (`0x00EA1DD0`–`0x00EB1C20`)

| Address | What | Notes |
|---|---|---|
| `0x00EA1DD0`, `0x00EA3680`, `0x00EA36D0`, `0x00EA3A20`, `0x00EA77B0` | text → number: hex digits; `0x` hex; signed decimal; float through `atof` (sign, digits, one `.`); span of chars from a set | replaced |
| `0x00EA9E60` | set `+0x10` = 1 and the vector `+0x14..+0x1C` | callers `0x00A6F120`, `0x00ACC6E0` |
| `0x00EA9EB0` | clear `+0x68` | |
| `0x00EA9EC0`, `0x00EA9F00`, `0x00EA9FC0` | read the two optional vec4s `+0xB0` / `+0xC0` (valid with bit 7 of `+0x68`); clear them and the `+0x10` flag | |
| `0x00EAA060` | `cEspControler` ctor: list `+0x98` empty, count `+0xA4`, magic `+0x9C` (0xDEEDBEEF → 0xABCDABCD once its lock `0x00DD7240` exists) | see `docs/fx.md` "Owner stops" |
| `0x00EAA260` | add an effect object to the controller's list (push front `+0x98`, count `+0xA4` +1) under the lock | |
| `0x00EAA5B0`, `0x00EAA6E0`, `0x00EAA750` | stop by EST id / all except movement flag 0x8000 / all: `0x00EDBE30(delay, fade)` on every live object (flags `+0x30` without `0xC0000000`) | `docs/fx.md` |
| `0x00EAA7B0` | store five values `+0x10..+0x20` and apply them to every live object (`0x00ED4CA0`) | |
| `0x00EAA840` | detach every object (`+0x84`, `+0x3B8`, links cleared), list emptied | `docs/fx.md` |
| `0x00EAA8C0` | kill all: each object (all, or with 0 only those without `+0x38` flag 0x400000 unless the controller kind `+0x24` is 6) gets flag bit 31, its slot 3 (kill) and bit 27 | |
| `0x00EAA9B0`, `0x00EAAB00`, `0x00EAAD60` | `cEspControler` dtor (kill all, detach, free the lock; warning on a bad magic) / `EspControllerHitStrip` dtor / deleting dtor | |
| `0x00EAABC0`, `0x00EAAC50` | the controller's lock: a 64-bit spin / reader count with an optional critical section (`+8`, used when `+0x20` ≠ 0) | replaced |
| `0x00EAB070`, `0x00EAF7D0` | empty / returns its argument | |
| `0x00EAB260`, `0x00EB0300` | DOF block blend start: three sets of 10 floats (`+0x30`, `+0x58`, `+0x80`) step toward the targets (`+0x160..`) over `+0x284` frames (10, or 1 with time 0); `0x00EB0300` copies the new source sets (`src+0xC/+0x34/+0x5C`) and the 0x21-word block to `+0x154`, the rate `+0x298` | defaults `0x00A1EBC0` |
| `0x00EAB330` | DOF blend step: rate `+0x298` > 0 → add step × rate × 10; else linear steps until the frame count `+0x284` runs out (−1 per frame), then snap to the targets and copy the 0x21-word block into `+0x1D8` and `+0xD0` | |
| `0x00EAB5E0` | DOF keyframe choice by the value `0x00E773A0(DAT_01BE5540)` (inferred: the event frame; `+0x50`/`+0x54` are set 0's StartFrame/EndFrame): set 0 when above `+0x50` (and `+0x50` ≠ `+0x54`), set 1 when above `+0x78`; lerp toward the next set; lerp of that set's five values from its near to its far end (t clamped to 1) into `+0x25C..+0x26C`; none → copy set 0 | |
| `0x00EB0210` | per frame with the event graphic mode (`0x00E6B900` = 3): DOF step and choice | |
| `0x00EB0450` | clear `+0x2AC` | |
| `0x00EAC200` | filter Work lerp `a + (b − a) t`: the byte pairs (count `+0x10`, warning when the counts differ), floats `+0x30..+0x7C` and `+0x90..+0x9C`, 16 records of 0x80 bytes from `+0xA0` (10 floats each), `+0x8A0..+0x8C0` | used by `0x00EB5760` |
| `0x00EAC880` | tone-curve texture (this = `*(mgr+0x60)`, arg the `float[256]`): each value clamped to 0..1, round(v × 255.0) into B, G, R, alpha 255, written into the other of two textures (`+0x20` flips) | `ToneCurve::lut` |
| `0x00EACE00` | eye adaptation: `+0x4438 += (target − it) × +0x2E78` (`kido_spd`), clamped to [`+0x2E6C`, `+0x2E70`] (`kido_min` / `kido_max`); `0x00EB50C0` adds `−(lum − kido_base) × saido_range × kido_range` to `g_Saido` | `render::exposure` |
| `0x00EACEB0` | reset 16 colour multipliers `+0x480..` to 1 (under the lock `+0x590`) | |
| `0x00EADF00` | screen-quad matrices: scale by the target / screen size, flip y, half-texel offset when asked | D3DX |
| `0x00EAE710` | per frame (with `DAT_01EDAB78` and not `DAT_01BEA080 & 0x2000`): lock the previous luminance ring slot (`0x01BE0718 + 0x4C·((DAT_01EDAB9C − 1) mod 4)`, 8 × 8, `0x00F97440`), luma = (0.114478 B + 0.298912 R + 0.586611 G) × `DAT_018D5DF4` (= filter manager `0x018D19C0 + 0x4434` = 1 / hdr_range, set in `0x00EB50C0`; no absolute store exists), feed the eye adaptation `0x00EACE00`; `DAT_01EDD5F0` = 1 | `render::exposure::drive_exposure` |
| `0x00A2F510` | luminance pass (frame slot list `0x00A3AEC0`; not a Ghidra function): ring index `DAT_01EDAB9C` + 1 (wraps after 3); target `0x01BE0630` (8 × 1, `0x00FA66D0`); `0x00EAE060` mode 2 (`Filter03`: 64 taps over u, v ∈ 0.3..0.7, × 1/64) of the scene colour `DAT_01B83C0C` as a 1 × 1 quad at (0, 0); `0x00FA18E0` copies the target into ring slot `0x01BE0718 + 0x4C·k` (8 × 8, made in `0x00A21920`) | `render::filter::luma_pass` |
| `0x00EAF160` | clip a polygon (vec4 vertices) against a plane `n·p + d > 0` (Sutherland–Hodgman); warning when it grows past n + 1 | |
| `0x00EAF5E0`, `0x00EAF630`, `0x00EAF660` | graphics device: create (`0x00FA6050` with width, height, mode) + the device wrapper; per frame `0x00F9D030`; release | replaced (wgpu) |
| `0x00EB1C20` | the first shape (0x60-byte entries, `0x00D900C0`) containing a point among 8 area lists | filter / fog areas (`0x00EB5760`, `0x00A381F0`) |

#### Sun direction, filter constants, visible-quad pass, screen fades, tone curve, copy shaders (`0x00EB1EB0`–`0x00EB6BA0`)

| Address | What | Notes |
|---|---|---|
| `0x00EB1EB0`, `0x00EB1FB0` | GAD light direction: with `+0x61C` the current light's position (`0x00A1FFE0`, w 0); else from the polar / azimuth angles: x = sin p · sin a, z = sin p · cos a, y = cos p (`0x00FDEE60` sin, `0x00FDED30` cos) into `+0x5D0..+0x5D8` | from `0x00A45590` |
| `0x00EB22A0` | write PS constants c189 / c190 (`0xBD` / `0xBE`) when they changed (cache `DAT_01F132A0` / `DAT_01F132B0`) | final filter `0x00A20B10` |
| `0x00EB2340` | bind the filter's extra texture: none while `DAT_01EDD5DC` < 12, else `DAT_01EDD5D8 + 0x210` | |
| `0x00EB2470` | `cFilterShaderZCullReload` slot 1: six constant handles −1, reload | |
| `0x00EB2490` | visible-quad pass (from the light step `0x00A4B080`): every 4-vertex quad of the 8 registered lists (`DAT_01DDAA90`, 0x18-byte entries with an optional matrix; registered by `0x00EAF360` / `0x00EAF450`) is transformed, clipped against the camera's near plane (`+0x1B0` direction, `+0x344` offset) and four frustum planes (`+0x2E0..+0x31C` × `DAT_016C4358`, `0x00EAF160`), projected (`0x00DA3980`) and ranked by screen area (top 12); quads hidden behind a larger nearer one (every vertex inside its fan with a depth test) are dropped; the survivors (≤ 8) are cut at the near plane (0–4 vertices in front) into `DAT_01EDD2A8` (count `DAT_01DDAB50`) | purpose inferred (portal / window quads read back by `0x00A4B080`); PARTIAL port `render::filter_pass` (clip, fan area, top-12 ranking; the area threshold source, occlusion drop, near cut into `DAT_01EDD2A8` and plane building are not ported) |
| `0x00EB3850` | `{0, 0, 0, 1}` | |
| `0x00EB3F70`, `0x00EB3FE0` | GAD set lookup: of 6 loaded sets (stride 0x388, id first) the one with this id whose slot n exists → handle set × 0x100 + n (warnings on −1 / missing) / the slot's 7-word record | `0x00A381F0`, `0x00EB9FC0` |
| `0x00EB4040` | screen fades (list `+0x7C..+0x80`): colour lerp from the start RGBA bytes (`+0xC..+0xF`) to the end (`+0x10..+0x13`) by frame / (frames − 1), or 1 − `+0x1C` with flag 2; a full-screen quad (draw type 5) with that ARGB and the entry's blend (`+0x20` / `+0x24`, `0x009327A0`); alpha 0 draws nothing | |
| `0x00EB4300`, `0x00EB4340` | fade by id running (frames left or flag 1) / done (not found or no frames left) | ~40 callers (events, menus) |
| `0x00EB4790` | tone curve (this = the frame Work `mgr+0x25C0`, out = `float[256]` at `mgr+0x7C`, arg = lum `DAT_018D5DF8` = `mgr+0x4438`): off = (lum − kido_base `+0x8A4`) × kido_range `+0x8A8`, gain s = 1 − off × 0.005 (`DAT_018D5F00`; ≥ 0.98 unless hdr_range `+0x8A0` = 0.5); knots X = (−5 or −2.5, pnt x + off, 261 or 143, 261), Y = (0, pnt y, 256 or 143, 266); two `StaticSpline<float,18>` walked in 42 steps of n/48, each step a linear ramp of Y/256 × s (clamped 0..1) over the integer X range (negative X → entry 0; > 255 skipped); a tail store of 1.0 at the last index (never reached with the 261 knot) | `mgrr_stage::tone::ToneCurve::build` |
| `0x00EB5CF0` | filter Work blend start: weight `+0x442C`, both Works prepared (`0x00EC3380`), timer `+0x4424` = 0 over `+0x4428` = 10 frames | |
| `0x00EB69B0`, `0x00EB6BA0` | copy-texture shader set-ups (`FilterShaderCopyTex.pso/.vso`; `g_WorldViewProjMatrix`, `g_MatrialColor`, `g_Sampler[0]`), sampler state linear / clamp bits | replaced (wgpu) |
| `0x00EB6A70` | sampler filter choice (point / linear) for the copy shader | replaced |

#### Filter shader objects, filter quads, back-buffer copy, filter Work copy (`0x00EB6C40`–`0x00EC49B0`)

The `cFilterShader*` classes wrap one D3D9 shader pair each; slot 1 ("reset") sets every constant / sampler handle to −1
(sampler state words to `0x1111111`) and reloads (`0x00F9E620`); the set-ups look the named constants up. The port's
post chain does this with wgpu (`docs/re/shaders.md` "Post chain"), so these are `replaced`.

| Address | What | Notes |
|---|---|---|
| `0x00EB6C40`, `0x00EB6E20` | filter shader 00 set-up: `g_WorldViewProjMatrix`, `g_Brightness`, `g_MulColor`, `g_AddColor`, `g_Saido`, `g_BloomColor`, `g_Sampler[0..1]`, `ColorTableTexture[0]` (point, clamp), and the noise variant's `NoiseTexture` (wrap) | replaced |
| `0x00EB7310` | `FilterShaderCopyTex` set-up (as `0x00EB69B0`) | replaced |
| `0x00EB76A0` | filter quad draw (`0x00A3AB10`, `0x00A20B10`, …; with `DAT_01EDAB78`): blend mode 0 off, 1 SRCALPHA / INVSRCALPHA, 2 SRCALPHA / ONE, 3 ONE / ONE, 4 DESTCOLOR / INVSRCALPHA (inferred from the D3DBLEND numbers); z off; the quad matrix (`0x00EADF00`) × the caller's; colour; shader 0 copy, 1 copy-alpha (`DAT_01EDCD80`), 2 colour with alpha from the colour (PS c185); the states restored after | |
| `0x00EB9070` | copy the frame into a target: same size → `StretchRect` (`0x00FA17A0`); else via the back buffer `DAT_01B83C00` and a copy quad, optionally a second alpha-blended pass; then the default 0..65535 depth matrix | |
| `0x00EBA270` | GAD set record by handle (set = low byte, slot = bits 8..23) | |
| `0x00EBBF70`, `0x00EC3660`, `0x00EC3240`, `0x00EC3B70` | `FactoryFixed` pool (0x28-byte items): allocate n × 12 bytes, chain the free list; delete every item | replaced |
| `0x00EBDA80`, `0x00EBDB30`, `0x00EBF550`, `0x00EBF700`, `0x00EBF960`, `0x00EBFBE0`, `0x00EBFDA0`, `0x00EBFF40`, `0x00EC00D0`, `0x00EC0340`, `0x00EC0580`, `0x00EC06D0`, `0x00EC0820`, `0x00EC0AA0`, `0x00EC0BC0`, `0x00EC1030`, `0x00EC1070`, `0x00EC11E0`, `0x00EC1310`, `0x00EC1450`, `0x00EC16B0`, `0x00EC17F0`, `0x00EC1920`, `0x00EC1E40` | slot 1 "reset" of `cFilterShader10` (and 0x00EC4060's), `Oculus`, `00`, `01` / `02`, `03`, `04`, `05`, `06`, `07`, `08`, `09`, `09_Sub`, `09_Sub2`, `10`, `CopyTex` / `CopyTexAlp`, `Gather`, `GatherNoise` base, `ZCopy`, `ZConversion`, `ZLinearConversion`, `Movie`, `2xAAResolve` / `Rot90`, `ZTurn`, `GatherNoise` | replaced |
| `0x00EBDCC0` | screen-fade list tick: running entries count down (`+0x14`); finished ones without the hold flag 1 go back to the free list | |
| `0x00EC1A50` | screen-fade manager teardown (delete items, free the pool) | |
| `0x00EC24A0` | copy of a 0xC0-byte ranked-quad record (`0x00EB2490`) | |
| `0x00EC3220` | `Spline<float>` deleting dtor | replaced |
| `0x00EC3380` | filter Work copy: header (5 words, 8 shorts), floats `+0x30..+0x9C`, 16 records of 0x80 bytes, `+0x8A0..+0x8C8`, 0x54 trailing words | |
| `0x00EC4720` | effect resource: attach the pack data and read its `header.bxm` (`0x00DE3D80`, `0x00E062B0`) | from `0x00F4B9A0` |
| `0x00EC4790` | empty | |
| `0x00EC49B0` | register 22 shader descriptors (`DAT_016D9180..9478`, `0x00F9F050`), then `0x009CE370` | replaced |

#### Effect system: registration, light requests, pack sub-files, object stop, manager (`0x00EC4BA0`–`0x00F44C80`)

| Address | What | Notes |
|---|---|---|
| `0x00EC4BA0` | free the 22 shader descriptors (`0x00F9CB70`) after `0x009CE380` | replaced |
| `0x00EC6040` | effect class registration at boot: ~190 `0x00F80F10` calls (one per `esp*` class / factory id), the model-data pool (`0x00F5C430`) and `0x00F5B4B0` | the factory tables of `docs/fx.md` |
| `0x00EC6FF0` | effect light requests of the frame: each 0x60-byte record (count `+0x3000`) runs its kind's handler (`PTR_016D6E94[kind]`) | with `0x00A4D630` true |
| `0x00EC9740` | handler: a point light (`0x00A382A0`: position, colour `+0x30..+0x38`, range `+0x40`, flags, a `cLightApplyScale` with `+0x48..+0x5C`) | effect type 8 → light manager (`docs/re/lights.md` step 4) |
| `0x00EC75E0`, `0x00EC7600` | effect pack resource ctor / dtor (two file slots, id 0xFFF, a `cXmlBinary`) | |
| `0x00EC7630` | pointer inside either of the pack's two files | |
| `0x00EC7680`, `0x00EC77E0`, `0x00EC78F0`, `0x00EC7A30` | pack sub-file lookups through its `header.bxm` (element by index, then an attribute): an EST table `NNN.est` / `NNN.sst` (number % 1000 as three decimal digits from `DAT_016CACF0`, number / 1000 picks the extension from `DAT_016D4768`; `0x00FDDCCC` is `ldiv`); a texture `NNN.wtb` (file 1); a texture pair `NNN.wta` (file 0) / `NNN.wtp` (file 1); a model pair `<hex×4>.dat` / `.dtt` | from `0x00F498F0`, `0x00F4B160`, `0x00F4B330` |
| `0x00EC7DB0` | fill an effect request record (ids, pack, bone, owner, position block, optional 0x40-byte matrix + flags) | Port: `fx::frame::fill_instance_request` (partial: `0x00E08600(p8)` and `0x00A7C960(&p12)` not modelled) |
| `0x00EC8050` | texture LOD estimate for effect textures waiting (`+0x78` = −1): `0x00F9A380(+0x18)` = 0 → `+0x70..+0x78` = the fallback `+0x7C..+0x84`; else depth = eye distance (`+0x50` = `+0x60`) or the depth of `+0x30` along normalize(`+0x60` − `+0x50`) (0 at the eye); h = 2·tan(fov `+0x48`·0.5)·depth, w = aspect `+0x4C`·h; needed = trunc(`+0x40`·`+0x1C`/w)·trunc(`+0x44`·`+0x20`/h) × the MSAA factor (`0x00F99150`, only 2 / 4 / 8) → `+0x74`; loaded → `+0x70`; ratio clamp(loaded/needed, 0..1) (0 for no need) → `+0x78`. Port: `fx::tex_lod::update_tex_lod` | |
| `0x00ED4CA0` | effect object: flag 0x40000 and the controller's five override values `+0x384..+0x394` | from `0x00EAA7B0` |
| `0x00EDBE30` | effect object stop (delay, fade; the `MOVE` bytes `+0x40E` / `+0x40F` override; keeps the shortest pending values; skipped when flag 0x20 of `+0x6C` and 0x4000000 of `+0x30`) | `docs/fx.md` (`Esp::stop`) |
| `0x00F3B960`, `0x00F405C0` | `cEffResource<cEffectModelData>` free list: clear the 0x1000 slots; singleton construction | |
| `0x00F40EA0`, `0x00F40EF0`, `0x00F40F20`, `0x00F40F60` | effect manager wrappers on the system `+0x1E70`: run slot 4 with `+0x1EF8` set; set / get `+0xC8` / `+0xCC`; slot 6 | |
| `0x00F416F0` | effect manager per-frame camera block: `+0x1ED0` = (`+0x1ECC` ≠ 0); `0x009CE4A0`; `+0x1EFC` pitch fade: s = \|sin(atan2(d.y, \|d.xz\|))\| of target − eye, 1 up to 0.6, then 1 − (min(s,1) − 0.6)/0.4; clears the 15 category words `+0xDB38..+0xDB70` and the masks `+0xDB2C..+0xDB34`; copies view `+0`, eye `+0x40`, target `+0x50`, `0x00E9FEF0()+4` / `0x00F98A90` / `0x00F98AA0` to `+0x60..+0x68`, projection `+0x70`; `+0x6C` += (`DAT_01BE942C` − `+0x6C`)·0.1; `+0x1E74` = `0x00E9FE60()`; vfunc `+0x14` of `+0x1E70` fills the categories; each mask ORs one group of five words. Not decoded: a merge of ten category bits into word 0. Port: `fx::tex_lod::CameraBlock::update` (partial) | `docs/fx.md` lists it as the pitch fade |
| `0x00F41B10` | start an effect (manager): not while flag 2; resolve the pack (`0x00F4B6D0`), count, allocate the instance (system slot `+0x1688`), fill the request (`0x00EC7DB0`), random seed when 0, init with the matrix (identity without one, × the owner's when given), add to the owner's controller (`0x00EAA260`) | |
| `0x00F422C0`, `0x00F44C80` | drain the dead list (lock-free pop): finish each object, drop its class counter (ids < 0x100 or 0x8000..0x8013, else the shared one), delete | |
| `0x00F42F70` | kill every live object whose slot 6 matches the argument | |
| `0x00F430B0` | stop by owner / pack / id (owner 0x80000000 = all; movement flag 0x8000 spared unless asked); fade 0 → 0.01 | `docs/fx.md` |

#### EffectResourceManager: packs, names, textures, models (`0x00F45840`–`0x00F4BED0`)

The manager keeps 4 fixed packs (`DAT_01EE5430` + i × 0x54: 0 = `core`, …; `DAT_018D7270` names) and a sorted table of
loaded packs (`DAT_018D72AC`, count `DAT_018D72B4`, binary search on the id; records 0x58 bytes in `DAT_018D72D8`).
A pack record: `+8` id (0xFFF = none), `+0x2C` name (16 chars), `+0x3C` references, `+0x40` user count, `+0x4C` texture
list, `+0x50` model list. The whole manager is guarded by the `0x00EAABC0` lock and `DAT_01EE6550` (manager alive).

| Address | What | Notes |
|---|---|---|
| `0x00F45840` | reset the frame's effect colour block (`DAT_018D7130` ← `DAT_018D7150`, scale 1) | from `0x00A4B080` |
| `0x00F498F0` | register a pack's EST tables: with a `header.bxm`, each listed variant (`0x00EC7680`); without, try every table number 0..1999 (`NNN.est`, then `NNN.sst`) | `0x00F5A5C0` registers one |
| `0x00F49A20`, `0x00F49D20` | effect model resource ctor / release (0x98 bytes) | |
| `0x00F49AB0` | effect model resource load: from the pack's files, `ef<hex4>.wmb`, `ef<hex4>.wta` / `.wtp` (or `.wtb`), `ef<hex4>_param.bxm` and 32 motions `ef<hex4>_<name>.mot` (names `DAT_018D7170..`) | |
| `0x00F49E10` | `GetNameFromEventNo`: event type 0 → `EV<hex4>`, 1 → `R<room hex3>EV<hex4>`, 2 → `P<phase hex3>EV<hex4>` (room / phase from `0x00932710` / `0x00932720`); asserts on the ranges and sizes | |
| `0x00F4A3F0` | event effect id (`0xE00xxxxx`) → (type = bits 16..19, number = low 16, room or phase) | |
| `0x00F4A450`, `0x00F4A4A0` | pack user count up / down; for an event pack (id ≥ 0x10000, event range) the object read system's second reference is taken / dropped (`0x00E9E9D0` / `0x00E9EA80`, ready check `0x00E9E810`), and on the last release its effects are killed (`0x009E02A0`); warning on underflow | |
| `0x00F4A7A0` | `GetNameFromEffId`: ids 0..3 the fixed names; 0x1000..0x1FFF `r<hex3>` (room packs); 0x2000..0x2FFF `p<hex3>`; event ids by `0x00F49E10`; else the object name (`0x009F8EA0`) | |
| `0x00F4A970` | take a pack record from the pool (`0x00F4C8D0`) when below the limit | |
| `0x00F4AA90`, `0x00F4AB60` | add a texture (`<i>.wtb`, or a `.wta` / `.wtp` pair through `0x00FA4D00`) to a pack: a `cEffResource<Hw::cTexture>` (0x3C bytes) created with the device (`0x00FA25D0`), linked into `+0x4C`; warnings on failure | |
| `0x00F4AC40` | add an effect model (`0x00F49AB0`) to `+0x50` | |
| `0x00F4ACE0`, `0x00F4AE70` | free a pack's textures / models (back to their free lists; warnings for pointers outside the pool) | |
| `0x00F4B0B0` | pack record by id (fixed 0..3 or the sorted table) | ~10 callers |
| `0x00F4B160`, `0x00F4B330` | load a pack's textures (header list, or `NNN.wta/.wtp`, then `NNN.wtb`, for NNN < 255) / models (header list, or `<hex4>.dat` / `.dtt` for i < 0x255) | |
| `0x00F4B4E0` | memory released by the object read system (`0x00E9CC50`): any pack whose data lies in it is dropped with a warning (its effects killed, textures and models freed, record removed from the table) | |
| `0x00F4B6D0` | resolve an effect start: the pack (missing → warning naming it) and the EST file of the effect number (`NNN.est`, or `NNN.sst` for 1000..1999; missing → warning with the number, ≥ 1000 marked as SST) | from `0x00F41B10` |
| `0x00F4B820`, `0x00F4B860` | pack use / unuse by id under the lock | `0x00E00DE0`, `0x00E00E40` |
| `0x00F4B8F0` | release a fixed pack (references 1 → free it, else −1) | |
| `0x00F4B9A0` | load a pack: attach its files and `header.bxm` (`0x00EC4720`), copy the name, textures, models, EST tables, references = 1 | |
| `0x00F4BC40` | release a pack by id (aliases `DAT_01885E50` remap first; 0xFFE ignored): last reference → kill its effects, free, remove; else −1; unknown → warning with its name | ~5 callers (`0x00E00860`, …) |
| `0x00F4BE20` | add a fixed pack (load on first use, else +1 reference) | |
| `0x00F4BED0` | release every pack queued in `DAT_01EE5530` (count `DAT_01EE5428`) as `0x00F4BC40` does; notes when a room pack (0x1000..0x1FFF) was among them | |

#### Effect resources (cont.), pools, model shader objects (`0x00F4C130`–`0x00F92020`)

| Address | What | Notes |
|---|---|---|
| `0x00F4C130` | `SetEffectResource(id, name, data, size)`: aliases remapped; fixed packs → `0x00F4BE20`; a new id → take a record, load it (`0x00F4B9A0`), insert into the sorted table (`0x00F4E660`); an id already loaded must come from the same data / size (then +1 reference), else a warning (with the name when given) | `docs/fx.md` (`EffectResourceManager`); Port (partial): `set_effect_resource` in `mgrr-game` `fx/resources.rs`; the loader `0x00F4B9A0` and the record pool (`0x00F4A970` / `0x00F4CF80`) are `ResourceEngine` hooks, and the equal-key branch of the insert search `0x00F4D6C0` is not decompiled (modelled as overwrite) |
| `0x00F4C3A0` | release the queued packs under the manager's critical section | Port: `release_queued` in `mgrr-game` `fx/resources.rs` (wraps `release_pending`) |
| `0x00F4C4A0`, `0x00F4C520` | append a texture / model resource to a pack's list | Port: `texture_pack_append` / `model_pack_append` in `mgrr-game` `fx/resources.rs` |
| `0x00F4C880`, `0x00F4C8D0`, `0x00F4CA90`, `0x00F4CAE0`, `0x00F4CB30`, `0x00F4CBD0`, `0x00F4CC20`, `0x00F4CD70` | lock-free free-list push / pop of the pack records (0x58), table nodes (0xC), textures (0x3C), models (0xB8) | replaced |
| `0x00F4CF80`, `0x00F4E050` | return a pack record / a texture resource to its pool (warning when outside) | replaced |
| `0x00F4CFD0`, `0x00F4D040`, `0x00F4D0D0`, `0x00F4D130` | per-index resource chains of the texture table (index < 1000 or 0xF000..0xF01F) / model table (< 0x1000 or the same range): link / unlink (warnings on bad indices) | Port: `texture_link` / `texture_unlink` / `model_link` / `model_unlink` on `ResourceTable` in `mgrr-game` `fx/resources.rs`; negative indices refused (DEVIATION) |
| `0x00F4D6C0` | binary search with a compare callback | replaced |
| `0x00F4DF70`, `0x00F4E490`, `0x00F4E5E0`, `0x00F4E660` | sorted pack table erase / append / insert-at-position / insert-or-find | replaced |
| `0x00F5A480`, `0x00F5A5C0` | relocate an EST file's tables: each record's offsets → pointers (warning on a null block) | `mgrr-formats` `est` reader; Port: `relocate_record` / `relocate_est` in `mgrr-game` `fx/resources.rs` (file offsets instead of pointers) |
| `0x00F5B4B0` | free the effect data heap block (`0x00DE3580(0)`) | Port: `free_data_block` in `mgrr-game` `fx/resources.rs` |
| `0x00F5C430`, `0x00F80F10` | `cEspShaderLine` / generic effect shader (`Shimmer_DAF`, `Mosaic`, `OutlineExtraction`, …) reset: handles −1 | replaced |
| `0x00F90060` | store two render settings (`DAT_01EEE948` / `94C`) | from `0x00A30E20` (graphics start-up); Port: `set_render_pair` in `mgrr-game` `fx/resources.rs` |
| `0x00F90120`, `0x00F90150`, `0x00F901C0` | `cModelShaderEventFixed` / `_I` / `EventWeight` reset | replaced |
| `0x00F908F0` | model shader table start-up: 49 model shader objects initialised and their pointers stored by kind (`+0x24C..+0x30C`) | replaced |
| `0x00F90ED0` | free 49 model shader descriptors | replaced |
| `0x00F91FC0`, `0x00F92020` | upload n bone matrices (3 registers each) to VS c40 / c112 when they differ from the cached copy | replaced |

#### Model shader objects, D3D9 device wrapper, frame pacing (`0x00F92220`–`0x00F990E0`)

The device wrapper keeps the `IDirect3DDevice9` in `DAT_01F206D4` and caches the bound state (`DAT_01F2059C` vertex
declaration, `DAT_01F205A0[16]` textures, `DAT_01F20594` index buffer, `DAT_01F20590` shader …) so a call that sets the
same value again does nothing. The port renders with wgpu, so the wrapper is `replaced`; the frame pacing rows are the
behaviour worth keeping.

| Address | What | Notes |
|---|---|---|
| `0x00F92220`, `0x00F92330`, `0x00F93460`, `0x00F93790`, `0x00F93A90` | `cModelShaderFixedDepth` / `WeightDepth` / `Fixed` / `Fixed_I` / `Weight` reset (handles −1) | replaced |
| `0x00F92600`, `0x00F92A80` | fixed / skinned model shader set-up: `g_WorldViewProj` or `g_WorldArray`, `g_MatrialColor`, `g_Sampler0`, optional `g_SetTangent` / `g_SetNormal` / `g_SetColor` | replaced |
| `0x00F95E50`, `0x00F95E80`, `0x00F95E90`, `0x00F95EB0`, `0x00F95F40`, `0x00F95F60`, `0x00F95FA0`, `0x00F96060`, `0x00F96100`, `0x00F96110`, `0x00F961D0`, `0x00F96220`, `0x00F96230`, `0x00F962E0`, `0x00F96420`, `0x00F96440`, `0x00F96550`, `0x00F96580`, `0x00F96E50`, `0x00F96F20`, `0x00F98A40`, `0x00F98A70`, `0x00F98A80`, `0x00F98A90`, `0x00F98AA0`, `0x00F98B40`, `0x00F98B50`, `0x00F98C30`, `0x00F98C40`, `0x00F98CD0`, `0x00F98E50`, `0x00F98F20`, `0x00F97DD0` | empty bodies / constant getters (debug and platform hooks compiled out; the getters return a register value Ghidra does not show, e.g. the screen width / height for `0x00F98A90` / `0x00F98AA0`) | `frame_pacing.rs` `stubs` / `HwGlobals`: 0x00F96420 / 0x00F96440 return 0; 0x00F97DD0, 0x00F98C30, 0x00F98C40, 0x00F98CD0, 0x00F98E50 return 1; 0x00F96E50 / 0x00F96F20 the object's first word; 0x00F98A40 / A70 / A80 / A90 / AA0 return `DAT_01F204DC` / `01F20584` / `01F20580` / `01F206DC` / `01F206E0` |
| `0x00F96FC0` | vertex declaration → usage mask (position 1, blend weight 0x10, indices 0x20, normal 2, texcoord n 0x100 << n, tangent 4, colour 0x10000) | replaced |
| `0x00F97120`, `0x00F971F0` | create a 2D / cube texture from a file in memory (`D3DXCreate…FromFileInMemoryEx`; width rounded up to 4; mips all or 1) into a `Hw::cTexture` | replaced |
| `0x00F972C0`, `0x00F972E0`, `0x00F972F0` | `Hw::cTexture` ctor / dtor / clear | replaced |
| `0x00F97440`, `0x00F974A0`, `0x00F97510` | lock a texture (read-only / discard) → pointer and pitch; unlock (warning on failure) | replaced |
| `0x00F97540`, `0x00F97580`, `0x00F975C0` | `Hw::cRenderTargetInfo`: dtor; set colour target n (< 4); set depth | replaced |
| `0x00F97A10`, `0x00F97B10`, `0x00F97CF0` | draw packet queue (see `0x00F9AEA0`): free / allocate two buffers of passes × slots (≤ 128) with 0x20-byte packets; split the filled cells into ≤ 6 sort jobs (cell index: pass in bits 30.., slot in bits 23..) | replaced |
| `0x00F97DE0`, `0x00F97DF0` | clear / set a pointer | `frame_pacing.rs` `stubs` |
| `0x00F97F90` | `Present`; device lost (`D3DERR_DEVICELOST`) or a pending reset sets `DAT_01F206F4`; warning "present failed." | replaced |
| `0x00F98000` | the time in ticks of 1/3 ms: counter since start-up × the f32 ms per count (`DAT_01DD4F14` = 1000 / QPF, from `0x00DF8110`) × the double `DAT_016B6980` = 3.0, chopped | `frame_pacing.rs` |
| `0x00F98070` | frame end: present, then wait until the frame interval `DAT_01F206EC` has passed since the last frame end `DAT_01F206F0` (`Sleep(remaining ticks / 3)` = the remaining ms per try), then store the new time | `frame_pacing.rs` (not wired: Bevy FixedUpdate paces the port) |
| `0x00F98AD0` | frame interval: mode 1 → 1/30 s, else 1/60 s, × 1000 (`DAT_016C5358`) × 3 (`DAT_016B6980`), chopped: 100 / 50 ticks; mode in `DAT_01F206D0` | `frame_pacing.rs` |
| `0x00F981C0`, `0x00F98250` | the windowed / fullscreen present parameters (back buffer size `DAT_01F206DC` × `DAT_01F206E0`, format 0x15 / 0x16, refresh 60 for fullscreen) | replaced |
| `0x00F98300`, `0x00F98960` | device reset handling (`TestCooperativeLevel`, switching windowed / fullscreen parameters) | replaced |
| `0x00F98510`, `0x00F98BF0`, `0x00F98C00` | scissor rectangle on / off | replaced |
| `0x00F98600`, `0x00F98720` | `SetStreamSource` / `DrawIndexedPrimitive` wrappers | replaced |
| `0x00F98930` | MSAA sample count (0, 2, 4, 8) | replaced |
| `0x00F98A50`, `0x00F98CE0`, `0x00F98D70` | store the clear colour pair / a flag; copy the 6-float viewport | replaced |
| `0x00F98B60` | `Clear` (flags, colour, z, stencil) | replaced |
| `0x00F98C50`, `0x00F98C90` | tile count for a w × h target (80 × 16 tiles, 40 × 8 with 4× MSAA, 80 × 8 with 2×) | replaced |
| `0x00F98CF0` | full-target viewport | replaced |
| `0x00F98ED0` | render target n (< 4) | replaced |
| `0x00F98F30` | primitive count from an index count by topology (list, strip, …) | replaced |
| `0x00F98F80`, `0x00F98FB0`, `0x00F99010`, `0x00F99090`, `0x00F990E0` | cached state set: vertex declaration, reset all, texture stage n, index buffer, shader | replaced |

#### Device wrapper (cont.), texture manager, draw packet queue (`0x00F99150`–`0x00F9AEA0`)

The draw packet queue orders every draw of a frame. A packet (0x20 bytes) is added with `0x00F9AEA0(pass, slot, layer,
key, callback, data)`: pass < `+0x50`, slot < `+0x54` (≤ 128), layer < 3, key < 2^20; its 64-bit sort word is
`((slot | pass << 7) << 3 | layer) << 20 | key` followed by its index (stable). At frame end (`0x00F9AD00`) the filled
cells are split into ≤ 6 jobs, each job sorted (quicksort on the word, `0x00F9A630`) by worker threads, the sorted runs
merged (`0x00F9A7D0`) into one linked list (`+0x3C` first). So draws run by pass, then slot, then layer, then key
(the depth / material keys of `0x00A184C0`). Two buffers alternate (`0x00F9A960`).

| Address | What | Notes |
|---|---|---|
| `0x00F99150`, `0x00F99190`, `0x00F991A0`, `0x00F99300` | empty / constant getters (`0x00F99150` = the MSAA factor read by `0x00EC8050`) | no behaviour |
| `0x00F99180` | thunk of the device reset check `0x00F98960` | replaced |
| `0x00F991F0`, `0x00F99260` | `TextureManager` heap (0x30000) and its 0x800-entry table; on / off flag `DAT_01F126C8` | replaced |
| `0x00F993A0`, `0x00F99400` | set the vertex / pixel shader when it changed | replaced |
| `0x00F994A0`, `0x00F99540`, `0x00F995E0`, `0x00F99620` | VS / PS float constant cache compare (`DAT_01F134D0` / `DAT_01F126D0`, 4 floats per register) and upload | replaced |
| `0x00F99700`, `0x00F99740`, `0x00F997C0`, `0x00F998A0`, `0x00F998D0` | `SetTexture`; sampler address mode (U / V / W, mode 3 → 2); sampler filters (min / mag / mip / anisotropy); clear the 16 cached texture slots | replaced |
| `0x00F999C0`, `0x00F99A40`, `0x00F99CA0`, `0x00F99D30`, `0x00F99D50` | index / vertex buffer lock and unlock (or the shared ring); fill a vertex buffer from memory | replaced |
| `0x00F99B40`, `0x00F99E10`, `0x00F99EF0` | dynamic index / vertex ring: atomic sub-allocation (4-byte aligned; warning when full); create the ring buffer | replaced |
| `0x00F9A130` | `Hw::cRenderTargetInfo` ctor | replaced |
| `0x00F9A1D0`, `0x00F9A310`, `0x00F9A380` | texture table entries (`DAT_018DA4B0`, 0x1C bytes): release; the texture when loaded; the texture when loaded and ready (warnings on bad / unused ids) | replaced |
| `0x00F9A480`, `0x00F9A570` | shader constant / sampler lookup by name in the constant table (`ID3DXConstantTable`); sampler types excluded | replaced |
| `0x00F9A630`, `0x00F9A740`, `0x00F9A7D0`, `0x00F9A9B0`, `0x00F9AA50`, `0x00F9AB40`, `0x00F9AD00` | draw queue sort and merge (above): quicksort, per-job bucket counts, k-way merge, job runners, split, frame build | |
| `0x00F9A960` | draw queue flip: switch buffers, clear the packet and cell counts | |
| `0x00F9ADB0` | fill the per-cell state table from slot 1 of the queue object for every (pass, slot) | |
| `0x00F9AEA0` | add a draw packet (above); a cell marked off (`+0x38` table) is skipped; warnings on bad indices or a full buffer | |

#### Device creation, display modes, shader objects, device reset (`0x00F9B090`–`0x00F9D0B0`)

| Address | What | Notes |
|---|---|---|
| `0x00F9B090`, `0x00F9D030` | dynamic vertex / index ring flip (two halves; unlock the old, lock the new, offsets 0) | replaced |
| `0x00F9B1F0` | atomic aligned sub-allocation from a ring (warning when full) | replaced |
| `0x00F9B2B0` | device creation: present parameters, MSAA probe (8, 4, 2 samples for both back-buffer formats; the lower common one, capped by the setting `DAT_01F20708`); the display mode list matched against 1920×1080, 1680×1050, 1366×768, 1280×720, 1024×768, 800×600 (the largest not above the request wins; its refresh rate kept); the 16:9 picture rectangle: height / width ≥ 0.5625 → bars top and bottom (`DAT_01F206C4` each), else bars left and right (`DAT_01F206C0`); `CreateDevice`; the frame interval (1/30 s with mode 1, else 1/60 s) and the start time | resolution list and letterbox are the visible behaviour |
| `0x00F9BC30`, `0x00F9C010` | set the MSAA sample count (0 / 2 / 4 / 8) and request a reset | replaced |
| `0x00F9BCA0`, `0x00F9C020` | switch to display mode n of the six above (when supported) and request a reset | replaced |
| `0x00F9BE20` | `BeginScene` unless the device is lost | replaced |
| `0x00F9BF20` | copy the 11-word render-target set `DAT_018DA6D4..` | replaced |
| `0x00F9BF90` | flush the pending vertex declaration and shader pair | replaced |
| `0x00F9C030` | default render state table (`DAT_018DA638..`) | replaced |
| `0x00F9C130` | reset the 0x80-byte state block `DAT_01F204E0` | replaced |
| `0x00F9C5F0` | write three render states 0xCF..0xD1 from a block | replaced |
| `0x00F9C750` | sampler filters from a packed word (min / mag / mip nibbles, anisotropy bit) | replaced |
| `0x00F9C7B0`, `0x00F9C880` | vertex / index buffer handle ctors | replaced |
| `0x00F9C7D0`, `0x00F9CAE0` | allocate from the dynamic ring when the buffer has no own storage | replaced |
| `0x00F9C810` | create an index buffer (16- or 32-bit indices) | replaced |
| `0x00F9C8A0` | decode packed normals into a float3 buffer: x and y 11 bits, z 10 bits (signed, ×1/1023 or ×1/511 style scale), all zero → (0, 0, 1), normalised (zero length → (0, 1, 0) with a warning) | the port's WMB reader |
| `0x00F9CB70` | release a COM object at `+4` | replaced |
| `0x00F9CC10` | texture table tick: take finished loads (`0x00FA85C0`), free released entries, mark cube / volume ones (type 3) ready after a probe read | replaced |
| `0x00F9CE80`, `0x00F9CF40` | create a vertex / pixel shader and its constant table | replaced |
| `0x00F9D0B0` | device reset: release the default-pool resources (types 0, 1, 6..10), `Reset`, re-create them at the new back-buffer size (render targets, depth, textures), recompute the 16:9 rectangle; logs "device reset failed / succeed / end" | replaced |

#### Render state cache, texture instances, constants (`0x00F9D650`–`0x00F9F490`)

All `replaced` (wgpu pipelines and bind groups do this in the port).

| Address | What | Notes |
|---|---|---|
| `0x00F9D650` | frame end: pacing (`0x00F98070`) + texture table tick (`0x00F9CC10`) | the pacing is documented in `0x00F98070` |
| `0x00F9D6E0`, `0x00F9D720`, `0x00F9D760`, `0x00F9D7A0`, `0x00F9D810`, `0x00F9D850`, `0x00F9D890`, `0x00F9D8F0`, `0x00F9D930`, `0x00F9D970`, `0x00F9DA00`, `0x00F9DA50`, `0x00F9DA90`, `0x00F9DB30`, `0x00F9DCF0`, `0x00F9DD70`, `0x00F9DE50`, `0x00F9DF20` | cached render states: cull mode (0x16), colour write 1 off (0xC2), z enable (7), z write (0xE), z func (0x17), alpha test (0xF), alpha ref + func (0x18 / 0x19), alpha blend (0x1B), separate alpha (0xCE), blend src / dst / op (0x13 / 0x14 / 0xAB), alpha blend ops (0xCF..0xD1), colour write mask (0xA8, RGB bits / A bit), stencil mode 0 / 1 / 2 (0x34 / 0xB9), stencil fail / z-fail / pass (0x35..0x37), stencil func / ref / mask (0x38..0x3A), stencil write mask (0x3B) | |
| `0x00F9DFB0`, `0x00F9E050` | draw the bound vertex buffer as n primitives of a topology / an indexed draw after flushing the shader | |
| `0x00F9E090` | thunk of the device reset `0x00F9D0B0` | |
| `0x00F9E0E0`, `0x00F9E160`, `0x00F9E1C0`, `0x00F9E260` | texture resource user lists (two chains; flags 2 / 0x20 and 1 / 0x10): add / remove a user (warnings when missing) | |
| `0x00F9E300`, `0x00F9E370` | texture lookup by hash (1033 buckets) under the table lock | |
| `0x00F9E5A0` | allocate an array of n `Hw::cTextureInstance` (0x30 bytes) | |
| `0x00F9E620` | shader object release (two shader / constant-table pairs) | |
| `0x00F9E6D0` | find a shader constant by name in the VS, the PS or both (both → kind 2 when the registers agree, else a warning) | |
| `0x00F9E7B0`, `0x00F9E870`, `0x00F9E930`, `0x00F9E9C0`, `0x00F9EE50`, `0x00F9EEC0` | write a transposed 4×4 matrix to VS / PS / both registers (cached and uncached versions) | |
| `0x00F9EA50`, `0x00F9EC50` | write n float4 constants to VS / PS / both through the cache | |
| `0x00F9EF30` | sampler max anisotropy from a packed sampler word (≥ 1) | |
| `0x00F9F050` | create a vertex declaration and its usage mask (`0x00F96FC0`) | |
| `0x00F9F490` | `Hw::cLockableTexture` ctor | |

#### Textures, shader binding, render targets, device start-up (`0x00F9F4E0`–`0x00FA17A0`)

All `replaced` (wgpu); listed for the count.

| Address | What | Notes |
|---|---|---|
| `0x00F9F4E0` | `Hw::cLockableTexture` dtor | |
| `0x00F9F540` | take a texture table entry (`DAT_018DA4B0`, 0x1C bytes) and queue it | warning when full |
| `0x00F9F5F0` | device teardown: free the resource list, release the swap chains, `IDirect3D9` and the device | |
| `0x00F9F6D0` | indexed draw with the bound buffers | |
| `0x00F9F880`, `0x00F9F940` | `TextureInfoManager` heap (0x50000) and its pools (0xC00 / 0x800 / 0x1000 entries) / teardown | |
| `0x00F9F9F0`, `0x00F9FAC0`, `0x00F9FB80`, `0x00F9FC80` | texture registry by hash: register a texture instance (new or existing record); resolve a hash to the device texture (following aliases, `0x80000000` = direct); same with a 16-entry per-frame cache; get-or-create with the placeholder texture (hash `0x132ED5C3`) | |
| `0x00F9FD80`, `0x00FA0000` | create the textures of a WTA / WTP pair: per entry 2D or cube (flag bit 31), mip flag bit 1, skipped with flag 1, registered by its hash with flag 0x20; table of 0x800 sets (`DAT_01F144D0`); failure frees the set | the port's WTA / WTP reader |
| `0x00FA01A0`, `0x00FA04E0`, `0x00FA06C0` | create a shader pair; with `g_ViewProjMatrix` / `g_WorldMatrix` / `g_MatrialColor` | |
| `0x00FA01F0` | bind a texture to sampler n with its packed sampler word (address, filter, anisotropy), only what changed; vertex samplers 0x100..0x10F get point / clamp | |
| `0x00FA05B0` | ARGB colour → float4 `g_MatrialColor` | |
| `0x00FA0740` | render target n of a target set (or by hash through the registry, cached per frame) | |
| `0x00FA07F0` | resolve a multisampled target into its texture (`StretchRect`) | |
| `0x00FA0850`, `0x00FA08F0` | sampler register lookup in the VS / PS constant table (types 5..14) | |
| `0x00FA0D80` | device start-up: the 0x75330-byte resource list (10000 entries), `Direct3DCreate9`, `0x00F9B2B0` | |
| `0x00FA0E20` | set colour target n (and the depth target with target 0) | |
| `0x00FA0F00`, `0x00FA1080`, `0x00FA17A0` | `StretchRect` from a target to another (rectangles clipped to both sizes; linear filter) | |
| `0x00FA1600` | copy the back buffer's render target data to a texture (`GetRenderTargetData`) | |
| `0x00FA16D0` | move a resource record to the free list | |

#### Render targets, buffers, texture references (`0x00FA17F0`–`0x00FA48F0`)

All `replaced` (wgpu).

| Address | What | Notes |
|---|---|---|
| `0x00FA17F0`, `0x00FA18E0` | `StretchRect` with a rectangle; copy the back buffer to a texture | |
| `0x00FA1A10`, `0x00FA1A90` | texture reference get-or-create (+1) / release (remove from the hash table, free) | |
| `0x00FA1AE0`, `0x00FA1BE0`, `0x00FA25D0`, `0x00FA37B0` | load a WTA / WTP texture set into a holder (under the set lock; set table `DAT_01F144D0`); warnings when already loaded / failed | |
| `0x00FA1D50` | bind a texture with its sampler word | |
| `0x00FA1ED0`, `0x00FA1EF0`, `0x00FA1F10`, `0x00FA1EC0`, `0x00FA21F0` | simple shader: view-projection / world matrix / colour writers; set-up (+ `g_OutLineColor` for the outline variant) | |
| `0x00FA22E0`, `0x00FA2440`, `0x00FA2490` | create / free an index buffer (16 / 32-bit) / a vertex buffer filled from memory | |
| `0x00FA2620`, `0x00FA26B0` | free a render target (with / without its depth surface) | |
| `0x00FA2FF0` | frame begin: point size 512, `BeginScene`, reset the four colour targets and the depth target | |
| `0x00FA30D0` | bind a render-target set: changed colour targets (resolving the old MSAA ones) and the depth target | |
| `0x00FA31C0` | record a default-pool resource for re-creation after a device reset | |
| `0x00FA3260` | frame start: invalidate the constant caches (0x7F7FFFFF), the sampler and texture caches, default states (z on, colour write RGB, z func 4), `0x00FA2FF0`, frame counter `DAT_01F20560` | |
| `0x00FA3610`, `0x00FA3700` | drop a texture instance's reference (placeholder swapped out at < 2 users; freed at 0) | |
| `0x00FA3830` | free a texture set (clear the per-frame cache entries, release each texture) | |
| `0x00FA39A0`, `0x00FA3B30`, `0x00FA3D60`, `0x00FA3F20`, `0x00FA4210` | sampler lookups for the 2D / sprite shaders (`g_Sampler0..3`, `g_UVPos`) | |
| `0x00FA44A0`, `0x00FA44E0`, `0x00FA45A0`, `0x00FA4600` | index / vertex buffer objects: free; create from memory (vertex buffers optionally decode packed normals `0x00F9C8A0`) | |
| `0x00FA4780` | create a render target (MSAA from the setting unless format 8 / 9; a resolve texture with 4× MSAA) | |
| `0x00FA48F0` | create a texture target by kind (0 plain, 1 / 2 render target 0x15, 3 0x1C, 4 0x74 float) | |

#### Render targets (cont.), graphics start-up / shutdown, primitives (`0x00FA4A20`–`0x00FA6750`)

All `replaced` (wgpu).

| Address | What | Notes |
|---|---|---|
| `0x00FA4A20`, `0x00FA4D60` | create a render target with its depth surface (format 0x15, 0x72 for kind 1, `NULL` for kind 5; MSAA from the setting except formats 8 / 9) and a resolve texture | |
| `0x00FA4D00` | load a WTA / WTP texture set into a holder (warning when already loaded / failed) | |
| `0x00FA4DE0` | create a texture target (`0x00FA48F0`; Ghidra names it `CRect::SetRect` by a library-signature match) | |
| `0x00FA4E30` | create an occlusion query (D3D query type 9) | |
| `0x00FA4EB0`, `0x00FA6050` | the dynamic geometry rings: free / allocate (two system heaps, two vertex buffers, two index buffers, halves of the requested sizes) | |
| `0x00FA5730`, `0x00FA6660`, `0x00FA66D0` | bind a render-target set (only when it differs); optionally set the full viewport of target 0 (or the back buffer); bind the back buffer / a given target | |
| `0x00FA5910`, `0x00FA5A00`, `0x00FA6650` | free every texture set / those whose data lies in a memory range | the object read system calls this on release |
| `0x00FA5B20`, `0x00FA5B50`, `0x00FA5B80`, `0x00FA5BB0` | 2D shader set-ups (1 / 1 / 3 / 4 samplers) | |
| `0x00FA5BE0`, `0x00FA5C70` | free an index / vertex buffer object | |
| `0x00FA5CD0` | create a render target into a holder | |
| `0x00FA5D00`, `0x00FA5DF0` | occlusion query table (n queries, texture table `DAT_018DA4B0`) create / free | |
| `0x00FA6150` | graphics start-up: device, texture manager, query table, samplers, texture info manager, four vertex declarations, default render states, colour write RGB | |
| `0x00FA6300` | graphics shutdown: reset the built-in shaders, release the vertex declarations, free texture sets, texture info, queries and the device | |
| `0x00FA6750` | `Hw::cPrimF`: a primitive of n 12-byte vertices copied into the dynamic ring (used by the screen fades) | |

#### Pools, hash tables, shader table, camera sets (`0x00FA8570`–`0x00FC0F40`)

| Address | What | Notes |
|---|---|---|
| `0x00FA8570`, `0x00FA85C0`, `0x00FA87E0`, `0x00FA8830` | lock-free free-list push / pop (texture table entries, loads) | replaced |
| `0x00FA8DF0`, `0x00FA8E80`, `0x00FA8FA0`, `0x00FA9040`, `0x00FA90E0`, `0x00FA92C0`, `0x00FA9350`, `0x00FA9460` | bitmap pools of 8- / 24-byte nodes (allocate the first free bit; heap fallback with a warning when full; free, recursively for chained 8-byte nodes) | replaced |
| `0x00FA9220`, `0x00FA95E0` | texture table entries (0x1C bytes): allocate n and chain them free | replaced |
| `0x00FA9740`, `0x00FA9820`, `0x00FA98C0`, `0x00FAA050` | texture hash table (1033 buckets keyed by `+0xC`): free all; insert; remove; free a node and its two user lists | replaced |
| `0x00FA99F0`, `0x00FB95B0`, `0x00FBFFB0` | fixed-list init (free chains) / allocate | replaced |
| `0x00FAA150` | `cFixedList<tC>::insert` (warning "list max over!") | replaced |
| `0x00FAB380`, `0x00FAB3F0` | WMB vertex-layout / shader table (`DAT_01F21BF8`, 1500 entries of 0xC0 bytes): entry n; index by shader name (case-insensitive); unknown → 0, or 1 when the 9th character is `B` | `0x00A14B80` (WMB vertex groups) |
| `0x00FAB500` | `+0xF68` | |
| `0x00FAC700` | light constants of a draw: colour × intensity by light type (`DAT_01B85B30` table), the w terms from `DAT_01B84188` / `DAT_01B84168` by two indices × `+0x14` / `+0x10` | |
| `0x00FAD610` | delete every object of a table (n at `+0x10`) | |
| `0x00FB10A0`, `0x00FB10E0`, `0x00FB8A40`, `0x00FB8A60`, `0x00FB8A80`, `0x00FB9120`, `0x00FC0B20`, `0x00FC0F40` | shader object resets (handles −1) | replaced |
| `0x00FB2080` | constant getter (empty body in Ghidra) | |
| `0x00FB2A00` | slot 4 ("reload") of every shader in the WMB shader table | replaced |
| `0x00FBA040`, `0x00FBA2F0` | select camera set n (7 matrices of 0x40 per set: view `+0xE00`, projection `+0xE04`, view-projection `+0xE08`, inverse view, …; positions eye / target / up), transposed copies, the normalised view direction (target − eye) `+0xF20`; set 0 | `docs/fx.md` (set 0 / 2), `docs/re/shaders.md` |
| `0x00FBA300` | upload the view constants (VS / PS c0..c15, VS c36..c39) | `docs/re/shaders.md` "View constants" |

#### Camera constant tables, shader resets, UI shader setters (`0x00FC12A0`–`0x00FCF230`)

| Address | What | Notes |
|---|---|---|
| `0x00FC1520` | per frame (from `0x00A51080`): with `DAT_01BEA084 & 0x40000`, camera set 4 is built from set 0 with a sideways offset and blended toward a second pose (`DAT_01BE1FC0..`; factor `DAT_01662568`; an extra rotation from a 5-value block when its w ≠ 0) and the camera FOV `+0x98` (+ `DAT_01BE1FE0`) — a stereo / second-eye camera (inferred; `cFilterShaderOculus` exists); then for 6 of 7 camera sets (list `DAT_016F3CBC` / `DAT_016F3CD8`) the view, projection, view-projection, inverse and three more matrices plus eye / target / up / extra vectors are copied into the constant tables `DAT_01F6B9A0..DAT_01F6C73C`; near / far / two more values of set 0 into `DAT_01F6C924..`; with `DAT_01BEA084 & 0x2000000` a mirror / reflection set (`DAT_01BE8E54` plane, `0x00FBA040(DAT_01F6C900)`) | |
| `0x00FC1ED0` | two 3000-entry fixed lists | replaced |
| `0x00FC1F10` | call slot 1 of every object in two lists, free them | replaced |
| `0x00FC12A0`, `0x00FC13D0`, `0x00FC1FC0`, `0x00FC4990`, `0x00FC49B0`, `0x00FC4A00`, `0x00FC4C30`, `0x00FC4D90`, `0x00FC4ED0`, `0x00FC5000`, `0x00FC5150`, `0x00FC5180`, `0x00FC53E0`, `0x00FC5530`, `0x00FC5660`, `0x00FC5790`, `0x00FC5A90`, `0x00FC5FC0`, `0x00FC6100`, `0x00FC6230`, `0x00FC6580`, `0x00FC67A0`, `0x00FC6AE0`, `0x00FC6CA0`, `0x00FC6DC0`, `0x00FC6F10`, `0x00FC70A0`, `0x00FC7200`, `0x00FC7330`, `0x00FC7350`, `0x00FC7370`, `0x00FC73C0`, `0x00FC7400`, `0x00FC7430`, `0x00FC7AC0`, `0x00FC7F70`, `0x00FC8290`, `0x00FC85A0` | model / post shader resets (`cModelShaderGBuffer` and the others registered by `0x00A26BB0`): handles −1, sampler words `0x1111111` | replaced |
| `0x00FCCB80` | constant getter | |
| `0x00FCEC10`, `0x00FCEC30`, `0x00FCEC50`, `0x00FCEC70`, `0x00FCEC90`, `0x00FCED00`, `0x00FCED90`, `0x00FCEDB0`, `0x00FCEDD0`, `0x00FCEDF0`, `0x00FCEE10`, `0x00FCEEA0`, `0x00FCEEC0`, `0x00FCEEE0`, `0x00FCEF00`, `0x00FCEF20`, `0x00FCEF90`, `0x00FCEFC0`, `0x00FCEFE0`, `0x00FCF010`, `0x00FCF0C0`, `0x00FCF0E0`, `0x00FCF100`, `0x00FCF120`, `0x00FCF140`, `0x00FCF1B0`, `0x00FCF1E0`, `0x00FCF200`, `0x00FCF230` | UI / sprite shader constant setters (three shaders used by `0x00CCACA0`, `0x00CCB150`, `0x00CCB270`, `0x00CCB410`): matrix, colour (4), two UV pairs (2 + 2), a channel selector (1 → (0, 1, 0, 0), 2 → (0, 0, 1, 0), else (1, 0, 0, 0)), on / off flags, a pair, screen / texture size ratio | replaced |

#### UI / sprite shader setters and texture binders (`0x00FCF2E0`–`0x00FD2CE0`)

All `replaced` (the port draws its UI with its own pipeline); the colour rule of the texture binders is worth keeping.

| Address | What | Notes |
|---|---|---|
| `0x00FCF2E0`, `0x00FCF300`, `0x00FCF320`, `0x00FCF340`, `0x00FCF360`, `0x00FCF3D0`, `0x00FCF400`, `0x00FCF480`, `0x00FCF4A0`, `0x00FCF4C0`, `0x00FCF4E0`, `0x00FCF500`, `0x00FCF570`, `0x00FCF5A0`, `0x00FCF620`, `0x00FCF640`, `0x00FCF660`, `0x00FCF680`, `0x00FCF6A0`, `0x00FCF6D0`, `0x00FCF6F0`, `0x00FCF710`, `0x00FCFA30`, `0x00FCFA50`, `0x00FCFA70`, `0x00FCFA90`, `0x00FCFAB0`, `0x00FCFB80`, `0x00FCFBA0`, `0x00FCFBC0`, `0x00FCFBE0`, `0x00FCFC00`, `0x00FD0080`, `0x00FD00A0`, `0x00FD00C0`, `0x00FD00E0`, `0x00FD0100` | constant setters of the UI shaders used by `0x00CCB5C0`, `0x00CCB700`, `0x00CCB840`, `0x00CCAF10`, `0x00CCB030`, `0x00CCADE0` (matrix, colour, UV pairs, channel selector, flags) as in `0x00FCEC10..` | |
| `0x00FD04D0` | upload up to 40 matrices as transposed 3×4 rows to VS c58 (through the cache) | from `0x00CCACA0` |
| `0x00FD1AA0`, `0x00FD1CA0`, `0x00FD1EA0`, `0x00FD2150`, `0x00FD2400`, `0x00FD2600`, `0x00FD2B90` | bind the main texture of a UI shader with filter mode (1 point, 2 linear, 3 keep) and clamp, and write two colour constants: a texture flagged 0x8000000 (alpha-only, e.g. font pages; inferred) → multiply (0, 0, 0, 1) + add (1, 1, 1, 0) so RGB is white and alpha comes from the texture; else multiply (1, 1, 1, 1) + add 0; with the override flag → multiply (1, 1, 1, 1) with add alpha 1 … (RGB from the texture, alpha forced) | the UI colour rule |
| `0x00FD1BF0`, `0x00FD1DF0`, `0x00FD1FF0`, `0x00FD20A0`, `0x00FD22A0`, `0x00FD2350`, `0x00FD2550`, `0x00FD2750`, `0x00FD2800`, `0x00FD2890`, `0x00FD2930`, `0x00FD2CE0` | bind a second / third texture of a UI shader with its filter mode | |

#### UI binders (end), last shader resets, the C runtime (`0x00FD2D90`–`0x00FDFD34`)

| Address | What | Notes |
|---|---|---|
| `0x00FD2D90`, `0x00FD2E20`, `0x00FD2F70`, `0x00FD3020`, `0x00FD36E0`, `0x00FD3830`, `0x00FD38E0` | UI shader texture binders (as `0x00FD1AA0` / `0x00FD1BF0`; the third ones force linear wrap) | replaced |
| `0x00FD4D60`, `0x00FD4EE0`, `0x00FD5320`, `0x00FD5490`, `0x00FD56B0`, `0x00FD57E0`, `0x00FD5910`, `0x00FD5B30`, `0x00FD5C60`, `0x00FD60A0` | shader resets (handles −1) | replaced |
| `0x00FDA39B`, `0x00FDA3E8`, `0x00FDA789`, `0x00FDB512`, `0x00FDB68B`, `0x00FDB6E9`, `0x00FDB75E`, `0x00FDB777`, `0x00FDB894`, `0x00FDB90B`, `0x00FDBA87`, `0x00FDBB6E`, `0x00FDBBA4`, `0x00FDBBAA`, `0x00FDBBD0`, `0x00FDBC60`, `0x00FDBC96`, `0x00FDBD10`, `0x00FDBD90`, `0x00FDC0F1`, `0x00FDC1B0`, `0x00FDC1F0`, `0x00FDC24D`, `0x00FDC43A`, `0x00FDC4A0`, `0x00FDC4E0`, `0x00FDC538`, `0x00FDC686`, `0x00FDC7B0`, `0x00FDC8B0`, `0x00FDC908`, `0x00FDC9C0`, `0x00FDC9F0`, `0x00FDCD51`, `0x00FDCDE9`, `0x00FDD014`, `0x00FDD05C`, `0x00FDD0B0`, `0x00FDD0EA`, `0x00FDD200`, `0x00FDD22C`, `0x00FDD30C`, `0x00FDD33B`, `0x00FDD380`, `0x00FDD440`, `0x00FDD479`, `0x00FDD539`, `0x00FDD5A1`, `0x00FDD7C9`, `0x00FDD88D`, `0x00FDD96D`, `0x00FDDB6A`, `0x00FDDBFE`, `0x00FDDCB6`, `0x00FDDCCC`, `0x00FDDCE0`, `0x00FDDE40`, `0x00FDDED0`, `0x00FDE15B`, `0x00FDE1C8`, `0x00FDE2AA`, `0x00FDE300`, `0x00FDE41D`, `0x00FDE4A0`, `0x00FDE8EB`, `0x00FDE937`, `0x00FDE949`, `0x00FDE96A`, `0x00FDE9DA`, `0x00FDEB47`, `0x00FDEB51`, `0x00FDEB60`, `0x00FDEB7F`, `0x00FDEBC0`, `0x00FDEC25`, `0x00FDECD0`, `0x00FDECDA`, `0x00FDECF0`, `0x00FDED30`, `0x00FDED7F`, `0x00FDED88`, `0x00FDEE20`, `0x00FDEE60`, `0x00FDEEAF`, `0x00FDEEB8`, `0x00FDEF70`, `0x00FDEF84`, `0x00FDEF8D`, `0x00FDF030`, `0x00FDF0A0`, `0x00FDF416`, `0x00FDF710`, `0x00FDF740`, `0x00FDF908`, `0x00FDF948`, `0x00FDF966`, `0x00FDF9C2`, `0x00FDFCE3`, `0x00FDFD34` | the statically linked MSVC 2010 C / C++ runtime: `std::length_error` / `out_of_range` throws, lock init, `_purecall`, float-format init, `vsprintf_s` / `vsnprintf` / `printf`, `atexit` / `_onexit`, `strstr` / `strchr`, `_ftol2` (`0x00FDBC60`, `0x00FDBC96`: x87 → 64-bit integer), `memset`, `memcpy` / `memmove`, `strncpy_s`, `ldiv` (`0x00FDDCCC`, quotient and remainder), the math library (`sin` `0x00FDEE60`, `cos` `0x00FDED30`, `sqrt`, `floor` / `ceil`, `atan2`, `pow`, …), the security cookie check, the CRT entry point (`0x00FDEB47`), exception helpers | replaced (Rust std) |
<!-- engine-pass:end -->

<!-- motion-pass:begin -->

## Motion / effect-request / event runtime decompile-first pass (`0x00E00000`–`0x00E80000`, 2026-10-07)

Status `documented`: read and described here, not ported; `replaced`: containers / CRT / D3D9 / middleware wrappers the
port does with Rust std or its own crates. "(inferred)" marks names or purposes not proven by the exe.

### `0x00E001B0`–`0x00E03D20`: effect start requests, pack ids, game speed

The game starts effects through an **effect request** (0x100 bytes, ctor `0x00E01CA0` / `0x00E01D00` / `0x00E01EB0`, reset
`0x00E00990`): up to 10 owner entries at `+4` (12 bytes each: part byte, owner, bone; count `+0x7C`), `+0x80` the
owner matrix source, `+0x84` = 0x80000000, `+0x88..+0xA4` request fields (group `+0x98` = 0xFF, …), `+0xA8` scale (1),
`+0xB0..+0xEC` two identity-ish blocks, `+0xF0` = 0xFFFF, `+0x100` flag. Pack ids: `0x7C0000` means `core` (id 0);
room / object packs are ≥ 0x10000 or event ids (`0xE00xxxxx`); anything else is warned about (`DAT_0163E20C`);
0xFFF = none.

| Address | What | Notes |
|---|---|---|
| `0x00E001B0`, `0x00E01540`, `0x00E015D0`, `0x00E01F10` | room-pack effect starts: id + 0x1000 (warning when the id has bits above 0xFFF), then start with a scale matrix / at a position | |
| `0x00E00260` | pack id remap through the alias table `DAT_01885FA8` (pairs, −1 ends); `0x7C0000` → 0 | ~20 callers |
| `0x00E002F0` | start one effect for one owner entry: `0x00F41B10` with the request's fields; on success register the start with the owner (`0x009CE390`), the sound / motion bindings (`0x00932C20`); warning when the entry already has a handle | |
| `0x00E00900` | clear the owner count `+0x7C` | |
| `0x00E00B40` | pack id normalise (`0x7C0000` → 0, warning on bad ids) | |
| `0x00E00B80`, `0x00E01260` | start an effect for every owner entry of a request (no entries → once with the request's owner or the default `DAT_01BE9450`; entry owner's matrix `0x00A7C910` unless part 0xFF); success if any started | |
| `0x00E00C50`, `0x00E01AB0` | load an object's effect pack (`SetEffectResource` with the object name, data and size of the object read files) unless the object is excluded (`0x009F9420`) | from `0x00E9CDC0` |
| `0x00E00D60`, `0x00E01AC0`, `0x00E00DE0`, `0x00E01AD0`, `0x00E00E40`, `0x00E01AE0` | release / use / unuse an object's effect pack (`0x00F4BC40` / `0x00F4B820` / `0x00F4B860`) | |
| `0x00E00F00`, `0x00E01BB0` | check an EST table `NNN.est` / `.sst` exists in a pack | |
| `0x00E00FB0`, `0x00E01020`, `0x00E010C0` | start with a uniform scale matrix; at a position; at a position with Euler rotation Z·Y·X (or a full rotation × scale when scale ≠ 1) | |
| `0x00E01B50`, `0x00E01C40` | the effect pack of a model (`+0x4F0` its object, `+0x4B0` the pack id; none → 0xFFF), and the table check for it | |
| `0x00E020F0`, `0x00E021C0`, `0x00E02140`, `0x00E03080`, `0x00E030A0` | set the request's owner (part 0xFF), from a model's `+0x4F0`, or add / replace a part entry (max 10, warning) | |
| `0x00E02240`, `0x00E023A0`, `0x00E028C0`, `0x00E029D0`, `0x00E02CD0`, `0x00E02CF0`, `0x00E02D50`, `0x00E02D70` | "start on this model" helpers: the model's pack, a request with the model as owner, scale / position variants | used by hundreds of enemy / object scripts |
| `0x00E03760`, `0x00E03850` | request owner entries: remove by part / find-or-add by part | |
| `0x00E03940`, `0x00E03960`, `0x00E03D00`, `0x00E03D10` | clear a word; constant getters; empty | |
| `0x00E03970` | frame-time ratio: measured frame time (`0x00DF81D0`) averaged and × `+0x88` into `+0x7C`, clamped 1..2 (1 when not measuring) | from `0x00A52510` |
| `0x00E03A70`, `0x00E03A90` | the four speed channels (`+0x3C + 16n` set, `+0x48 + 16n` get; 1 for n ≥ 4) | ~30 callers (time scales per category, inferred) |
| `0x00E03BD0` | value × factor × the speed of its channel (`DAT_01DD9160`, warning when absent) into `+0x18` | |
| `0x00E03D20` | lower-case copy of a name (< 128 chars); the hash loop has no effect (inferred: compiled-out hash) | |

### `0x00E03EA0`–`0x00E239D0`: speed channels, BXM reader, motion tracks, blend faders

The **speed manager** (`DAT_01DD9160`, set up by `0x00E086A0`) keeps a pool of 0x400 speed objects (0x34 bytes:
`+4` channel, `+0xC` / `+0x10` factors, `+0x14` target, `+0x18` result, `+0x1C` fading flag, `+0x20` / `+0x24` fade
frames, `+8` users) and four channels of four floats (`+0x3C..+0x78`, all 1; `+0x48 + 16n` is the channel speed,
`+0x78` the global speed). An object's speed = its factors × its channel's speed (`0x00E03BD0`).

| Address | What | Notes |
|---|---|---|
| `0x00E03EA0` | lower-case name copy of a C string (`0x00E03D20`) | |
| `0x00E049A0`, `0x00E049B0`, `0x00E04A00` | object speed handle: refresh its result; read it (no handle → the global speed `+0x78`; no manager → 1 with a warning); set a target with in / out frame counts (0 / 0 → applied at once) | ~60 callers (enemies, Raiden) |
| `0x00E06230`, `0x00E08640` | create a speed object (channel 3, factors 1) from the pool and attach it / set an object's channel (warning without a manager) | |
| `0x00E086A0` | speed manager init: pool of 0x400, the 1/60 s tick from the frame rate argument (`1 / (1/rate × 1000)`), all channels 1 | from `0x00A4B150` |
| `0x00E08740` | speed manager teardown (warning for objects still referenced) | |
| `0x00E060F0`, `0x00E085E0`, `0x00E08600` | speed handle release / release / assign (reference counted) | |
| `0x00E04180`, `0x00E05360`, `0x00E05380`, `0x00E054C0`, `0x00E05520`, `0x00E062B0` | `cXmlBinary` (BXM): clear, ctor, parent table build (recursive), node data / attribute value pointers (16- or 32-bit offsets, flag 1 when the counts pass 0xFFFE), open (header counts at `+8..+0xF`, optional parent table) | replaced (`mgrr-formats` BXM) |
| `0x00E144A0`, `0x00E14500`, `0x00E14560`, `0x00E145C0`, `0x00E14650`, `0x00E146D0`, `0x00E14730`, `0x00E147B0`, `0x00E14810`, `0x00E14870`, `0x00E148D0`, `0x00E14930`, `0x00E14990`, `0x00E149F0`, `0x00E14A50` | BXM text values → float2 / float3 / float4 / matrix (16) / byte, short and int arrays / float arrays / n × 3 floats (space separated) | replaced |
| `0x00E14350`, `0x00E14F60`, `0x00E14FB0`, `0x00E17B80`, `0x00E198A0` | speed object pool: lock-free push / pop, chain, allocate n × 0x34 | replaced |
| `0x00E22DE0` | evaluate the current track record with its interpolation kind (`PTR_018CF9C8[kind]`, kind = record byte 3) and advance | |
| `0x00E22E40` | model motion: notify the motion owner (slot `+0x50`) when flag 1 of `+0x94` | |
| `0x00E22E70` | a motion's frame step: 1/60 with flag 0x10; with flag 2 the owner's speed × 1/60; else 0 | |
| `0x00E22F10` | set mode 1, or 3 with the flag | |
| `0x00E22F60`, `0x00E22FD0`, `0x00E23040`, `0x00E230E0` | blend weight fader: state 0 off, 2 fading in (weight += dt (1 − w) / (end − t), then 3 on at 1), 5 fading out (w −= dt w / (end − t), then 6 off at 0); fade in / out requests with a duration (≤ 0 → immediate; a negative duration → states 1 / 4) | motion blend weights |
| `0x00E23310` | retarget a translation by the size ratio of two skeletons per axis (offset when the reference is 0) | |
| `0x00E233C0` | ratio of two bone distances (retarget scale; 1 when the reference is 0) (inferred) | |
| `0x00E23490`, `0x00E234B0`, `0x00E234D0`, `0x00E234F0` | `Animation::Control::Node` slots 7..10 base: warn "not supported" and return 0 | |
| `0x00E23740` | name kind: starts with a digit → 0; longer than n and containing `/` or `\` → 2 (path); else 1 | |
| `0x00E23860`, `0x00E23900`, `0x00E23960` | motion track search in the sorted 12-byte records (bone short, component byte; end 0x7FFF): index of a bone; advance to a bone; advance to a bone and component | `docs/formats/mot.md` |
| `0x00E239D0` | read a bone's three components (x / y / z) from the tracks at the cursor; flag 1 of the track set negates the vector (mirror) | |

### `0x00E23BB0`–`0x00E26830`: track reads, key dequantisation, motion expressions, motion nodes

The motion runtime is a tree of `Animation::Motion::Node` objects (`NodePlay` = one motion, `NodeSequence`,
`NodeBlend`, `NodeParallel`, `NodeGridBlend`, `NodeRingBlend`), driven by `Animation::Control::Node`s. Each node has a
weight fader (`0x00E22F60..`, state `+0x74` / weight `+0x78`, time `+0x7C`, end `+0x80`).

| Address | What | Notes |
|---|---|---|
| `0x00E23BB0`, `0x00E23F00`, `0x00E23FD0` | read a bone's translation (components 0..2, defaults from the bind values; mirror negates x), rotation (7..9 — the track numbering of `mot.md`; untouched channels left) and scale (7..9 default 1) at the track cursor | `docs/formats/mot.md` |
| `0x00E240C0` | clear a track set (`+0`, `+0x10`, `+0x1C`, `+0x28`) | |
| `0x00E240F0` | bone id remap through the set's pair table (`+0x28`, count `+0x2C`; −1 = drop, clears flag 1 of `+0x14`) | mirrored / retargeted motions |
| `0x00E24400` | build the key dequantisation tables: 2^(i − 47) for i = 0..63 at `DAT_01DD91A0` and the negated copies at `+0x100` | compressed `mot` keys |
| `0x00E24B50` | motion expression operator: + − × ÷ (÷0 → left), <, >, and, or (as 0 / 1) | |
| `0x00E24CB0` | expression token is a value (kind 0 or 2) | |
| `0x00E24CD0`, `0x00E24FF0` | expression bone value read / write by channel: 0..2 position × 10 (cm, inferred), 3..5 rotation in degrees (× 57.2958 / × 0.0174533), 7..9 scale; missing bone → warning | |
| `0x00E24E20` | expression function call: 0 select (`a ? b : c`), 1 abs, 2 ceil, 3 floor, 4 a math function (`0x00FE090A`, not identified); argument count 1..8 | |
| `0x00E250E0` | clear a motion slot (`+0x24..+0x3C`, weight `+0x40` = 1) | |
| `0x00E25400` | set `+0x80` | |
| `0x00E25450`, `0x00E25500`, `0x00E259D0` | node fade in (as `0x00E23040`) / fade out (`0x00E230E0`); the fade-out of a non-looping or 0x10-flag motion is immediate | ~20 callers |
| `0x00E257F0` | node slot pointer by index 0..8 (`+0x10`, `+0xC0`, `+0x170`, `+0x220`, `+0x2D0`, `+0x380`; others → the extension `+0x430`) | |
| `0x00E258F0` | create a motion effect binding (0x440 bytes, six `cEspControler`s) in the first of four free slots (warnings when full / out of memory) | |
| `0x00E259B0` | loop mode of a motion (flag 0x10 → 2, else bit 18 of the motion flags `+0x64`) | |
| `0x00E25A20` | fade progress of a node (0 off / on, 1 when done, else the eased fraction) | |
| `0x00E25AA0` | bone filter test: the node's sorted bone list `+0x90` (count `+0x94`) is an include list, or an exclude list with flag 4 | |
| `0x00E25B50`, `0x00E25BB0`, `0x00E25D10` | play cursor: start (speed, start frame, length; −1 start = 0 or the end for reverse play); advance with looping (counts wraps `+0x20` / total `+0x24`, ends within 0.001 of the end count as a wrap) or clamping; "reached the end" test | |
| `0x00E25E50` | clear a 0x68-byte record (`+0x60` = −1) | |
| `0x00E25F70`, `0x00E260C0` | did a frame (or a frame range) get crossed between the previous and current play time, for forward / reverse play, with loop-wrap and "include start" options | event keys (sequence tracks) |
| `0x00E263A0` | a frame-ranged value lerp sent to `0x009315F0` (a pair of values over `+0xA` / 60 s) | |
| `0x00E26430` | call slots 24 and 25 of a node | |
| `0x00E26500` | set a node's parameter `+0x68` (only from its own parent, else a warning) and refresh | |
| `0x00E26540`, `0x00E26550`, `0x00E26560`, `0x00E26680`, `0x00E267C0` | `Motion::Node` slots 17 / 18 / 19 / 23 defaults (return 0 / empty) | |
| `0x00E265E0` | allocate n grid / ring points (16 bytes each) for a blend node, once | |
| `0x00E26690` | grid blend weight of a point: (1 − \|dx\|)(1 − \|dy\|)(1 − \|dz\|) when the point is within 1 on every axis, else 0 | `NodeGridBlend` |
| `0x00E26760`, `0x00E26780`, `0x00E267A0` | `NodeParallel` slots 13..15: not supported (warning, −1) | |
| `0x00E267D0`, `0x00E26820`, `0x00E26830` | `NodePlay`: finished (fade state 6, or a stopped non-looping motion); flag 0x40; set the two end callbacks `+0x138` / `+0x13C` | |

Port status (2026-10-19, b13-motion): the track reads, remap, dequantisation table, expression terms and slot clear are in `motion_basics.rs`; the node members 0x00E257F0..0x00E26830 in `motion_node_ops.rs` (slot table at 0x00E25868: 0/1 → +0x10, 2 → +0xC0, 3 → +0x170, 4 → none, 5/6 → +0x220, 7 → +0x2D0, 8 → +0x380). 0x00E23F00 reads channels 7..9 (as the scale read) without defaults. 0x00E259D0 fades out at once when the loop bit and flag 0x10 are both clear. 0x00E24E20 keeps function 4 (0x00FE090A) as a hook.

### `0x00E26850`–`0x00E2CFE0`: NodePlay, control nodes, motion banks, rotation sampling, curves

**Rotation sampling (`0x00E278A0`, `0x00E28240`):** a bone's rotation channels (tracks 3..5) are not interpolated as
three Euler angles. Unless the sample context asks for a direct read (flag 1), the angles are evaluated at the two
integer frames around the time (`+8`, `+0xA` of the context) and wrapped to (−π, π] (`0x00DDBDB0`); `0x00DE21A0`
turns both triples into quaternions (`0x00DDB6B0` order 5: X, then Y, then Z) and slerps them by the fraction, then
back to Euler; a fraction below 0.001 uses the first frame, above 0.999 the second. A mirrored set negates y and z
before and after. Ported in `mgrr-anim` `Motion::sample` (`docs/anim.md`).

| Address | What | Notes |
|---|---|---|
| `0x00E26850` | `NodePlay` slot 10: set the end callbacks with flag 4 | |
| `0x00E26870`, `0x00E26880`, `0x00E268A0`, `0x00E268B0`, `0x00E26920` | `NodePlay` slots 13..16 / 23: current frame `+0xFC`; total frames played (wraps × length + frame); length `+0x110`; (frame, length) when playing; empty | |
| `0x00E269C0`, `0x00E2CF80` | find a motion bank entry by name among 16 (`+0xC`, name at `+0x20`); find a control node by name in a tree | |
| `0x00E26A20` | relative rotation: q⁻¹ · q' between two quaternions applied to a third (inferred: retarget / additive) | |
| `0x00E26D90`, `0x00E26DF0` | write a bone's position / rotation (and scale) into the model's bone record (`+0x50`, `+0x90`, `+0x70`) | |
| `0x00E26E50`, `0x00E26E90` | motion paused flag (bit 1 of `+0x94`) / warn that a model has no motion (names its object) | |
| `0x00E26FA0`, `0x00E26FD0`, `0x00E26FF0`, `0x00E27010` | `Animation::Control::Node` slots 2..4 / 6: forward to every child (slot 6 returns 1 if any child did) | |
| `0x00E272B0`, `0x00E27330` | motion bank: set the main motion pack (object id, archive data) and add up to three more packs (`+0x2C`, 0x20-byte entries) | ~15 callers (enemies) |
| `0x00E273E0`, `0x00E27480` | find a motion file `<pack>_<name><suffix>` / `<name><suffix>` (lower-cased) in the bank's packs | |
| `0x00E278A0`, `0x00E28240` | bone rotation sampling with quaternion slerp (above) | |
| `0x00E29510`, `0x00E29600`, `0x00E297E0`, `0x00E298D0` | velocity / extra track reads: position-like (tracks 0..2) and rotation-like (3..5, → quaternion) through the second / third evaluator tables (`PTR_018CF978`, `PTR_018CF9F0`; missing tracks 0) | |
| `0x00E29AB0` | one angle with seam handling: interpolate the angle difference wrapped to ±π (`0x00DDBA30`) | |
| `0x00E29E30`, `0x00E29E50` | motion cursor: free / bind a motion file (records at `+0xC`, per-record state × count `+0x10`; frame rate = header byte `+0x15` for files from 2011-11-09 on, else 60) | `docs/formats/mot.md` |
| `0x00E29F00`, `0x00E29F40` | seek the cursor to a bone (remapped) / a bone and component | |
| `0x00E2C3E0`, `0x00E2C500` | bind a curve file (tables at `+8` / `+0x10`; warning when empty) | from `0x00C02660` |
| `0x00E2C450`, `0x00E2C4B4` | sample curve n at t: keys of (t, value, in, out) — before the first key its value, between keys a Hermite segment (`0x00E24360`), after the last its value | |
| `0x00E2C540` | expression value: 1 constant (`0x00E30D90`), 3 bone value, 4 inline float, 6 function, 8 curve (`0x00E30DE0`); others warn | |
| `0x00E2C5D0`, `0x00E2CDB0` | `Animation::PostControl::Work` dtors | |
| `0x00E2CE30` | root-motion delta of a node: (position, rotation) difference between this and the previous sample, rotated into the model's frame | |
| `0x00E2CFE0` | motion effect binding teardown: stop (fade 15) and detach both controllers, destroy the six | |

### `0x00E2D0E0`–`0x00E2F370`: motion event keys, node tree defaults, blend / parallel nodes

**Motion event lists** (sequence tracks inside a motion node, `+4` records, `+0xC` count, `+0x14` present): every record
has a category mask (word 0), a start frame (1) and an end frame (2), flags (word 3; 0x8000 = disabled, 1 =
range-type) and its payload. Each step the node tests every enabled record whose mask matches the caller's against the
previous / current play time (`0x00E25F70` / `0x00E260C0`, loop- and direction-aware).

| Address | What | Notes |
|---|---|---|
| `0x00E2D0E0`, `0x00E2D3C0`, `0x00E2D400` | motion effect bindings: stop (fade 15) the main controller and kill the two side ones, the extension's slot 3; free a binding; stop all four of a model | |
| `0x00E2D750` | node fader step (fade in / out by dt; states 1 / 4 warn) | |
| `0x00E2D7E0` | seconds → frames (× 60, `DAT_016ccd90`); with motion flag 0x100000: `floor(floor(f × 512 + 0.5) × 1/512)` (`DAT_016ccf90` = 512.0, `DAT_01646bc0` = 0.5, `DAT_016ccb78` = 0.001953125), each step stored as f32. `0x00FDDCE0` is confirmed MSVC SSE2 `floor` (`_floor_pentium4`: MXCSR check with x87 fallback, mantissa bits cleared by exponent via PSRLQ/PSLLQ, negatives minus 1.0 from `0x016f46e0` when truncation moved up, \|x\| ≥ 2^52 / NaN returned as is). `0x00E2D850` is a byte-identical copy | `motion_events::seconds_to_frames` |
| `0x00E2D8E0` | snap a play delta to the frame grid in the play direction (keeps it when within 0.001) | |
| `0x00E2DAA0`, `0x00E2DBC0` | collect the crossed point events (≤ 8 per step, at most 64 records; their indices in a bitmask `+0x3C`), and list the events active at a frame (range records) plus the crossed ones | effect / sound keys |
| `0x00E2DCC0`, `0x00E2DD80` | OR the two flag words of crossed range records (`+0x18` / `+0x1C`); the flag word n of records active at a frame | motion flags (e.g. cancel / hit windows) |
| `0x00E2DFA0` | apply four bone toggles of an event (1 → set flag 1 of the bone record `+0x38`, 2 → clear) | bones `+0x320` × 0x70, count `+0x324` |
| `0x00E2E010` | send each crossed event's payload to `0x00932F40` (event dispatch to the owner) | |
| `0x00E2E0F0` | first record active at a frame with the mask → its value | |
| `0x00E2E1C0` | ranged value events: for each record overlapping the step, its lerped value (`0x00E263A0`) | |
| `0x00E2E390`, `0x00E2E3E0`, `0x00E2E410`, `0x00E2E450`, `0x00E2E540`, `0x00E2E590`, `0x00E2E5C0`, `0x00E2E5F0`, `0x00E2E620`, `0x00E2E650`, `0x00E2E690`, `0x00E2E770`, `0x00E2E7B0`, `0x00E2E860`, `0x00E2E890`, `0x00E2F000` | `Animation::Motion::Node` defaults (all node kinds): step children (dt from `0x009313F0` with flag 0x800000); all children finished; set / clear flags recursively; stop children and free the effect binding (`+0x84`, `+0x7C` = 1); recursive stop of looping parts; forward slots 7..10, 21, 23 (frame snapped), 22; weight = parent weight × `+0x70` × `+0x74` into `+0x78`; average frame / length of children (weighted by weight, else plain); speed = parent × `+0x68` into `+0x6C`; with flag 0x2000 only the heaviest child keeps root motion (flag 0x1000 on the others) | |
| `0x00E2E8D0`, `0x00E2E950`, `0x00E2E9E0`, `0x00E2EA70`, `0x00E2EAF0`, `0x00E2EB10`, `0x00E2EB40`, `0x00E2ED00` | `NodeBlend` (and grid / ring): step children at the blend's normalised length; seek children to the same fraction (frame × child length / own length; only from the parent); current frame scaled; length of the first child; (frame, length) cached at `+0xA8`; weighted average of the children's root transforms (position + quaternion, weights summed, ≤ ε → none); the same for the (current, previous) pair | |
| `0x00E2F020` | `NodeGridBlend` weights: each grid point's weight (`0x00E26690`) normalised by the sum; all 0 when the sum is 0 | |
| `0x00E2F130`, `0x00E2F1B0`, `0x00E2F1E0`, `0x00E2F230`, `0x00E2F280`, `0x00E2F370` | `NodeParallel`: step children scaled by own length / the given length; cache (frame, length); seek children (only from the parent); root transforms summed (not averaged) | |

### `0x00E2F4F0`–`0x00E33CF0`: NodePlay slots, root motion, motion expressions, motion layers

A model's motion owner (Animation layer object) holds up to 24 layers (`+0..+0x5C`, each a node tree root `+0x20`),
the category mask `+0x60` and the control nodes. The **motion expression** byte code (8-byte tokens: 0 end of
expression, 1 `(`, 2 `)`, 3 bone value, 4 inline float, 5 operator (short), 6 function, 7 `,` / end of arguments,
8 curve) is evaluated left to right without precedence (`0x00E30C80`).

| Address | What | Notes |
|---|---|---|
| `0x00E2F4F0` | `NodeParallel` slot 22: forward to children | |
| `0x00E2F510` | `NodePlay` slot 7: forward; play mode 1 → fade in (`0x00E40750`), 4 → fade out (`0x00E259D0`) | |
| `0x00E2F580`, `0x00E2F6E0` | `NodePlay` weight / speed (as the base slots, cached in `+0xF8` / `+0xEC`) | |
| `0x00E2F5D0`, `0x00E2F650` | `NodePlay` seek: frame (−1 = start, or the end when playing backwards), flags 4 (and 0x10 with the previous frame kept for event crossing) | only from the parent, else a warning |
| `0x00E2F720` | `NodePlay` slot 22 reset (state 1, previous −1, wraps 0) | |
| `0x00E2FC30`, `0x00E30490`, `0x00E304B0` | control node list: update each (`0x00E41890`); reset each (`0x00E41880`); evaluate each and, when any changed, refresh the model's bones (`0x00A17B00`, `0x00A07820`) | |
| `0x00E2FD20` | warn with the name of a motion error code (47-entry table `DAT_018CFA38`) | |
| `0x00E30000` | `NodePlay` need flags: 1 sampling, 2 events, 4 bone filter, 8 flag 0x80000, 0x10 / 0x20 extra tracks | |
| `0x00E30070`, `0x00E30140` | blend a bone's translation / scale sample into an accumulator by weight | |
| `0x00E30220` | apply a root-motion delta to the model: × scale `+0x48` and the axis mask `+0x4C..+0x54`, rotated by the yaw `+0x58` and the model's current Euler rotation (Z·Y·X) and base matrix `+0xB0`; position `+0x50`, rotation `+0x90` added | |
| `0x00E30480` | thunk of the dequantisation table build `0x00E24400` | |
| `0x00E307A0` | `Animation::Control::Node` slot 5 (`0x00E433A0`) | |
| `0x00E308C0` | eight `Control::NodeSlot::NodeHandler`s ctor | |
| `0x00E30950` | find a motion by name: number → the bank (`0x00E273E0`), name → `0x00E27480`, path → the file system (`0x00DE4850`) | |
| `0x00E30A10` | read a motion's camera / object record n (bone id 0x7000 + 2n): position, rotation (as quaternion), roll (track 0xE), FOV (track 0xF, −1 when absent) and the target (bone 0x7001 + 2n) and up vector | event cameras (`docs/cutscenes.md`) |
| `0x00E30C80`, `0x00E30D90`, `0x00E30DE0` | expression evaluation; parenthesised sub-expression (warnings on missing `(` / `)`); curve call `curve(n, expr)` (`0x00E2C450`) | |
| `0x00E33270` | motion layer index by name (bank, then the control tree) | ~10 callers |
| `0x00E332B0` | the current root transform of a layer (position + rotation), or zero | |
| `0x00E33350` | free all four motion effect bindings | |
| `0x00E333A0` | play cursor step: delta = dt × speed × direction (normalised by the given length), snapped to frames; tracks direction (+1 / −1 / 0), seek / restart flags (1 → 2, 4 → 8, 0x10 → 0x20 for one step), loops (`0x00E25BB0`), flag 0x40 at the end (speed 0 when not looping) | |
| `0x00E33580` | set a value on the selected parts of a layer's 24 slots (bit 0..6 → `+0x38`, `+0x5C`, `+0x74`, `+0x94`, `+0xAC`, `+0xF0`, `+0x108`) | |
| `0x00E33780`, `0x00E33870` | the motion flag word of all 24 layers at their current frames (`0x00E2DD80`); the active events of all layers (`0x00E2DBC0`) | `0x00A96270`, `0x00A8AAE0` — the action-window flags Raiden's states read (inferred) |
| `0x00E338F0` | apply the crossed bone-toggle events of a layer | |
| `0x00E339B0` | node init: owner, name (64 chars), weights 1, flags, user data | |
| `0x00E33A10` | add a child with blend coordinates (x, y, z) to a grid / ring blend node (array grows; warning when the child already has a parent) | partial: `motion_play::grid_add_child` keeps the capacity / parent checks and the (x,y,z) entry; the sibling links (+8/+0xC/+0x10/+0x14) and child +4 / +0x60 = self are left to the caller |
| `0x00E33B60` | `NodePlay` ctor | |
| `0x00E33C00` | `NodeSequence` / `NodePlay` slot 21: set slot values, forward | |
| `0x00E33CF0` | free a node under the tree lock (detach, release its id, delete) | |

Port status (2026-10-19, b13-motion): 0x00E2FC30, 0x00E30220, 0x00E30490, 0x00E304B0, 0x00E308C0, 0x00E332B0, 0x00E33B60, 0x00E33C00, 0x00E33CF0 are in `motion_runtime_ops.rs`; 0x00E33350 is `motion_node_ops::BindingSlots::free_all`. 0x00E30220 is partial: the yaw axis and the Z·Y·X·base order are inferred (the matrix operands are lost in the decompile).

### `0x00E33D50`–`0x00E35C60`: node handles, sequence parameters, camera motion blend, motion owner

Nodes are addressed by handle: 0..15 are the owner's 16 named slots (`+0xC + 16n`); larger handles are
`(index << 8) | serial` into the global node table (`DAT_01DD9498`, count `DAT_01DD9488`; the serial byte must
match). A sequence (`*_seq.bxm`) has input / output / parameter tables (counts in header bytes 4 / 5 / 6); parameters
are S32 (kind 0 / 2) or F32 (kind 1).

| Address | What | Notes |
|---|---|---|
| `0x00E33D50`, `0x00E352E0` | unlink every node of a list | |
| `0x00E33DB0` | attach a node to named slot n < 16 (warning on bad n) | |
| `0x00E33DF0`, `0x00E33E50` | node by handle (above; warning on an index past the table) | ~10 callers |
| `0x00E33EB0`, `0x00E35AB0` | initialise a control node and append it to a model's control list (`+0x98`; warning when already linked) | `0x00C02660` (Raiden), `0x0043DAC0`, `0x008782B0` |
| `0x00E33F30`, `0x00E33FB0`, `0x00E34030`, `0x00E340C0` | sequence output / input / S32 / F32 parameter by id (missing → warning naming the id from the 47-entry name table, −1 / 0) | |
| `0x00E34180` | collect the model's bone pointers (0xB0-byte bone records `+0x350`, count `+0x358`, of the base model) and sort them (`0x00E41350`) | |
| `0x00E34230`, `0x00E34DF0`, `0x00E34E60` | reset the three camera-track lists: cursor −1, sampling time from `+0x54` (snapped to whole frames with flag 0x100000), weight `+0x8C` = `+0x78` × `+0x44` | |
| `0x00E342F0`, `0x00E34620`, `0x00E34A80` | camera motion blend of the three lists: (1) weighted running blend of every playing camera record (position, target, up normalised, roll, FOV), (2) the same blended onto the given camera by the total weight (≤ 1), (3) additive (weights × values summed, roll wrapped, up normalised) | event / motion cameras |
| `0x00E34CC0` | pick a node allocator by kind (all `0x00E43F00`) | |
| `0x00E34D10` | unlink a camera track from list 1, 2 or 0 (counts `+0x14` / `+0x20` / `+0x2C`) | |
| `0x00E35080`, `0x00E35190` | motion owner ctor (bank of four packs, 0x2A0 state, eight control handlers) / dtor (listeners reset, effect bindings freed) | `0x00A7C810` |
| `0x00E35340` | detach the owner's eight listener slots from their nodes | |
| `0x00E355E0` | load a model's motion by name: a 3-character name is tried as `0<name>` first; `<name>.mot`, else `<name>_anim.hkx` (Havok animation) | ~20 callers |
| `0x00E356A0` | load a sequence `<name>_seq.bxm` (a 5-character name tried as `0<name>` first) | |
| `0x00E35750` | evaluate the motion's bone expressions and write the results into the bones (`0x00E24FF0`) | |
| `0x00E35AE0` | free an owner's root node, detach it, free the effect bindings | |
| `0x00E35B70` | delete every finished child node of a tree under the node lock | |
| `0x00E35C60` | stop a slot (and recursively the looping parts of slot 0), clear finished nodes' slots, detach a finished root | |

Port status (2026-10-19, b13-motion): 0x00E34CC0, 0x00E35080, 0x00E35190, 0x00E352E0, 0x00E35340, 0x00E35AB0, 0x00E35AE0, 0x00E35C60, 0x00E36D20, 0x00E3E690, 0x00E3E820, 0x00E3FB10 are in `motion_runtime_ops.rs` (engine calls as `PlayHost` / `OwnerSetupHost` / closures).

### `0x00E35DE0`–`0x00E37EF0`: owner API by handle, NodePlay init, root motion, effect events

| Address | What | Notes |
|---|---|---|
| `0x00E35DE0` | stop a node by handle (slot 6 with the fade; fade ≤ 0 → delete now; named slots refreshed) | ~10 callers |
| `0x00E36060` | node finished (slot 8); unknown / free handles count as finished | ~40 callers (enemy scripts) |
| `0x00E36390`, `0x00E36450` | create a blend / ring-blend node in a slot (stop the old one, init, allocate n points, attach, activate); returns its handle or −1 | |
| `0x00E36510` | set a blend node's three parameters (`+0x9C..+0xA4`; type-checked) | |
| `0x00E365C0`, `0x00E36640` | set / test node flags by handle | |
| `0x00E366B0` | node name by handle (empty string when none) | |
| `0x00E36720`, `0x00E36AC0` | set a node's weight `+0x70` / speed `+0x68` and refresh (only for root nodes, else a warning) | |
| `0x00E36840`, `0x00E36970`, `0x00E36A50` | node effective weight `+0x78` / current frame / length by handle (−1 when none) | many callers |
| `0x00E368B0`, `0x00E36910` | seek a node (or the root) to a frame with / without event crossing | |
| `0x00E36B50` | set values on a node's slot parts (slot 21) | |
| `0x00E36B80`, `0x00E36C20` | set a `NodePlay` byte `+0x140`; a node as `NodePlay` by handle (type-checked, warnings) | |
| `0x00E36D20` | the root's current pose transform (position, rotation, scale; identity when weightless) | |
| `0x00E36F60` | `NodePlay` start: bind the motion (`0x00E29E50`), weight 1, play range (length = frames − 1 at 60 fps, start, speed), fade in, loop mode → allocator, flag 1; with motion flag 0x40 copies two values from the owner | |
| `0x00E37190`, `0x00E37790` | `NodePlay` root motion for the step: root (bone −1) position / rotation at the previous and current times, plus whole loops crossed × (end − start) pose (loop flag 0x4000 without 0x8000000); scaled by the skeleton size ratio (`0x00E233C0`) unless flag 0x200000; x / z of the rotation dropped unless flag 0x1000000; the delta rotated by the previous rotation; per-axis weight (flags 0x8000 / 0x10000 / 0x20000 force 1 on x / y / z); the second form also returns the previous state | `docs/anim.md` root motion |
| `0x00E37D80` | `NodePlay` current root pose (position, rotation, scale) | |
| `0x00E37E30` | first active value event of the layers in a list (1 when none) | |
| `0x00E37EF0` | motion effect event: the pack by kind (0 the event's pack, 1 `core`, 2 room pack id + 0x1000, 3 the owner's pack); a once-only event (flag 1) is remembered per index (< 64); creates the node's effect binding on demand; starts the effect (`0x00931400`) with the event's id, slot, bone, offset and flags | the motion `effect` keys |

**Port status (`motion_owner.rs`):** translated: list unlink `0x00E34D10`, rewinds `0x00E34DF0` / `0x00E34E60`,
name loaders `0x00E355E0` / `0x00E356A0`, expression channels `0x00E35750`, child reap `0x00E35B70`, the handle API
`0x00E35DE0`–`0x00E36C20`, root motion `0x00E37190` / `0x00E37790` / `0x00E37D80`, `0x00E37E30`, record teardown
`0x00E38160` / `0x00E381E0` / `0x00E38260` / `0x00E38390`, tree deletion `0x00E38620` / `0x00E38730`, flag switch
`0x00E38770`. Partial: `0x00E36390` / `0x00E36450` (`spawn_node`: the step order and failure path; the node
creators `0x00E44DB0` / `0x00E44E80` and setup callees are caller closures). Left documented: ctor / dtor
`0x00E35080` / `0x00E35190`, `0x00E352E0`, `0x00E35340`, `0x00E35AB0`, `0x00E35AE0`, `0x00E35C60`, `0x00E36D20`,
`0x00E36F60`, `0x00E37EF0`.

### `0x00E38160`–`0x00E3B160`: event list teardown, node deletion, bone blending, post-control constraints

**Bone blending:** each bone's pose is accumulated additively from the playing `NodePlay`s weighted by their
effective weight: translation and scale as weighted differences from the bind values, rotation with a weighted
quaternion step (`0x00DE2760`, or a scaled-axis form for motion files from 2011-11-09 whose header byte `+0x14` is 1).
`0x00E38970` subtracts the same contributions for the reverse case (mask / override layers); `0x00E39380` blends one
motion onto a bone by a weight (lerp / slerp), or writes it directly when the bone has flag 0x1000.

| Address | What | Notes |
|---|---|---|
| `0x00E38160`, `0x00E381E0`, `0x00E3A8C0` | on stop: fire the "on end" (flag 0x8000) bone-toggle / dispatch / effect events of a list, then free the list | |
| `0x00E38260`, `0x00E38390` | free all seven event lists of a motion (bone, dispatch, value, effect, sound, …) | |
| `0x00E38620`, `0x00E38730` | delete a node's children (under the node lock) and free its effect binding; blend nodes also free their point array | `Motion::Node` slot 4 |
| `0x00E38770` | `NodePlay` set / clear flags; switching flag 0x40000 (loop) moves its camera-track entry between the loop / non-loop / ping-pong lists | |
| `0x00E38840`, `0x00E38850`, `0x00E38860` | `NodePlay` slots 17..19 (root motion, root motion with previous, root pose) | |
| `0x00E38930` | camera motion blend (all three lists) | `0x00E3A2C0`, `0x00E76030` |
| `0x00E38970` | remove the weighted contributions of the subtractive list from every bone (bones with flag 8 skipped) | |
| `0x00E38CD0` | add the weighted contributions of the additive list to one bone (first contributor initialises it to bind / identity / 1) | |
| `0x00E39380` | blend one motion onto one bone by weight (direct write with bone flag 0x1000) | |
| `0x00E3A1A0`, `0x00E3A1E0` | set / test owner flags (negative masks → the owner's `+0x98`, else the node flags) | ~20 callers |
| `0x00E3A2C0` | per frame camera output: when enabled, blend the camera tracks and hand the camera (position, target, up, roll, FOV) to `0x009330F0`; one-shot mode clears itself | event cameras |
| `0x00E3A360` | `Animation::Control::Node` slot 1: delete all children | |
| `0x00E3A400`, `0x00E3A4C0` | create the owner's control root / motion root ("RootNode"; warnings when slots are still in use) | |
| `0x00E3A560` | per frame: delete finished nodes, step the root by its own frame / length | |
| `0x00E3A7F0` | fire crossed effect events (`0x00E37EF0`) | |
| `0x00E3A9E0` | stop events of a node: effects, dispatch, then free the lists, bone toggles last | |
| `0x00E3AAE0` | `NodePlay` start in a slot (warning on failure), weight 1, refresh | |
| `0x00E3AB70` | `NodePlay` step (slot 2): dt (or `0x009313F0` with flag 0x800000) × the value-event speed, cursor step, fader | |
| `0x00E3AC00`, `0x00E3ADE0`, `0x00E3B160` | post-control bone constraints read from the sequence's I/O and parameters (hashed names): rotate the output bone toward the input bone around an axis (0 x, 1 y, 2 z) with a weight; a two-axis version that also writes the translation along an axis (÷ 10); a single-axis twist | `Animation::PostControl` |

Port status (2026-10-19): `motion_node.rs` ports 0x00E37EF0 and 0x00E38840–0x00E3AB70 (thunks, subtract/add/lerp bone passes, effect events, timed-event firing, owner flags, control/motion roots, node start/step) with unported engine calls as hooks; the quaternion helpers 0x00DE2850/0x00DE2760/0x00DE21A0 are the `QuatOps` hook. 0x00E3AC00, 0x00E3ADE0 and 0x00E3B160 were read from the disassembly in batch 14 and are ported in `motion_post.rs` (see below). 0x00E38CD0 reads DAT_01DD94CC as the fourth unit-scale value; its one-time init only sets the first three to 1.0, so the port takes it as a parameter. 0x00E37EF0 is partial: the effect parameter build (0x00E257F0, 0x00E01CA0, the 0x00DFFB20..0x00DFFBC0 setters) and the start call 0x00931400 are one `EffectHooks::start` hook.

Port (batch 14, `motion_post.rs`, from the listings): all constraints read the input bone's angles as a quaternion
(`0x00DDB590`) and write order-5 angles (`0x00DDD760`). Swing = arc (`0x00DE13B0`) from an axis vector v to v turned by
the input (`0x00E26A20`); twist = swing⁻¹·input (Hamilton; D3DX `Multiply(input, conj swing)`); weights are
`D3DXQuaternionSlerp(identity, ·, w)`.
- `0x00E3AC00`: v = −axis (`0x721D4591`, 0/1/2; `DAT_0163B73C` = −1.0); output = slerp(swing, `0x746B1E53`) after
  slerp(twist, `0x28FEFC52`).
- `0x00E3B160`: twist only (same axis / weight).
- `0x00E3ADE0`: axes A (`0x721D4591`) ≠ B (`0x7BD01908`), +1 units; output rotation = twist about A by `0x28FEFC52`;
  output position component `0x7201C8DB` = clamp((input·A)·(B × A) × `0x2133A0CB`, `0x2AFF9948`, `0x16F2A611`) / 10
  (`DAT_016C4350`). `0x004FBD50` is that clamp (x < lo → lo, hi < x → hi).
- `0x00E3B3F0` (axes `0x488DF340` / `0x4240804D`, n = A × B) and `0x00E3BAB0` (n = |dir `0x6EB242A0`/`0x19B57236`/
  `0x00BC238C`|, side = |n × |up `0x03B9EAFF`/`0x74BEDA69`/`0x6DB78BD3`||, A = |side × n|, B = side) share one body:
  angle = acos(n·n′ / |n||n′|), f = atan2(|n′·A|, |n′·B|)·2/π (`0x00FDECDA` = `_CIatan2`, table "atan2"); swing 1 =
  ((−n′·B ≥ 0) ? 1 − f : f − 1)·angle·`0x126E4A83` clamped to [`0x116FFFB0`, `0x2D62C0E9`]° (`DAT_016CA688` = π/180);
  swing 2 = ±f (sign of n′·A)·angle·`0x18A3398E` clamped to [`0x39D51EAB`, `0x05D821F2`]°; s = |s1| + |s2|; for
  s ≥ 1e-10 (`DAT_016CDFE0`) a = sin(s2·π/2/s)·sin s, b = sin(−s1·π/2/s)·sin s; w = √clamp(1 − a² − b², 0, 1), negated
  for s > π/2; output = arc(n, a·A + b·B + w·n).
- Axis values outside 0..2 leave the exe's vectors uninitialised; the port skips the constraint (DEVIATION).
- `0x00DDD1E0` modes 1, 2, 5 multiply the asin term by `DAT_016C4F58` = −2.0 (the earlier port used +2, which made
  order-5 angles round-trip with a negated y); fixed in `engine_math::quat_to_euler`.

### `0x00E3B310`–`0x00E3E9D0`: more constraints, bone samplers by blend mode, motion owner per frame, play requests

| Address | What | Notes |
|---|---|---|
| `0x00E3B310` | post-control: copy a fraction (parameter, slerp from identity) of the input bone's rotation to the output bone | |
| `0x00E3B3F0`, `0x00E3BAB0` | post-control: two-axis aim / swing constraints (axes from parameters or explicit vectors, limits in degrees, weight), result written as the output bone's rotation | |
| `0x00E3C3B0` | run the sequence's post-control nodes by type hash (`0x5B25272E`, `0x00A94FEE`, `0x39156520`, `0x55B15E68`, `0x62E1D6B0`, `0x723769E0`; unknown → warning with the object id) | |
| `0x00E3C4C0`, `0x00E3C7F0`, `0x00E3CCD0` | sample one bone over a node's motion list by blend mode (normalised weighted average: translation / scale lerp, rotation slerp by running weight); the second one blends onto the bone by the fade progress (direct write for flag 0x1000 bones); the third onto the bone by the summed weight (≤ 1). Motion flag 0x80000 reads components separately (tracks 0 / 3 / 7) | returns which channels were written (1 / 2 / 4) **Channel rule** (2026-10-12): a leaf (weight = `+0x78` × `+0x44`, 0 skipped; bone filter `0x00E25AA0`) adds to a bone only when its motion has a record on the bone (`0x00E23900`); with its node's flag 0x80000 (`+0x64`) the test is per channel: translation only with a component-0 record, rotation with component 3, scale with 7 (`0x00E23960`, exact component). Missing translation components default to the bone's bind position (`0x00A06DE0` / `0x00A06E70`). A channel no leaf gives is not written (the bone record keeps its value). `0x00E3CCD0` (the second list `+0x18`) lerps the bone toward its average by the summed weight (≤ 1). Ported in `motion::blend_children` (`Lean`). |
| `0x00E3D0A0`, `0x00E3D170`, `0x00E3D1F0` | bone sampler table entries (`DAT_018CFBB0`): write every bone directly; blend every bone by 1 − fade; write with translation retargeted by the skeleton size ratio (`0x00E23310`) | |
| `0x00E3E620` | motion owner per frame (when enabled and bound): dt = the frame step (`0x00E22E70`), step the motion tree, the extension `+0x2A8`, the control nodes; clear the dirty bit | from the model update (`0x00AA36F0`, `0x00AC3FF0`) and effect models |
| `0x00E3E690` | play a motion in a slot: optionally take over the slot's effect binding (flag 0x800), stop the old node, create a `NodePlay` (name, flags), start it (fade, start frame, speed), attach to the root and the slot; returns the handle or −1 | the common "play motion" call |
| `0x00E3E820` | play a motion as a point of a blend node (by the blend's handle; type-checked) with blend coordinates | |
| `0x00E3E9D0` | stop the events of every motion of a list (slot data: weights −1) | |

### `0x00E3EAC0`–`0x00E3FF90`: motion event list loading, the model motion update, play-by-name

| Address | What | Notes |
|---|---|---|
| `0x00E3EAC0`, `0x00E3EAF0`, `0x00E3EE30` | load a motion's event lists from its sequence BXM (`0x00E456F0..0x00E45B00` read the seven lists: bone toggles, dispatch, value, effect, sound, …) and name the set (32 chars) | |
| `0x00E3EBE0`, `0x00E3EC90` | sample every bone (not flag 8) of the model: main list (weighted / fade-progress blend), the override list, then the additive list | |
| `0x00E3ED40` | per layer: fire the crossed events of every enabled layer (effects, dispatch, range flags, point events, ranged values, bone toggles) for the step (previous / current frame, loops, direction) | |
| `0x00E3EEE0` | `NodePlay` stop (slot 6): stop its events (when the fade ≥ 0), stop children, fade out (immediately for non-looping) | |
| `0x00E3EF70` | pose the skeleton: reset the camera / additive lists, then with a single main motion the sampler chosen by its need flags (`DAT_018CFBB0[flags]`), else the blended samplers; mark all lists sampled | |
| `0x00E3F050` | model motion update (when enabled and bound): run the control nodes (`0x00E418A0`), pose, bone expressions (flag 4), post-control constraints (flag 8); root motion by mode `+0x334` (0 / default: the root delta applied to the model, 1 the difference form, 2 / 3 the root pose written into the root bone with / without scale, 4 read only); the camera output | ~20 callers (every animated model) |
| `0x00E3F1E0` | `NodePlay` slot 20: fire its events for the step | |
| `0x00E3F3B0`, `0x00E3F520`, `0x00E3F490`, `0x00E3F570`, `0x00E3F7F0` | motion event sets: free a node's (≤ 4) / all 24; create one from a sequence BXM into a free slot (of 24) and attach it to a node (max 4, warnings) | |
| `0x00E3F600` | motion owner unbind: delete the control root, listeners, motion root, event sets, buffers | |
| `0x00E3F940` | motion owner bind to a model: base model, bone list, roots ("RootNode"), control root, flags `0xE`, root-motion mode 0 | |
| `0x00E3FA90` | attach an event set to a `NodePlay` by handle | |
| `0x00E3FAC0` | `NodePlay` slot 4: leave the camera list, free its event sets, delete children | |
| `0x00E3FB10` | motion owner setup for a model: object id / name, the skeleton (`<obj>_rag.hkx`, else `_rig.hkx`), bind, the model's curve file and expression table | `0x00A80E70` |
| `0x00E3FC50` | load the event sequences of a motion: `<motion><suffix>_seq.bxm` for the four suffixes `PTR_01885E40`, attached to the motion's node | |
| `0x00E3FD90`, `0x00E3FEA0` | play a loaded motion (in a slot / as a blend point; flag 0x100000 forced when the owner snaps to frames) and, unless flag 0x400, load its event sequences; warning naming the object when the motion is missing | |
| `0x00E3FF90` | play a motion by name (`0x00E355E0` load + `0x00E3FD90`) | the "play motion" API (~20 callers incl. Raiden) |
<!-- motion-pass:end -->

<!-- ray-dc2 begin -->

## Engine ranges on the R-00 path, decompile-first (2026-10-07)

Read from the exe (Ghidra `K:` + `tools/re/gd.py`), not ported yet unless a row says so.
Offsets are on the object (`this`) unless named. Status `documented` in the TSV;
Havok internals `replaced` (the port uses Rapier).

### Raiden-side helpers (`Pl0000` / `Pl0010` state machine, Zangeki, datsu, sub-weapons)

| Address | Status | What it does |
|---|---|---|
| `0x0085C270` | documented | datsu enter: `DAT_01DC08BC` = 1, `DAT_01DC08C0` = 0, `core_se_btl_char_datsu_in` |
| `0x0085C300` | documented | start the 300-frame timer `+0x2BAC` once, with vfunc +0x3E0 (0xB5, `+0x2AF0`) the first time |
| `0x0085C430` | documented | `Pl0000` stored vector `+0x3E60` |
| `0x0085C460` | documented | `Pl0000` stored vector `+0x3E70` |
| `0x0085C530` | documented | `Pl0000` `+0x5430` and `+0x542C` both set |
| `0x0085C5B0` | documented | `StateMachineFactory` destructor |
| `0x0085C5F0` | documented | `StateMachineNode` +0: class info `DAT_01DC53C4` |
| `0x0085C630` | documented | `StateMachineNode` destructor |
| `0x0085C910` | documented | `Pl0000` sub-weapon / item use request: unless `DAT_01BEA090` bit 18: `0x00B876D0` → action 0x100043; with a sub-weapon (`0x00B8F1B0`) by its kind `0x00B7F610`: 1..4 / 7 → 0x10003A, 5 / 6 → 0x100040 |
| `0x0085D910` | documented | `Pl0000` button request (input `+0xCFC` & `+0xE20`, or the latched `+0x2568`) → action 0x10000F, counters reset |
| `0x0085DCF0` | documented | play a paired motion (map 0x11405) on the handle's object; `+0xB9C` = 4 |
| `0x00860F40` | documented | a bone's position in the object's root frame (bone `0x00A12290`, inverse root) |
| `0x008635C0` | documented | `Pl0000` attack-input dispatch (~50 callers): unless `DAT_01BEA090` bit 23 or a running script check: the request flags (light / strong / special / item / dodge) against the cancel flags (FlagsTrack 0 / 0x18 / 0x22) → actions 0x10001B, 0x100011 (light), 0x100012 / 0x100013 (strong forms), sub-weapon `0x0085C910`, `0x0085D910`, 0x10001C |
| `0x00864400` | documented | play a mapped motion on the attached object of class `0x01BE9D80` (`0x00B7D0B0`) |
| `0x00869630` | documented | post the Blade Mode exit BGM event by `+0x4C4` (0 `bgm_Zangeki_Exit`, 1 `_SP_Exit`, 2 `_SP_Ray1_Exit`, 3 `_SP_Ray2_Exit`, 4 `bgm_Datsu_Exit`), then `+0x4C4` = 5 |
| `0x008696C0` | documented | add 240 to `+0x524` of an object of class `0x01B35B78` |
| `0x0086E930` | documented | `Pl0000` sheath blend: when `+0x1078` ≤ 3 and not in `+0xB74`, `+0x5450` = 2 and motions 0xBA / 0xB9 on layers 1 / 2 (blend 1/15) and the attached object's 0xB9 |
| `0x0086EFB0` | documented | `Pl0000` jump request: with the jump input (or the buffered `+0x40CC` / `+0x40D0`): action 0x100008 (from 0x10000A/B/9: `+0x61C` = 2), sheath blend, `+0xB74` = 1; else the double-jump input (`+0xCFC` & `+0xE18`) → 0x100003 (+0x100009 when in 0x100008), count `+0x261C` |
| `0x0086F370` | documented | `Pl0000` idle / move dispatch: ground: attack input `0x008635C0`, run 0x100001 / 0x100002 by the stick (squared magnitude > 90000; > 810000 runs unless flags 0x1000000 / 0x10), jump `0x0086EFB0`, vfunc +0x39C; air (vfunc +0x1D8): 0x100017 / 0x100019 (two flags), 0x100004 (air attack, max 2), 0x10000C; else 0x100007 |
| `0x00876530` | documented | state work: owner vfunc +0x320 (1/60) |
| `0x00877430` | documented | state work: `+0x524` = the owner's `+0x341C` |
| `0x008774A0` | documented | state work: `0x00B7AB30` with `+0x524` |
| `0x008779B0` | documented | state work: owner kind `+0x40C8` 9 / 0xC / 0xD / 0xF, or a handle, or not finished → 1 |
| `0x00877AD0` | documented | state work: owner vfunc +0x88 with the root's y (vfunc +0x84) |
| `0x0088FAA0` | documented | collect guts in reach (`BehaviorDatsu`, not held, shown): from the player within a radius and a yaw window around a heading, below him or within 3 m height (unless asked), excluding one; into the list `+0x344` |
| `0x0089C390` | documented | Zandatsu start test: off under `DAT_01BEA090` bit 31 / bit 11; the guts within π and 10 m (`0x0088FAA0`); none → clear the prompt; prompt only (no input bit 0x20 of `+0xCFC` and not forced) → datsu enter SE once, `+0xBB8` = 2.0, `+0xBBC` = 2; else the nearest gut within 10 m (yaw toward it); a held machine gut needs its carrier; outside kind 8: on the ground with two "datsuTransitionCheck" rays (from 1 m above to 10 m below the gut, then 1.5 m around Raiden) → the short Zandatsu (6) when both within 1.5 m in height, in the air when the gut is ≤ 1.8 m above → 6, else the jump Zandatsu (5) (`0x00D82510`), `+0x2F4` = 1 |
| `0x0089D610` | documented | "DatsuJump::CollisionCheck": all-hits ray (filter 6) from a point to a point, ignoring hits on non-colliding / phantom-flagged (`+0x4C0` bit 6) objects; the nearest hit point out |
| `0x008A20E0` | documented | sub-weapon attach offset / rotation by kind (`0x00B7F610`): 1 / 4 (0, −0.03, 0); 7 (0, 0, −0.1) rotated −90° about z; 10 (0, 0, −0.2) rotated −180° about x; else zero |
| `0x008A2740` | documented | light-attack input (`+0xCFC` & `+0xE20`, or latched `+0x2568`) |
| `0x008A2760` | documented | strong-attack input (`+0xCFC` & `+0xE24`, or latched `+0x256C`) |
| `0x008A5FC0` | documented | attach the sub-weapon (attach slot 6) to Raiden's bone 0x700 with its offset (`0x008A20E0`) |
| `0x008A66B0` | documented | leave the current action: vfunc +0x314, release the held object `+0x544C` (`0x008E5C50`), motion scale 1 |
| `0x008AA950` | documented | post the Blade Mode exit BGM event by `+0x4C4` (copy of `0x00869630` for another state family) |
| `0x008AA9E0` | documented | add 240 to `+0x524` of an object of class `0x01B35BDC` |
| `0x008AAA30` | documented | state work: the effect controller `+0x190` fade 10 |
| `0x008ABC80` | documented | change Raiden's action (~57 callers): previous action `+0x5414`, leave (`0x008A66B0`), request; outside 0x8xxxx actions stop effect 0x34 when `+0x5700` |
| `0x008ABE00` | documented | attack from a move: light → 0x20002 (unless the string limit, `+0x2654` bit 1 with 3 hits), strong → 0x20003 (unless bit 0); optional vibration |
| `0x008ABF00` | documented | attack from a move (second form): light → 0x20004, strong → 0x20005 |
| `0x008ABFD0` | documented | dash attack (`+0x25F8`): strong → 0x20005, light → 0x20006 |
| `0x008AC1F0` | documented | sub-weapon use: unless `DAT_01BEA090` bit 18, with one available and not in 0x80003 → action 0x80004 and attach it |
| `0x008B7810` | documented | state work: airborne test (no FlagsTrack 0x2B, not riding): owner vfunc +0x320 or the proxy (`0x008E2740`) |
| `0x008B8630` | documented | state work: `+0x524` = the owner's `+0x341C` (class `0x01B35B90`) |
| `0x008B86A0` | documented | state work: `0x00B7AB30` with `+0x524` (class `0x01B35B90`) |
| `0x008B8BB0` | documented | state work: owner kind 9 / 0xC / 0xD / 0xF, a handle, or not airborne → 1 |
| `0x008B8CC0` | documented | state work: owner vfunc +0x88 with the root's y |
| `0x008B9DA0` | documented | attack dispatch from the ground states (~24 callers): unless bit 23: forced light / strong forms, the sub-weapon input, dash attack, light 0x20000 / strong 0x20001 |
| `0x008C23E0` | documented | collect guts in reach (copy of `0x0088FAA0` without the held test) |
| `0x008C8C50` | documented | ground-state dispatch: the item input with flag 0x22 → 0x90000; attack (flag 1); jump from a ledge (flag 0x1C, proxy airborne) → 0x10005; run start by the stick (> 90000) → 0x10002 / 0x10004; returns 0xE0000 (stay) |
| `0x008CE550` | documented | Zandatsu start test of the second state family (`Pl1500` / Sam DLC copy: prompt SE `core_se_btl_char_datsu_in_pl1500` when `+0x6B8`): as `0x0089C390`; jump kind forced by kind 8 or the request's `+0x2C` = 5; short when the gut is ≤ 2.3 m above |
| `0x008D1370` | documented | "DatsuJump::CollisionCheck" (second family; ignores objects with `+0x4C0` bits 5 / 6) |
| `0x00DA9610` | documented | clear the lock-on marker words `+0x4C` / `+0x54` of the object at `+0x6E4` |
| `0x00DA97C0` | documented | the aim work `+0x6E8`'s `+0x340` is 0 (or none) |
| `0x00DA97E0` | documented | the aim work `+0x6E8`'s `+0x344` is 0 (or none) |

### Camera states (`cCameraGame`, `Camera::State*`, shake, event camera hooks)

| Address | Status | What it does |
|---|---|---|
| `0x00DA01F0` | documented | copy a 0x4C-byte camera view record (eye, target, up, roll, fov, distance) (~34 callers) |
| `0x00DA0640` | documented | `cCameraGame` rotation-only view matrix: look-at from eye `+0x1B0` / target `+0x1C0` / up `+0x1D0` without translation, inverted |
| `0x00DA0730` | documented | camera axis: (1, 0, 0) rotated by the angles `+0x1E0` (Euler order 5) and the frame `+0x390`, plus `+0x3C0`, scaled |
| `0x00DA0880` | documented | `cCameraGame` view record `+0x4B0` |
| `0x00DA0F40` | documented | `cCameraGame` `+0x8CC` (override slot owner) |
| `0x00DA0F50` | documented | `cCameraGame` override slot on / off with two values (`+0x8D0`, `+0x8DC` / `+0x8E0`) |
| `0x00DA0F90` | documented | `cCameraGame` `+0x8D0` |
| `0x00DA10C0` | documented | `cCameraGame` `+0x8B4` |
| `0x00DA3940` | documented | view × projection products: `+0x200` = view `+0x10` × `+0xB0`, `+0x240` = `+0x130` × `+0x50` |
| `0x00DA3980` | documented | view-projection matrix `+0x200` |
| `0x00DA3990` | documented | matrix `+0x240` |
| `0x00DA39A0` | documented | previous view-projection `+0x280` |
| `0x00DA45A0` | documented | camera look-target: an object handle with a bone `+0x8C` and offset `+0x70` → the target point `+0x40` (bone frame, or the object's, or the offset as a world point) |
| `0x00DA46A0` | documented | camera eye anchor: object, bone `+0x88`, offset `+0x60` → the point `+0x30` |
| `0x00DA47A0` | documented | camera fixed eye / target: mode `+0x94`, handles cleared, eye `+0x10`, target `+0x20` |
| `0x00DA6EF0` | documented | point rotated by Euler angles (order 5) in a frame, plus the frame's translation |
| `0x00DA8390` | documented | `cCameraGame` projection defaults: fov 50° (0.8727), aspect 16:9, near 0.1, far 10000; eye (0, 0, −2) looking at the origin, up y |
| `0x00DA8480` | documented | `cCameraGame` per-frame matrices: keep the previous view-projection `+0x280` and view `+0x170`, rebuild view / projection / products; with `+0x350` and not `DAT_01BEA084` bit 31, projection from fov `+0x94`, near / far `+0x98` / `+0x9C` |
| `0x00DA8900` | documented | the camera's view record out: eye, target, up, roll `+0x1E8`, fov `+0x94`, distance /eye − target/ |
| `0x00DA8E40` | documented | camera subject position: the player (or the event's player in `DAT_01BEA094` bit 17) or the subject handle |
| `0x00DA8EA0` | documented | `Camera::StateNormal` reset: angles (pitch 7°, yaw = the subject's), distance work `+0x4F4` = 3.0, pivot = subject + 1.4 m, fov 50°, eye placed from the angles; the view record copied twice |
| `0x00DA9230` | documented | `cCameraGame` set override owner `+0x8CC`, slot cleared |
| `0x00DA9820` | documented | view angles of a view record: pitch / yaw from eye → target, roll from the up vector |
| `0x00DB1DB0` | documented | camera manager: release, `+4` = 0 |
| `0x00DB5480` | documented | camera subject: handle, its model `+4` and the player cast `+8` |
| `0x00DB5C70` | documented | normalize with a 0.001 floor (fallback: the default up `DAT_01BEA920`) |
| `0x00DB5FE0` | documented | cross product normalized (parallel within 0.999 → a fallback axis) |
| `0x00DB61D0` | documented | cross product normalized (second fallback form) |
| `0x00DB6410` | documented | look-at matrix from eye / target / up (rows: right, up, forward, eye) (~22 callers) |
| `0x00DB8150` | documented | set the camera subject (thunk of `0x00DB5480`) |
| `0x00DB84E0` | documented | camera look-target from the lock-on work `+0x6E4` |
| `0x00DB8520` | documented | camera eye anchor from the lock-on work |
| `0x00DB85A0` | documented | camera fixed mode with the current eye / target |
| `0x00DB8650` | documented | screen extent of a sphere at a point (target 1.3 m up, clamped to a distance from the subject): the camera distance needed to frame it with fov − 5° (min 5°) and the aspect |
| `0x00DB8F60` | documented | wall-steer frame: two points shifted along the normal with y up |
| `0x00DC0F20` | documented | `cCameraGame` +0xC reset: subject cleared, angles, `+0x5D0` / `+0x580` / `+0x5D4` = 0, `+0x584` = 1, `+0x570` = 0 |
| `0x00DC0F70` | documented | framing distance for an object's lock-on point and radius (vfuncs +0x208 / +0x20C(8)) |
| `0x00DC0FF0` | documented | `Camera::StateNormal` snap behind the subject (unless an override `+0x8C0` runs): yaw to the subject's yaw, pitch to 7°, the turn works cleared, distance 3.0 (+1.0 when the player's `+0x11A0` > 1, outside events), pivot = subject + 1.4 m, eye placed back along the angles |
| `0x00DC1270` | documented | `cCameraGame` override request (~56 callers): kind 0 a timed override (`+0x8C0` = t, `+0x8C4` = t / 2; warning when kind 1 is running), kinds 1..3 (`+0x8C4` = 0); `+0x8C8` = kind; t = 0 snaps behind (`0x00DC0FF0`) |
| `0x00DE4DC0` | documented | unproject a screen point with the camera (viewport = the screen size) |
| `0x00DE4EC0` | documented | `Hw` camera defaults: eye / target 0, up (0, 1, 0), roll 0, angles 0, kind 2, distance 1 |
| `0x00DE5170` | documented | camera: inverse view `+0x80` |
| `0x00DE5180` | documented | camera: set the view matrix and its inverse |
| `0x00DE5380` | documented | camera: pitch `+0x130` / yaw `+0x134` from eye → target, roll `+0x138` from the up vector |
| `0x00DE54E0` | documented | camera: distance `+0x144` = /target − eye/ |
| `0x00DE5560` | documented | camera frustum set-up: aspect = w / h, sin / cos of half fov, side-plane factors, near / far `+0x74` / `+0x78` |
| `0x00DE5650` | documented | frustum test of a sphere (near / far band + four side planes) |
| `0x00DE5710` | documented | frustum test of a sphere without the far plane |
| `0x00DE57B0` | documented | frustum test of a box (centre + extents) |
| `0x00DE58E0` | documented | frustum test of a box without the far plane |
| `0x00DE59F0` | documented | frustum side planes from a new fov |
| `0x00DE5AA0` | documented | camera projection: fov `+0x94`, aspect (16:9 unless `+0xA0` gives `+0x90`), near / far; and its inverse |
| `0x00DE5B30` | documented | camera: set the projection matrix and its inverse |
| `0x00DE5B60` | documented | project a world point to the screen with depth (outside 0..1 → zero, w −0.1) |
| `0x00DE5D10` | documented | camera: set eye / target / up, angles and distance |
| `0x00DE5F20` | documented | camera: set the eye, angles and distance |
| `0x00DE5FC0` | documented | camera: set the target, angles and distance |
| `0x00DE6060` | documented | camera: set the up vector and angles |
| `0x00DE6410` | documented | camera: view matrix from eye / target / up and its transposed rotation `+0x40` |
| `0x00DE6460` | documented | camera frustum planes: the view direction plane at the eye, four side planes from the sin / cos factors (`+0x64..+0x70`), the eye stored |
| `0x00DE6B20` | documented | orthographic frustum planes: side planes offset by the half extents, near / far `+0x74` / `+0x78` |

### Motion player / animation (`0x00E2xxxx`..`0x00E3xxxx`: units, curves, layers, bones)

| Address | Status | What it does |
|---|---|---|
| `0x008D7570` | translated (`player/anim_map_query.rs`) | animation map load (empty body in this build; callers `0x00AA91C0`, `0x00A9D130`) |
| `0x008D7D10` | translated (`player/anim_map_query.rs`) | animation map: entry by id (0x3C-byte entries, `+0` id) or 0 |
| `0x008D7D70` | translated (`player/anim_map_query.rs`) | animation map: entry's motion slot block (`+8`) by id (~27 callers) |
| `0x008D7DB0` | translated (`player/anim_map_query.rs`) | animation map: entry flags `+0x10` |
| `0x008D7DF0` | translated (`player/anim_map_query.rs`) | animation map: entry blend `+0x14` in seconds (frames / 60, −1 kept) |
| `0x008D7E50` | translated (`player/anim_map_query.rs`) | animation map: entry start `+0x18` in seconds (−1 kept) |
| `0x008D7EB0` | translated (`player/anim_map_query.rs`) | animation map: entry window start `+0x1C` in seconds |
| `0x008D7F00` | translated (`player/anim_map_query.rs`) | animation map: entry window length `+0x20` in seconds |
| `0x008D7F50` | translated (`player/anim_map_query.rs`) | animation map: entry word `+0x24` |
| `0x008D7F90` | translated (`player/anim_map_query.rs`) | animation map: entry word `+0x28` |
| `0x008D7FD0` | translated (`player/anim_map_query.rs`) | animation map: entry word `+0x2C` |
| `0x008D8010` | translated (`player/anim_map_query.rs`) | animation map: entry word `+0x30` |
| `0x008D8050` | translated (`player/anim_map_query.rs`) | animation map: entry word `+0x34` |
| `0x009FD040` | translated (`motion_basics.rs`) | does the motion player have a motion for the object's first bone set (`0x00E29F00`) |
| `0x00DE21A0` | documented | Euler triple interpolation for motion blending: handles the gimbal case near ±90° pitch (within 0.5°), picks the shorter of the two equivalent triples, slerps in order 5, back to the triple nearest the source |
| `0x00DE2760` | partial (`motion_basics.rs`) | additive Euler blend: a × b in quaternions, slerped by t, back to a triple near a |
| `0x00DE2850` | partial (`motion_basics.rs`) | subtractive Euler blend: a × b⁻¹ slerped by t |

### Blend nodes (1-D / 2-D / grid / ring, parameters)

| Address | Status | What it does |
|---|---|---|
| `0x00808650` | documented | set a blend parameter on the object's motion player `+0x98` (`0x00E35DE0`) (callers `0x00CB6960`, `0x00872B80`, ..) |

### Event work (`.evn`, executors, event pause)

| Address | Status | What it does |
|---|---|---|
| `0x00DA4F60` | documented | event camera key record: active, eye / target / up, fov, roll, two words, flag `+0x50` = 0 (callers `0x009330F0`, `0x009323A0`) |
| `0x00DA4FE0` | documented | event camera key record: `+0x50` = 1 (done) |

### Effect controller / effect start-stop (`0x00EAxxxx`, `esp` helpers)

| Address | Status | What it does |
|---|---|---|
| `0x009CE370` | translated (`game_sys2.rs`) | empty |
| `0x009CE380` | translated (`game_sys2.rs`) | empty |
| `0x009CE390` | translated (`game_sys2.rs`) | empty |
| `0x009CE4A0` | translated (`game_sys2.rs`) | copy the current light area's colours (three 0x18-byte sets) into the effect light work |
| `0x009CF0E0` | translated (`game_sys2.rs`) | the effect manager getter (its result is the `this` of `0x00F430B0` in `0x00DFFCD0` / `0x00DFFD60`; the earlier "empty" note was wrong) |
| `0x009CF0F0` | translated (`game_sys2.rs`) | effect system per-frame hook (`0x00F40EA0` when active) |
| `0x009CF300` | replaced | `EspControllerBullet` destructor body |
| `0x009D18A0` | translated (`game_sys2.rs`) | effect controller `+0x44` = value (~12 callers) |
| `0x009D18F0` | translated (`game_sys2.rs`) | effect controller flag bit set / clear (bitset `+0x30`) |
| `0x009D4730` | documented | `cEspControler` +4: stop all and release |
| `0x009D4750` | translated | `cEspControler` +8: flag → stop every (`0x00EAA750`) else stop all but 0x8000 (`0x00EAA6E0`); `Effects::controller_stop` |
| `0x009D4780` | translated | `cEspControler` +0xC: `+0x68` = 0; Port: `fx::frame::EspControlerWords::clear_68` |
| `0x009D5EA0` | partial | effect pools per-frame step (12 pools, 0x7C apart, vtable `+0x10` each); Port: `fx::frame::pools_step`, run by `Effects::step` (`SystemHooks`: the pools' slot `+0x10` not resolved; `0x00F80F10` = handles −1 / samplers 0x1111111 / `0x00F9E620`, replaced) |
| `0x009D5F00` | partial | effect system frame start: flag 0x40000 / 0x200 of `DAT_01BEA084`, light areas; Port: `fx::frame::frame_start`, run by `Effects::step` after the object update (`SystemHooks`: `0x00F40EF0` = `EspListThread +0xC8`; `0x00F416F0`'s vtable `+0x14` = `0x00F42220`: `+0xCC` = 0 then the threaded update, during which the enable test counts (`0x00F40F40`); `0x00F40F60` = `+0xCC`. Not modelled: `0x00EC8050`'s texture list, the camera block, `0x00EC6FF0`'s records, `DAT_01B78868` (0)) |
| `0x009D5F80` | partial | effect system frame end; Port: `fx::frame::frame_end`, run by `Effects::step` (`0x00F40F20` = `EspListThread` vtable `+0x18` = `0x00F436C0`: unless `DAT_01BEA060 & 0x10000000`, each live object's `+0x2C` sound list posted (`0x009327A0`) and cleared; the port's sims hand cues to the sound queue, no-op) |
| `0x009D6140` | partial | `EspControllerBullet` destructor; Port: `fx::frame::bullet_delete` (base body `0x00EAAB00` behind `BulletDtor`, not modelled) |
| `0x009E02A0` | translated | effect debug hook when `DAT_01B7A738` bit 0; Port: `fx::frame::pack_kill_hook` (bit 0 → `object_ops::kill_matching`) |
| `0x009E85D0` | translated | end an object's effects (~7 callers incl. the bullet ends): every live object of the controller except PART type 0x65 and movement flag 0x8000 faded (`0x00EDBE30(0, fade)`); `Effects::end_owner` |
| `0x00DFFAD0` | translated | effect request record: `+0x84` = id tag (object `+0x78`); Port: `EffectRequest::with_id_tag` |
| `0x00DFFB20` | translated | effect request record: controller `+0x94` (object `+0x84`; ~160 callers); Port: `EffectRequest::with_controller` |
| `0x00DFFB30` | translated | effect request record: controller `+0x94` (second copy; ~70 callers); Port: `EffectRequest::with_controller` |
| `0x00DFFBA0` | translated | effect request record: `+0xA4` value (object request copy `+0x88`; no reader found); Port: `EffectRequest::with_value` |
| `0x00DFFBC0` | translated | effect request record: bone id `+0xF0`; Port: `EffectRequest::with_bone` |
| `0x00DFFBD0` | translated | effect request record: offset `+0xE0`; Port: `EffectRequest::with_offset` |
| `0x008DCE10` | partial | scene setup: `0x00D81E90(0x109,4,1)`, EST 10 stopped (`0x00DFFCD0(0,10)`), `DAT_01BEA090` gets bits 0x680000, camera calls, objects 0xF0033..36 `+0x364` bit 1 cleared; Port: `Effects::scene_setup_effects` (only the EST stop and the flag bits; `0x00D81E90`, `0x00D89E60(0x24)`, `0x00A00A60(0x40002,0)`, the `0x00C1BD10` vtable calls, the object bit clears and `+0x304` calls not modelled) |
| `0x00DFFCD0` | translated | script stop (delay, EST id): `0x00F430B0` on the manager (getter `0x009CF0E0`), fade 0 → 0.01, any pack; `Effects::script_stop` |
| `0x00DFFD60` | translated | script stop (fade, delay, EST id): `0x00F430B0`, any pack; `Effects::script_stop_fade` |

### Sound helpers (SE posting, sound work)

| Address | Status | What it does |
|---|---|---|
| `0x009C9410` | translated (`game_sys2.rs`) | empty |
| `0x009C9490` | documented | BGM director: post `bgm_p%03x_statusSB_stealth` once when the director is in state 7 |
| `0x009C94E0` | documented | BGM director: post `bgm_p%03x_statusSB_battle` once when in state 7 |
| `0x009CA1B0` | translated (`collision_se.rs`) | SE table lookup for a collision pair: by the object id / material, the object class groups (stage / enemy / weapon tables), id 0x700000 the stage; the matching or a default record |
| `0x009CAB20` | translated (`collision_se.rs`) | collision SE rule: first record whose masked id / material / attribute match |
| `0x009CABD0` | translated (`collision_se.rs`) | collision SE rule (second table): masked id / attribute match |
| `0x009CAE00` | translated (`collision_se.rs`) | collision SE request reset |
| `0x009CB4F0` | translated (`collision_se.rs`) | play the collision SE for a contact (rule found for the phase's material set; DLC alternate id; position, warning when the event fails) |
| `0x009CB5A0` | documented | set the BGM volume option: Wwise bus volume and the movie volume from the dB table `DAT_0188F4E8` (−96.3 below 0) |
| `0x009CB610` | documented | set the SE volume option (same table) |
| `0x009CB680` | documented | set the voice volume option (same table, movie voice) |
| `0x009CB9F0` | translated (`collision_se.rs`) | footstep SE id by object, attribute and material (`SeFootstep` tables) |
| `0x009CBA50` | translated (`collision_se.rs`) | collision SE id by the two objects' classes, with a 0x200-entry cooldown table (one sound per pair; flags: needs a hit, not the same class) |
| `0x009CC2E0` | translated (`collision_se.rs`) | collision sound between two contact bodies: each side's SE (`0x009CBA50`) posted at its object |
| `0x009CC420` | translated (`collision_se.rs`) | collision sound (thunk; caller the contact listener `0x0092F1C0`) |
| `0x009D1F40` | translated (`collision_se.rs`) | hit sound request from a hit record (attacker / target / attribute / position or bone) (`0x009CB4F0`) |
| `0x00DECB40` | replaced | sound manager settings defaults (0x40 / 0x80 / 0x100 / 0x200 counts, 0x20000 bytes) |
| `0x00DECB90` | replaced | empty |
| `0x00DECCA0` | replaced | Wwise id of a string (FNV-1 of the lowercase name, `AK::SoundEngine::GetIDFromString`) |
| `0x00DECDA0` | replaced | Wwise wrapper: `SoundEngine::LoadBank` |
| `0x00DECE90` | replaced | sound command ring buffer allocate |
| `0x00DEDA10` | replaced | Wwise wrapper: `SoundEngine::RegisterPlugin` |
| `0x00DEDC50` | replaced | Wwise wrapper: `SoundEngine::RegisterPlugin` |
| `0x00DEDCA0` | replaced | Wwise wrapper: `SoundEngine::RegisterPlugin` |
| `0x00DEDD30` | replaced | Wwise wrapper: `SoundEngine::RegisterPlugin`, `MotionEngine::RegisterMotionDevice` |
| `0x00DEE320` | replaced | bank table: binary search by id |
| `0x00DEE650` | replaced | Wwise wrapper: `SoundEngine::RegisterGameObj` |
| `0x00DEE780` | replaced | Wwise wrapper: `SoundEngine::SetGameObjectAuxSendValues` |
| `0x00DEE920` | replaced | bank slot table clear |
| `0x00DEE960` | replaced | event slot table clear |
| `0x00DEF970` | replaced | Wwise wrapper: `SoundEngine::StopAll` |
| `0x00DEF980` | replaced | stop everything and render until the stop is acknowledged |
| `0x00DEFC30` | replaced | empty |
| `0x00DEFD30` | replaced | sound command ring: release one entry (warning when nearly full) |
| `0x00DF00F0` | replaced | find a registered sound object by id in the object lists |
| `0x00DF0F50` | replaced | Wwise init: default settings (memory 0x300000, 0x3C0000, 0.8), music engine, plug-ins and the Vorbis codec |
| `0x00DF1510` | replaced | Wwise stream device: report a read completion |
| `0x00DF1600` | replaced | Wwise memory hook: allocate |
| `0x00DF1620` | replaced | Wwise memory hook: free |
| `0x00DF1630` | replaced | Wwise memory hook: allocate (pool form) |
| `0x00DF1650` | replaced | Wwise memory hook: free (pool form) |
| `0x00DF1890` | replaced | Wwise wrapper: `StreamMgr::GetCurrentLanguage` |
| `0x00DF1A30` | replaced | Wwise wrapper: `StreamMgr::GetCurrentLanguage` |
| `0x00DF1F00` | replaced | find a registered sound object by id (thunk) |
| `0x00DF2180` | replaced | Wwise wrapper: `SoundEngine::SetListenerPosition` |
| `0x00DF2440` | replaced | Wwise wrapper: `StreamMgr::GetFileLocationResolver`, `StreamMgr::SetFileLocationResolver`, `StreamMgr::CreateDevice`, `MemoryMgr::CreatePool` |
| `0x00DF25B0` | replaced | Wwise wrapper: `StreamMgr::GetFileLocationResolver`, `StreamMgr::SetFileLocationResolver`, `StreamMgr::DestroyDevice`, `MemoryMgr::DestroyPool` |
| `0x00DF2950` | replaced | bank slot: release a reference |
| `0x00DF2B20` | replaced | bank slot: release a reference (thunk) |
| `0x00DF2B70` | replaced | Wwise wrapper ("FactoryFixed") |
| `0x00DF2BC0` | replaced | Wwise wrapper: `SoundEngine::UnloadBank` |
| `0x00DF30A0` | replaced | Wwise wrapper ("FactoryFixed") |
| `0x00DF3140` | replaced | playing id state: 0 / 1 → 0, 2 / 3 → 1, unknown → −1 |
| `0x00DF32B0` | replaced | Wwise wrapper ("FactoryFixed") |
| `0x00DF3400` | replaced | Wwise wrapper: `SoundEngine::SetPosition` |
| `0x00DF3570` | replaced | Wwise wrapper: `SoundEngine::SetGameObjectOutputBusVolume` |
| `0x00DF35D0` | replaced | Wwise wrapper: `SoundEngine::SetRTPCValue` |
| `0x00DF36B0` | replaced | Wwise wrapper: sound handle validation (warning on a stale handle) |
| `0x00DF39F0` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3A30` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3AD0` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3B20` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3B40` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3B60` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3B80` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3BF0` | replaced | playing-id state query (`0x00DF3140`) with a warning for bad ids |
| `0x00DF3CD0` | replaced | Wwise wrapper: `SoundEngine::GetIDFromString` |
| `0x00DF3E00` | replaced | Wwise wrapper: queue a sound command into the ring (post event / stop / set switch / state / RTPC / position kinds) |
| `0x00DF3F10` | replaced | Wwise wrapper: bank / object slot management |
| `0x00DF4120` | replaced | Wwise wrapper: `SoundEngine::CancelEventCallback`, `SoundEngine::StopPlayingID` |
| `0x00DF41B0` | replaced | Wwise wrapper: `SoundEngine::CancelEventCallback`, `SoundEngine::StopPlayingID` |
| `0x00DF4230` | replaced | Wwise wrapper: `SoundEngine::PostEvent` |
| `0x00DF42D0` | replaced | Wwise wrapper: `SoundEngine::ExecuteActionOnEvent`, `SoundEngine::StopPlayingID` |
| `0x00DF4340` | replaced | stream device set-up: base path `sound/stream/` and the language folder (`English(US)`) |
| `0x00DF4440` | replaced | Wwise wrapper: `SoundEngine::UnregisterGameObj` |
| `0x00DF44E0` | replaced | Wwise wrapper: `SoundEngine::UnregisterGameObj` |
| `0x00DF4570` | replaced | sound manager init: Wwise, the "WwiseUpdate" thread, languages (Japanese / English(US)), bank / event / object tables, the command ring |
| `0x00DF48B0` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF4920` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF4980` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF49B0` | replaced | Wwise wrapper: `SoundEngine::UnloadBank` |
| `0x00DF4B30` | replaced | Wwise wrapper: `SoundEngine::CancelEventCallback`, `SoundEngine::StopPlayingID` |
| `0x00DF4C40` | replaced | Wwise wrapper: `SoundEngine::UnregisterGameObj` |
| `0x00DF4CE0` | replaced | Wwise wrapper: `MusicEngine::Term`, `SoundEngine::Term`, `IAkStreamMgr::m_pStreamMgr`, `MemoryMgr::Term` |
| `0x00DF4DD0` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF4E10` | replaced | Wwise wrapper: `SoundEngine::GetIDFromString` |
| `0x00DF4E80` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF4EE0` | replaced | Wwise wrapper: sound object / bank / stream bookkeeping |
| `0x00DF6180` | replaced | Wwise wrapper: sound slot pool create ("FactoryFixed") |
| `0x00DF6200` | replaced | Wwise wrapper: sound slot pool: allocate a slot (generation-tagged handle) |
| `0x00DF62C0` | replaced | Wwise wrapper: sound slot pool: free a slot |
| `0x00DF63B0` | replaced | Wwise wrapper: sound slot pool create ("FactoryFixed") |
| `0x00DF6430` | replaced | Wwise wrapper: sound slot pool: allocate a slot (generation-tagged handle) |
| `0x00DF64F0` | replaced | Wwise wrapper: sound slot pool: free a slot |
| `0x00DF65F0` | replaced | Wwise wrapper: sound slot pool create ("FactoryFixed") |
| `0x00DF6670` | replaced | Wwise wrapper: sound slot pool: allocate a slot (generation-tagged handle) |
| `0x00DF6730` | replaced | Wwise wrapper: sound slot pool: free a slot |
| `0x00DF6A10` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6B30` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6B90` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6C50` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6D10` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6D70` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6DD0` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6EF0` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6F50` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF6FB0` | replaced | Wwise wrapper: sound command: execute one queued command on the sound thread |
| `0x00DF73B0` | replaced | Wwise wrapper: sound object create in a pool slot |
| `0x00DF7420` | replaced | Wwise wrapper: sound object create in a pool slot |
| `0x00DF7480` | replaced | Wwise wrapper: sound slot pool destroy |
| `0x00DF74C0` | replaced | Wwise wrapper: sound slot pool destroy |
| `0x00DF7500` | replaced | Wwise wrapper: sound slot pool destroy |

### Hit / attack volumes and collision queries (`0x00D7xxxx`..)

| Address | Status | What it does |
|---|---|---|
| `0x009CA8A0` | translated (`collision_se.rs`) | attack table lookup and apply (vfuncs +0x9C / +0xE8) |
| `0x009D1E40` | documented | object ids with no hit sound (0xD000F, 0xD0080, 0xD0084/5, 0xD00CD, 0xD00ED, 0xD0171, 0xD017B, 0xD01F1/2, 0xD0226, 0xD0315/6, 0xD0504, 0xD00E6/7, 0xD00EE, 0xE0084..0xE0086) |
| `0x009DBCF0` | documented | hit record reset (~70 callers) |
| `0x009DBD40` | documented | hit record: target class `+0x44` and room `+0x20` from an object |
| `0x009DBF90` | documented | hit effect request reset (identity matrix, bone 0xFFF, ids −1) |
| `0x009DC560` | documented | hit effect table by the target id: the no-sound ids, class 0xF0000, stage / enemy (0x10000) / weapon (0x20000) / 0x30000 tables, else the default |
| `0x009E5E80` | documented | hit effect table: a per-object override list first, else `0x009DC560` |
| `0x009EC6B0` | documented | hit effect table entry flag bit 30 |

### Physics wrappers (character proxy, rigid bodies, phantoms, ray casts; Havok side)

| Address | Status | What it does |
|---|---|---|
| `0x00860DE0` | replaced | Havok world lock (thread-local count, `0x00DD72C0`) |
| `0x00860E40` | replaced | Havok world unlock (`0x00DD7300`) |
| `0x008714A0` | documented | ride body: a phantom on the owner's bone (`+0xEC`) with layer 3 and the bone's frame (callers `0x00871630`) |
| `0x00871630` | documented | ride body update: created at frame `+0xE4`, removed at `+0xE8`; moved along its forward by a decaying speed (`+0xE0` × `+0xF4`) |
| `0x008E0AE0` | documented | character proxy: `+0x10C` = value (~68 callers) |
| `0x008E0AF0` | documented | character proxy: gravity flag `+0x104` = (arg == 0); on, clears the vertical speed |
| `0x008E0B70` | documented | character proxy: `+0x1C0` = value (~113 callers) |
| `0x008E0B80` | documented | character proxy: `+0x1C4` / `+0x1C8` |
| `0x008E0BA0` | documented | character proxy: `+0x1CC` = value |
| `0x008E0BB0` | documented | character proxy: `+0x1D0` = value |
| `0x008E0BE0` | documented | `CharacterControl`: zero the velocity (`+0xD0` vector) |
| `0x008E0C00` | documented | `CharacterControl`: set the velocity (~95 callers) |
| `0x008E0C30` | documented | `CharacterControl`: set the horizontal velocity (x / z only) |
| `0x008E0CE0` | documented | `CharacterControl`: displacement this step (`+0x1B0` − `+0x1A0`) |
| `0x008E0DC0` | documented | `CharacterControl`: release the three listener / collector objects `+0x128..+0x130` |
| `0x008E0E30` | documented | `CharacterControl`: half the height `+0xFC` |
| `0x008E10D0` | replaced | empty virtual (Havok base objects, ~460 vtable slots) |
| `0x008E1740` | replaced | `hkpCharacterProxyCinfo` defaults: dynamic friction 1, static 0, keep-contact tolerance 0.1, up (0, 1, 0), extra frictions 0, keep distance 0.05, contact angle sensitivity 10, user planes 4, max solver speed 10, strength `DAT_0163D07C`, mass 0, max slope π/2, penetration recovery 1, max cast iterations 10 |
| `0x008E1970` | documented | `CharacterProxyListener` constructor (owner pointer) |
| `0x008E1B90` | documented | `CharacterControlPointCollector` add point: ignores bodies whose collision word has bit 0x2000 |
| `0x008E1C60` | documented | `CharacterControl`: flag `+0x168` bit 2 (~95 callers) |
| `0x008E1C70` | documented | `CharacterControl` disable: release the ray `+0x160`, flag bit 1, recursively for the children `+0x54` |
| `0x008E1CC0` | documented | `CharacterControl` enable: clear flag bit 1, recursively |
| `0x008E1D30` | documented | `CharacterControl`: the proxy's shape (phantom or rigid body form by `+0x16C` bit 2) |
| `0x008E1D50` | documented | `CharacterControl`: the proxy's position (under the world lock) |
| `0x008E1E10` | documented | `CharacterControl`: set the proxy's position |
| `0x008E24A0` | documented | collision filter bits of the player proxy & mask |
| `0x008E2520` | documented | `CharacterControl`: set the collision filter info (`+0x2C` of its collidable), refresh in the world, recursively |
| `0x008E2620` | documented | `CharacterControl`: collision filter info |
| `0x008E26E0` | documented | `CharacterControl`: set the layer group (`+0x100`, high word of the filter), recursively (~32 callers) |
| `0x008E2760` | documented | `CharacterControl`: `+0x10` = 2 when `+0x16C` bit 3 |
| `0x008E28A0` | replaced | default `hkpCharacterProxyCinfo` value at `+0x5C` (keep distance 0.05) |
| `0x008E29C0` | translated (`char_control_queries.rs`) | set a stored vector `+0x70` on the proxy's data |
| `0x008E29F0` | documented | `CharacterControl`: `+0x16C` bit 0 |
| `0x008E2FE0` | replaced | `hkpCharacterRigidBodyCinfo` defaults: mass 100, max force 1000, max slope 60°, friction 0, up (0, 1, 0), max linear velocity 20, allowed penetration −0.1 / 10, 0.5, 0.1, quality 0xA0FF0000 |
| `0x008E3C10` | documented | `CharacterControl` clear (~317 callers): flag bit 0, release the ray, filter to layer 0x1F, zero velocity, `+0x10C` / `+0x120` / `+0x124` = 0, recursively |
| `0x008E3CF0` | documented | `CharacterControl`: proxy position from an object position: capsule kind 0 adds the radius + keep distance along the object's rotation (Euler order 5), kinds 1 / 4 add half the height |
| `0x008E4020` | documented | `CharacterControl`: object position from the proxy position (inverse of `0x008E3CF0`) |
| `0x008E43F0` | documented | `CharacterControl` warp with a transform: children first; the proxy at the converted position with the rotation; `+0x90` / `+0xA0` |
| `0x008E4580` | documented | `CharacterControl` warp (~39 callers): optional velocity reset, children, proxy at the converted position; `+0x90` / `+0xA0` / `+0x1B0` |
| `0x008E4780` | documented | `CharacterControl::setRadius`: kind 0 sphere (lifts the proxy by the change), kind 1 capsule radius, kind 4 capsule (radius < half the height, segment ±(h/2 − r)); warnings for bad radii |
| `0x008E49E0` | documented | `CharacterControl::setHeight`: capsule kinds 1 / 4 (kind 4 keeps the height above twice the radius + 0.01), the proxy lifted by half the change along the object's frame; warning for other shapes |
| `0x008E4F60` | documented | the player proxy's collision word `+0x10` |
| `0x008E5270` | documented | `CharacterControl`: OR bits into the collision attribute word 2 (dirty bit 1), refresh, recursively |
| `0x008E5370` | documented | `CharacterControl`: clear bits of attribute word 2 |
| `0x008E5610` | documented | `CharacterControl`: OR bits into attribute word 0xC (dirty bit 0x400) |
| `0x008E5720` | documented | `CharacterControl`: clear bits of attribute word 0xC |
| `0x008E59C0` | documented | `CharacterControl`: OR bits into attribute word 3 (dirty bit 2) (~40 callers) |
| `0x008E5AC0` | documented | `CharacterControl`: clear bits of attribute word 3 (~59 callers) |
| `0x008E5C50` | documented | `CharacterControl`: set the collision layer (`+0x110`, low 5 bits of the filter) (~250 callers) |
| `0x008E5E20` | documented | `CharacterControl`: build the proxy shape: sphere (radius, optional keep distance), capsule y-axis (height, radius 0.05 margin), kind 4 capsule (height − 2r), else the current shape |
| `0x008E6C60` | documented | `CharacterControl`: collision on / off by layer: off → keep `+0x11C` and use layer 0x1F; on → back to the kept layer (~46 callers) |
| `0x008E6D00` | documented | `CharacterControl` activate (~280 callers): warp the proxy to the owner (rotation Z·Y·X × parent frame), `+0x1A0` / `+0x1B0` = position, the filter (layer group + layer), zero velocity, scale 1, `+0x10C` = 1, limits 1000 / 1000, recursively |
| `0x008E6FE0` | documented | `CharacterControl`: attribute bit 0x40 of word 2 and bits of word 4 on the proxy and its phantom, recursively |
| `0x008E7400` | documented | `CharacterControl`: attribute word 5 = value (dirty bit 8), recursively |
| `0x008E8420` | documented | "CharControl::createCharacterProxy" (phantom form): a shape phantom with the object's collision filter, every collision attribute word reset (words 2..0x21 to 0, 0x10 / 0x11 to −1), word 7 = 1, word 9 = the filter, word 10 = the proxy; the proxy cinfo over the defaults (`0x008E1740`) with up = −gravity (normalized; (0, 1, 0) without gravity), max slope 60° (1.0472), keep distance 0.02, 8 user planes; the owner id on the phantom (`0x008F7F00`); `CharacterProxy` + `CharacterProxyListener` |
| `0x008E90C0` | documented | create the rigid-body character form: `hkpCharacterRigidBodyCinfo` defaults (`0x008E2FE0`) with up = −gravity, max slope 70° (1.2217), 0.02, the shape's `+0x10` = 0.2; `CharacterRigidBody` + listener; filter word / owner set |
| `0x008EA0B0` | documented | `ContactPointCollector`: stop collecting at 32 points |
| `0x008EA110` | replaced | `ContactPointCollector` destructor (Havok collector) |
| `0x008EAC10` | translated (`char_control_queries.rs`) | "CharacterControl::checkClosestPoints" / "checkSafeSpace": a temporary phantom of the proxy shape at a position (optionally lowered by the keep distance); every closest point pushes the position out along its normal by its distance; the pushed position out; 1 when any contact |
| `0x008EAF70` | translated (`char_control_queries.rs`) | "CharacterControl::checkLinearCast": cast the proxy shape from its position to a target (`0x009062F0`); the first hit's fraction gives the reachable object position (`0x008E4020`); 0 and the full target when clear (~26 callers) |
| `0x008EB9C0` | translated (`char_control_queries.rs`) | `CharacterControl`: create its point collectors (two `CharacterControlPointCollector`, one `ContactPointCollector`) |
| `0x008EBAF0` | replaced | `CharacterControlPointCollector` destructor |
| `0x008EBCD0` | translated (`char_control_queries.rs`) | `CharacterControl` create: layer `+0x110` / group `+0x100`, phantom proxy (`0x008E8420`) or rigid-body form (`0x008E90C0`, flag 4 of `+0x16C`); owner `+0xF0`; gravity `+0xF4` = world gravity y × 5; velocity pointer `+0xD0` → `+0xC0`; up (0, 1, 0) `+0x140`; position `+0xA0` and proxy position `+0x90`; collectors; optional registration in the controller list `DAT_01B35D9C` (flag 2) |
| `0x008EC660` | translated (`char_control_queries.rs`) | create an object's `CharacterControl` at its position with its room (`0x008EBEC0`; ~60 callers) |
| `0x008ED304` | translated (`rigid_body_collision.rs`) | any collidable in a list (vfunc +0xC / +0x14) that is a phantom (`0x00916340`) → out flag |
| `0x008ED474` | translated (`rigid_body_collision.rs`) | bodies of a collection whose name matches: enable / disable each (`0x00916370` / `0x0091A8B0`), optionally the first only; returns the count |
| `0x008ED654` | translated (`rigid_body_collision.rs`) | bodies whose name matches: all active (`0x009163A0`), or the first |
| `0x008F01E0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: set every body to collision layer 0x1F (`0x00915C00`) |
| `0x008F03A0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: set / clear attribute word 10 bits on every body (~25 callers) |
| `0x008F0450` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: set / clear attribute word 10 bits on the bodies with a name |
| `0x008F0EA0` | replaced | world step helper (`0x00904650` on the physics world `DAT_01885D20`) |
| `0x008F0F00` | replaced | world: optional `0x00904680`, then `0x00904370` |
| `0x008F0FA0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: the `_param.bxm` filter bits onto each body (`0x0091D410`) |
| `0x008F1040` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: `0x00917F30` on each body |
| `0x008F12D0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: `0x0091D480` on each body |
| `0x008F1600` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: OR collision attribute bits on each body (`0x00917BD0`; ~75 callers) |
| `0x008F18C0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: clear collision attribute bits on each body (`0x00917CF0`; ~38 callers) |
| `0x008F1F80` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: remove its physics system from the world (`HkRemovePhysicsSystem` command), `+0x14` = 0 (~67 callers) |
| `0x008F2390` | translated (`rigid_body_collision.rs`) | set a body's motion: 0 dynamic (motion type 1; its bone flag 4), 1 keyframed (4; bone flag cleared), 2 type 3, else 5 (fixed); the bone from the body's word `+0x40` (−1 = the object) |
| `0x008F2440` | translated (`rigid_body_collision.rs`) | motion type on the bodies with an id (optionally the first only) |
| `0x008F2520` | translated (`rigid_body_collision.rs`) | motion type on the bodies with a name (not `DAT_016416FA`) |
| `0x008F2630` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: flag every body's bone 0x100 and remove the constraints of one body |
| `0x008F2A60` | translated (`rigid_body_collision.rs`) | make a body dynamic (bone flag 4) |
| `0x008F2B00` | translated (`rigid_body_collision.rs`) | bodies with an id → dynamic |
| `0x008F2B20` | translated (`rigid_body_collision.rs`) | bodies with a name → dynamic |
| `0x008F2CD0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: every body quality type 4 (attribute word 0xE = 4); with the flag: friction 1, restitution 1, max linear 200, max angular 160 (~76 callers) |
| `0x008F2EA0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: every body quality type 5 |
| `0x008F3030` | translated (`rigid_body_collision.rs`) | make a body keyframed (bone flag 4 cleared) |
| `0x008F30E0` | translated (`rigid_body_collision.rs`) | bodies with an id → keyframed |
| `0x008F32A0` | translated (`collision_layers::stage_body_layer`; the player proxy's sweeps and contacts skip bodies whose layer the group filter keeps apart from layer 6, so `FlagValue` 0x20000/0x40000/0x400000/0x800/0x2000000 (0x1B), 0x4000 (0x16) and 0x200 (2) bodies don't block Raiden; rays still see them) | body collision layer by its material: 1, or 0xB for some shapes; the material's layer (`0x008FD4D0`); `buran_wall` bodies → layer 0x1F and attribute bit 31; the layer group from the object |
| `0x008F33D0` | translated (`rigid_body_collision.rs`) | "applyTransformFromObject": a body's transform from its bone (or the object; Euler order 5) (`0x00918520`) |
| `0x008F3840` | translated (`rigid_body_collision.rs`) | "setAllTransform" for bodies driving bones: the bone's matrix from the body (`+0x120` rotation), bone flags 4 / 2; the object's root scaled by `+0x70` |
| `0x008F3970` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: motion type on every body |
| `0x008F3C70` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: all bodies dynamic |
| `0x008F3C80` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: all bodies keyframed |
| `0x008F3CB0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: all bodies placed from their bones (~90 callers) |
| `0x008F40F0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision`: sync bodies and bones both ways by each body's flag `+0xE8` (~31 callers) |
| `0x008F4670` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision` constructor (~81 callers) |
| `0x008F46D0` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision` destructor body |
| `0x008F4760` | documented | `RigidBodyCollision` add an object's body (caller `0x008F6410`): attribute words (4 = 1, 0xE = quality `+0xE8`, three shape values `+0x8C..+0x94`, bit 0x200000 of 0xC), its material / layer (`0x008F92A0`, `0x008F8C50`, `0x008F32A0`), scaled by the object's scale `+0x70` (`0x00927840`), its bone id (vfunc +0x20) in word 0x10, word 0x20 a material id; placed at the bone (rotation as a quaternion, the offset scaled about the object's position); added with 1.5 (`0x01271CB0`) |
| `0x008F4FE0` | documented | `RigidBodyCollision` add a body without a bone (word 0x10 = −1): same attributes, placed at the object's position / rotation (Z·Y·X) |
| `0x008F5990` | documented | `RigidBodyCollision` keyframed step (~14 callers): for each body the target transform from its bone (or the object; bones 0xFFF skipped) over the frame time (dt × 1/60, `0x008FA810`), then applies the computed linear / angular velocities (vfuncs +0x40 / +0x44) |
| `0x008F5CD0` | documented | place one body at its bone (or the object), as a quaternion (`0x00918520`) |
| `0x008F6410` | documented | `RigidBodyCollision` create from an `_col.hkx` resource (~81 callers): load the physics data (vfunc +0x18), the owner `+0x34`; each body: its attribute block (`0x008F8AC0`, every word reset), a body record; bone-driven (`+0x30` = 0, `0x008F4760`) or object-bound (1 / −1 for bone 0xFFF, `0x008F4FE0`, warning for unknown ids); place from the bones; vfunc +0x88 unless the object id is in `0x009F9320`; world refresh |
| `0x008F71E0` | translated (`rigid_body_collision.rs`) | "mappingHk2Parts": bones follow their bodies (the object root from bodies with id −1; bones 0xFFF skipped; warning when a bone is missing); bodies flagged in word 2 bit 0 are placed from the bone instead |
| `0x008F7700` | translated (`rigid_body_collision.rs`) | `RigidBodyCollision` bodies → bones by mode `+0x30`: 0 all (`0x008F71E0`), 1 the first body only ("mappingHk2PartsNullOnly") (~15 callers) |
| `0x008F7780` | documented | the owner process of a collidable (`0x008F7F80`) (~140 callers) |
| `0x008F7F00` | documented | set a collidable's owner handle (attribute block `+0xAC`) |
| `0x008F7F80` | documented | a collidable's owner handle, resolved |
| `0x008F80D0` | documented | 8-direction support points: keep the farthest point of a set along 8 diagonal axes (±1, ±1, ±1) |
| `0x008F8280` | documented | support points of a convex vertex list in a frame |
| `0x008F8320` | documented | centroid of a convex vertex list in a frame |
| `0x008F84A0` | documented | contact listener: add an object to the touching list `+4` once (vfunc +8) |
| `0x008F8AC0` | documented | create a collidable's attribute block (0xB0 bytes + owner handle) and register it with the entity / phantom listener; warnings on failure |
| `0x008F8C00` | documented | set attribute word 0xC (flag 0x400) of a collidable |
| `0x008F8C50` | documented | attribute word 0xC of a collidable |
| `0x008F8CF0` | documented | attribute word 0xC & mask (~14 callers) |
| `0x008F8D20` | documented | support points of a mesh's vertex sets (stride 0xC or 0x10) |
| `0x008F8E50` | documented | centroid of a mesh's vertex sets |
| `0x008F9010` | documented | contact listener: remove an object from the touching list |
| `0x008F92A0` | documented | body attributes from the hkx `hkAttr` block: `MainAttrValue` → word 0xB, `FlagValue` → word 0xC, `VersusFilter` → word 4 (with word 2 bit 0x40), `EmMovePass` = 0 → word 0xC bit 0x80 |
| `0x008F95B0` | documented | set attribute word 0xC |
| `0x008F9610` | documented | set / clear bits of attribute word 0xC (~13 callers) |
| `0x009FDB60` | documented | create the collision bodies of a mesh group from the model's hit shapes (box / capsule records at `+0xB0`, kinds 0 always, 2 without cut data, 3 with), layer 0xB, on its bone |
| `0x009FDD80` | documented | create the model's collision bodies for all mesh groups |

### Game system (game work, phase / room flow, managers, process table)

| Address | Status | What it does |
|---|---|---|
| `0x0085BF90` | translated (`engine_misc_e3.rs`) | the process behind a handle (`0x00A81330` → `0x00A7C8A0`), else 0 |
| `0x0085C1B0` | translated (`engine_misc_e3.rs`) | resolve a handle (result unused) |
| `0x00860A80` | translated (`engine_misc_e3.rs`) | RTTI cast to class `0x01BE9C3C` |
| `0x00860B50` | translated (`engine_misc_e3.rs`) | RTTI cast to class `0x01B35260` |
| `0x00860B80` | translated (`engine_misc_e3.rs`) | RTTI cast to `BehaviorDatsu` (`0x01BE9CA8`) |
| `0x008A0770` | translated (`engine_misc_e3.rs`) | the process of a handle when its `+0x34` is set |
| `0x00983FD0` | translated (`engine_misc_e3.rs`) | unregister a callback node by owner (list `+0x11C`, lock `+0x118`) |
| `0x009841C0` | translated (`engine_misc_e3.rs`) | unregister a callback node by owner (list `+0x19C`, lock `+0x198`) |
| `0x00987DD0` | translated (`engine_misc_e3.rs`) | post a message to an object's queue (free node, warning when the pool is empty) |
| `0x009880B0` | translated (`game_sys2.rs`) | stage navigation object: the model's `nr_navi_obj` mesh (hidden, flag 0x10, its batches flagged 0x80000) queued as a navigation mesh source (max 128; warning when full) (caller `BehaviorBgBase` init `0x00AA94C0`) |
| `0x009C3BA0` | translated (`game_sys2.rs`) | empty |
| `0x009C3E30` | translated (`save_work.rs`) | save work: clear a section (0 story / stats, 1 / 2 the two extra blocks), common fields reset |
| `0x009C4020` | translated (`save_work.rs`) | save work: clear the counters `+0x9CC..+0xA68` |
| `0x009C4120` | translated (`save_work.rs`) | save work: clear the possession block by part (0 all, 1 / 2 the sub-ranges from `0x0094A8E0`) with slot ids −1 |
| `0x009C42F0` | translated (`game_sys2.rs`) | default PC key config: W S A D, Tab, Space, mouse 1 / 2, 0x9F / 0x9B, F R E C Q, 1 2 3, 0x91, mouse 4, X Z, mouse 1 |
| `0x009C44E0` | translated (`save_work.rs`) | copy a save block out by kind (0 profile / name, 1 0x30 bytes, 2 0x1800, 3 0x3D0) |
| `0x009C4980` | translated (`save_work.rs`) | copy a save work by section mask (1 all but options, 4 stats with the play-time sum capped at 9 999 999, 5 story + stats, 6 options, 7 story) |
| `0x009C4B00` | translated (`game_sys2.rs`) | set the current mission result kind `DAT_01B762B8` |
| `0x009C4B40` | translated (`game_sys2.rs`) | difficulty of a phase: 0xE02 → 3, 0xE03 → 4, 0xE40 → 1; the 0xC71..0xC75 / 0xD71..0xD75 VR phases follow difficulty 3 / 4; 0xC75 → 0; DLC / VR checks (`0x00A4A3D0` / `0x00A4A320` / `0x00A4A350`) → 1 / 2; else the chosen difficulty `DAT_01B76230` |
| `0x009C4BF0` | translated (`game_sys2.rs`) | difficulty of the current phase (~60 callers) |
| `0x009C5300` | documented | scale a colour by the brightness option (`DAT_01B6EFC0` × 0.2) |
| `0x009C5530` | translated (`game_sys2.rs`) | story chapter of a save: phase 0xCxx → 8, 0xDxx → 9, else the high nibble of the checkpoint phase (`+0x7490`) 0..7, 0xA00 → 0 |
| `0x009C5600` | translated (`game_sys2.rs`) | Easy assist flag `DAT_01B76234` when the current phase uses the chosen difficulty |
| `0x009C56D0` | translated (`save_work.rs`) | save summary: chapter, play time in seconds, counts of collected items (> 2) in two groups, `+0x7250` |
| `0x009C66E0` | translated (`save_work.rs`) | options defaults: volumes 10 / 10 / 10, 5 / 5, display mode, the key config |
| `0x009C6770` | translated (`save_work.rs`) | apply options: the player's camera settings, flags 0x800000 / 0x400000 of `DAT_01BEA094`, BGM / SE / voice volumes (×0.1) |
| `0x009C7170` | translated (`save_work.rs`) | save system state reset |
| `0x009C7B50` | partial (`save_work.rs`) | save system init: "Variable" heap, handle tables, state |
| `0x009C7C00` | translated (`save_work.rs`) | save system shutdown |
| `0x009C7C20` | translated (`save_work.rs`) | apply the costume / blade / wig from the save (DLC phases use their own), the player's vfunc +0x84, item / wig refresh |
| `0x009C8280` | translated (`save_work.rs`) | new save: clear every section, possession slots −1, profile flag from `DAT_01BEA098` bit 29, options defaults, copies into the live save `DAT_01B6EFE0`; apply costume and options |
| `0x009C8520` | translated (`save_work.rs`) | save load / commit by kind: 0 / 1 / 4 player refresh, 2 new save, 3 keep the checkpoint snapshot (`+0x7490` 0x19C0, `+0x4880` 0x2160, count capped); copy sections into the live save |
| `0x009C8B00` | partial | save write: start the "DataSave" thread with the save image (0x8EE0 bytes) and its summary |
| `0x009C8BA0` | translated (`save_work.rs`) | save write of the current slot: snapshot `DAT_01B660C0`, summary (`0x009C56D0`), thread start |
| `0x009C8C00` | translated (`save_work.rs`) | save request (~10 callers incl. game over `0x00C29A50`, checkpoints `0x00D4F310`): commit by kind (`0x009C8520`); DLC / VR phases skip the write (except phase 0xD20 kind 0); kinds other than 4 / 6 clear the dirty flag; writes queue while one runs, else start with a 120-frame indicator |
| `0x00DD8DA0` | documented | fiber scheduler pass (the object update loop's fibers, `0x00DD8DA0` from the main loop): each fiber started on first use, resumed for its count, finished ones moved to the free list |

### Game flags and requests

| Address | Status | What it does |
|---|---|---|
| `0x0099A2E0` | translated (`game_sys2.rs`) | `DAT_01B3922C` set (a game mode flag read by the player / pause code) |
| `0x009CD310` | translated (`game_sys2.rs`) | bit of the flag set `DAT_01BEA080` |
| `0x009CEF70` | translated (`game_sys2.rs`) | bit of the flag set `DAT_01BEA09C` |

### Items and possessions

| Address | Status | What it does |
|---|---|---|
| `0x008A23D0` | documented | sub-weapon item id by kind: 1 `0x4B20F7AE`, 2 `0x20CEB102`, 3 `0x126FFCBB`, 4 `0x70DCE4D0`, 7 `0x2250063D`, 10 `0x154B4AAB`, else `0x65544DEF` |
| `0x008A6450` | documented | sub-weapon available: its possession exists and is usable (vfunc +0x44 = 0) or has a count (vfunc +0x3C) |

### Loaders and resources (DAT / BXM readers, file lookup)

| Address | Status | What it does |
|---|---|---|
| `0x008D93A0` | translated (`res_lookup.rs`) | interned string pool: find by hash key or add (a copy of the text, refcount `+0x18`), under a critical section (~17 callers) |
| `0x00982310` | replaced | mount the sound stream CPKs (`sound/stream..`, "Sound Mount File[%s]", "%s.cpk") |
| `0x00982480` | replaced | mount the data CPKs: patches (kinds 5..8 as `.edat`), else ROM / HDD ("Cpk Mount File[..]") |
| `0x009825F0` | replaced | file system start-up: 10 / 0x80 / 0x2800 / 0x80 limits, mount CPKs ("Unused Cpk Mode!!" without) |
| `0x00982690` | replaced | file system shutdown (thunk) |
| `0x009826A0` | replaced | file system per-frame step (thunk) |
| `0x009FE180` | translated (`obj_res.rs`) | object file path: `<prefix>\<prefix><id %04x><lang><ext>` (`pl\pl0010.dat`), the `_us` language suffix for listed ids (and 0x1E012 / 0x1FFF2 / 0x1E013 / 0x1FFF3) unless `DAT_01BEA064` bit 15, DLC prefixes |
| `0x009FE410` | translated (`obj_res.rs`) | the language-variant file record of an object (table `DAT_0189EAB8`, 0x40 entries) |
| `0x009FE620` | translated (`obj_res.rs`) | the second linked file record of an object |
| `0x009FE6B0` | translated (`obj_res.rs`) | object resource present (always-loaded ids `DAT_0189E7B8`, or the resource manager `0x00E9E8F0`) |
| `0x009FE710` | translated (`obj_res.rs`) | use an object: second reference (`0x00E9E9D0`) on its files, its dependencies (by the aliased id), its language variant and second object |
| `0x009FE7D0` | translated (`obj_res.rs`) | drop the uses taken by `0x009FE710` (`0x00E9EA80`) |
| `0x00A00A60` | translated (`obj_res.rs`) | request an object's resources (main, linked list from the creation table, language, second) (~35 callers) |
| `0x00A00BD0` | translated (`obj_res.rs`) | wait / finish an object's resource load |
| `0x00A00CA0` | translated (`obj_res.rs`) | object resources loaded |
| `0x00A00F80` | translated (`obj_res.rs`) | object resources ready (second test) |
| `0x00A01170` | translated (`obj_res.rs`) | load an object's resources synchronously (warning when it fails) (~13 callers) |
| `0x00DE3550` | translated (`mgrr-formats dat_query.rs`) | pair: second word |
| `0x00DE3570` | translated (`mgrr-formats dat_query.rs`) | DAT archive table: set slot n |
| `0x00DE3580` | translated (`mgrr-formats dat_query.rs`) | DAT archive table: slot n |
| `0x00DE3590` | translated (`mgrr-formats dat_query.rs`) | DAT: file count of the first archive |
| `0x00DE3670` | translated (`mgrr-formats dat_query.rs`) | DAT: member size by index (archive in the top 4 bits, `+0x14` sizes) |
| `0x00DE36A0` | translated (`mgrr-formats dat_query.rs`) | DAT: index of the n-th member with an extension (`+0xC` 4-byte extensions) in archive k |
| `0x00DE3730` | translated (`mgrr-formats dat_query.rs`) | DAT: index of a member by name (case-insensitive, `+0x10` name table) in archive k |
| `0x00DE37A0` | translated (`mgrr-formats dat_query.rs`) | DAT: index of a member by hash (`+0x18` hash table: shift, bucket table, sorted hashes, indices) in archive k |
| `0x00DE3850` | translated (`mgrr-formats dat_query.rs`) | DAT: index of the n-th member whose name matches a pattern (`0x00FDBBD0`) in archive k |
| `0x00DE38D0` | translated (`mgrr-formats dat_query.rs`) | DAT: member name by index |
| `0x00DE3C20` | translated (`mgrr-formats dat_query.rs`) | DAT: extension of member n |
| `0x00DE3CF0` | translated (`mgrr-formats dat_query.rs`) | DAT: member data by index (`+8` offsets) (~40 callers) |
| `0x00DE3D30` | translated (`mgrr-formats dat_query.rs`) | DAT: data of the n-th member with an extension in archive k |
| `0x00DE3D80` | translated (`mgrr-formats dat_query.rs`) | DAT: data of a member by name in archive k (empty name → the archive) |
| `0x00DE3DD0` | translated (`mgrr-formats dat_query.rs`) | DAT: data of the n-th pattern match in archive k |
| `0x00DE3E90` | translated (`mgrr-formats dat_query.rs`) | DAT: data of a member by hash in archive k (~23 callers) |
| `0x00DE3EE0` | translated (`mgrr-formats dat_query.rs`) | DAT: member size by index |
| `0x00DE3F20` | translated (`mgrr-formats dat_query.rs`) | DAT: n-th member with an extension over the two archives (dat, dtt) |
| `0x00DE3FD0` | translated (`mgrr-formats dat_query.rs`) | DAT: member by name over both archives |
| `0x00DE4130` | translated (`mgrr-formats dat_query.rs`) | DAT: n-th pattern match over both archives |
| `0x00DE4420` | translated (`obj_read/registry.rs`) | file registry: add an entry (two words and a 32-char name) |
| `0x00DE44B0` | translated (`mgrr-formats dat_query.rs`) | DAT: data of the n-th member with an extension (~22 callers) |
| `0x00DE4500` | translated (`mgrr-formats dat_query.rs`) | DAT: data of a member by name (~90 callers) |
| `0x00DE4550` | translated (`mgrr-formats dat_query.rs`) | DAT: data of the n-th member matching a pattern (e.g. `_col.hkx`) (~160 callers) |
| `0x00DE46D0` | translated (`mgrr-formats dat_query.rs`) | DAT: size of the n-th pattern match |
| `0x00DE47A0` | translated (`obj_read/registry.rs`) | file registry entry: match a path prefix (either slash), then the member under it |
| `0x00DE4820` | translated (`obj_read/registry.rs`) | file registry clear |
| `0x00DE4850` | translated (`obj_read/registry.rs`) | file registry: find a loaded file by path (`dir/member`) |
| `0x00DE48A0` | translated (`obj_read/registry.rs`) | file registry: remove an entry |
| `0x00DE4C10` | translated (`obj_read/registry.rs`) | file registry: free every entry |
| `0x00DE7C30` | replaced | file log ring (256 × 0x38): the last path parts of a loaded file |
| `0x00DE7E50` | replaced | `Hw` directory iterator: FindFirstFile with "\*" for directories |
| `0x00DE8100` | replaced | `Hw::cDvdFst` free its tables |
| `0x00DE8210` | replaced | `Hw::cDvdFst` debug print of its counts |
| `0x00DE8260` | replaced | path ends with one of the excluded names |
| `0x00DE8360` | replaced | `cDvdFst` add a directory name to the string pool |
| `0x00DE84A0` | replaced | `cDvdFst` add a file name to the string pool |
| `0x00DE8560` | replaced | async read request table (n × 0x10) |
| `0x00DE8610` | replaced | read request kinds 1 / 2 / 4 not done |
| `0x00DE8800` | replaced | file system option `DAT_018CDE0C` |
| `0x00DE8810` | replaced | file system option `DAT_018CDE10` |
| `0x00DE8820` | replaced | file system option `DAT_018CDE14` |
| `0x00DE8850` | replaced | file system option `DAT_018CDE18` |
| `0x00DE88B0` | replaced | the base path buffer `DAT_01DD4158` |
| `0x00DE88C0` | replaced | empty |
| `0x00DE8C00` | replaced | close every open file handle slot |
| `0x00DE8E40` | replaced | file system init: queues, log |
| `0x00DE8E90` | replaced | read queue: append a request (highest priority kept) |
| `0x00DE8EE0` | replaced | read queue: remove a request (priority recomputed) |
| `0x00DE8F70` | replaced | read queue: may this request run now (exclusive mode, priority) |
| `0x00DE9120` | replaced | `cDvdFst` free all tables |
| `0x00DE9330` | replaced | `cDvdFst` allocate the directory / file / string tables |
| `0x00DE93D0` | replaced | `cDvdFst` next directory node |
| `0x00DE9400` | replaced | `cDvdFst` next file node |
| `0x00DE9430` | replaced | `cDvdFst` scan a directory tree (skips ".", "..", ".svn" and excluded folders), file sizes |
| `0x00DE9780` | replaced | `cDvdFst` find a file by a backslash path |
| `0x00DE9810` | replaced | `cDvdFst` total size of a tree |
| `0x00DE98B0` | replaced | read request close |
| `0x00DE9900` | replaced | read request start (save data from "D:/project/PRJ_020/SaveData/" for `PRJ_020_SaveData.bxm`, else the base path), state 2 or 6 |
| `0x00DE9A50` | replaced | read request poll (state 3 done, 6 error) |
| `0x00DE9B30` | replaced | read request: poll the close (state 5 done, 6 error) |
| `0x00DE9BE0` | replaced | read request: file size lookup through the CRI file system |
| `0x00DE9C80` | replaced | "DvdReadFactory" heap for 0xCC-byte read requests |
| `0x00DE9CE0` | replaced | read request cancel (state 5, or 4 after stopping a running read) |
| `0x00DE9D60` | replaced | read request reset |
| `0x00DE9E30` | replaced | close every open file handle slot (thunk) |
| `0x00DE9E40` | replaced | read request heap has room |
| `0x00DE9E70` | replaced | CRI file system init (callbacks, buffers, the load mode `DAT_018CDE24`) |
| `0x00DEA380` | replaced | find a file in the patch / base / extra trees, then the plain paths |
| `0x00DEA590` | replaced | start the queued read requests sorted by their file offset |
| `0x00DEA7B0` | replaced | read request close (thunk form) |
| `0x00DEA800` | replaced | read request state machine: 1 queue or start, 2 poll, 4 poll close |
| `0x00DEA8B0` | replaced | wait for a read request (busy step until done) |
| `0x00DEAAA0` | replaced | file size: from the tree (mode 1) or the CRI file system (mode 2) |
| `0x00DEAB30` | replaced | `Hw::cDvdFst` init: scan the root (and patch root) tree, timing and size print |
| `0x00DEAD20` | replaced | file system init: base directory (SetCurrentDirectory), options, the trees, CRI heap, read factory, queues |
| `0x00DEAED0` | replaced | file lookup: found in a tree → the file system handle |
| `0x00DEAF60` | replaced | file exists (trees or open handle slots) (~7 callers) |
| `0x00DEAFB0` | replaced | open a file handle slot (CRI open, "%s%s" path) |
| `0x00DEB0C0` | replaced | open a handle slot (second form) |
| `0x00DEB160` | replaced | read request create for a path (queued with its priority) |
| `0x00DEB2F0` | replaced | read request create when the request heap has room |
| `0x00DEB530` | replaced | open a file into a handle slot (warning on failure) |
| `0x00DEB690` | replaced | read into a new buffer: request create, buffer allocate |
| `0x00DEB7B0` | replaced | read request step and finish (free on error) |
| `0x00DEB8B0` | replaced | file system shutdown: requests, slots, trees |
| `0x00DEB980` | replaced | file exists for a formatted path |
| `0x00DEB9D0` | replaced | open a file by path into a free handle slot |
| `0x00DEBA40` | replaced | open a handle slot for a path (second form) |
| `0x00DEBB00` | replaced | read requests: batch the starts, step all, finish the done ones |
| `0x00DEBC30` | replaced | cancel every read request of an owner |
| `0x00DEBC80` | replaced | find a read request by owner |
| `0x00DEBCD0` | replaced | file system per-frame step (requests, CRI server) |
| `0x00DEBD10` | replaced | load a file into a heap buffer (path formatted, size, request) |
| `0x00DEBE10` | replaced | load a file into a given buffer |
| `0x00DEBF10` | replaced | cancel every read request of an owner (second form) |
| `0x00DEBF70` | replaced | find a read request by owner (second form) |
| `0x00DEC000` | replaced | load a file into a buffer, synchronously (request, wait, close) |
| `0x00DEC390` | replaced | file exists for a path (~30 callers) |
| `0x00DEC420` | replaced | load a file into a given buffer (thunk) |
| `0x00DEC4D0` | replaced | load a file synchronously (thunk; ~9 callers) |
| `0x00DEC850` | replaced | read request destroy (free, unlink) |
| `0x00DEC940` | replaced | read requests: destroy all |

### Math and containers

| Address | Status | What it does |
|---|---|---|
| `0x0085DEF0` | documented | reset a 4×4 matrix at `+0x90` to identity and `+0xD0` = 0 |
| `0x008609B0` | documented | pointer array allocate (n × 4, align 0x20; warning on failure) |
| `0x00860C00` | documented | copy a vector when the destination exists |
| `0x00878130` | documented | pool: take the next entry (or the first when full) |
| `0x008781B0` | documented | pool: reset the free list |
| `0x008D7B20` | documented | red-black tree rotate left |
| `0x008D7B70` | documented | red-black tree rotate right |
| `0x008D7BC0` | documented | red-black tree successor |
| `0x008D87E0` | documented | red-black tree insert fix-up |
| `0x008D90B0` | documented | red-black tree insert by key `+0x10` |
| `0x008D9490` | documented | red-black tree erase |
| `0x00984F50` | documented | lock-free stack push |
| `0x00985150` | documented | lock-free stack push (second copy) |
| `0x009853F0` | documented | lock-free stack pop (64-bit tagged head) |
| `0x009855F0` | documented | lock-free stack pop (second copy) |
| `0x009D2B00` | documented | `Spline<float>` destructor |
| `0x009D2F00` | translated | `StaticSpline<float,18>` build (vtable `0x016D4584` slot 1; 3..=18 knots, else a log and no build): natural cubic over the knot index, c = 3(y[i−1] − 2y[i] + y[i+1]) solved with the (1, 4, 1) factors `DAT_01DD8F60` (`0x00E13A40`: t[0] = 0, t[i] = 1 / (4 − t[i−1])), d = Δc / 3, b = Δy − c − d (`mgrr_stage::tone::Spline`) |
| `0x009D3240` | translated | `StaticSpline<float,18>` evaluate (slot 2): segment clamp(floor(t), 0, n − 1), ((d u + c) u + b) u + y (`Spline::eval`) |
| `0x009DF6D0` | documented | atomic increment of a 64-bit counter (low word) |
| `0x009DF740` | documented | atomic decrement while positive |
| `0x009E7B70` | documented | pointer array push (or the first entry when full) |
| `0x00DDB590` | documented | quaternion from Euler angles (X·Y·Z composition) |
| `0x00DDB6B0` | documented | quaternion from Euler angles by rotation order 0..5 |
| `0x00DDBAA0` | documented | asin clamped (±π/2 outside [−1, 1]) (~280 callers) |
| `0x00DDBB50` | documented | acos clamped (π / 0 outside [−1, 1]) |
| `0x00DDBBD0` | documented | store a word |
| `0x00DDBDB0` | documented | wrap three angles to (−π, π] (`0x00DDBA30`) |
| `0x00DDC1D0` | documented | rotation matrix from Euler angles by order: 0 X·Y·Z, 1 X·Z·Y, 2 Y·X·Z, 3 Y·Z·X, 4 Z·X·Y, 5 (default) Z·Y·X (~154 callers) |
| `0x00DDC540` | documented | rotation matrix from Euler angles by order (second copy) |
| `0x00DDCCC0` | documented | perspective projection from fov, aspect, near / far (D3D form, z / w) |
| `0x00DDCFE0` | documented | rotation matrix about an axis (quaternion) |
| `0x00DDD140` | documented | scaling matrix from a vector (~75 callers) |
| `0x00DDD1E0` | documented | Euler angles from a quaternion by order 0..5 |
| `0x00DDD760` | documented | Euler angles from a quaternion, w = 1 |
| `0x00DDE210` | documented | angle step: the wrapped difference × rate, clamped to ±max, added and wrapped |
| `0x00DDE290` | documented | random generator seed word = 0 |
| `0x00DDE430` | documented | reflect a vector about a normal (v − 2(v·n)n) |
| `0x00DDE500` | documented | reflect (thunk) |
| `0x00DDE510` | documented | pitch / yaw from point a to point b (asin-free atan2 forms) |
| `0x00DDE5D0` | documented | pitch / yaw between two points (thunk; ~130 callers) |
| `0x00DDEEC0` | documented | add two angle triples, wrapped |
| `0x00DDEF20` | documented | subtract two angle triples, wrapped |
| `0x00DDEF80` | documented | subtract angle triples, wrapped (second form) |
| `0x00DDEFE0` | documented | interpolate two Euler triples by t (0 → a, 1 → b): through quaternions (slerp) by order; a when the dot passes `DAT_0163E0C0` |
| `0x00DDF0F0` | documented | project a world point to the screen: view × projection, viewport x / y, depth; behind the camera → the centre |
| `0x00DDF270` | documented | project to the screen (thunk) |
| `0x00DDF460` | documented | normalize a vector (zero kept) (~690 callers) |
| `0x00DDF530` | documented | rotation about an axis around a pivot point (translate, rotate, translate back) |
| `0x00DDF620` | documented | rotation about an axis around a pivot (thunk) |
| `0x00DDFFF0` | documented | direction angles (pitch, yaw, 0) of a vector |
| `0x00DE0190` | documented | direction angles (thunk; callers incl. RAY `0x00558760`) |
| `0x00DE05B0` | documented | right-handed look-at view matrix (eye, target, up) (~24 callers) |
| `0x00DE1080` | documented | shortest-arc quaternion between two directions (identity above `DAT_016C4FB8`, a perpendicular axis for opposite ones) |
| `0x00DE13B0` | documented | shortest-arc quaternion (thunk) |
| `0x00DE13C0` | documented | Euler triple from a quaternion closest to a reference triple (the two equivalent solutions compared) |
| `0x00DE19D0` | documented | distance from a point to a segment (and the nearest point) |
| `0x00DE1CE0` | documented | distance point–segment (thunk; ~17 callers) |
| `0x00DE2070` | documented | unproject a screen point at a depth to world space |
| `0x00DE2190` | documented | unproject (thunk) |
| `0x00DE28E0` | translated | rotation-and-translation matrix rebuilt from a matrix with scale (Z·Y·X angles extracted); engine_math::rebuild_matrix_euler |
| `0x00DE34C0` | documented | the equivalent Euler triple (x + π, π − y, z + π), wrapped |

### Lock-on entries and enemy caution helpers

| Address | Status | What it does |
|---|---|---|
| `0x008A07C0` | documented | lock-on entry lookup (`0x00C4E710`): kept when active, with a part (or not required) and a process; timer 480 |
| `0x008A4F80` | documented | copy a lock-on entry (0x68 bytes, handle by `0x00A7C960`) |
| `0x008A50C0` | documented | copy a lock-on entry (handle by `0x00A7C940`) |

### Movie playback (CRI Mana wrapper)

| Address | Status | What it does |
|---|---|---|
| `0x00DF9D60` | replaced | movie settings defaults |
| `0x00DF9FA0` | replaced | CRI Mana init (60 fps, 2400 work units, buffer sizes) |
| `0x00DFA080` | replaced | CRI Mana shutdown |
| `0x00DFA1D0` | replaced | movie: set the file / memory source |
| `0x00DFA2D0` | replaced | movie: allocate the work buffer |
| `0x00DFA380` | replaced | movie: playback speed 1.0 |
| `0x00DFA6F0` | replaced | movie: frame time |
| `0x00DFA720` | replaced | movie: frame time (second form) |
| `0x00DFAA80` | replaced | movie: destroy the CRI handle |
| `0x00DFAB30` | replaced | movie: fetch the next frame when due |
| `0x00DFAD00` | replaced | movie: sync to the sound time |
| `0x00DFAE20` | replaced | movie: mark finished |
| `0x00DFAE70` | replaced | movie: decode / upload a frame |
| `0x00DFAF80` | replaced | no movie playing |
| `0x00DFB0B0` | replaced | movie: release textures |
| `0x00DFB440` | replaced | movie: load the file into memory |
| `0x00DFB4C0` | replaced | movie: destroy |
| `0x00DFB580` | replaced | movie: audio state |
| `0x00DFB6E0` | replaced | movie: prepare |
| `0x00DFB780` | replaced | movie: header decode |
| `0x00DFB910` | replaced | movie: start |
| `0x00DFB9D0` | replaced | movie: stop |
| `0x00DFBE90` | replaced | movie record constructor |
| `0x00DFC100` | replaced | movie: delayed requests by time |
| `0x00DFC180` | replaced | movie: per-frame update |
| `0x00DFC250` | replaced | movie state machine |
| `0x00DFC380` | replaced | movie record pool allocate |
| `0x00DFC450` | replaced | movie record reset |
| `0x00DFC6A0` | replaced | movie: create textures |
| `0x00DFC790` | replaced | movie system init |
| `0x00DFC810` | replaced | movie system shutdown |
| `0x00DFCAD0` | replaced | movie system per-frame update |
| `0x00DFCB40` | replaced | movie list maintenance |
| `0x00DFCC70` | replaced | movie list maintenance (thunk) |
| `0x00DFCC80` | replaced | stop all movies |
| `0x00DFCD00` | replaced | stop all movies (second form) |
| `0x00DFCFC0` | replaced | movie texture release |

### Mesh cut work (`MeshCut` data records)

| Address | Status | What it does |
|---|---|---|
| `0x00980110` | documented | cut mesh work record reset (ids −1) |
| `0x009804B0` | documented | cut mesh work: free the vertex block and the 0xB0-byte part records |
| `0x009809A0` | documented | cut model work destroy: buffers `+0x10` / `+0x60..+0x68`, the index work, the two mesh works `+0x94` |
| `0x00980DA0` | documented | cut cluster work: free its arrays and the 0x110-byte cluster records |
| `0x00980EC0` | documented | cut face record reset: free five buffers and its cluster work, id −1 |
| `0x009817E0` | documented | cut face list free |
| `0x00981860` | documented | cut face list set-up from a mesh record (vertex data `0x00A06F70`, index / batch offsets) |
| `0x009818F0` | documented | cut face list reset |

### Object base (`cObj`, time groups, object ids, cloth)

| Address | Status | What it does |
|---|---|---|
| `0x009F79C0` | documented | cloth / spring work reset (gravity scale 1, angle limit 60°, damping 0.1, 1.5 unless kept) |
| `0x009F7A90` | translated (`cloth_capsules.rs`) | cloth work: release its debug lines |
| `0x009F7B80` | documented | cloth collision debug draw (capsule / sphere) |
| `0x009F82E0` | translated (`cloth_bxm::read_at`) | read a cloth collision record from BXM: two bone ids, `weight`, `radius`, `offset1`, `offset2` |
| `0x009F8460` | documented | `+0xBD8` bit 31 set |
| `0x009F8470` | documented | `+0xBD8` bit 31 clear |
| `0x009F88E0` | translated (`cobj_e3.rs`) | `cObj` destructor (its `cXmlBinary` member) (~230 callers) |
| `0x009F8930` | translated (`cobj_e3.rs`) | pair store (thunk) |
| `0x009F8940` | documented | `cObj` set-up from a creation record: ids, position, rotation, scale, parent matrix and its inverse, `+0x490` / `+0x49C` |
| `0x009F8A10` | documented | `cObj` class id from a source object and its model set-up (`0x00A12110`) |
| `0x009F8A30` | documented | empty virtual (+0x10 of ~300 classes) |
| `0x009F8A40` | documented | empty virtual (+0x14) |
| `0x009F8A50` | documented | `cObj` +0x18 pose: skip unless bones moved; `0x00A16680`; flag 0x10000 |
| `0x009F8A60` | translated (`cobj_e3.rs`) | `cObj` model draw set-up (`0x00A19180` with `+0x518`) |
| `0x009F8A80` | documented | `cObj` draw: the shadow pass when flag 0x1000000 without 0x40000 |
| `0x009F8AB0` | documented | `cObj` +0x3C: empty |
| `0x009F8AE0` | documented | time group push: keep the current group, switch to a new one (vfunc +0x3C) (~140 callers) |
| `0x009F8B10` | documented | time group pop (~100 callers) |
| `0x009F8B40` | documented | the object's time group id (`+0x4D8` when pushed, else the group's) (~570 callers) |
| `0x009F8B60` | documented | the object's time group record (~260 callers) |
| `0x009F8C40` | documented | time group callback `+0x4DC` vfunc +4 |
| `0x009F8C60` | translated (`cobj_e3.rs`) | yaw from the object to a point (object frame) (~25 callers) |
| `0x009F8CE0` | documented | first visible mesh of a mesh group (model `+0xB8` groups) |
| `0x009F8D30` | documented | any mesh group visible |
| `0x009F8EA0` | documented | object id → name (`pl0010`, `em0010`, prefixes from `DAT_01890198`; "eObjInvalid", "Null", "Unknow"; DLC prefixes) (~90 callers) |
| `0x009F92A0` | documented | object id → prefix |
| `0x009F92F0` | documented | object id → `%04x` |
| `0x009F9320` | documented | id class 0x90000 or 0xD0000 |
| `0x009F9350` | documented | id class 0x10000 (player) |
| `0x009F93B0` | documented | id class 0x20000 (enemy) |
| `0x009F9400` | documented | id class 0x30000 (weapon) |
| `0x009F9420` | documented | id class 0x50000 |
| `0x009F9460` | documented | id class 0xD0000 (background object) |
| `0x009F9480` | documented | id class 0xF0000 |
| `0x009F94A0` | documented | id class 0xE0000 |
| `0x009F94C0` | documented | id class 0x70000 |
| `0x009F9500` | documented | id has a high-byte prefix (DLC) |
| `0x009F95C0` | documented | id classes that use the full update (0x10000..0x40000, 0x60000, 0xF0000, some 0xA0000 / 0x71000 / 0x8000xx ids) |
| `0x009F9670` | documented | id not 0x50000 |
| `0x009F96E0` | documented | weapon / enemy ids of the sword-type weapon list (63 ids) |
| `0x009F9970` | documented | weapon / item ids of the second list (13 ids) |
| `0x009F9A00` | documented | object memory group by id (player kinds 1..3 / 8, enemies 8 / 10, weapons 7 / 8 / 10, items 7 / 9, 0xA0000 effects 9 / 11 / 12) |
| `0x009F9C10` | translated (`cobj_e3.rs`) | object factory init |
| `0x009F9C30` | translated (`cobj_e3.rs`) | object factory shutdown |
| `0x009F9D10` | documented | object id alias table (`DAT_0189E8A0` pairs) for enemy / 0xF0000 ids |
| `0x009F9D60` | documented | object heap by memory group (`0x009F9A00`), main or sub heap, plus a "shared" flag |
| `0x009F9ED0` | partial | object creation table entry by id and variant (records of 0xC8 bytes from `DAT_01890208`). Lookup ported generically in `obj_id::find_keyed_entry`; the static 0xC8-byte table at 0x01890208 is not extracted yet |
| `0x009F9F80` | documented | packed flag table: read a 1-bit flag by key |
| `0x009FA070` | documented | packed flag table: read a 2-bit value by key |
| `0x009FAB30` | translated (`cobj_e3.rs`) | `cObj` +4: class info `DAT_01B7B380` |
| `0x009FAB40` | documented | `cObj` +0x2C: empty |
| `0x009FAB50` | documented | `cObj` +0x30: empty |
| `0x009FAB60` | documented | `cObj` +0x34: empty |
| `0x009FABA0` | documented | `cObj` +0x1C show: `+0x4C0` bit 0 |
| `0x009FABB0` | documented | `cObj` +0x20 hide |
| `0x009FAC50` | documented | cloth parameters default: 0.7 / 0.9 stiffness pair, 0.1, gravity −0.01, 1.5 |
| `0x009FAD80` | documented | cloth work init (`+0xBC8` = 2, counts cleared) |
| `0x009FADB0` | documented | cloth: push a particle out of the collision spheres (radius + particle radius × scale `+0xB14`, by a rate) |
| `0x009FAFB0` | documented | cloth: push a point out of the spheres (returns the offset) |
| `0x009FB210` | documented | cloth: push a triangle out of the spheres along its normal (closest point `0x00D90BF0`) |
| `0x009FB580` | documented | cloth wind source applied to a particle (directional, or a sphere falloff) |
| `0x009FB780` | documented | cloth: two wind sources applied to a particle (scale `+0xB88`) |
| `0x009FB990` | documented | cloth reset to the bones: particle positions from their bone offsets × the model scale (bone `+0xB98` length) |
| `0x009FBB20` | documented | cloth wind sources set-up from data (count `+0x930`, owner `+0xB00`) |
| `0x009FBC50` | translated (`cloth_capsules.rs`) | cloth collision capsules from bone pairs (each frame; off when the owner hides) |
| `0x009FBDD0` | translated (`cloth_wind_drive.rs`) | cloth wind source step: pulse sine, rotating direction (swing / random by mode), interval timer |
| `0x009FC170` | documented | cloth debug draw of the wind sources (all or one) |
| `0x009FC5E0` | documented | cloth collision list free |
| `0x009FC640` | documented | read the cloth parameters from BXM: `m_Num`, `m_LimitSpringRate`, `m_SpdRate`, `m_Stretchy`, `m_BundleNum` / `m_BundleNum2`, `m_Thick`, `m_GravityVec`, `m_GravityPartsNo`, `m_FirstBundleRate`, `m_WindVec`, `m_WindPartsNo`, `m_WindOffset`, `m_WindSin`, `m_HitAdjustRate`, `m_OriginalRate`, `m_ParentGravity`, `m_FixAxis`, `m_bNoStretchy`, `m_bWorldWindEnable`, `m_bAtCenter`, `m_bLateAddMode`, `m_ExpandMax` (defaults `0x009FAC50`) |
| `0x009FC970` | documented | read a cloth node record: bone ids (0xFFF default), `noDown`, `noSide`, `noPoly`, `noFix`, `rotLimit` (π default), `offset`, `m_OriginalRate` |
| `0x009FCB40` | documented | cloth collision file: `CLOTH_AT_NUM` |
| `0x009FCBD0` | documented | cloth collision file: `CLOTH_AT_NUM` records from `CLOTH_AT_WK_LIST` (`0x009F82E0`) |
| `0x009FCD20` | documented | cloth wind file: `CLOTH_WIND_NUM` |
| `0x009FCDB0` | documented | read a cloth wind record: `WindType`, `PartsNo`, `Offset`, `Offset2`, `Radius`, `Power`, `Timer`, `SwingRate`, `SwingSpd`, `DelayMax`, `RotMax`, `RotSpd`, `RotType` (radius 0.1 default) |
| `0x009FD1E0` | translated (`cobj_e3.rs`) | `cObj` destructor (deleting form) |
| `0x009FD350` | documented | `cObj` model create (`0x00A17C30`): shared model unless listed (`DAT_0189EDB8`), shadow / LOD defaults by id class (background / item classes), cull AABB, special cases (0x11011, ids of `DAT_01890128`, 0xD5500 flag 0x400), 0x60000 weapon flags |
| `0x009FD5E0` | translated (`cobj_e3.rs`) | `cObj` model create from a resource |
| `0x009FD630` | documented | copy the class / owner ids and the model from a source object |
| `0x009FD6A0` | documented | drop the attached-to object `+0x518` when it is dying |
| `0x009FD6C0` | documented | `cObj` +0xC: stop and release the effect controller `+0x4DC` (~300 classes) |
| `0x009FDDE0` | documented | request the object's deletion (process end, or hide and vfunc +0xC once) (~320 callers) |
| `0x009FDE20` | documented | object is drawable (not dying, shown, flags clear, has meshes) |
| `0x009FDE60` | documented | parse an object name (`em0010`, `DLC_..`) into its id (prefix tables, 4 hex digits) (~20 callers) |
| `0x009FEB00` | documented | apply a packed object parameter block to an object: kinds 1 (`+0x4EC`), 2, 0x40 / 0x42 bytes, 0x43 mesh brightness (× 0.01), 0x80 4-bit LOD value `+0x338`, flags 0xC0 / 0xC1 (shadow / cast), 0xC2 hide |
| `0x009FEDD0` | documented | packed flag 0xC3 of an object block |
| `0x009FF550` | documented | cloth: every wind source applied to a particle |
| `0x009FF5B0` | documented | cloth: wind sources step (enabled bitset `+0xBA8`) |
| `0x009FF660` | documented | cloth: the world wind source step |
| `0x009FF680` | translated (`cloth_wind_drive.rs`) | cloth: the two local wind sources step (sine pulse, random direction) |
| `0x009FF9B0` | documented | cloth: free the node and collision arrays |
| `0x009FFA00` | documented | cloth: allocate n nodes (0x100 bytes) |
| `0x009FFA70` | documented | cloth: allocate n collision records (0x40 bytes) |
| `0x009FFAE0` | documented | cloth file: `CLOTH_HEADER` → parameters (`0x009FC640`) |
| `0x009FFB90` | documented | cloth file: `CLOTH_WK_LIST` → nodes (`0x009FC970`) |
| `0x009FFCA0` | documented | cloth file: `CLOTH_WIND_WK_LIST` → wind sources (`0x009FCDB0`) |
| `0x009FFDF0` | translated (`cloth_wind_drive.rs`) | cloth: the world wind from the global wind work (`DAT_01BE8EA0` modes 1..3) into a source: power 0.4 × /z/, 5..8 s cycles, 10° swing, 0.35..0.7 rad |
| `0x00A005F0` | documented | `cObj` set the ids / owner / room (warning when already set) |
| `0x00A006C0` | documented | `cObj` release its resources, model and process |
| `0x00A00730` | translated (`cobj_e3.rs`) | `cObj` +8 create (~300 classes): its object record, the model from the DAT (`dummy.wmb` / `.wtb` / `.wta` / `.wtp` fallbacks), `_param.bxm`, `CutInfo.bxm`; id 0x700000 has none |
| `0x00A0076F` | translated (`cobj_e3.rs`) | `cObj` create, model part (members, `_param.bxm`, `CutInfo.bxm`) |
| `0x00A008C0` | translated (`cobj_e3.rs`) | `cObj` create from a source object (player / enemy kinds share the source's model) |
| `0x00A01300` | documented | cloth: free the collision records |
| `0x00A01350` | partial (batch 14, `cloth_step.rs` + `cloth_solve.rs`: every stage; only the argument-3 debug drawing left; no live host) | cloth simulation step (caller `BehaviorAppBase` +0x54 `0x00A9D3E0`): owner checks; reset after teleports; per substep: Verlet-style particle move with damping (`m_SpdRate`), gravity (`m_GravityVec`, parent gravity), wind sources (world / local / data), spring and bundle constraints (`m_LimitSpringRate`, `m_Stretchy`, `m_ExpandMax`, `m_OriginalRate` back toward the rest pose), collision spheres / capsules / triangles (`m_Thick`, `m_HitAdjustRate`), rotation limits and fixed axes per node (`noDown` / `noSide` / `noFix` / `rotLimit`); bones written back from the particles; `et0502_fall` special case |

### UI / HUD side

| Address | Status | What it does |
|---|---|---|
| `0x009827A0` | translated (`ui/mouse_areas.rs`) | mouse hit test against a UI rectangle (`+0x18..+0x24`, when `+8` bit 0) |
| `0x00982AB0` | translated (`ui/mouse_areas.rs`) | mouse button state of a UI hit area: hover → press (left 1 / right 3) → held 2 / 4, released |
| `0x00982BF0` | translated (`ui/mouse_areas.rs`) | mouse drag direction of a UI hit area (beyond a threshold: 3 / 4 horizontal, 1 / 2 vertical) |
| `0x00982F00` | translated (`ui/mouse_areas.rs`) | UI hit area by id → its state |
| `0x009832C0` | translated (`ui/mouse_areas.rs`) | UI mouse input per frame: cursor history, each hit area's state and drag (threshold 5 % of its size, at least 2 px), pressed ids into a list; the free drag beyond 50 px |
| `0x00984620` | translated (`ui/mouse_areas.rs`) | any of four UI works active (`+0x1C..+0x28`) |
| `0x00984650` | translated (`ui/mouse_areas.rs`) | UI slot value n (`+0x68`) |
| `0x00984670` | translated (`ui/mouse_areas.rs`) | UI slot n clear |
| `0x009846C0` | translated (`ui/mouse_areas.rs`) | UI works update (`0x00CB68B0`, `0x00CB6470`, `0x00CB6D30`) |
| `0x00984A00` | translated (`ui/mouse_areas.rs`) | UI work `+0x24` update (`0x00CB5F10`) |
| `0x00989190` | translated (`ui/mouse_areas.rs`) | empty UI frame virtual (+0xC of ~110 menu classes) |
| `0x009891A0` | translated (`ui/mouse_areas.rs`) | empty UI frame virtual (+0x10) |
| `0x009891B0` | translated (`ui/mouse_areas.rs`) | empty UI frame virtual (+0x18) |
| `0x0098E6D0` | translated (`ui/mouse_areas.rs`) | empty menu-parts virtual (+8) |
| `0x0098E6E0` | translated (`ui/mouse_areas.rs`) | empty menu-parts virtual (+0x14) |

### `ModelCutCtrl` / `CutModel` / `CutParts`

| Address | Status | What it does |
|---|---|---|
| `0x009FD240` | partial | create the object's cut control `+0x370` (`ModelCutCtrl`, `0x00A1AD60` / `0x00A1BEF0`) when its model has cut data (`+0xD8`); radius ≥ 0.1 tested only at cut depth `+0xCC` > 0 (pieces); cuttable unless `+0x4A0` bit 3; words 1 / 2 = 1 (~80 callers) |

### Other functions in these ranges

| Address | Status | What it does |
|---|---|---|
| `0x00808850` | translated (`engine_misc_e3.rs`) | `DebrisLeaveSignalContext` +0: class info `DAT_01B35310` |
| `0x00808870` | translated (`engine_misc_e3.rs`) | `DebrisLeaveSignalContext` destructor (base `SignalContext`) |
| `0x00981CB0` | replaced | Steam API init ("SteamAPI_Init() is failed"), remote storage |
| `0x00981D10` | replaced | Steam achievement unlock by index (table `ACH_FILE_R_00_CLEAR`.., 100 bytes apart): set + store stats |
| `0x00981D70` | replaced | `CCallback<UserStatsReceived_t>` run |
| `0x00981D80` | replaced | `CCallback<UserStatsReceived_t>` run with result |
| `0x00981DA0` | replaced | `CCallback<UserStatsReceived_t>` size |
| `0x00981DD0` | replaced | `CCallback<UserStatsStored_t>` run |
| `0x00981DE0` | replaced | `CCallback<UserStatsStored_t>` run with result |
| `0x00981E00` | replaced | `CCallback<UserStatsStored_t>` size |
| `0x00981E30` | replaced | `CCallback<UserAchievementStored_t>` run |
| `0x00981E40` | replaced | `CCallback<UserAchievementStored_t>` run with result |
| `0x00981E60` | replaced | `CCallback<UserAchievementStored_t>` size |
| `0x009820D0` | replaced | `CSteamAchievements` constructor: three Steam callbacks (0x44D / 0x44E / 0x44F), app id |
| `0x009821A0` | replaced | Steam step 0: create the achievements object (60 achievements) |
| `0x00982200` | replaced | Steam shutdown (unregister callbacks) |
| `0x00982280` | replaced | Steam per-frame: create → request stats → run callbacks |
| `0x009826D0` | translated (`game_sys2.rs`) | getter of `DAT_01B37918` (startup: the Steam layer is up; the earlier "empty" note was wrong) |
| `0x0099A390` | translated (`engine_misc_e3.rs`) | vsprintf into 0x20 bytes |
| `0x0099A460` | translated (`engine_misc_e3.rs`) | vsprintf into 0x10 bytes (motion names; ~24 callers) |
| `0x009C5F50` | replaced | create a directory path recursively |
| `0x009C6470` | replaced | "Variable" double buffer of 0x3C bytes |
| `0x009C6540` | replaced | unlock an achievement id (bitset `DAT_01B737B4`; DLC ids 0x34..0x3B only in their DLC phases; not in phase 0xF01) |
| `0x009C6930` | replaced | mission-end achievement by result kind (0x10..0x14, 0x35, 0x39) on difficulty > 1 |
| `0x009C7930` | replaced | write `Documents\MGR\SaveData\GraphicOption` (0x30 bytes) |
| `0x009C7A20` | replaced | read `GraphicOption` (defaults written when missing: 2, 2, 0, 1, brightness 5, ..) |
| `0x009C8150` | replaced | read `GraphicOption` (thunk) |
| `0x00DD2930` | replaced | `Hw` heap: parent `+0x28` |
| `0x00DD2960` | replaced | `Hw` heap: name / id `+0x38` |
| `0x00DD29B0` | replaced | `Hw` heap allocate (vfunc +0x38, falls back to the parent heap) (~380 callers) |
| `0x00DD2A00` | replaced | `Hw` heap: append a child to the sibling chain `+0x30` |
| `0x00DD2A30` | replaced | `Hw` heap: remove a child from the chain |
| `0x00DD2BA0` | replaced | `Hw` heap: address within `+0x48`..`+0x54` |
| `0x00DD2BC0` | replaced | `Hw` heap: allocate its whole remaining block |
| `0x00DD3500` | replaced | operator new on a heap (align 0x20) (~690 callers) |
| `0x00DD3540` | replaced | operator new on a heap (second copy) |
| `0x00DD3580` | replaced | operator new[] on a heap (~200 callers) |
| `0x00DD36F0` | replaced | `Hw::cHeapFixed` constructor |
| `0x00DD3890` | replaced | `Hw` heap set-up over a block: first free node, 256 size bins |
| `0x00DD3D90` | replaced | `Hw` heap free through the block's owner heap |
| `0x00DD3F20` | replaced | `Hw::cHeapGlobal` constructor |
| `0x00DD48D0` | replaced | free through the owner heap (~1300 callers) |
| `0x00DD4920` | replaced | operator delete (~3800 callers) |
| `0x00DD4940` | replaced | operator delete[] (~230 callers) |
| `0x00DD4990` | replaced | `Hw` global heap create (Win32 `HeapCreate`) |
| `0x00DD4A50` | replaced | `Hw::cHeapFixed` destructor |
| `0x00DD5650` | replaced | debug print (empty in retail; ~2600 callers) |
| `0x00DD56A0` | replaced | debug print (empty in retail) |
| `0x00DD6D70` | replaced | RTTI: same class info |
| `0x00DD6D80` | replaced | RTTI: class info in the parent chain (`IsKindOf`; ~2000 callers) |
| `0x00DD6F40` | replaced | thread / job slot table: 0x24 slots −1, filled from a list, reverse index for the first six |
| `0x00DD7240` | replaced | critical section init (spin 4000) once |
| `0x00DD7270` | replaced | critical section delete |
| `0x00DD7290` | replaced | lock object init (`+0x28`) |
| `0x00DD72C0` | replaced | lock object enter |
| `0x00DD72E0` | replaced | lock object enter (second copy) |
| `0x00DD7300` | replaced | lock object leave |
| `0x00DD7320` | replaced | lock object leave (second copy; ~475 callers) |
| `0x00DD7340` | replaced | lock object delete |
| `0x00DD7420` | replaced | priority list: take the free node and insert it sorted by priority |
| `0x00DD75D0` | replaced | worker pool: set a job function / argument for one or all workers |
| `0x00DD76A0` | replaced | thread table: wait for a thread by id |
| `0x00DD77B0` | replaced | thread table: this thread's id |
| `0x00DD7870` | replaced | task list: register a task (function, argument, priority) → handle |
| `0x00DD79A0` | replaced | worker pool: run a job on n workers (semaphores) and wait |
| `0x00DD7AD0` | replaced | worker pool: this thread's worker index |
| `0x00DD7B70` | replaced | thread table create (n × 0x14) |
| `0x00DD7C70` | replaced | thread exit: clear its slot, `_endthreadex` |
| `0x00DD7CE0` | replaced | thread table: stop and join every thread |
| `0x00DD7DB0` | replaced | create a thread (suspended, priority, resume) |
| `0x00DD8000` | replaced | fiber / thread object destroy (semaphores) |
| `0x00DD80E0` | replaced | fiber switch: run and wait; exit when finished |
| `0x00DD8240` | replaced | thread table shutdown |
| `0x00DD82C0` | replaced | thread table: start a thread in a free slot (id counter `DAT_01DD0560`); refused during shutdown |
| `0x00DD8450` | replaced | fiber set destroy (each fiber's semaphores) |
| `0x00DD8570` | replaced | fiber switch (thunk) |
| `0x00DD8810` | replaced | fiber thread body: wait, run the fiber function, signal back, exit |
| `0x00DD8860` | replaced | `JobManager` shutdown: wake and join the workers, close semaphores |
| `0x00DD8A10` | replaced | fiber set create (n × 0x38 records, two semaphores each, linked list) |
| `0x00DD8B70` | replaced | `JobManager` create: n workers (0x18 records) on threads named by the list (default "JobManager"), stack 0x10000, priorities / affinities |
| `0x00DD93A0` | translated (`pad_device.rs / keyboard.rs`) | bit test in a big-endian bitset (bit 31 first) (~8 callers) |
| `0x00DD9400` | documented | bit test in the bitset at `+0x18` |
| `0x00DD9670` | replaced | DirectInput keyboard poll (256-byte state; reacquire when lost or minimized) |
| `0x00DD9710` | replaced | DirectInput mouse poll: relative state, the cursor position before / now (`DAT_018CDDF4..`) |
| `0x00DD9800` | translated (`pad_device.rs / keyboard.rs`) | mouse buttons → held / pressed / released / repeat words (left 1, right 2, middle 4), wheel, cursor; repeat after `DAT_018CDDEC` frames every `DAT_018CDDF0` |
| `0x00DD99F0` | translated (`pad_device.rs / keyboard.rs`) | stick dead zone / range per pad (5 = all four) |
| `0x00DD9A70` | translated (`pad_device.rs / keyboard.rs`) | pad button repeat delay / interval (`DAT_01DD05BC` / `DAT_01DD05B8`) |
| `0x00DD9BF0` | translated (`pad_device.rs / keyboard.rs`) | XInput state → the engine pad record: sticks (y negated), triggers, D-pad as 8 / 4 / 1 / 2 + bits 0x8000000.., face / shoulder / start / back / stick-click bits (A 0x1000, B 0x2000, X 0x4000, Y 0x8000 → 0x10 / 0x20 / 0x40 / 0x80 ..) |
| `0x00DDA0E0` | replaced | DirectInput mouse axis range set-up (−32767..32767) when needed |
| `0x00DDA210` | translated (`pad_device.rs / keyboard.rs`) | button word → held / pressed / released / repeat (repeat after `DAT_01DD05BC`, every `DAT_01DD05B8`) |
| `0x00DDA270` | translated (`pad_device.rs / keyboard.rs`) | stick dead zone set (thunk) |
| `0x00DDA2F0` | translated (`pad_device.rs / keyboard.rs`) | vibration enable for the four pads (`+0x24` of each 0x38-byte pad record) |
| `0x00DDA340` | translated (`pad_device.rs / keyboard.rs`) | pad connected word of a pad |
| `0x00DDA360` | translated (`pad_device.rs / keyboard.rs`) | pad vibration: left / right motor targets and blend frames (~78 callers) |
| `0x00DDA410` | translated (`pad_device.rs / keyboard.rs`) | vibration only while the window is active (`DAT_01DD0810`) |
| `0x00DDA450` | translated (`pad_device.rs / keyboard.rs`) | mouse state update (thunk of `0x00DD9800`) |
| `0x00DDA460` | translated (`pad_device.rs / keyboard.rs`) | set the cursor position; optionally forget the previous position |
| `0x00DDA500` | documented | keyboard bitset (6 words) → pressed / released / repeat words (repeat `DAT_018CD830` / `DAT_018CD834`) |
| `0x00DDA660` | replaced | DirectInput keyboard device create (non-exclusive, foreground) |
| `0x00DDA710` | translated (`pad_device.rs / keyboard.rs`) | keyboard state → the engine's key bitset through the scan-code table `DAT_018CD838` (0x5B pairs), then edges |
| `0x00DDA850` | replaced | DirectInput mouse device create |
| `0x00DDA900` | translated (`pad_device.rs / keyboard.rs`) | XInput vibration step: blend the motor values over `+0x2C` / `+0x30` frames, clamp 0..1, send when changed (scale `DAT_016C4EA8`) |
| `0x00DDAAC0` | translated (`pad_device.rs / keyboard.rs`) | XInput pad → engine pad (`0x00DDAFE0` from the pad update): sticks scaled by the range (default 1000; ÷32767 / ×1/32768), dead zone 400 (circular, per stick), direction bits beyond 600 (left 0x10000..0x80000, right 0x100000..0x800000), triggers ×1000/255 with dead zone 400 and button bits 0x800 (LT) / 0x4000 (RT) beyond 600; held / pressed / released / repeat words (repeat after 10 frames, every 3) |
| `0x00DDAF70` | replaced | DirectInput joysticks release |
| `0x00DDAFC0` | translated (`pad_device.rs / keyboard.rs`) | clear a pad record (0x30 bytes) |
| `0x00DDAFE0` | translated (`pad_device.rs / keyboard.rs`) | pad update (thunk of `0x00DDAAC0`) |
| `0x00DDAFF0` | translated (`pad_device.rs / keyboard.rs`) | clear a keyboard record (0x7C bytes) |
| `0x00DDB010` | documented | keyboard update (thunk of `0x00DDA710`) |
| `0x00DDB020` | translated (`pad_device.rs / keyboard.rs`) | clear a mouse record (cursor −1) |
| `0x00DDB140` | replaced | DirectInput joystick enumeration and set-up (up to 4) |
| `0x00DDB230` | replaced | input devices release |
| `0x00DDB2A0` | partial (`pad_device.rs`) | input defaults: stick range 1000, dead zone 400, digital threshold 600 (sticks and triggers), button repeat after 10 frames every 3, vibration on for all pads |
| `0x00DDB350` | translated (`pad_device.rs / keyboard.rs`) | XInput poll of the four pads: connected flags, vibration step, vibration timer countdown (motors off at 0) |
| `0x00DDB3C0` | replaced | DirectInput8 create + input defaults + keyboard / mouse devices |
| `0x00DDB430` | partial (`pad_device.rs`) | input poll: pads, keyboard, mouse |
| `0x00DDB500` | replaced | empty |
| `0x00DDF520` | translated (`pad_device.rs / keyboard.rs`) | clear `DAT_01DD0814` |
| `0x00DE3530` | replaced | empty constructor (~80 callers) |
| `0x00DE3540` | replaced | store two words (pair constructor) |
| `0x00DE3560` | replaced | empty |
| `0x00DE3610` | replaced | store two words |
| `0x00DE43C0` | replaced | "FactoryFixed" heap for 0x28-byte factory entries |
| `0x00DF7C00` | replaced | `Hw` OS: frame hook (empty in this build) |
| `0x00DF7CF0` | replaced | `Hw` OS init flags (`IsDebuggerPresent`) |
| `0x00DF7E50` | replaced | `Hw` OS: build a full base path ("%s%s%s") |
| `0x00DF7F70` | replaced | empty |
| `0x00DF7FD0` | replaced | empty |
| `0x00DF8090` | replaced | `Hw` OS: copy a path with backslashes |
| `0x00DF8100` | replaced | empty |
| `0x00DF8110` | replaced | `Hw` timer init (1 ms period, performance counter) |
| `0x00DF81C0` | replaced | `timeGetTime` |
| `0x00DF81D0` | replaced | seconds since start (performance counter) |
| `0x00DF8230` | replaced | ticks since start |
| `0x00DF8260` | replaced | seconds per tick |
| `0x00DF8340` | replaced | destroy the game window |
| `0x00DF8410` | replaced | window: clip / move the cursor to the client area |
| `0x00DF84B0` | replaced | empty getter (instance handle) |
| `0x00DF84C0` | replaced | empty getter (window handle) |
| `0x00DF84D0` | replaced | empty getter |
| `0x00DF84E0` | replaced | empty getter |
| `0x00DF84F0` | replaced | empty getter |
| `0x00DF8500` | replaced | empty getter |
| `0x00DF8520` | replaced | empty getter (client size) |
| `0x00DF8590` | replaced | empty getter (window active) |
| `0x00DF85C0` | replaced | empty getter (cursor x) |
| `0x00DF85D0` | replaced | empty getter (cursor y) |
| `0x00DF85E0` | replaced | window: requested cursor position |
| `0x00DF8BF0` | replaced | empty getter |
| `0x00DF8C00` | replaced | `timeGetTime` |
| `0x00DF8C10` | replaced | seconds since start (thunk) |
| `0x00DF8CA0` | replaced | empty getter |
| `0x00DF8CB0` | replaced | empty getter |
| `0x00DF8CC0` | replaced | window: fullscreen flag |
| `0x00DF8CE0` | replaced | window: show / hide the cursor |
| `0x00DF8D10` | replaced | window: screen size and the window size |
| `0x00DF8E40` | replaced | window: show and focus |
| `0x00DF8F20` | replaced | window: resize |
| `0x00DF9030` | replaced | window: toggle fullscreen / windowed |
| `0x00DF9580` | replaced | window: class / title name |
| `0x00DF95A0` | replaced | window: resize (thunk) |
| `0x00DF9980` | replaced | window: show (count) |
| `0x00DF99F0` | replaced | window class register (icons `MAINICON` / `SMALLICON`) |
| `0x00DF9B70` | replaced | window: recreate ("[HW::OsWindow] Warning cleanup.") |
| `0x00DF9BE0` | replaced | window create (detects an existing instance) |
| `0x00DF9C70` | replaced | `Hw` OS init: timer, window, flags |
| `0x00DFD140` | translated (`pad_device.rs / keyboard.rs`) | pad index remap (a forced pad `DAT_018CEA10` becomes pad 0) |
| `0x00DFD2D0` | replaced | double buffer allocate |
| `0x00DFD500` | replaced | "Variable" heap (0x4000) |
| `0x00DFD540` | replaced | "Variable" heap release |
| `0x00DFD580` | replaced | empty |
| `0x00DFD640` | replaced | forward to `0x00981D10` |
| `0x00DFD6B0` | replaced | empty |
| `0x00DFD6F0` | replaced | double buffer allocate (thunk) |
| `0x00DFD7A0` | replaced | empty |
| `0x00DFE290` | replaced | handle table A clear (id base 0x6000000) |
| `0x00DFE530` | replaced | handle table B clear (id base 0x5000000) |
| `0x00DFE7C0` | replaced | handle tables init (bases 0x1000000..0x6000000) |
| `0x00DFE820` | replaced | empty |
| `0x00DFE890` | replaced | empty |

<!-- ray-dc2 end -->

<!-- a0-pass:begin -->

## `0x00A00000`–`0x00A20000` decompile-first pass (2026-10-07)

Status `documented`: read and described here, not ported. "(inferred)" marks names or purposes not proven by the exe.

### `0x00A005F0`–`0x00A01350`: model resources, object data checks, chain physics

Object data ids: `0x9xxxx` objects and the ids in the always-resident list `DAT_0189E7B8` (−1 ends) need no loading; any
other object's data (its main file, up to 48 dependent objects `0x009F9ED0`, its weapon `0x009FE410` and attachment
`0x009FE620`) goes through the object read system (`0x00E9EEB0` request, `0x00E9E7C0` ready, `0x00E9E810` loaded,
`0x00E9E780` release; `docs/re/functions.md` engine pass).

| Address | What | Notes |
|---|---|---|
| `0x00A005F0` | model: bind its object id `+0x4B0`, archive `+0x4B4` / `+0x4B8` (re-binding releases the old one with a warning), owner pair `+0x494`; mark it loaded (`0x009FE710`) | from the process creation `0x00A80E70` |
| `0x00A006C0` | model: release its archive, detach its part list (`0x00A18C30`), clear `+0x520` / `+0x4F0` / `+0x514` | |
| `0x00A00730`, `0x00A0076F` | behaviour slot 2 "load model": the object's model / texture files (`.wmb`; `.wtb`, or `.wta` / `.wtp`; `_param.bxm`; `CutInfo.bxm`), with `dummy.wmb` / `dummy.wtb` / `dummy.wta` / `dummy.wtp` stand-ins (flag 2 of `+0x4C0` while the dummy model is used); objects `0x700000` skip it; build the model (`0x00A19920`) and its materials / textures (`0x009FD350`) | `BehaviorAppBase`, `BehaviorEmBase`, … slot 2 |
| `0x00A008C0` | model setup from given files (or the behaviour's own loader), optional parameter set (`0x009FD630`); objects that are not players (`0x2xxxx` other than 0x91 / 0x221, `0x3xxxx` other than 0x90) and not in the id tables `0x00C13980..0x00C13AB0` get flag 0x400000 of `+0x364` (inferred: environment-lit); allocate its light slot `+0x51C` (`0x00A4AF90`) | |
| `0x00A00A60` | request an object's data and its dependencies; a missing dependency releases all of them again (remapping `0x2xxxx` / `0xFxxxx` ids through `DAT_0189E8A0`) | ~10 callers (stage / enemy loaders) |
| `0x00A00BD0` | release an object's data and its dependencies | |
| `0x00A00CA0`, `0x00A00F80` | object data (and dependencies) ready / loaded | ~20 callers each |
| `0x00A01170` | create-or-get an object's data: already present (`0x009FE6B0`) → done; else request, pause the read system (`0x00E9C100(1)`), load synchronously (`0x00A4A6B0`), check (warning naming the object), release the request | `0x00A80E70`, `0x00C02660`, … |
| `0x00A01300` | free two arrays (`+0x1C`, `+0x28`) | |
| `0x00A01350` | **chain physics step** (hair / cloth / tail chains of a model; `0x00A9D3E0` late update, `0x00AC4040`; inferred name): per node (0x100 bytes, count `+0x18`) — rest length × the model's scale (bone `+0x2E6` length; a second bone `+0x2E7` checks the scale agrees within 0.2), wind / external force `+0x2CC` and per-node velocity integrated by dt, gravity / drag (`0x009FF550`, `0x009FB780`), pinned nodes (bone id ≠ 0xFFF without flag 0x2000, or a node with `+0xD4`) follow their bone, optional axis lock (`+0x2F3` 1..3 zeroes x / y / z in the bone frame), ground clamp from a ray cast down ("et0502_fall", 5 m) against the floor + offset `+0x2F0`, blend toward the animated pose by `+0x2E5` (or the node's own `+0xFC`), stretch limit to the parent (`+0x2D1`), then `+0x2C4` iterations of collision against capsules / spheres (`0x009FB210`, `0x009FADB0`, `0x009FAFB0` with node pairs / triangles) and `+0xB12` iterations of length constraints (parent `+0xB0` with stiffness `+0x2C3`, child `+0xB4`, mass ratio `+0xC8`, optional deferred accumulation `+0x2EF`); velocities = Δposition / dt × damping `+0x2C2` (dt clamped to ≥ 0.1); each bone is rotated so its axis points at its new position (angle limit `+0xD0` / `+0x2E3`, softness `+0x2E4` / `+0x2C1`), twist fix-ups toward a sibling around x; bones refreshed (`0x00A17B00`); debug spheres with the third argument | `docs/anim.md` known gap (no hair / cloth physics) |

Port (batch 14, `cloth_step.rs`): `step` runs the exe's order: owner / count / model checks (model `+0x4C8` bits 0..1
clear word 0x2BC), pending reset (word 0x2F5, `0x009FB990`), word 0x2F6 bit 31 skip, model scale (word 0x2C5 = model
`+0x74`, or |bone 0x2E6 × axis of word 0x2F2| (0 x, 2 z, else y); a second model (word 0x2BF) whose bone 0x2E7 differs by
more than 0.2 resets and stops), sphere / wind passes (host), pose gather (`+0x90` bone position, `+0x70` = bone × rest
offset `+0x20` + position, pinned nodes' `+0x80` from the pin bone with word 0x2BE, `+0x14` / `+0x18` = lengths ×
scale), integration (host), axis lock (word 0x2F3 1..3: zero x / y / z in the node bone's frame), word 0x2F1 = 0, ground
clamp (host, word 0x2EB), pose blend (word 0x2E5 capped at 1, node `+0xFC` overrides when positive), stretch limit (word
0x2D1: pinned / fixed nodes back to `+0x80`, then pull toward `+0xB0` by (d − `+0x14`)·k).

Port (batch 14, cloth 2, `cloth_solve.rs`; the late stages read from an `L:00a01350` listing because the decompile's stack
slots alias): **force frame**: the uniform scale matrix (word 0x2C5) at ESP+0x290 is overwritten by `memcpy` when word
0x2D0 ≥ -1 (model `+0x10`, then the word 0x2BD model's `+0x10`, then with word 0x2D0 ≥ 0 that bone via `0x00A12210` on
the 0x2BD model when word 0x2F4 is set, else on the 0x2BC model); force = TransformNormal(words 0x2CC..0x2CE) into
ESP+0x210..0x218, its w (ESP+0x21C) is never written (DEVIATION: 0). **Integration** (dt > 0): `+0x60` = position, pos +=
force·dt, pos += `+0x40`·dt, `0x009FF550`, `0x009FB780`, pinned / fixed back to `+0x80`, `+0xF8` = 1. **Ground clamp**
(word 0x2EB; frame = word 0x2BF model if set, else 0x2BC): model `+0x50` through the matrix at `+0xF0` (translation
`+0x120`), ray `0x0090B490(start, 0, 0, 0, start, end, 0x1E, "et0502_fall")` from y+1 to y−5 (hit overwrites start); floor =
hit y, else y + word 0x2F0; free nodes (pin 0xFFF or flag 0x2000) whose `+0xF0`-frame y is below the floor get y = floor and
go back through `+0xB0` (translation `+0xE0`); word 0x2F1 = 1 only on the 0x2BC branch. Which of `+0xB0` / `+0xF0` is the
inverse world matrix is not resolved. **Rotation pass** (per node, after the stretch limit; inverse scale 1/word 0x2C5 at
ESP+0x4C): bone refresh `0x00A15310` when bone `+0xA2` & 0x8004 = 0; a = unit(rest axis `+0x30` × bone); d = unit(pos −
`+0xB0`), len = |d| (zero → +y; < 0.001·`+0x14` → 0.1·`+0x14`, direction = unit(`+0x20`) when exactly 0); len ≤ `+0x14` ×
word 0x2E8; angle = acos(a·d) (`0x00DDBB50`), applied when 1e-4 < angle < 3.1414928: limit `+0xD0` (if below word 0x2E3:
lerp toward it by word 0x2E4), past the limit `+0xF8` = 0.25 when angle > 1.25·limit and angle = lerp(limit, angle, word
0x2C1); bone = bone × RotationAxis(a × d, angle) when the axis is non-zero; bone translation = `+0xB0`; pos =
TransformNormal(`+0x30`·len/scale, bone) + `+0xB0` (w = `+0x3C`·len/scale + target w). `DAT_01B7B374` (0 in the image, no
xrefs) selects a second store that differs only in w. The inlined normalise logs `DAT_0163D0AC` and gives +y on NaN.
**Iterations**: word 0x2C4 low u16 outer passes; each clears `+0xA0` to (0, 0, 0, w) (w = ESP+0x10C, never written in the
function: DEVIATION 0), then with word 1: triangles (word 0x2EE = 0; nodes with `+0xC0` and `+0xC4`; side flag 0x4000
flips the order) `0x009FB210(+0xB0, pos, +0xC0)` + `(+0xC0, pos, +0xC4)` (flipped: `(+0xB0, +0xC0, pos)` + `(+0xC0, +0xC4,
pos)`), radius word 0x2C6, rate word 0x2E1·dt; every node `0x009FADB0`; with word 0x2EE midpoint / centroid pushes
`0x009FAFB0` on (parent, node) [parent moved only when `+0xC8` < 1], (node, link), (side, node), (node, side, parent), (side
2, side, node), each offset added to the node and the points involved; debug spheres (`0x00F96100`, 0.01, 0xFFFF00FF) with
argument 3. Nested high u16 (byte 0xB12) length passes: link `+0xB4` (length `+0x18`, factor (d − L)·word 0x2C3 / d), then
parent `+0xB0` (length `+0x14`, no factor); only when d² > L² or word 0x2EC; node gets f·`+0xC8`, target −(1 − `+0xC8`)·f;
with word 0x2EF the node share goes to its `+0xA0` and the target share to `+0xBC` / `+0xB8` (if set), then all `+0xA0` are
added and cleared; pinned / fixed reset. **Velocities**: inv = min(1/dt, 10) (`DAT_0163B618`); dt > 0: `+0x40` = (pos −
`+0x60`) × word 0x2C2 × inv × `+0xF8`, zero when this step reset (ESP+0xDC = word 0x2F5 was set). **Write-back**: parent
id 0xFFF copies the bone translation (4 floats) into `+0xB0`'s target; refresh; pinned / fixed reset; free nodes with
flag 0x2000, word 0x2BE and a pin bone copy the pin bone matrix and sit at TransformCoord(`+0x20`, pin bone); others turn
the bone onto the node like the rotation pass without limits and move it to `+0xB0`; bone `+0xA2` |= 0x20. **Twist
fix-up**: nodes with link `+0x6` ≠ 0xFFF and `+0xD8` find the first other node whose bone id = link & 0xFFF; that bone's
position in this bone's frame (D3DXMatrixInverse) gives atan2(z, y) − (π/2, or −π/2 when `+0xE8` < 0) wrapped by
`0x00DDBA30`; bone = RotationX(angle) × bone, translation kept (FSUBRP `DE E1` checked: atan2 − base). Then `0x00A17B00`
on the model; with argument 3: `0x009F7A90`, sphere debug draws, `0x009FC170(-1, 1)` (not ported). Constants: 0.001
`0163DAFC`, 0.1 `0163B728`, 1e-4 `0163E0B8`, 3.1414928 `0165C3FC`, 1.25 `0163C7BC`, 0.25 `0163CB1C`, π/2 `0163B744`,
10 `0163B618`. Live host (2026-10-20, b14-cloth-live): `cloth_live.rs` — Raiden's parts load their `_0_0_*` cloth set at spawn and step it in `player::pose_parts` after the attach follow (see the port status under `0x00A039E0`).

### `0x00A039E0`–`0x00A07870`: chain setup, object data hooks, `cParts` (bones)

A model's bones are `cParts` (0xB0 bytes, ctor `0x00A07410`): `+0x10` world matrix, `+0x50` local position, `+0x70`
scale, `+0x90` rotation, `+0xA0` bone id, `+0xA2` flags (4 kept on copy, 0x10 / 0x20 dirty, 8 / 0x1000 / 0x8000 / 0x80
used by the motion and chain code). Bone id → index uses the WMB three-level table (`0x00A06DE0`, as `Wmb::bone_by_id`).

| Address | What | Notes |
|---|---|---|
| `0x00A039E0` | chain physics setup: for n source records (0x20 bytes: bone, parent, child, link, side link, pin bone, radius, flags) fill the 0x100-byte nodes: rest offset to the child (or from the parent; from the bind positions `0x00A06EC0`), rest length, axis (normalised, warning when zero), phase angle +5° per node, current / previous positions from the bone; parent / child / side links by bone id (side link flag 0x8000 takes the other's links; side stiffness 0.5); mass ratio `+0xC8` from the argument for linked nodes | warning on allocation failure |
| `0x00A040E0`, `0x00A04420` | chain collision shapes: n records (0x24 bytes: two bones, two offsets / radii) copied into 0x40-byte shapes; both bones must exist | |
| `0x00A04230` | chain physics init from a chain file (`0x009FFAE0` header: node count, iteration counts `+0xB10` / `+0xB12`, damping, stiffness, gravity vector `+0xB30`, wind `+0xB50`, limits, …) then the nodes (`0x00A039E0`) | `0x00A91E90`, `0x005C97F0`, `0x00AE4660` |
| `0x00A04490` | chain extra constraint records (0x44 bytes, `0x009FBB20`) | |
| `0x00A04500` | start a model's effect pack binding: the object's pack and EST table variant (from the object's `0xC4` / `0xA0` parameters), a `cEspControler` at `+0x4DC` (warnings when it exists / fails), start on the model (`0x00E028C0`) | |
| `0x00A04670` | `cObjReadManager::updateHookLoading`: count frames until the hooked object's data is ready or 300 frames pass ("…DATA IS TIMEOUT"), then resume the read system and the loader | |
| `0x00A047A0` | four buffer handles ctor (3 vertex, 1 index) | replaced |
| `0x00A04A40` | vertex element descriptor by usage bit (position 1, normal 2, tangent 4, colour 0x30, uv 0x100, blend 0x200, indices 0x10000; table `DAT_0165C500`) | replaced (WMB reader) |
| `0x00A04E50`, `0x00A04E70` | clear a 7-word block; empty | |
| `0x00A04F60` | dequantisation table 2^(−15)..2^(16) with negated copies (`DAT_01B7B3A0`) | compressed vertices / motion keys (inferred) |
| `0x00A06470`, `0x00A06CD0` | clear a model-part block / a model header block (`+0x38` = 0xFFFF, `+0xDC` = −1) | |
| `0x00A06520` | atomic decrement with an underflow warning | replaced |
| `0x00A06DE0` | bone id → bone index (12-bit id, three 4-bit levels; 0xFFF when absent) | |
| `0x00A06E70`, `0x00A06EC0` | bind local offset / bind world position of bone n (WMB bone record 0x20 bytes) | |
| `0x00A06F30`, `0x00A06F70` | `+0x5C`; record n of 0x50 bytes at `+0x64` | |
| `0x00A071E0` | free a model's mesh arrays | |
| `0x00A07310` | index of an entry with `+0x20` = id in a 0x30-byte list | |
| `0x00A074D0` | copy a bone (matrix, position, rotation, scale, id; flag 4 optionally) | |
| `0x00A07600`, `0x00A07660`, `0x00A07750` | bone array: free; allocate n `cParts` and a pointer table; `cParts` deleting dtor (array form) | |
| `0x00A07820` | clear the dirty flags 0x30 of a model's bones | |
| `0x00A07870` | translate a model's bones and root by a vector | |

Live cloth (2026-10-20, b14-cloth-live, `cloth_live.rs`): Raiden's cloth data is in his part DATs, not in `pl0010` / `pl0100`: the hair `pl0101` (`pl0101_0_0_clp.bxm`, 23 nodes on bones 0x600..0x616, plus `pl0101_0_0_clw.bxm`, one wind source) and the blade `pl0102` (`pl0102_0_0_clp.bxm`, the 6-node pommel tassel on bones 0xA01..0xA06); no `clh` files. Other costumes' parts carry their own sets (`pl1011`, `pl1031`, …). Loader: `0x00A92380` (283 bytes; ~6 callers `0x00C40850` / `0x00C40B00` / `0x00C40DA0` / `0x009B28E0` / `0x009BADE0` / `0x009C1220`): object DAT file `_0_0_clp.bxm` → `0x00DD3500(0xBE0)` + `0x009FAD80` into `+0x76C`, `0x00A04230(file, model 0x00A7C800, obj, 0.5)`; failure frees the work (`0x00A01300`) and logs `DAT_0166508C` with `+0x4B0`; then `_0_0_clw.bxm` → `0x00A04490`, `_0_0_clh.bxm` → `0x00A04420`, `+0x768` = 1, return 1 (no memory: log `DAT_016650C8`). `BehaviorAppBase` vtable `0x0163F724` slot +0x244 = `0x0040DB80` (returns 1), so the late update `0x00A9D3E0` steps the cloth with dt = the time scale (1 per 60 Hz frame). Bone refresh: `0x00A17B00` runs `0x00A165B0` when the model has no shared skeleton (`+0x360` = 0); `0x00A165B0` walks the root then every bone: a bone is recomputed (`0x00A15310`, unless flags 0x8004) and marked 0x20 when it has flag 0x10, or when its parent has 0x20 and it does not. Not ported for the live cloth: the debug drawing; the ground clamp (word 0x2EB) is wired to the collision raycast but nothing in Raiden's data sets that word. The blade was drawn unskinned until b14-wind (below).

Cloth wind (2026-10-20, b14-wind, `cloth_wind_drive.rs`): the step's pre-part in `0x00A01350` runs, in order, `0x009FFDF0` when word 0x2ED (`m_bWorldWindEnable`, CLOTH_HEADER +0x60) is set (else word 4 = 0), `0x009FBC50`, then `0x009FF680` (the two local sources) if the world wind returned 1, else `0x009FF5B0` (the data sources), then `0x009FF660` (global source) and `0x00A07820`. `0x009FBDD0(source, bone, dt)` (callers `0x009FF5B0` with the source's bone or the owner for a negative id, `0x009FF660` with none; `0x009FF680` inlines it with none): rest timer word 0x1E > 0 → minus dt, power 0, done; pulse phase 0x1C += 0x10·dt (wrapped `0x00DDBA30`), power 0x1D = (sin·0xF + 1)·0xD clamped 0..1; turn angle = sin(swing phase 0x21)·0x1F (phase advanced by 0x20·dt afterwards in mode 0x22 = 0); M = RotY(angle) (× bone +0x10 when a bone is given); position 0x14 = local 4..6 through M (w kept), tip = local 8..0xA through M; timer 0x12 += dt, past interval 0xE → timer 0, rest = 0x11, mode 1 steps the swing phase, mode 2 re-rolls it (`0x00DDE300(−π, π)`, LCG `DAT_01DD0814`); type 1: direction 0x18 = (tip − position)·power; else direction (0,0,1) and, with interval > 0, the centre slides by (tip − position)·timer/interval and the direction is that slide normalised (`0x00DDF460`; (0,1,0) when it has no length). The tip's w and the radial direction's w are unwritten stack words. `0x009FFDF0`: no model (word 0x2BC) → 0; position = `+0x50` of the word 0x2BD model if set, else of 0x2BC; global wind work `DAT_01BE8EA0` (mode; power `+4`; vector `+0x10`): mode 1 pos − v, 2 v − pos, 3 v, else 0; zero length → 0; normalised (xyz), × power (4 lanes); source 0x274 tip (x, 0.4·|z|, z, w), source 0x298 tip (x, −0.4·|z|, z, w); first call (word 4 = 0) sets word 4 and both sources (type 1, no bone, power 0.005, pulse speed 10°, source A interval `rand(5,8)` amplitude 0.5 rest `rand(5,10)` swing `rand(20°,40°)` mode 2; source B interval 5 amplitude 1 rest 15 swing `rand(15°,25°)` at `rand(4°,6°)` mode 0; draws in that order); later calls only refresh the two tips; returns 1. Only `0x009FFDF0` references `DAT_01BE8EA0` by address (reads); no writer was found, so the port keeps mode 0 (no world wind). Raiden's hair `clw` source (PartsNo −1 = the owner, power ≈ 0.05) is now driven each step; the tassel has no `clw`. `0x009F82E0` (CLOTH_AT_WK_LIST element): `p1` / `p2` (+0 / +2 shorts, strings `DAT_0165BED4` / `DAT_0165BED0`), `weight` +4, `radius` +8, `offset1` +0xC, `offset2` +0x18 → `0x00A040E0`; the live cloth now loads `_clh` files and feeds `0x009FBC50`'s spheres to the step (Raiden's standard parts have none). Blade tassel draw: the blade object (`pl0102`, one bone set) is drawn skinned on its own bones (`player::SwordBones`); its `_clp` cloth (6 nodes, bones 0xA01..0xA06) steps after the blade follows bone 0x700 and writes those bones (the same late-update cloth path as the parts).

Port status (2026-10-19, b13-motion): the chain setup 0x00A039E0..0x00A04490 is `chain_setup.rs` (node links as `NodeRef`s; 0x00A04420 / 0x00A04490 take `this` = cloth work, then file and owner; the hit owner goes to `+0xAFC`); the `cParts` / model helpers 0x00A04500..0x00A07870 are `cparts.rs` (0x00A04F60 is 2^(k−15) for k = 0..31).

### `0x00A07960`–`0x00A0AE50`: model materials, mesh visibility, draw batches

A model's **materials** are 0x560-byte records (`+0x328`, count `+0x32C`): `+0xF0..+0x46F` the shader constant block,
`+0x470` the shader, `+0x480..+0x48C` four material parameters (default 0.8, 1, 0, 0), `+0x490` the shader setting,
`+0x494` eight texture overrides (id, holder, texture), `+0x4F4` texture slot table (count `+0x4F8`), `+0x4FC` texture
list (kind, texture; count `+0x500`), `+0x51C` flags (2 / 4 / 8 / 0x10 / 0x20 dirty / 0x400000 / 0x800000 …),
`+0x524..+0x54C` the slot index of each texture kind (11 kinds), `+0x550` the cube-map kind, `+0x554` a global texture
override.

| Address | What | Notes |
|---|---|---|
Ported in `model_draw/materials.rs` (2026-10-19): `Material` (the record above), the blend table with its wgpu mapping, texture load / shader bind / override / resolve, the per-frame parameters (unlit: parameter 1 = parameter 2; lit: parameters 0 / 1 = the light value unless flag 1, parameter 0 doubled, 1 and 2 swapped), UV scroll, group material lists, bones, query release and the draw-start / opaque flags. `0x00A07CF0` keeps the inverse-matrix segment set-up with the caller (partial).

| `0x00A07960` | a 9-word record: four −1 values (or given), 0.85, `+0x1C` from the source | |
| `0x00A07AC0` | bone matrix with the inverse bind offset (bind world position negated and added) | |
| `0x00A07BE0` | model GAD set refresh: when asked (flag 1) or forced (`DAT_01BEA084` bit 28) re-pick the light set (`0x00A33360`) and its record (`0x00EBA270`), flag 4 when it changed | |
| `0x00A07CF0` | ray against a model's collision parts (flag 1 parts; segment in the model's frame; `0x00D8D720`) | |
| `0x00A07EB0` | blend mode n → render states: 0 alpha (SRCALPHA / INVSRCALPHA), 1 additive (SRCALPHA / ONE), 2 reverse-subtract (op 3), 3 DESTCOLOR / INVSRCALPHA, 4 max (op 5), 5 INVDESTCOLOR / INVSRCALPHA; others warn | the material / effect blend table |
| `0x00A07FA0` | material reset (defaults above, all slots −1, 3 = `+0x518`) | |
| `0x00A08100` | material textures from the WMB material (kind 0..10 + texture hash; kind 4 cube maps by hash `0x3619F83E` / `0x1D418CE6` / `0x750D0069` / `0x5E5574B1` → 0..3; bad kind warns) | |
| `0x00A082C0` | material shader binding: slot table sized by the shader, slot index per kind from the shader setting bytes | |
| `0x00A084C0` | material flags from the shader setting (alpha test, two-sided, normal map, specular …) | |
| `0x00A08810` | material UV scroll: two scroll phases advance by dt / (speed × 30) when flag 8 | |
| `0x00A088F0`, `0x00A08AE0` | resolve the material's texture slots (overrides first, then the list; the global override slot `DAT_01BE15B8` table) | |
| `0x00A08C10` | material per frame: copy flags, resolve textures, shadow / light flags (`0x00A4A2D0`), material parameters (doubled when lit), shader slot 8 call (`+0x470`) | from the model draw update `0x00A13040` |
| `0x00A08D50`, `0x00A08DE0` | set a texture override on a material (8 slots, dirty flag) | ~5 callers |
| `0x00A08F20`, `0x00A08F70` | mesh group visibility block: reset (8 colour factors 1) / build the material pointer list of a mesh group | |
| `0x00A09090` | mesh group colour: two RGBA multipliers (× the model's colour, alpha × fade) packed to ARGB; flags 2 (translucent) / 4 (visible) from the alphas (≤ 0.01 hidden, < 1 translucent) | `model_draw/batches.rs` `group_color` |
| `0x00A09750` | toggle flag 0x800000 on a mesh group's materials with setting bit 8 | |
| `0x00A09C00` | read `meshPattern.bxm` of the object | |
| `0x00A0A680` | build the model's bones from the WMB bone records (parent pointer, bind local position, id; id table) | `docs/formats/wmb4.md` |
| `0x00A0A770` | copy all material records from another model with the same count | |
| `0x00A0AAD0` | release the occlusion queries of a model's draw batches | |
| `0x00A0AB30` | model draw flags at draw start (0x40000, 0x20000 with shadow, 0x200 while textures load, 0x80000 when any material is translucent) | |
| `0x00A0ABF0` | model fully opaque (model alpha `+0x45C` and every mesh group's alphas ≥ 1, no translucent material) | |
| `0x00A0ACC0`, `0x00A0AD80`, `0x00A0AE50` | build a draw batch record (mesh, material, vertex / index buffers, bone palette, light slot, LOD, pass kind: 0 none, 1 opaque, 2 translucent / alpha) and append it (0x44 bytes, warning when full); occlusion query allocated per batch when used | `model_draw/batches.rs` |

### `0x00A0AF60`–`0x00A0E470`: draw batch building, bone palettes, mesh buffers, render frame globals

| Address | What | Notes |
|---|---|---|
| `0x00A0AF60` | build the draw batches of LOD n: consecutive meshes with the same material, buffers and bone set merge; a mesh joins only when its group is visible (flag 4) and, for the second pass, its material is lit and not suppressed (event graphic mode 3 with `DAT_01B83D3C & 0x40`) | |
| `0x00A0B2D0` | read back the batches' occlusion queries: any visible pixels → `+0x484`; more than 20 → `+0x488` (no result yet counts as 50) | |
| `0x00A0B370` | model batches for the frame: LOD `+0x198`, plus LOD 3 as the shadow pass when the model casts (flag 1, not with `DAT_01BE1F48`) | from `0x00A18770` |
| `0x00A0B420` | submit every batch to its pass (opaque / translucent queue, `0x00A212C0`) | |
| `0x00A0B990`, `0x00A0B9D0` | set `+0x50C` / `+0x510` on every material | |
| `0x00A0BA60` | toggle flag 0x800000 on materials whose setting has bit 8 | ~10 callers |
| `0x00A0BC90`, `0x00A0BCE0`, `0x00A0BD30` | any material whose shader has `+0x50` / `+0x38` / `+0x60` (feature tests) | |
| `0x00A0BF60` | material flags 0x40 / 0x80 for shaders with `+0x20` | |
| `0x00A0BFF0` | per mesh group colours (model alpha `+0x45C`, the colour table of the model; groups with flag 8 use the second table) | |
| `0x00A0C110`, `0x00A0C1A0`, `0x00A0C240`, `0x00A0C2E0` | bone palettes per bone set (n bone indices, two buffers of n × 0x30 for double buffering): allocate; copy the bone matrices in; the current / previous palette of a set; its texture form | |
| `0x00A0C350`, `0x00A0C560` | bone palettes as textures (with `DAT_01BEA084` bit 30): create 64 × 4 float textures and write the 3 × 4 matrices column-wise (current / previous) | vertex-texture skinning path (inferred) |
| `0x00A0C7B0` | release a model's resource reference (`+0xF8`) | |
| `0x00A0C8A0`, `0x00A0C900`, `0x00A0CF50`, `0x00A0CFA0` | lock-free lists (pop the first free; drain; push / pop by `+0x1E0`) | replaced |
| `0x00A0D040`, `0x00A0D080`, `0x00A0D0D0`, `0x00A0D120` | red-black tree replace / rotate left / rotate right / delete fix-up | replaced |
| `0x00A0D5A0`, `0x00A0D690`, `0x00A0D720` | mesh buffer sets (0xB0 bytes: two vertex streams, index buffer): create from WMB data (packed normals optional); bind; draw a range of primitive groups (0x14-byte records) | replaced (the port's WMB renderer) |
| `0x00A0D7F0` | vertex stride per stream from the usage bits (`0x00A04A40`) | replaced |
| `0x00A0DA20` | render frame inputs: current camera `DAT_01BEB8C0` (+ its plane `+0x2D0`), the mirror / second camera `DAT_01BE8E54` (`+0x130`), light tables | |
| `0x00A0DE70` | frame flags `DAT_01B7B39C`: bit 31 `0x00A289A0`, 30 `DAT_01BE5550`, 29 `DAT_01BEA084` sign bit, 28 when `DAT_01BEA084 & 0x8000000` or `DAT_01BEA060 & 0x4A000400` | from the graphics step `0x00A4B080` |
| `0x00A0E3F0` | mesh buffer description from WMB offsets | replaced |
| `0x00A0E470` | WMB bone-set table: n (pointer, count) pairs relocated | `docs/formats/wmb4.md` |

### `0x00A0E4F0`–`0x00A0FFD0`: WMB4 table readers

These relocate the WMB4 header tables into runtime arrays (`docs/formats/wmb4.md`); the port's WMB reader does the same,
so they are `replaced`. Boxes are stored as centre ± extent and turned into min / max.

| Address | What | Notes |
|---|---|---|
| `0x00A0E4F0` | mesh groups (`+0x64`, count `+0x68`): bounding box min / max, four LOD batch lists, name, material list | replaced |
| `0x00A0E690` | the four LOD batch ranges (`+0x38`; the highest LOD present at `+0x64`) | replaced |
| `0x00A0E710` | bone bind positions table (`+0x3C`, count `+0x40`) negated into float4s | replaced |
| `0x00A0E8D0`, `0x00A0E960`, `0x00A0EC70`, `0x00A0ED40`, `0x00A0F210`, `0x00A0F390`, `0x00A0F440`, `0x00A0F740`, `0x00A0F9D0` | the extra block at header `+0x6C` (eight tables: named entries, 0x3C-byte matrices → 4 × float4 + 3 × float4, part lists marking used materials, 0x3C-byte boxes with ids and a name, nested lists, pointer pairs, 0x30-byte boxes, 0x58-byte records), then the model's scale (max of the three extents) and the table pointers copied into the model | replaced |
| `0x00A0FD00` | the model's `+0xB0` table header (5 words) | replaced |
| `0x00A0FFD0` | clear five words and the model header block (`0x00A06CD0`) | |

### `0x00B036D0`: action `0x10C` input handler

| Address | What | Notes |
|---|---|---|
| `0x00B036D0` | `Pl0000` input handler for action `0x10C` (entered from event message 0x2A, `0x00BF5690`; called by the dispatcher `0x00C104B0`) | from phase `+0x61C` 2 on, once motion flag 11 is set (`0x00A8C760(11)`), the idle handler `0x00C0EB60` takes over (walk / run / chooser); before that, no input |
<!-- a0-pass:end -->

### Blade Mode effect object and blend root (2026-10-13, r00-raiden)

| Address | What | Notes |
|---|---|---|
| `0x00F4A7A0` | effect pack id → name: 0..3 from `DAT_018D7270` (`CORE`, `DEBU…`, `EDIT…`), `0x1000..` `rXXX`, `0x2000..` `pXXX`, … | pack argument 0 = core |
| `0x00A8C930` / `0x00A8C8B0` | model effect start with a pack argument / with the model's own pack (`0x00E00260(+0x4B0)`): optional binding on `+0x7A0`, then `0x00E010C0` (position / rotation / scale matrix) or `0x00E00FB0` (scale) → `0x00E00B80` | `player::et0006` |
| `0x00E2ED00`, `0x00E2EB40` | blend node root motion (slots 17 / 18): each child's root result × its weight, summed, divided by the weights' sum when above `DAT_0164AFB0` | `motion::slash_root` |
| `0x00E22F60` / `0x00E22FD0` / `0x00E23040` / `0x00E230E0` | blend fader: fade-in step, fade-out step (weight − dt·weight / remaining), start fade-in (state 2), start fade-out (state 5; ≤ 0 → state 6 at once) | `AnglePose::fade` |
| `0x00DB6410`, `0x00DB5FE0`, `0x00DB61D0` | look-at matrix (z = to − from, x = up × z, y = z × x, at from); the normalised crosses with their parallel fallbacks | `et0006::look_at` |

### Raiden weapons / state inits pass: port status (player/weapons_targeting.rs)

Ported (translated): the 20 state-node initialisers, free-action test (0xB80840), handle predicates,
action-parameter stores, tunnelling-guard decision (0xB84BF0 decision part), stagger decrement, Ripper
start parameters (0xB85190), money / slash-start slot events. Constructors, array reserves, the
StateMachineFactory dtor and the entry-list iterators are replaced by Rust std (Vec, Drop).

Partial (gap = callee or maths not modelled):
- 0xB804F0 / 0xB80560 / 0xB80580 / 0xB808D0: weapon slot 16 equip/teardown and the current-action reset call
  engine services (0xA999C0, 0xAA4980, 0xA8C820, 0xAA1C50, 0xA81330) with no Rust counterpart.
- 0xB81BE0 / 0xB81DF0 (identical code): yaw toward a point via D3DXVec3TransformNormal on (p0+p1) and p0
  then atan2; the x87 operand order of the final subtraction is not fully pinned down.
- 0xB84B90: stores the model pointers into DAT_01BE8E54/58 (engine globals).
- 0xB84BF0: the "Nuke " ray cast (0x90B130) and proxy teleport are not modelled; only the decision is ported.

### Raiden state destructors and slot 9 (2026-10-13)

- 64 state-class scalar-deleting destructors (`0x00B90BC0..0x00B91C60`): restore the `StateMachineNode` vtable, then free the object when the delete flag is set (`0x00DD4920` calls the object's deleting virtual). Three also run a member destructor first: `0x00B90EF0` (cEspControler, `0x00EAA9B0`: guarded teardown of its owned buffer) and `0x00B91140`/`0x00B918B0` (`0x00A60400`: frees two vectors, then the cXml/cXmlBinary base). All are ownership only: status `replaced` (Rust `Drop`).
- 62 slot-9 wrappers (`0x00B80BD0..0x00B83BE0`): return the base leave routine `0x00D823A0` unchanged; ported as `player::state_slots::node_leave` / `state_slot9` (child at +0x10 first, then +0x0C, returns true).

- 2026-10-13: the Raiden base-only state slots (init/enter/execute/post-execute/exit, 55 rows) are ported as `node_init/enter/execute/post_execute/exit` in `crates/mgrr-game/src/player/state_slots.rs`; the 26 empty slot callbacks and 13 `Slot` destructors are `replaced` (no-op / Rust Drop).

- 0x00B7D840 (partial): only the mode switch is modelled (helpers_b7c::mode_switch_d840); the +0x1d9 call 0x008E6D00 and the vfunc 0x388 dispatch are not wired.
- 0x00B7C5B0 (partial): the trigger test, action 0x2A, bone 0xF01 and the wrapped placement yaw are ported (helpers_b7c::item_point_wanted_c5b0 / item_point_yaw_c5b0). Not ported: the item-point manager at 0x01886930 (0x009452B0 find, 0x009484D0 consume), the copy into +0xC30, the bone-matrix lookup 0x00A12210, the D3DXVec3TransformNormal offset and the vtable +0x7C placement call.
- 0x00B7C8A0 / 0x00B7C900 (partial): the +0xAB0 values (1 / 2), the 0xC9 effect gate on DAT_01BEA064 & 0x1000, the 10.0 fade and the +0xB70 clear are ported (helpers_b7c::state_exit_c8a0 / state_exit_c900). Not ported: the effect stop 0x00EAA6E0 and the vtable +0x3E0 spawn. Not wired because the +0xAB0 game-state switch (0x0085C0E0) in 0x00BE8330 is not ported.
- 0x00B7D560 (partial): the Blade Mode gate, the +0x1078 / +0x2BB4 clears and the layer 1 / 2 fade over 1/60 are ported (helpers_b7c::layer_reset_d560). Not ported: the motion-layer fade itself (0x00A94BC0 → 0x00E35DE0).
Raiden helper port gaps (`player/id_tables.rs`, `lock_part.rs`, `raiden_gates.rs`): pick-up mesh passes `0x00C11AC0`/`0x00C11BE0`/`0x00C11FD0` port only the bit-0 flag sets (the `+0x930` / `+0x880` vfunc effects and, in `0x00C11FD0`, `0x004039A0`/`0x00DFFB20`/`0x00A8C8B0` are not); `0x00C14F90`, `0x00C15320`, `0x00C15420`, `0x00C157C0` port the field writes only (base handle helpers `0x00A7C950`/`0x00A7C7F0`/`0x00A7C960` not); `0x00C15370` omits the owner/matrix lookup; `0x00C1C780`/`0x00C1C890` omit the base copy/compare (`0x00A7C940`/`0x00A81330`); `0x00C19C00`/`0x00C19CC0`/`0x00C1A300`/`0x00C1A4B0`/`0x00C1A530` port the list-index gate only (callees `0x00C9E8B0`, `0x00CA12C0`, `0x00C9EAB0`, `0x00C9EFC0`, `0x00C9F000` not). Input handlers `0x00C0FC40`, `0x00C0FCF0`, `0x00C10120`, `0x00C10320`, `0x00C12690`, `0x00C13030` left documented (need unported predicate `0x00A8C760`).

- Partial (raiden pass): 0x00B87970 ports only the pitch choice (`gates_b86::voice_pitch`), the handle/sound calls (0x00E36720 etc.) are not modelled; 0x00B88710 ports only the bone-0x710 offset constants, the effect call (0x00A9F3C0) is not modelled.

R-00 parkour / carried-objects pass (helper, partial): `0x00BAB310` ported only for the post-ninja-run Idle stop (`enter.rs`); the run-2+-frame units `0x68` / `0x69` / `0x64`, the 0x25 / 10 cases and the -1 fallthrough are not modelled. The remaining rows of that group (Any* / Avoid* enters, carried-object records) stay documented (the tug-of-war exit `0x00BA6810` and the carry swing / grab hit were ported 2026-10-18, `player/carried_object.rs`): the Rust `Act` model has no matching state objects.

R-00 Zangeki helpers / damage pass (helper, partial): `player/zangeki_helpers.rs` ports the pure decision parts. Gaps: `0x00B94640` (damage apply) ports only the scaling and post-hit life logic; the vtable calls, `0x00B87840` and item use stay with the caller. `0x00B94790` ports only the `+0x280` bit update, not the surrounding object setup. `0x00B949B0` ports only the field constants; the model attach needs engine state. `0x00B92EA0`, `0x00B930D0`, `0x00B932B0`, `0x00B93330`, `0x00B948D0` are left documented (they need engine state or are not yet ported).
- Raiden stance/msgs port (raiden_stance.rs, raiden_msgs.rs): 0x00B8CC70 partial (decision only; no attach/grab state in the Rust model). 0x00B8D3B0, 0x00B8DAA0, 0x00B8DE70 left documented (engine-heavy, unresolved 0x00E26E90 conditions). Angle wrap 0x00DDBA30 assumed equal to controller::wrap_angle (not re-verified). Handlers are pure decisions, not yet wired into the dispatcher.
- event-QTE executes 0x00BF8E60/0x00BF90C0 partial: only alive test and end test ported (player/event_qte_exec.rs); camera/HUD/time-scale/child-state/facing engine calls not expressible. Other 20 executes (BF9460..BFE5E0) left documented: engine-call dominated, BF9730 decompile garbled.

## DatsuSetTable group: partial / left notes (2026-10-13)

Ported in `crates/mgrr-game/src/blade/datsu_table.rs` and `datsu_gut.rs`.
- 0x0093BDD0 partial: the reward by colour is returned as an ordered action list; applying it to the player work (+0x13E0..0x13F0) and the engine calls is the caller's.
- 0x00AC6A70 translated 2026-10-20 (`glow_apply`: per-mesh tint by substring, exact-name flag pass); the spine renderer does not consume the tints yet.
- 0x00ACDF10, 0x00ACE260, 0x00ACE4A0, 0x00AD2EA0, 0x00AE4000, 0x00AE4390, 0x00AE45B0 (left on 2026-10-13) ported 2026-10-19 in `blade/datsu_gut_ops.rs`: the gut's fields in `GutObj`, every engine call through a `GutOp` callback in exe order; 0x00ACDF10 partial (0x9B4..0x9BC effect-work words not modelled), the rest translated.
- Whether core.dat stores unit values as BXM children or attributes is not recorded in the exe; the parser accepts both (inferred).
- Raiden-side helpers 0x0088FAA0 / 0x008C23E0 partial: per-candidate guts filter ported (`raiden_helpers_85c::gut_candidate_ok`); entity iteration and result-list append are engine state.
- Raiden-side helpers 0x008A5FC0 partial: attach offset/rotation per sub-weapon kind ported (0x008A20E0); the slot-6 / bone-0x700 attach itself is engine-bound.
- Raiden-side helpers 0x008774A0 / 0x008B86A0 partial: only the forwarded field (`raiden_helpers_85c::STATE_WORK_FIELD`, +0x524) is ported; the callee `FUN_00B7AB30` is not ported.
- Raiden-side helpers 0x008AAA30 partial: the call arguments (10.0, 0, 0) are ported (`raiden_helpers_85c::effect_fade_args`); the effect controller (+0x190) vfunc +8 is not ported.
- Raiden-side helpers 0x0089C390 / 0x008CE550 partial: the start decision (prompt/off/kind 5 or 6, +0x358/+0xBB8/+0xBBC/+0x2F4 writes) is ported (`raiden_helpers_85c::datsu_start`); the guts list iteration, nearest-gut selection (`FUN_00DDBA30`), the ray casts and `FUN_00D82510` are engine-side and come in as inputs.

- Gekko/Raiden helpers 0x00B6CDB0..0x00B7B440 (2026-10-18): the Em0030 exec bodies 0x00B6D2B0, 0x00B6DFE0, 0x00B6E2F0, 0x00B6EC10, 0x00B6EF70, 0x00B6F2B0, 0x00B6FDE0, 0x00B70DD0, 0x00B70EA0, 0x00B712A0, 0x00B71740, 0x00B741F0 are translated as effect lists in enemy/em0030/exec_bodies.rs (`Eff`, with `ObjVtN` / `CallHeld` / `CallNHeld`); 0x00B6F5F0, 0x00B6F890 (ray cast), 0x00B70070, 0x00B70150 partial there (engine queries the caller answers). Raiden helpers in player/helpers_b7a.rs: 0x00B7A260 `attach_turn` (partial: the matrix source is the caller's), 0x00B7A760 `reset_calls`, 0x00B7B270 `turn_to_target`, 0x00B7B440 `damage_parts`. Earlier helpers: enemy/em0030/gekko_helpers.rs.
- Model drawing helpers, partial ports (crates/mgrr-game/src/model_draw.rs): 0x00A11250 only the alpha fade-step tail is ported (rest touches engine state); 0x00A12750 only the shadow-record sizing is ported (allocation is engine); 0x00A15BC0 only the palette flip is ported (remainder uses engine/D3D calls).

### Engine effect requests (fx/request.rs), all 17 translated 2026-10-15
Ported in `crates/mgrr-game/src/fx/request.rs`: owner entries, pack ids, start planner, matrix builders, constructors, frame ratio, plus the start wrappers below. Engine callees are returned as values or passed in as closures (each is its own row):
- 0x00E002F0: `plan_entry_start` gives the 0x009CF0E0 pre-call flag (+0x100 == 0) and the 0x00F41B10 argument list, or None when slot handle != -1 (warn DAT_016CA620). `entry_started` gives the follow-up calls: 0x009CE390(p1,p2,key,p3), then the speed record {p1,p2,key} for 0x00932C20 under handle p5. 0x009CF0E0's own effect is not decompiled here.
- 0x00E00C50 / 0x00E01AB0: `object_pack_load`. Class 0x5xxxx ids are skipped (0x009F9420). "eff" missing means no load. 0xFFF warns only. Otherwise 0x00F4C130 runs if the name lookup 0x009F8EA0 succeeds.
- 0x00E00F00 / 0x00E01BB0 / 0x00E01C40: `est_table_name` ("NNN.est" / "NNN.sst" from id/1000, id%1000) with `est_table_exists` / `model_est_table_exists`. The exe's lock is left to the caller. DEVIATION: ids >= 2000 have no name, whereas the exe reads past the 2-entry table.
- 0x00E01540 / 0x00E015D0 / 0x00E01F10: `room_start`, `room_start_at` and `room_object_start` (object +8). Pack = room + 0x1000. The matrix is scale (+0xA8), plus a position through 0x00E01020.
- 0x00E02240 / 0x00E023A0: fresh default request owned by the model (bone -1), scale 1.
- 0x00E028C0 / 0x00E029D0: the caller's request, which gets the model as owner only when it has 0 entries.
- 0x00E02CD0..0x00E02D70: the same four calls on the object's +0x4F0 model. The pack is 0xFFF for a null model or no 0x00A7C800 object; there is no +0x4F0 check, unlike 0x00E01B50.

Engine: effect resource manager, port notes (fx/pack_manager.rs). Left documented: 0xF4AA90, 0xF4AB60, 0xF4AC40 (pool and device resource creation), 0xF498F0, 0xF4B160, 0xF4B330 (archive vtable / file iteration and register functions), 0xF4B9A0 (archive open and loaders). F49A20 / F49D20 (clear event files) are bookkeeping folded into EventFiles::default(). Negative ids in find() are treated as not found (the exe indexes out of range).
- 0x00B901D0 (Raiden pair setup, partial): only the +0xA71 byte and +0xAEC bit 17 selection by +0xA40 is ported (raiden_inputs::pair_flag_setup); the garbled iStack_20 written to +0x58C/+0x57C and the engine spawn calls are not ported.
- 0x00B90310 (translated, batch 12): engine_math::turn_root_toward. No turn when |target - root position|^2 <= 0 (PTR_0163B564 = 0.0) or |up x d|^2 <= 0.001 (0x0163DAFC); the decompile's write of the cross product to root +0x40 is a stack-local artifact (the position is saved and restored). The flag x `vtable +0x24` scaling of (rate, max) is left to the caller.
- 0x00B93330 (translated, batch 12): player/vr_wall_check.rs as a cast half (`wall_cast`: delta = front point with y = 0, all four lanes x 10, filter (group<<16)|3, radius 0.5, none with DAT_01BEA090 bit 31) and a result half (`wall_result`: kinds 0x1A..0x1C give yaw atan2(nx, nz) of the flattened normal, zero length -> (0,1,0), and +0x26C0 = horizontal distance; otherwise the stop call when +0x26A4 is latched, no bit 31 and the VR controller exists). The cast 0x0090FB00 / query 0x00907640 and the effect calls 0x005D7710 / 0x005D75A0 stay with the caller.

- 0x00B34920, 0x00B34B10 (translated): gate predicate and the spawn call in em0010/b3_helpers.rs. B34920 registers a Zandatsu target through 0x00C59410 (handle +0x4F0, bone -1, zero offset, 1.0, 1.5, pi, pi/4, 0x1001, 0); B34B10 calls 0x00C593A0 (handle +0x4F0, bone -1, zero offset, 2.5, 1.5, 0x24, 8).
- 0x00B32C90, 0x00B32D90, 0x00B33170, 0x00B33010 (partial): only motion choice (and the attack timer of 0x00B33010) ported; the step machine's motion starts, blend and vtable calls are engine-bound.

- 0x00B2E2D0 partial (b2_helpers.rs): slot swap, kind-2/3 stores and the 0x19D0 timer are ported; the handle releases and the 0x00EAA6E0(10.0) call are engine calls.
- 0x00B2FD20 partial (b2_helpers.rs): the 0xDD8 flag, the 0x1ADC..0x1AF8 clear and the notify gate are ported; the surrounding engine calls are not.
- 0x00DDEFE0 (partial): Euler lerp; needs the Euler to quaternion converter (0x00DDB6B0, other orders) and the slerp that are not decompiled in this group; the dot threshold is 0.999 (0x0163E0C0, double).
- 0x00DDF530, 0x00DDF620 (partial): rotate about an axis around a pivot; the pivot scale is -1.0 (0x016C4358, double) but the matrix composition order is not verified.
- 0x00DDFFF0, 0x00DE0190 (partial): Euler angles from a scaled matrix; the three row lengths are known, the atan2 operand pairs are not fully traced.
- 0x00DE28E0 (translated, batch 12): engine_math::rebuild_matrix_euler; operands traced: x = atan2(m6/sz, m10/sz), y = asin(-m2/sz), z = atan2(m1/sy, m0/sx), rebuilt in order 5 (the mixed row lengths are the exe's).
- 0x00DE05B0 (partial): look-at variant (thunk of 0x00DE01A0); the existing camera_core::look_at is 0x00DB6410, not this one, and the degenerate fallbacks are unchecked.
- 0x00DE13C0 (partial): nearest equivalent Euler; only order 5 is in animation motion::quat_to_euler_near, the other orders are unchecked (equivalent triple itself is engine_math::equivalent_euler).
- 0x00DE19D0, 0x00DE1CE0 (partial): point to segment distance; camera_steer::dist_segment matches the normal case, the degenerate-segment branch (x87 operands dropped by the decompile) is unverified.

- 0x00B30650 (Em0010 timed pose): partial; the target-follow easing of +0x50 (a8c760(10) block) and the init offset rebuild are engine-side, only gates/timers ported.
- 0x00B309C0 (Em0010 pair-slot request): translated; the 0x00B30A60 branch was read and mirrors the 0x28 path with slot 0x29 (JP taken when angle² > (π/2)²).
- Sam 0x00417250: only the run gate is ported (helpers41::reticle_gate); the position/effect call (y +1.2) is not.
- Sam 0x00418280: init ported (helpers41::init_fields) except +0x127C/+0x128C/+0x129C/+0x12AC, which the exe copies from an uninitialised stack local.

Sam set-up/thinks gaps (r00-fix2): 0x41D210 spawn pose copy and string compare are engine side; 0x41DC50 and 0x420530 port only the flag/counter decisions (virtual calls and the 0x41DC50 sub-phase writes not verified); 0x41EC40 sub-phase branch values (3000) and table read order not re-verified; 0x41F500 only the low-HP test (effects are engine); 0x422050 only the tail after the motion switch (case 1 falls into case 2 in the decompile, unclear). 0x4229C0/0x422DB9 left: decompile uses unaff_retaddr/in_ST0 for its parameters.
- 0x00B356F0 partial (b38_steps.rs): step machine ported; the wall-check gate (vrWallCheck ray, notify 9, +0x19C4=0) is not, ray end points are garbled in the decompile.
- 0x00B3D300 and 0x00B3D190/0x00B3DA70 (b38_steps.rs): engine matrix transform of the local move vector and the vt calls are returned as flags for the caller.

- Sam 0x0042DFF0: step 3 position advance has an uninitialised fourth lane in the decompile; xyz lanes only.
- Sam 0x0042E3D0: only step 0 ported.

- Sam `Em0020` 0x00431610 (partial): the second `+0x12B8` store path reuses a value left over from the first path; the port follows the condition as read, not verified against the exact register reuse.
- Sam `Em0020` 0x00431700 (partial): `+0x107C` and `+0x11EC` are stored from an uninitialised local (value unknown); the parent-read fields `+0x12CC`, `+0x10D8..+0x10E0` stay with the caller.
- 0xB3FC40 (partial): hit-point copy, state-0 request and flag effects ported (em0010/b3f_request.rs); the 0x10000 kill-flag tail (vt 0x358, bone-array loop, three 0xAC85C0 calls) is not ported. Call targets in the +0x4AC==1 block should be re-verified.
- 0xB45FD0 (partial): foot-dust gate, ground-ray endpoints and hit position ported (em0010/b45_misc.rs); the engine calls (0x4039A0, 0xE03080, 0xE00B40, 0xA8C930) are not ported.
- Em0010 0x00B4CF00 (partial): the motion speed argument comes from an x87 RNG call (0x00DDE300 with 0.8, 1.2) whose result is not modelled; step logic not ported.
- 0x00B33200 (b2e_actions.rs): partial; the object argument of 0x00A93B70 is taken from +0x7B0 as an input and the class of that object is not modelled.

- 0x00B2A660 partial: only the two kick vectors are ported (`b29_vtable::kick_vectors_b2a660`); the held-object calls need engine state.
- 0x00B2B880, 0x00B2B8C0, 0x00B2B900, 0x00B2BCA0 translated: `0x00A9E290` call now carries the full (name, 0, 0, 1.0, 0x8000000, 0, 1.0) argument list.
- 0x00B2B350 stays documented: D3DX vector maths on a parent object, not ported.
- 0x00B4B4B0 (em0010 b4b_steps.rs): end test is a parameter; teardown calls before request 0xA0005 not ported.

- 0x00B5CCC0 (Em0010 hit intake) left documented: long float/engine-call body with unresolved constants (DAT_0163d154 etc.) and unmodelled critical-section use; needs its own pass.

## Em0010 b37_request.rs gaps (0x00B37C80..0x00B3BE10)

- 0x00B3B6F0 partial: `Em0010_Box` spawn and `CardboardSlashSlot` allocation (0x00DD3500, 0x00D89EC0) not ported.
- 0x00B3BC30 / 0x00B3BD20 / 0x00B3BE10 partial: only the spawn parameter block is ported; the tail calls (0x00A7C8A0, 0x00A9E290, 0x00AC80A0, `param_3 * [0x0163BB98]`) have no documented helpers.
- 0x00B37F40, 0x00B380E0, 0x00B3A660, 0x00B3A940 stay documented: pure engine glue (bullet/magazine/RPG/hammer spawn through undocumented 0x00A7C7F0/0x00A7C960/0x00A82090 helpers).
- Em0010 0x00B4D490 (partial, b4c_startup.rs): only the arc height and the middle control point are ported (`curve_ctrl_b4d490`); the normalised tangents (zero-length fallback (0,1,0)) and the 8-point array passed to 0x00A5E090 are not, because the stack layout decompiles badly.
- Em0010 0x00B4F530 (partial, b4c_startup.rs): only the hit-handler prelude is ported (`hit_pre_b4f530`: kind filter, +0xDD4/+0xDD8 stamps, damage zeroing, result flags 1/0x8001). Not ported: kind 0x92 armour stripping, the _EFD/limb mesh hides and +0xDDC bits, the counter/guard and random-dodge branches, vt+0x30C damage, the death request 0xB0000 and the 0xB39F00 request tail.
- Em0010 0x00B50E00 (partial, b4c_startup.rs): the countdown list (`TIMERS_B50E00`, `countdown`) and the +0x1B60 mapping (`alert_b50e00`) are ported. Not ported: the early returns (0x1BEA070 global, +0x19B8, +0x19C8), the look-target priority scan (+0x1ABC/+0x1AC0) and the +0x1948 ground counter.
- Em0010 0x00B522F0 (partial, b4c_startup.rs): only the limb flag to part-name mapping is ported (`limb_b522f0`). Not ported: the attacker state copy, hit-record flags 4/7 (+0xDD4 bits 0x40000000/0x20000000) and the 0x00B4C530 tail.

### Em0010 helpers (0x00B2E1C0..0x00B34C00) gap notes
- 0x00B2FEC0: `enemy/em0010/b2e_helpers.rs::fall_step_b2fec0` ports the whole step: flag/vt+0x220(5.0), the 0x00D46690 failure report and vt+0x34C, the 0x00AA4080 motion constants (2/15, 1.0, -1.0), +0x928 = 0.15, the per-frame 0x00AC80A0, curve sample into +0x924/+0x50/+0x58 and yaw atan2 into +0x94, and the completion copy. The 0x00A581B0/0x00A585A0 curve maths are engine-side inputs. +0x58 is buf[2] of the sample (stack -0x14); +0x50 comes from ESI in the decompile, read as buf[0] (inferred).
- 0x00B342F0 (partial): `wall_check_req_b342f0` ports the request record (name, flags, kind, mask, arg). Missing: the probe start/end vectors (D3DXVec3TransformNormal results plus register inputs).
- 0x00B4B1F0 (partial): `enemy/em0010/b4a_legless.rs::step_b4b1f0` ports the motion, the +0x894 write, the Y-rotated forward move of +0x50/+0x54/+0x58 and the 0x10000028 request. Missing: the add into the +0x5C lane, whose source is an uninitialised stack value in the exe.
- 0x00B334C0 stays documented: spawn glue with nothing portable.

### Em0010 leftovers gap notes
- 0x00B47D30 translated (`em0010/b47_armor.rs`, `step_b47d30`): held-weapon break. Prologue vt+0x1D4(1), +0x168C=1, +0xDD4|=2. Steps 0/2 pick the motion from `+0x4B0` class and `+0x618==0xB0006` (step 0: 0x335/0x34A/0x34E, alt 0x345/0x353/0x357; step 2: 0x337/0x34C/0x350, alt 0x347/0x355/0x359; the class ids reach the second switch in EDX across 0x00B34D30). Step 0 also does the `+0x764` 0x008E0AE0(0) call, held 0x00A95EE0(0), 0x00AC48E0 or 0x00B354B0(3,1), 0x00C1A1C0 on 0x01C78CB0 with +0x4F0/+0xB9C, clears 0x364 bit 20, 0x00B3A8D0 when +0xDDC bit 0x8000. Step 1 sheds all armor on trigger 0x1F; triggers 0x19 fire vt+0x358(0x104, this+0x1220) (step 3 only with +0xA50). On motion end: request 0xB0004, +0xDD8|=0x800000. Tail: 0x8E0AE0(1) or the held pose copy (0x00A8CE90 offset rotated by the held matrix, yaw wrapped by 0x00DDBA30).
- 0x00B2E150 stays documented: thunk of the base-class init 0x00ACE740 (type casts, motion tables, copy from a parent object); engine glue.
- 0x00B48420 translated (`em0010/b47_armor.rs`, `step_b48420`): steps 0-1 play 0x33D (step 0 sets 0x00A92F90 object +0x280 bits 1/4 by class 0x20170 and the two 0x00E26E90 results, +0x940/+0x944=0, vt+0x64 on 0x00C1B9A0's object, +0xDD8|=0x4000), advance on motion end; steps 2-3 play 0x33F and on end run the `+0x764` 0x008E6D00 / 0x008E49E0(1.9) / 0x008E4780(0.5) calls, 0x00B2B450, and either request 0xB0002 + 0x00B354B0(0,1) or (+0xDD8 bit 0x1000) step 4 + 0x00B2F010. Armor triggers: 0x37 both legs, 0x36 right arm + 0x00B35070(0x49,1,1), 0x35/0x1F everything. Per-part shed (mesh hide 0x00AC94E0, vt+0x358 effect from the 8-entry table 0x149..0x151 or the 0x20170 ids 0x154..0x158, 0x00AC9420 EFD, 0x00AC8DD0 limb name, +0xDDC bit) and the once-only 0x15B effect latched by +0xDD4 bit 0x1000 are shared with 0x00B47D30. Tail: trigger 0x1C releases (+0x940 latch), else the held pose copy unless 0x00AC82F0 (sets +0x944).
- 0x00B388B0 / 0x00B388C0 (replaced): byte-identical thunks of 0x00B32100 (`b30_helpers::b32100`).

### cEm0010Magazine and weapon objects gap notes
- Ported in `enemy/em0010/magazine.rs`: 0x00B2B6A0 (startup), 0x00B2B770 (teardown, thunk of 0x00ACA650), 0x00B2B780, 0x00B2B790 (follow the gun, bone-3 matrix and lanes copy), 0x00B2DD90 / 0x00B2DDD0 / 0x00B2DF80 (Em0010WeaponShield update, post-update with ground test, held flag), 0x00B2DE70 (drop), 0x00B2DFE0 (Em0010RPGBullet startup), 0x00B2E050 / 0x00B2E0B0 (idle and fall actions), 0x00B2E160 / 0x00B2E190 (identical end-on-group-event bodies), 0x00AB7C10 (Behavior base destructor).
- 0x00B2DED0 (translated): vt+0xD8(1); with a live voice (`+0x7B0` non-null, vt+8 non-zero) the voice's vt+0xC8 gets the front point from 0x00A925A0, bone 0's `+0x40` block (`0x00A12210(0)`) and 0.
- 0x00A925A0 (translated, `front_point_a925a0`): builds a point, not a matrix: the forward (0,0,1) goes through the euler-order-5 rotation of the angles at `+0x90` and then the 4x4 at `+0xB0` (both as direction transforms), and the position at `+0xE0` is added.
- 0x00ACA6B0: matrix, flag and child-lane copies are ported with a Frame model here; the full function, tail included (`0x00A17A40`, the `+0x7B0` proxy, the `+0x7B4` / 16 `+0xA0C` bodies), is `obj_base_ac2::PartsModel::pose_follow` (translated). The exe copies from unchecked bone pointers; the port skips unresolved bones (DEVIATION noted in code).
- Not read: the strings at 0x0163B5F4 (idle motion) and 0x0163B604 (fall motion); only their addresses are passed on.
- 0x00B2E150 and 0x00B334C0 stay documented (engine glue, see above).

### Event-QTE execute plans (port, `player/event_qte_plan.rs`)

The 20 execute states are ported as ordered effect plans (`Effect` lists from `run_generic` profiles and the one-off `run_bf9730`, `run_bfb920`, `run_bfc480`, `run_bfca80`, `run_bfd870_bfdf60`, `run_bfe5e0`). They are not wired into the controller: the engine calls (camera, HUD, slow motion, child state) have no ported counterparts yet. Gaps: 0x00BFD870, 0x00BFDF60 and 0x00BFE2D0 are `partial` - their end-block tails (0x00DA8810/0x00DB3E80 arguments, cast-target placement, the +0x378 setter near 0x00BFC7B0) were read only roughly and need a second pass against the decompile.

### Raiden pass: energy gain, thrown weapon, parkour executes (r00-blade)

Ported in `player/energy.rs` (0xBD9F60 fuel cell, 0xBDA2B0 plain gain, 0xBDA2D0 current energy),
`player/thrown_weapon.rs` (Sai flight 0xBDC370, hold-charge 0xBDC120, reset 0xBDC2A0, glow
0xBDBFD0/0xBDC060, weapon effect kind 0xBD9220/0xBD9360, Ripper exit 0xBD9590) and
`player/parkour_executes.rs` (0xBDC910, 0xBDC9E0, 0xBDCEA0, 0xBDE5D0, 0xBDE790). Engine calls
(effects, motion restarts, handle lookups, stick-yaw, basis transforms, shared tail calls) are
returned as request values; the flight direction epsilon `[0x0163B564]` is a parameter.
Partial: 0xBD9460 (array-of-64 constructor, sub-ctor 0xBBCC50 not decompiled), 0xBD9E50 (only the
effect id and `%4` gate are ported; the effect spawn is engine-bound), 0xBDA8A0 (engine-bound),
0xBDC0F0 (frame step stored; the three engine refreshes 0xA92FB0/0xBC8A30/0xA9D2F0 not ported).

### Collision factories, state machine nodes, free-run params, physics jobs, area shapes (0x00D7DF90..0x00D908F0), ported 2026-10-18

| Addresses | Port | Notes |
|---|---|---|
| `0x00D7DF90`, `0x00D7E080` | `collision_factories.rs` `create_sphere` / `create_mesh` | alloc 0x530 / 0x520 from heap `DAT_01B7C0B8`, `0x00D7C050(obj+0x110, p1, p2, p3)`, `CollisionSphere` / `CollisionMesh` vtable, setup `0x00A6B210` / `0x00A6B960`; null on a failed alloc |
| `0x00D81E90` | `collision_factories.rs` `set_slot_flag` | slot > 0x3F logs `DAT_016C1B60`; finds the `DAT_01DC538C` entry whose `+0x3024` is the owner; slot word `entry + (slot*3+3)*0x40` gets bit 27, then bits 29 + 31 set (on) or cleared (off). Meaning of the bits not found; only caller seen `0x008DCE10` (0x109, 4, 1) |
| `0x00D821A0`..`0x00D82F40` (17) | `player/state_machine.rs` | state machine nodes, node list (fixed 32-entry array → `Vec`, deviation), factory, context |
| `0x00D82FF0`, `0x00D83290`..`0x00D83770`, `0x00D85060`, `0x00D850D0` | `player/freerun_params.rs` | free-run parameter block (83 defaults, 81 keys, group "root"), flag reader, jump-angle search (60° → 0°, fail 0.7853982), activity axes, record head / clear. The return flag of `0x00D83770` / `0x00D836D0` reads as "value found" |
| `0x00D89A90`..`0x00D8A1D0` (7) | `physics_jobs.rs` listener registry | notify / notify_key / remove / add / remove listener. Partial `0x00D89EC0`: the pushed value and the `vt+0x4` receiver are register-mangled, read as the listener being added |
| `0x00D8B330`, `0x00D8BC00` | `physics_jobs.rs` pool release | |
| `0x00D8B460`, `0x00D8B4A0`, `0x00D8B4E0` | `physics_jobs.rs` `CutBudget` | the cut-memory gate (`DAT_016C2644` is the "not enough memory to cut" message) |
| `0x00D8C550` | `physics_jobs.rs` `request_cut` (partial) | builds the request behind `CutHost`; the `+0x4F0` fallback is a host call |
| `0x00D8CBF0` | `physics_jobs.rs` `submit_job` (partial) | −1 without a job array / free slot; the success return is EBX, lost in the decompile; the port returns the allocator handle |
| `0x00D8D620`..`0x00D908F0` (18) | `area_shape.rs` | area shape reader and point-in-shape test (`0x00D90100`); kind 3 segment distance and kinds 6 / 7 go through `AreaShapeHost` |
| `0x00B89800`, `0x00B8A1D0`, `0x00B8A620`, `0x00B8C170`, `0x00B8C2B0`, `0x00B8C600`, `0x00B8C630` | `player/controller/blade_resets.rs` | engine calls through `RaidenHost` in exe order; the work's reset block is `WorkBlock` (words 0x62..0x127); `0x00B8C170` takes no lock (deviation) |
| `0x00B94C10`, `0x00B94D20` | `controller/blade_resets.rs` `hard_reset`, `slot64` | share the Blade Mode / free-run parts with `0x00B8C170` / `0x00B8A620` |
| `0x00B8DAA0` | `controller/blade_resets.rs` `viewray_filter` (partial) | the hit filter after the cast; the cast itself (layer 4, mask `layer<<16 \| 6`) is the caller's |
| `0x00B8DE70` | `controller/blade_resets.rs` `weapon_mesh_bits` (partial) | the nine `0x00E26E90` results are inputs (arguments not resolved) |
| `0x00BF6DA0` | `controller/blade_resets.rs` `missile_run_step` (partial) | `+0x948` blocked counter, retarget after 5 blocked frames; the first retarget test's two handle reads are host calls |
| `0x00C1CEE0`, `0x00C1D9B0` | `controller/blade_resets.rs` `set_e8`, `Record3C::assign` | |
| `0x00B2F240`, `0x00B79DF0`, `0x00B79E00`, `0x00DA4FF0` | `controller/blade_resets.rs` `empty_slot_event`, `clear_view_slot` | three empty slash-slot virtuals; the direct-view slot clear |

### Batch 13: Raiden misc rows (2026-10-19)

- `player/engine_helpers_b13.rs`: 0x008774A0 / 0x008B86A0 (class test, result unused, then `0x00B7AB30(+0x524)`), 0x008AAA30, 0x008A5FC0 (slot 6 / bone 0x700), 0x0088FAA0 / 0x008C23E0 list build, the 0x0089C390 / 0x008CE550 gut pick (the LAST gut with entity, object `+0x690` 0, model and dist² <= 100 wins; the yaw difference `0x00DDBA30` is computed and discarded, so it is not a nearest pick), 0x00E087F0 (light list; the existing `node_step` had the `+0x24` hold outside the `+0x1C` test, fixed), 0x00600000 (7 pod bullets: id 0x3B005, words 5..8 = 30/150/30/0xA00, word 9 = `+0x8E8`, BulletId 0x81, kind 6, speed 0.1, range 800), 0x00602820 (impact wave op order).
- `player/raiden_b13.rs`: 0x00BE8330 `+0xAB0` switch and `0x00C1BD80` gate (`word & 0xF`), `0x0085C0E0` game state; 0x00BC2E10 refill; 0x00BC3370 gates (`DAT_01BEA060 & 0x6A000000`, `DAT_01BEA070 & 0x200000`, mode 2 in Blade Mode); 0x00BC3690 mash-out timers `+0x2BA8..+0x2BB0` (−5 per press `+0xCFC` / `+0x2600`, reset 6, `vtable +0x30C(1,0)`, `+0x38C` with life < 1; 30-frame fade); 0x00BDA230 mode-5 unscaled branch; 0x00BD9E50 / 0x00BDC0F0 / 0x00BD9460 (+ 0x00BBCC50 fill loop).
- Missile run handles (listings): current `+0x3EE8`, previous `+0x3EEC`, next `+0x3EF0` (`0x00BEC070` writes next). 0x00BF6B80's first retarget needs phase 3 and `+0x920 >= 2` (the old chooser had `> 2` without the phase; fixed). `0x00B8FC60` reads a handle not resolved here; 0x00BF6DA0's ">4 blocked" retarget handle is inferred to be next. Full ports: `raiden_b13::missile_input_3d` / `missile_input_3e`; `controller/blade_resets.rs::missile_run_step` still has the unresolved-handle version.
- 0x00C064C0: push-out sweep (`+0x3B64` and `+0x3B68`: sweep pos − `+0x900` on proxy `+0x764`, tol 0.01; blocked → place, drop probe −0.2, y from its end, proxy `+0x124` = 0; `+0x3B68` cleared), decay `_CIpow` bases: `+0x1020` 0.7 (`DAT_0163DEB0`), `+0x10B0` 0.96 (`DAT_01640848`), the knockback decays every frame (fixed: was only inside the windows), debug hit stops: motion flags 0xE / 0xF / 0x10 → `0x00B7AB80(2.0, 0.01 / 0.05 / 0.1)`.
- Duel chooser window (settled): `0x00C0AD40` passes the config [0,0,1,1,1,1,1,0,1,1] to both `0x00C070A0` calls; words 4 / 6 set make the chooser's window motion flag 1 (or flag 0x18 with `+0x39E0`), and under `DAT_01BEA090 & 0x10` a closed window returns before the presses are read. So the duel's `0x7B` re-entry is only inside the bit-1 window, not at any time.

### Batch 13: Raiden body states (raiden-states-3)

- `0x00C070A0` under Sam's duel reads the presses only inside the caller's window
  (config words 4 / 6: motion flag 1, or 0x18 with `+0x39E0`); `0x00C0AD40` now runs
  live as the duel attack's input (`ExeInput::C0AD40`).
- `0x00BC9C70`: the 27-unit list it tests first holds `0xA4` and `0xA5`, so its later
  `0xA4` / `0xA5` branches (units `0x3B`/`0x40`, `0x3C`/`0x41`) never run.
- `0x00BCA750`: the Idle's requests (parkour 0x32, dash-or-idle 0x19, turn 0x4B, and
  `+0x5080` = 1) run only with none of layers 8..11 playing and `+0xB74` set, or with a
  window of one of them open and the stick past the walk limit, and `+0x24` != 5. The
  run button up and the stick past 400: states 0x16 / 0x15 (100) from the analyzer
  records (context `+0xC0` `+4`: `+0x384`/`+0x388`, `+0x234`/`+0x238`) within twice the
  proxy radius plus the proxy's `+0xFC`. The Run execute `0x00BE09A0` asks the same
  (0x16 only after 1/6 s, `0x0163D214`).
- `0x00BDEB40` (high over) reads the stop records only past 0.1 s (`0x0163B728`); the
  anyway jump (`0x00BDCC40`) always, and may land after 1/3 s instead of 1 s.
- Typed ports: `player/raiden_body_states.rs`, `player/raiden_high_jump.rs`.

### Body states wired live (b13-raiden-wire-3)

- `0x00A9F760(n)` / `0x00A9F7D0(n)` take a map id: "layers 8..11" are the dash's stop
  units 8..11 (`6014`/`6015`/`603C`/`603D`). `0x00A9F7D0` is the unit's cancel window:
  `cancelStartFrame` < 0 → none; `cancelValidFrame` < 0 → the frame past the start
  (`0x00A95140`), else start..start+valid (`0x00A94F00`). Live on the base layer's unit
  (`Controller::unit_id`, `controller/body_wire.rs`).
- The Idle's height records: the analyzer's records are 0x70 apart from its base, so
  `+0x384`/`+0x388` = record 8 (middle cat leap) valid / distance, `+0x234`/`+0x238` =
  record 5 (low obstacle); `+0x24` / `+0x94` = records 0 / 1 `+0x24` (long / short cliff
  in range: the high jump's stop records). 0x15 = LowOverJump, 0x16 = MiddleCatLeap
  (`0x00B91CC0`). `0x008E28A0` (cinfo `+0x5C`, 0.05) is the reach term.
- `0x00BB8D00(prio, a, b)`: Dash (10) with the stick past the walk limit and the run
  button, else Idle (0x11); `a` drops the Idle request, `b` a request of the caller's own
  state id. The Dash execute calls `(0x19, 0, 1)`: a released run always asks Idle, whose
  enter `0x00BAB310` has no stick branch (the port's NinjaStop).
- `0x00BDD4E0` (`player/raiden_dash_execute.rs`): the gear-up count (`+0x44` to 100
  frames, gear += 1, `+0x48` 1 s, `+0x50` cleared; only with `+0x50`, the run held and
  `**(+0x5070)` 0), the release (`+0x38` 1/6 s, `+0xB4` += 1/60 held, past 1 clears the
  `+0x98` / `+0xB0` latch), the lean (threshold, ±`+0x54`, 0.2 × `+0x910`), the post-slash
  timer (`+0x90`, frozen while `+0x1078` is 5, `+0x2C00` sheathes) and the slash tree
  (`0x29A`/`0x29B` alternating on layer 4, `0x146` on 3 for a fresh one, `0x4D` + hips on 5,
  an ended slash without a press → `+0x90` 2 s). `0x00A94DB0(id)` = the unit's handle is
  no longer active (`0x00A94CE0`); `0x00A8C760(1)` = `+0x790` flag bit 1.
- Free-run Idle → walk / run (b13-raiden-parkour): the Idle's requests set `+0x5080`;
  the machine runs in the post-update (`0x00BBDEC0` → `0x00D82A20`), the action input
  `0x00C07A90` in the main update, so the next frame the input's tail (`+0x5080` →
  `0x00B8A620`, `vtable +0x388(0)`) ends the free run; `Pl0000`'s idle input starts the
  walk / run. `0x00D82980(n)` (`0x00D827E0`) walks the active states and their children
  `+0xC` / `+0x10`: 8 is the body root of `0x00B8A510`, active under both the Dash (10)
  and the Idle (0x11). With the run and stick held `0x00B8A4C0` passes on `+0x40CC`, but
  the `+0x5080` test still leaves; the port keeps the body machine's own Dash request
  (`Act::NinjaRun` at once; the exe goes through `Pl0000` idle → `0x00B8A510`).
- Activity `+0x4254` / `+0x4250`: `Pl0000 +0x4250` is the `FreeRunActivity` object
  (`0x00D85160`; `+0x14` its `StaticArray<Info,30>`, records at `+0x18` = `+0x4268`);
  its `+0x4` / `+0x0` are written only by the ledge-edge probe `0x00D87F90` (0 at the
  start, 1 with the signed distance): `freerun::Analysis::edge`, now live in the Idle /
  Landing / Dash hip tests. The reach term: `0x008E28A0` returns `m_keepDistance`
  (`+0x5C`) of a default `hkpCharacterProxyCinfo` (`0x01269700`) = 0.05; the live
  proxy's own keep distance in the same slot is 0.02 (`0x008E8420`). Both stand.
  Slash vetoes: `DAT_01BEA094 |= 0xC0` only in phase p740 (`0x00D68EE0`: P740_START /
  ARMSTRONG / QTE), so 0 in R-00; `0x444` = event (2, 0x444, phase 0) playing
  (`0x00E678D0`, `0x00E7A6E0`; `0x00932720` is a stub returning 0).
- High jumps live (b13-raiden-parkour-2): `controller/high_jump_wire.rs` runs
  `raiden_high_jump` enter / update / execute (`0x00BA8CD0` / `0x00BAB090`, `0x00BC9690`
  / `0x00BCA620`, `0x00BDCC40` / `0x00BDEB40`): the Landing request from the update
  (no step-direction test), the let-go by the proxy's falling velocity (last frame's
  flight step), the end by `0x00BB90C0` (`parkour_end_check`). Not traced: the proxy's
  `+0x1C0` / `+0x1CC` (kept, 0), `+0x490` (phase 0x710 bodies), `0x008E0C00(+0x560)`.
  Inferred: `0x00A95270(0xB5, 8)` once per jump; `+0x170` / `+0x174` the parkour turn.
- Short cliff (b13-raiden-parkour-2, `player/raiden_short_cliff.rs`): hops blend 1/30 s
  (`0x00A95F70`), from the update 0 when the new hop continues the last (`0x00B824B0`:
  same unit, or up `0x82/83/87/88` / down `0x84/85/89/8A` keyed by a second hop);
  `0x00BB9020` releases unless the run button is held with the stick past the walk
  limit; the end asks FreeFall (off the ground, no ground within `+0x160`), Dash / Idle
  (0x32) and the parkour kind (100, last: it replaces FreeFall). The HighJump and short
  cliff executes end with the foot-effect tail (now in `foot_effects`).

### Tower, short cliff, Sai (b13-raiden-rest)

- Tower run `0x00BA5250`: `0x00AA4080`'s last argument is the playback speed, 1.2 for
  `0x4B2` / `0x4B4` (the tick's motion rate). The integrator `0x00B7ADE0` runs for `0x3A`
  as for `0x38` / `0x39` (`vtable +0x33C` true outside `0xE8` / `0xE9`): the fall
  `+0x8A8` = 0.3 along the up vector, held on the face by the landing test. Step 2 also
  clears bit 0 and sets bit 2 of `+0x118C → +0x280` (not modeled).
- Tower brake `0x00BA48C0` step 0: `+0x3EAC` (70°) and `+0x3EB0` (0.8) are written and
  never read (instruction search over the exe); `+0x13FC` = 1 is read only by the sheath
  visibility `0x00B8A740` (and set by `0x00B7D090`). The tower jump `0x00BA4EC0` sets none
  of these.
- Short cliff: `+0x4170` = 1 from the enter `0x00BB14D0`; the update `0x00BCC5F0` clears
  it at motion flag 0x1C (`Flag0` bit 28), so the free-run input `0x00C07A90` (it runs
  under every parkour state) takes a jump press late in the hop (jump 4 → 5). The exit
  `0x00BB16F0` restores the proxy gravity, clears `+0x4170`, the turn parameters and stops
  the hop's handle. Ported: `controller/tick.rs` (`CliffWork::lock_4170`). Not resolved:
  `0x00A96070(hop, 0x4000, 1)` (a motion flag word; meaning of 0x4000 not traced).
- `GetMoneySlotPl0010` `0x00B79D80` / `0x00B79D90`: both are a bare `ret` (nothing to port).
- `cPl0000SaiWeapon`: constructor `0x00AAF280` (base `cPl0000Weapon`, fields `+0x8A0`,
  `+0x8A8`, `+0x8B4` = 0), class info `0x00AAF310` → `DAT_01BE9DD0`; no code xref to the
  constructor (created through the class-info factory). The port has no sub-weapon
  equipment or Sai spawn, so `sai_update` (`0x00BEC5A0`) and its handlers
  (`0x00BA5E90`, `0x00BA65D0`) have no object to tick yet.

## Small free functions / engine helpers 0x00445xxx..0x0051Cxxx ported (batch 13)

The 114 `documented` rows of "Small functions: free functions" and "Engine helpers and
small object functions" (descriptions in `docs/re/r00_level.md`):

- `small_obj_helpers.rs`: the 0x148-byte attack description (`0x00445DB0` defaults, copies
  `0x00448F50` / `0x004ADF40` / `0x004AB4B0` = `Clone`), the 0x18 record, the ray-cast
  request (`0x00468970`) and ray step (`0x0048AAF0`), the fixed 1/60 updates, `Ba0120`
  flag clear / stop (`0x0049CF50` / `0x0049CFA0`), restart words, teleport request
  (`0x004FEDE0`), bone-or-root, attach link release / remove by id (`0x004B53D0` /
  `0x004BDF70` on `AttachRec50`), BehaviorEmBase defaults.
- `enemy/soldier_partner.rs`: request with partner (`0x004E14D0`), partner release /
  break-off, hit flag words and the partner-variant hit reaction (`0x004E5AA0`). Listing
  check: the reaction's flag word is a local cleared at entry (0x40 with hit flag
  0x10000) and `0x004E2700` leaves EDX alone, so `+0x198` gets `extra | 1`.
- `player/qte_mash_event.rs`: the QTE event objects `0x0046E870` / `0x0046EC90` /
  `0x0046ED30`. Correction to the note: the count may go below 0 only from frame 35
  (`0x00B7C970` is Raiden's life `+0x870`, not a mash count).
- `default_virtuals.rs` / `small_free_fns.rs`: empty bodies, `FLD1` (`0x0059FA90`),
  getters `+0x870` / `+0x390`, forwarders to slots `+0x34C` / `+0x3F0`, `+0x350` counter.
- `replaced`: empty virtuals, singleton getters, thunks, discarded handle lookups, the
  0x70 / 4-byte list allocators, the caution manager destructor, the array erase
  (`Vec::remove`); `middleware`: the two null-checked sound forwarders.
- Not wired: the port has no objects running these QTE event classes or the partner
  soldier yet; the helpers are pure ports with host traits.

### Batch 13: game system 2 / main loop / object handle rows

| Address | Status | What |
|---|---|---|
| `0x00A4D610` | translated (`main_loop_flags.rs`) | run `0x00A4C980` when the word's 0xF00 bits are set |
| `0x00A4D630` | translated (`main_loop_flags.rs`) | effect system active: 0 while `0x00C1D6D0`, else bit 1 of `+8` |
| `0x00A4F560` | translated (`main_loop_flags.rs`) | game update step: job lists (pause bit 0x2000 of `DAT_01BEA064` around them), pause enter / tick steps, `DAT_01BEA060` 0x8000 follows 0x4000 (`0x00A21750` on set) |
| `0x00A50660` | translated (`main_loop_flags.rs`) | render prep: `0x00A4B080` (no `0x00C1D6D0`, `DAT_01BE8E48` bit 1) or `0x00A0DA20` + `0x00A15E90(5, 0)`; `+0x8C` → `0x00A4ED40`, `+0x90` → `0x00CF72D0` |
| `0x00A52510` | partial (`main_loop_flags.rs`) | main loop: frame-time measure unless paused, post-chain hold (`DAT_01BEA084 & 0x200000` or paused), update / render passes, exit checks |
| `0x00A52AD0` | replaced | main cleanup ("--- MAIN CLEANUP END ---"): engine and middleware teardown in order |
| `0x00A52F10` | partial (`main_loop_flags.rs`) | startup: data root `<exe dir>GameData\`, Steam / archives / jobs (`MainJob0` CPUs 0 2 3 5 1, `MainUpdate` 0 1), render mode from `DAT_01B6EFCC` (0→0, 1→2, 3→8, else 4), heaps 0x280000 / 0x34A000 / 0x20B000, `GameTask` |
| `0x00A53360` | replaced | program entry: startup, loop, cleanup, `0x00A4A570`, exit |
| `0x00A54A60` | translated (`enemy/bezier_path.rs`) | Bezier path done: count ≤ 0, or (count − 1) / 3 ≤ (int) t |
| `0x00A5C570` | translated (`obj_list.rs`) | record queue (5 × 0x30, `DAT_01B77CF0`) by key: overwrite, first free, or warning; with `DAT_01BEA060 & 0x40` straight to `0x0095F000` |
| `0x00A5DC60` | translated (`enemy/bezier_path.rs`) | Bezier path: free the point and segment arrays, loaded = 0 |
| `0x00A5DCC0` | translated (`enemy/bezier_path.rs`) | Bezier path load from XML: points, one 0x20-byte segment per three points (first index, bounding box, length `0x00A57720(0, 1, 0.1)`), `PARENTINFO` (`ParentId`, `PartsNo`, `HashNo` → parent object `0x00A18D70`) |
| `0x00A603A0` | translated (`enemy/bezier_path.rs`) | Bezier path constructor (parts number −1) |
| `0x00A60400` | translated (`enemy/bezier_path.rs`) | Bezier path destructor (arrays, then the `cXmlBinary`) |
| `0x00A6DD90` | translated (`game_sys2.rs`) | getter of `DAT_01BE9A30` |
| `0x00A7C740` | translated (`obj_list.rs`) | motion owner `+0xE0` = v when different |
| `0x00A7C7F0` | translated (`obj_list.rs`) | object handle (`+0x2C`) |
| `0x00A7C800` | translated (`obj_list.rs`) | object work (`+0x3C`) |
| `0x00A7C810` | translated (`obj_list.rs`) | create the motion owner (0x344 bytes, `0x00E35080`) at `+0x40`; existing → warning |
| `0x00A7C890` | translated (`obj_list.rs`) | motion owner (`+0x40`) |
| `0x00A7C8A0` | translated (`obj_list.rs`) | behaviour (`+0x48`) |
| `0x00A7C8B0` | translated (`obj_list.rs`) | position (work `+0x50`, or zero `DAT_01BE9A50`) |
| `0x00A7C8D0` | translated (`obj_list.rs`) | rotation (work `+0x90`, or zero) |
| `0x00A7C8F0` | translated (`obj_list.rs`) | scale (work `+0x70`, or zero) |
| `0x00A7C910` | translated (`obj_list.rs`) | returns `this` |
| `0x00A7CA20` | translated (`obj_list.rs`) | `this + 0x38` |
| `0x00A7CA30` | translated (`obj_list.rs`) | `this + 0xE0` |
| `0x00A7CE60` | translated (`obj_list.rs`) | destroy the motion owner (`0x00E35190`) |
| `0x00A7CE90` | translated (`obj_list.rs`) | set position |
| `0x00A7CEC0` | translated (`obj_list.rs`) | add to position |
| `0x00A7CF00` | translated (`obj_list.rs`) | set rotation `+0x90` |
| `0x00A7CF90` | translated (`obj_list.rs`) | set scale; motion owner `+0xE0` follows x |
| `0x00A7D000` | translated (`obj_list.rs`) | register an object (not `+0x54`): every `em`, `db`f000, listed `bm` / `bh` / `ba` / `wp` serials; once each, `0x00D89E60(0xD)` |
| `0x00A7F2B0` | translated (`obj_list.rs`) | free the object list manager `DAT_01BE9A70` |
| `0x00A7F3B0` | translated (`obj_list.rs`) | push an object request (full → warning, 0) |
| `0x00A7F440` | translated (`obj_list.rs`) | visit the objects with an id (`+0x24`) |
| `0x00A7F600` | translated (`obj_list.rs`) | first object with an id |
| `0x00A7F660` | translated (`obj_list.rs`) | first object with an id within a range |
| `0x00A7F7B0` | translated (`obj_list.rs`) | nearest object with an id (< 10000) |

### Batch 13 engine pass 2 (2026-10-19): graphics / phase helpers ported

- `render/gfx_sys.rs`: `0x00A2DC20` object light scales (4 tables at manager `+0x15C` / `+0x36C` / `+0x48C` / `+0x56C`, 8 slots × 7 words; object slot bytes `+0x374..+0x377` (8 → 0), column `+0x44D` → `+0x440`, outputs `+0x37C` scales and words 4 / 5 at `+0x38C` / `+0x39C`; game mode (`0x00E6B900` = 3) picks one slot for all four from the group key `+0x444` among the manager's 8 group bytes `+0x360`, else the first free one, `+0x448`); `0x00A497E0` room key → group base (low byte down to a multiple of 0x20, ≥ 0xE0 / < 0x100 → −1); `0x00A4C980` common room (first of 8 words at `+0x214` that is a room key with low byte 0..0xC0 step 0x20); phase checks `0x00A4A320` (0xC08 / 0xC09, 0xEF3..0xEF7), `0x00A4A350` (0xD20 / 0xD21, 0xE00..0xEFF, 0xC00..0xC0F, 0xC71..0xC7F, 0xD20..0xD2F, 0xD71..0xD7F), `0x00A4A3D0` (0xD20 / 0xD21); `0x00A4A6B0` / `0x00A4A6D0` `DAT_01BEA060` bit 14; `0x00A49D40` system word reset; `0x00A4B150` speed manager at 60 Hz then channel resets 0, 1, 2, 3, 3, 0; `0x00A4A4E0` start-up order; `0x00A4BF60` / `0x00A4C810` slot table idle check (busy kinds 2..0xC, 0xE..0x13); `0x00A28B50`.
- `mgrr-stage` `light.rs`: `find_keyed` for the manager's five keyed lists (`0x00A331D0`..`0x00A33310`: exact (a, b), else the **last** entry with b = 0, else the list's default record; `find_work` used the first before); `pick_light_set` (`0x00A33360`: areas of kind ≠ 1, top-byte flags only when asked, `round(room) << 8 + round(No)`, else default room `+0x35E4` << 8); `release_lights` (`0x00A2D740`: free pool lights whose flags share a bit with the mask).
- Left `documented`: `0x00A2D8E0` / `0x00A2D9A0` / `0x00A36040` / `0x00A36510` / `0x00A380B0` (pool light reset / copies / alloc / fill), `0x00A35200` (Work state reset, ~400 words), `0x00A381F0`, `0x00A40C60`, `0x00A4C6C0`. `0x00A424B0` / `0x00A389E0` / `0x00A391A0` are `partial` (the existing `set_work` / `step_blend`).
## Batch 13: UI / HUD, radar, reticle, area geometry (2026-10-19)

Ported from the `b13_ui` group (117 rows; 65 translated, 16 partial, 22 replaced, 14 still documented):

- `crates/mgrr-game/src/area_geom.rs`: closest point on a segment (`0x00D909F0`) / triangle (`0x00D90BF0`),
  segment-vs-box SAT (`0x00D91800`, epsilon `_DAT_01646D48` = 1e-6; earlier notes called it box-vs-box),
  plane records (`0x00D93A30`, `0x00D93A90`, `0x00D93B70`, `0x00D99510`), triangle normal (`0x00D95F80`,
  `(c−a)×(b−a)`, up when degenerate), the inner-side test (`0x00D95AC0`) and the kind-7 six-face box
  (`0x00D95C60`), the kind-8 hull read and its six normals (`0x00D93E70`, `0x00D93BD0`), the kind
  dispatcher (`0x00D95780`), the sphere tests (`0x00D95490`, `0x00D954D0`, `0x00D96A00`).
  `ShapeReader::read_vec3` is vt+0x48.
- `crates/mgrr-game/src/ui/ui_ctrl.rs`: UI work dirty flags, content-check frame thunks, pad / mouse
  detection with the button repeat (fires at 10 frames, then every third frame), the ext-502 arc clamp,
  the state "finished" node flags, the 28-layer draw ordering, the UI part state machine, cursor hit
  records (button codes 1/2/3/4 → 1/2/4/3), the hit list, the hit-node registration, the HUD part
  layout loads (`hud0060`, `hud0044`, `hud0523`, `hud0517/0516/0511`, `hud0512` or prologue package 4
  layout 1), the prim shader constants per draw mode (modes 1/3/4 white; screen colour
  `DAT_01DC2050..5C` unless blend 2; mode 9 grid then also × the fade colour `DAT_01DC2020..2C` for every blend unless `DAT_01BEA060 & 0x80`, corrected 2026-10-20) and the shader-set override of
  `0x00CCBA80` (blend 3 → 1, 4 → 2 unless mode 6/8, 5 → 3, 6 → 4).
- `crates/mgrr-game/src/ui/radar_ctrl.rs`: lock-part marker setters, active-part copy, objective table
  reset, `cRadarMap` ctor defaults and shown setter, icon part ctors / resets, the radar-map build gate,
  the icon boot blink (`0x00D32910`: 13 / 13 / 7 / 13 frames), the kind-2 target slots, `cEnemyTargetDisp`,
  the 32-slot object register, the `pa10` hint voice gate, `CollisionAttackData` proxies.
- Still `documented`: `0x00C1D090`, `0x00C2ECA0`, `0x00C2EFA0`, `0x00C54210`, `0x00CE0370`, `0x00CE12E0`,
  `0x00CF68C0`, `0x00CF6B20`, `0x00CF9770`, `0x00CFD880`, `0x00D78120`, `0x00D78DA0`, `0x00D7A140`,
  `0x00D7AD60` (TSV notes say what is missing).
- Batch 13 (engine3): ported to `mgrr-stage/src/light_pool.rs`: `0x00A2D8E0` reset, `0x00A2D9A0` pool copy (all but `+0x80` / `+0xAC`), `0x00A36040` room-light record copy (all but `+0x00` / `+0x64`), `0x00A36510` alloc, `0x00A380B0` fill, `0x00A381F0` object light set, `0x00A4C6C0` (returns 4) -> translated; `0x00A40C60` partial (the bone attach transform is a closure); `0x00A2D800` is `cobject_dtor`. `0x00A35200` stays `documented`. `0x009F8C60` (`cobj_e3.rs`): `atan2(dx, dz)` between the point and `+0x50`, both through the `+0xF0` matrix (rotation + row-3 translation).
- `0x00A424B0` vs `light.rs` `set_work` (checked field by field, not changed): the exe clears `+0x5BFA4`; with a previous target it copies that Work's `+0xC` and `+0x228..+0x264` into the new Work when arg 4 is set (the blend frames are used whenever there is a previous target); the immediate path sets the counter `+0x5BFA0` to 1.0 (the port uses 0.0); the blend path has no `c <= 0` shortcut (it always runs `0x00A389E0`), then `+0xBF0` takes the new Work's `+0xBE0` when they differ and the Work's pair `+0x228 + i*8` differs from the manager's `+0x238 + i*8`; arg 4 = 0 ends with `0x00A1FCC0`. The Work model in `gad.rs` has no `+0x228` block yet.

### Batch 14 (blade 1): Blade Mode open items

| Address | Name | Notes |
|---|---|---|
| `0x00BF1210` | Zangeki enter (pad / lists) | allocates context `+0x178` as `StaticArray<cVec4, 5>` and `+0x17C` as `StaticArray<cVec4, 10>` (list words: vtable, data, count, capacity `+0xC`); before the `core_se_btl_zangeki_in` sound: `0x00DDA360(pad 0, left 1.0, right 0.8 = DAT_0163BAD8, 8 frames)`, the only pad vibration of the Blade Mode states. Rust: `controller/blade_mode.rs` `ZANGEKI_ENTER_RUMBLE` → `Controller::rumble` → `player::player_rumble` (Bevy gamepad rumble) |
| `0x00BB98C0` | ring list push | when count ≥ capacity `+0xC`, entries shift down one (oldest dropped) and the count drops, then the list's vtable `+8` appends. Pushers `0x00BBAD20` / `0x00BBB5E0` / `0x00BBBC20` push the same line into `+0x178` and `+0x17C`. Rust: `zangeki_helpers::ring_push_capped` with `blade_states::CUT_LINES_CAP` = 5 |
| `0x00BE6000` / `0x00BE5640` / `0x00BE18E0` | slash per-cut speed set | (was read as a pad rumble): with Raiden `[0x1023]` (`+0x408C`) set, `+0xB4` due and `+0xB0` < `[0x1024]`: Raiden vtable `+0x214` (`0x00B87120`) with `(ftol [0x1025], [0x1026], ftol [0x1027])`, `+0xB0` += 1, `+0xB4` = 0. `[0x1023..0x1027]` come from `0x00C02660`: battle-parameter record 0x100 through the `+0x754` table's vtable `+0x24` (`0x00D755E0`, int 4 by id) / `+0x2C` (`0x00D75660`, int 5) / `+0x34` / `+0x3C` / `+0x44` (floats 0..2). Retail pl0010: on, 1 per slash, (3, 0.01, 0) → `0x00E04A00(0.01, 3, 0)` now on Raiden and his attached models: a 3-frame speed drop to 0.01. Rust: `blade_states::CutStopParams`, `SlashExec::cut_stop`, `gates_b86::ColourSet::set` |
| `0x00BD2570` | Zangeki root execute (lock-on) | Raiden's lock-on handle `+0x3230` resolved (`0x00A81330`, object `0x00A7C8A0`): `wrap(atan2(dx, dz) − yaw +0x94)²` ≤ 0.6168503 ((π/4)²) → state `+0x30` = 1 and `TargetManagerImplement` (`0x00C26530`) vtable `+0x24` = `0x00C26C40` (slot B) with the target; while state `+0x34` is set: `+0x24(0)`, `+0x2C(0)` (`0x00C26D30`, slot C), `+0x1C(0)` (`0x00C26B60`, slot A). No writer of the root state's `+0x34` found. Rust: `zangeki_ctx_fields::root_lock` (slot B kept in `ZangekiCtx::lock_b`; the manager is not live) |
| `0x005EFA10` | `Pl001c` hit callback | now called from `Controller::blade_cut_entered` (flag 0x100 inferred for a Blade Mode cut entry): first hit of the cut request → `SlashFirstHit` 0x13 → context `+0x3E0` |
### Sai spawn / equip, OvercomeBridge state (batch 14, raiden 1)

- Equip: `0x009C7E10` output `[1]` is weapon slot 2 (the saved custom weapon `0x01B7588C`;
  category 1 → 0, 4 / 5 / 7 → 5, 8 / 9 → 0), `[2]` slot 3 (`0x01B75890`, the DLC saves
  `0x01B75990` / `0x01B759A4` while a DLC character runs; categories 1 / 4..7 → 0);
  `0x00C23E90` stores them in `0x01BE9FD8` / `0x01BE9FEC` (bit 31 for categories 8 / 9).
  `0x00C245E0` channel 0 loads `0x018A99F0[index]` (index × 4 added in 32 bits, so bit 31
  drops out): `wp10f0`, `wp2010`, `wp2000`, **`wp2030` = the Sai**, `wp2020`, `wp2040`.
  R-00 (category 1) loads `wp10f0`: the Sai never appears in the prologue.
- Create: the object factory rows at `0x018A33D0..` are `{id, create, 4, class name}`;
  `0x32030` → `0x00ABDA40` "cPl0000SaiWeapon" (not a Ghidra function: found by a byte scan for
  `JMP 0x00AAF280`): allocates 0xDE0 bytes aligned 0x20 (`0x00DD29B0(0xDE0, 0x20, 0, 0)`),
  zeroes them, tail-jumps to the constructor `0x00AAF280`. `0x310B0`,
  `0x310C0`, `0x32000`, `0x32010`, `0x32020`, `0x32040` use `0x00AAAA30` "cPl0000Weapon".
  `0x00AAF310` (slot 2) returns the class id `DAT_01BE9DD0`, registered under
  `cPl0000Weapon` (`DAT_01BE9DBC`) by `0x014B0960`; `0x00D5A6xx` casts Raiden's attached
  object (`0x00B7D0C0`) to it.
- Spawn: `0x00B948D0` takes slot 2's id only once its load is settled (`0x01BE9FDC` = 0 and
  next = current), else −1, creates "Pl0010_SUBWEP1" from it (`0x00A82090`), attaches it
  at slot 5 to bone `+0x1424`, calls its vtable `+0x20` and sets its `+0x518` = Raiden.
  Port: `player/sai_weapon.rs` (`spawn_subwep1`, `Controller::sai`, ticked through
  `0x00BEC5A0` each frame). The action handlers (`0x00BDC120` / `0x00BDC370` / `0x00B90050`
  / `0x00BA5E90`) are still host calls.
- OvercomeBridge (state 0x1D): `player/overcome_bridge.rs` holds the node and its path
  (enter builds it with `0x00A5E090`, execute / landed post follow it 0.3 m with
  `0x00A581B0`, `0x00A54A60` is the end test, exit frees it). No requester found: no
  `PUSH 0x1D` before a `0x00D82510` call and no `+0x24` store of 0x1D in the exe's Raiden
  code (the `PUSH 0x1d` sites in `0x00B7..0x00C3` are event / unit ids); `0x004056B0`
  ("_bridge_start", Ba0105) does not request it. Not live.
  Path parameter (batch 14, raiden 2): both `0x00A581B0` calls (`0x00BAF972`,
  `0x00BCBC67`) drop the returned parameter (`FSTP ST0`); the parameter is the node time
  `+0x08`, which the base execute `0x00D82260` advances by the frame time. The path is
  embedded at node `+0x54`. `0x00A581B0` past the end returns the segment count
  (`FILD [ESP+0x18]`) and 0 with no points; `0x00A54A60` is true with no points
  (count ≤ 0), else `(count − 1) / 3 ≤ (int) t`.

### Player manager for Raiden (batch 14, raiden 3)

`0x00C13920` returns `DAT_01BEA100`, the `PlayerManagerImplement` (vtable `0x016A6BDC`,
created by `0x00C56DA0` → constructor `0x00C4CD10`, freed by `0x00C13930`). Rust:
`player/player_manager.rs` (`Controller::manager`).

| Address | Slot | Notes |
|---|---|---|
| `0x00C41040` | +0x08 | stage set-up: unless category 2, `0x009C7E10(this + 0xE0, category)` fills the five words `+0xE0..+0xF0`, `+0xF4` = 0 (DLC 8 / 9: `0x00C40B00` / `0x00C40DA0`, `+0xF8` list: not ported) |
| `0x009C7E10` | - | word 0 (`+0xE0`, main weapon): category 1 → 9, 5 → 5, 6 / 7 → 0, 8 → 10, 9 → 11, else the saved blade `0x01B75888` (DLC saves `0x01B75994` / `0x01B759A8`); 8 → 0. Words 1 / 2 the weapon slots (`weapon_slots`), word 3 the saved `0x01B75894` (0 for categories 1 / 6 / 7), word 4 the skill bits: outside categories 1 / 8 / 9 and the phases of `0x00A4AE30` / `0x00A4A3D0`, items 0x2B→0x10, 0x25→0x1000, 0x2C→4, 0x29→2, 0x27→1, 0x28→8, 0x2D→0x20, 0x26→0x800, 0x2A→0x2000, 0x2F→0x40, 0x2E→0x80, 0x30→0x100, 0x31→0x200, 0x32→0x400 |
| `0x009C4930` | - | item `0x25..0x32` owned: record `0x01B73860 + id·0x20` (save `+0x4880` = the possession block) byte 0 is 3 and byte 1 nonzero |
| `0x00C135C0` / `0x00C135D0` | +0x54 / +0x58 | set / get `+0xE0` (the main weapon kind; set by the customize menu `0x00992AB0` through `0x00B7F5C0`) |
| `0x00C135E0` / `0x00C13600` | +0x60 / +0x68 | set / get `+0xE4` (weapon slot 2: what earlier notes call the "manager mode"; 5 is the fixed weapon of categories 4 / 5 / 7). Set by `0x00992AB0` through `0x00B7F5E0` |
| `0x00C135F0` / `0x00C13610` | +0x64 / +0x6C | set / get `+0xE8` (slot 3) |
| `0x00C13620` / `0x00C13630` | +0x74 / +0x78 | set / get `+0xEC` |
| `0x00C138E0` | +0x5C(kind) | null when `0x00A4AE60` (the current phase in `0x00A4A350`), else `0x009C47F0(kind)`: 0x20-byte records at `0x01B73A10 + kind·0x20` for 0..5, 7 at `0x01B73AD0`, 6 at `0x01B73AF0` (save offsets `0x4A30..`), else null; byte `+1` is the upgrade level |
| `0x00C13900` | +0x70(kind) | the same with `0x009C48B0`: slot-2 kinds 2 / 3 / 4 at `0x01B73B30` / `0x01B73B50` / `0x01B73B70` |
| `0x00C138B0` / `0x00C138D0` | +0xAC / +0xB0 | `+0xF0 & mask` nonzero / `+0xF0 |= mask` |
| `0x00C13810` / `0x00C13830` | | `+0xD4` +1 up to 10 / −1 down to 0, false at the limit (`0x00C13890` reads it) |
| `0x00C13850` / `0x00C13870` | | `+0xD8` the same up to 5 (`0x00C138A0` reads it) |
| `0x00C13780` | | add to `+0xDC` (battle points) clamped to 0..9 999 999 with an interlocked exchange; returns the old value when it changed (`0x00C137F0` reads it) |
| `0x00C13690` | +0x7C | writes `+0xD4` / `+0xD8` / `+0xDC` and the five words back to the save (`0x009C69C0`) outside phase checks and modes 2 / 6 / 7 (not ported: the port's save is text) |

The multipliers `0x00B8DCC0` (vtable +0x3A8) and `0x00B8DD50` (+0x3AC) have a single
caller in the exe, the hit energy `0x00BDA230` (no attack-damage use: both are only in
Raiden's vtable, `0x0169CC94` / `0x0169CC98`, and no other `+0x3A8` / `+0x3AC` call
exists): records with `+0x8C` bit 3 take `+0x3A8`, else 1 when `+0x68` is 5 with
Raiden's `+0x1400`, else `+0x3AC`. `MultTables::attack_mult` / `attack_mult2`,
`energy::hit_scale`, `Controller::hit_energy_scale` (live in `combat.rs`).
`DAT_01BEA010` (the `+0x1DF8` row) is not live in the port: 0 is taken (inferred).
`0x00A4AE60` returns the check (the earlier note said the result is dropped: fixed in
`gfx_sys::current_phase_check`).

### Batch 14 (light): the light manager's Work `+0x228` block and set-work gaps (2026-10-20)

The "Work `+0x228` block" is `m_DirAng[8]` (property table `0x00A2B640`: `m_ShadowMove` `+0xC`,
`m_DirAng` `+0x228`, `m_ShadowDirIdx` `+0xBE0` byte, `m_screenResolution` `+0xBE4`,
`m_backLightRate` `+0xBE8`). It lives in each GAD Work record (no separate allocation); the
manager's blended state is a Work at manager `+0x10`, so its angles are at `+0x238` and its
shadow index at `+0xBF0`. The manager is the global at `0x01B83D20` (`+0x5A198` previous Work
= `DAT_01BDDEB8`, `+0x5A19C` target = `DAT_01BDDEBC`, `+0x5BFA0` counter = `DAT_01BDFCC0`,
`+0x5BFA4` fraction = `DAT_01BDFCC4`).

| Address | Status | Notes |
|---|---|---|
| `0x00A424B0` | translated (`light.rs` `set_work`) | clears the fraction; same Work → nothing; with a target the blend length is arg 3 and arg 4 ("keep sun") overwrites the new Work record's `m_ShadowMove` and `m_DirAng[0..8]` with the target's (`GadWork::inherit_sun`, persistent); no previous Work or 0 frames → apply at once (`0x00A36590`), counter 1.0, previous = target = new; else counter = frames − counter (frames when negative; 0 is kept, the exe then divides by 0 but never steps), previous = target, deltas (`0x00A389E0`), and `+0xBF0` takes the new `m_ShadowDirIdx` when it differs and the new Work's angles at the old index differ from the blended ones; arg 4 = 0 → `0x00A1FCC0`. Caller `0x00A45590` passes `+0x35EC` (0 on the area path, 1 on the `+0x3628` override and the phase-0x340 case) |
| `0x00A1FCC0` | translated (`light.rs` `room_pass`; also `hw_boot.rs`) | the table is the pool (`+0x20E0`, 0x400 × 0xB0: `+0x70` room, `+0x74` the adding Work's No, `+0x78` flags); the "current room" is the target Work's No (`+8`) |
| `0x00A389E0` | translated | field check: deltas for amb colour `+0xB0`, the four 8 × 7-word apply-scale tables `+0x15C` / `+0x36C` / `+0x48C` / `+0x56C` (6 scales each, ÷ `_ftol(counter)`), dir angles `+0x238`, dir colour `+0x280`, spec / cube rates `+0x448` / `+0x468`, hemisphere `+0xAF0` / `+0xB70`, `+0xBF8` back light, `+0xBFC..C04` light-map shadow pow: the `LightState` set; flags / groups snap at the end |
| `0x00A391A0` | translated | fraction > 0 with a target: every blended field = target − delta × (1 − fraction), counter untouched; else counter blend, at ≤ 0: apply the target, counter 0, previous = target |
| `0x00A40E10` (ShadowMove part) | translated (`step_sun_move`, `light_dir`) | bit 0: `DAT_01BE7518` += time rate × light 0 polar, bit 7: `DAT_01BE7514` += time rate × light 0 azimuth, each back to 0 above 360; light 0's direction then uses them (no pole nudge). Only this function touches the two globals |
| `0x00A45590` (event part) | partial (`set_event_blend`, not called) | `+0x360C` set: counter 1, fraction `+0x363C`, state = key Work when fraction < 1 / NaN else the event Work, previous = key Work, target = event Work, `0x00A389E0`, `0x00A1FCC0`. Who sets `+0x360C` / `+0x363C`, the override `+0x3628..+0x3630`, `+0x3640` / `+0x3644` and the phase-0x340 case were not traced |

Live: `render/shadow.rs` reads `LightManager::shadow()` (now the blended `+0xBF0` index) and
`light_dir` (with the sun move) every frame; `LightManager::frame` feeds the same directions to
the per-draw light constants.

### Raiden rows, batch 14 raiden 6 (2026-10-20)

- `0x00B7E090` enter Blade Mode (kind → `+0x40C8`): `+0x26D4`, `DAT_01DC08D4`, `+0x3458` = 0; vtable `+0x39C`; unless kind 0x11: the sheath to `0x711` under `DAT_01BEA090` bit 31 (`0x00A9E120(3, 0x711, 0)`), time groups 2..8 at 1/60 (`0x00A94BC0`), action `0x45`; `+0x2644` = 0; the work's state `0x44` entered (`0x00D825D0` on `+0x7CC`); `+0xBFC` = 1. Port: `controller/blade_in_out.rs`.
- `0x00B8A040(no_action, unused, hold)` / `0x00B8A140(action, hold)` leave Blade Mode: `+0x3BCC` = 0; only in state `0x44` (`0x00D82980` on `+0x7CC`): `0x00D82DE0(+0x7D0)`; with the work cast: the resume action / argument `+0x3EC` / `+0x3F0` (positive only) taken, both and `+0x188` cleared, `hold` raises `+0x2F0`; `0x00B8A040` requests the resume action unless `no_action` (the fall `0xB`: `+0x890..+0x898` = 0, `+0x89C` from an uninitialised stack word `[ESP+0x1C]`, `+0x2C60` = `+0x44`), `0x00B8A140` the given one; `+0x40C8` = 0.
- `0x00B89E20`: after the duel / hit-stop / mode-5 tests, with the work: state `0xB` active → machine reset; `+0x2F0` dropped when `0x00B7A500` is false, blocks while up.
- `0x00B86B00(light_ok, fresh, strong_ok)` (three arguments; the callers' fourth word is not read): strong (pressed `+0xCFC & +0xE24` or `+0x256C`) with `strong_ok`: `+0x2654` bit 0 clear, `0x00B86A90` and stick² > 90000 → `0x5E` (+ `0xB4` with `0x00B80980`); bit 2 set and bit 3 clear → kind 0 `0x5D`, 2 `0x9B`, 5 `0xB3` / `0x5D`, other kinds on to the light; bit 2 clear → kind 3 `0x00B86010(1)`, `0x9E` (+ `0xA1` when the linked object `0x00B7B200` is within √`+0x27BC`), else `0x5C` then kind 1 `0xA6`, 2 `0x9A`, 3 / 4 `0xAD`, 5 `0xB2` (with `0x00B80980`); every strong clears `+0x256C` / `+0x2620`. Light (`+0xCFC & +0xE20` or `+0x2568`) with `+0x268C` = 0, `light_ok`, and bit 1 clear or not `fresh` → `+0x2568` = 0, `+0x2620` = 0 when fresh, `0x5B` (+ `0xB1`). `0x00B86A90` is (kind 0 or 5) ∧ skill `0x2000` (the `+0x1400` test is unreachable). Port: `controller/air_request.rs`.
- `0x00B84BF0`: on a "Nuke " hit the exe calls `0x00A12310(+0x3B80 − +0x40)` and then copies `+0x40` to `+0x50` and the proxy; whether `0x00A12310` moves `+0x40` was not traced (the host answers). Port: `player/raiden_calls.rs` with the other wrappers (`0x00B804F0`, `0x00B80560`, `0x00B80580`, `0x00B84B90`, `0x00B866C0` / `0x00B866E0`, `0x00B88400`, `0x00B88710`, `0x00B88960`, `0x00B88C50`, `0x00B88C90`, `0x00B88D30`).
- Not finished: `0x00B87FF0` processes bones `0x12`, `0x16`, `0x91`, `0xD1` in that order and its sums are stack-mangled; `0x00B808D0`'s two handles and `0x00B87120` / `0x00B87260`'s four apply targets are not named by the decompile; `0x00B99D60` (0x5E) needs Raiden's vtable `+0x324` / `+0x388` before it can run on the Controller.

## Batch 14 raiden 5: Blade Mode ready / stance re-check (2026-10-20)

- `0x00BBC850` (air / special stance): true for Raiden's kind `+0x40C8` 9 / 0xC / 0xD / 0xF, a live context `+0x404` handle, not standing (`0x00BBB570` = vtable `+0x320(1/60)`), or context `+0xE0`. `+0x404` is the lock-on handle that `Zangeki`'s enter `0x00BF1210` tests (kind 0xC); its only copy-in in 0x00B70000..0x00C30000 is `0x00BE8F50` (`0x00A7C7F0`). Port: `zangeki_bbc::air_stance`.
- `0x00BD6370` (stance unit, called by `ZangekiIdle` enter `0x00BE3E60` with the state and `0x00BBC5F0`): 0x13E / 0xEB as `0x00BD6530`; outside kind 8 blend 0.1; under kind 8 with `+0x330` = 1: `0x00E36AC0(0, 1)` then blend 0.1 speed 0.01; otherwise only when `0x00BBC850` or `0x00B930D0` (= context `+0xE4`), blend 0.2 when the previous state `+0x2C` is Hold 0x36, else 0. `0x00BE3E60` also sets Raiden `+0x40BC` = 1. Port: `zangeki_event_rows::stance_unit`, live in `blade_idle` (RAY's left-arm event, kind 8 without a lock-on, now keeps its motion as the exe does).
- `0x00BE4C10` / `0x00BE4D00`: the held `Et0006` (`+0x4BC`, class `DAT_01B35260`) gets `+0x8D0` = 0 at Ready's enter and every Ready frame until `+0x44` (motion past frame 12), after the parent's `0x00BBB050` refresh, so the Blade Mode effect starts only then. `0x00BBB050` itself runs in `ZangekiNormal` / `ZangekiChance` only while context `+0x2F4` = 0.
- Raiden `+0x4058`: only ever stored 0 (`0x00BCD120`, `0x00BCD2C0`, `0x00BF1210` and the other characters' copies at `0x00887E10`..`0x008CD170`); no reader by operand in the exe.
- `0x00BD2570` clears context `+0x304` every frame right after its decrement, so `0x00BBB430`'s `+0x304 < 1` always holds after the Zangeki execute.

### Batch 14 engine pass (2026-10-20)

- `0x00DDD1E0` quaternion to Euler: the x87 listing shows modes 3, 4 and the default branch scale both atan2 numerators by `DAT_016C4F58` (−2.0), not +2; `engine_math::quat_to_euler` fixed. With the fix every mode inverts `0x00DDB6B0` of the same mode (unit test).
- `0x00DDB6B0` Euler to quaternion by mode: half-angle sin (`0x00FDEE60`) and cos (`0x00FDED30`) of x, y, z; mode 5 = `0x00DDB590`. Ported (`euler_to_quat_order`).
- `0x00DE13C0`: the equivalent triple wins only when strictly nearer; w = 1.0 for the primary triple, the equivalent's w word is never written by the exe (stack leftover).
- `0x00DDEFE0`: t ≤ 0 → a, t ≥ 1 or NaN → b, quaternion dot > 0.999 → a (all four words), else slerp and back with w = 1.
- `0x00DDF530`: T(−pivot) × (axis rotation with translation row = pivot), i.e. (v − p)·R + p for row vectors.
- `0x00DDFFF0`: row lengths l0..l2; x = atan2(−m6/l2, m5/l1), y = atan2(−m8/l0, m0/l0), z = 0 (traced; m6 over l2 as in the exe).
- `0x00DE19D0`: degenerate segment (a == b word for word) → |p − a| and a; otherwise the clamped projection (traced).
- `0x00E2D8E0`: the "lost" x87 operand is the constant 0 kept on the stack; `motion_events::step_to_boundary` matches the listing.
- `0x00E2CFE0`: controllers at `+0x10 + 0xB0·k` (k = 0..5): fade 15 on 0 and 3, stop 0 and 3, release 5..0. `0x00E2D0E0` / `0x00E2D400`: life word `+0x9C` 0xABCDABCD alive, 0xDEEDBEEF dead, anything else warns `DAT_0163EEF4`.
- `0x00E2C4B4` is not a function entry (uses the parent's ESI / EAX); `0x00E2C5D0` / `0x00E2CDB0` only store the `Animation::PostControl::Work` vftable.
- `0x00DE05B0` (look-at, thunk of `0x00DE01A0`): three normalisations each fall back to (0, 1, 0) with warning `DAT_0163D0AC` when the squared length is below `PTR_0163B564`; the axis stores were not traced (the tracer loses the normalised vectors in memory).
### Raiden rows, batch 14 raiden 7: Blade Mode in / out live (2026-10-20)

- Live path: the action inputs' Blade Mode runs `0x00B7E090(0)` (`Controller::blade_mode_in`, host `BladeIo` in `controller/blade_in_out_live.rs`): vtable `+0x39C` (not identified), the sheath `0x00A9E120(3, 0x711, 0)` under `DAT_01BEA090` bit 31 and the time groups `0x00A94BC0(2..8, 1/60)` are logged no-ops; action `0x45` is `Act::Blade`; the work's state `0x44` enter is `Controller::zangeki_enter` (`0x00BF1210` and its child). The part's forced Blade Mode (`0x00BF5600` → `0x00BE8F50`) passes 0 too. The event QTE / Zangeki jump / vault entries are action `0x46` (`0x00B89C20`): they set the action and enter `0x44` without `0x00B7E090` (no `+0xBFC`).
- Leave: action `0x45`'s input `0x00B95270` (`+0x26D8` = 1) runs `0x00B89F80` (`blade_in_out::leave_check`: forced by `DAT_01BEA090` bit 0x8000 / `+0x3BCC` / a raised work `+0x2F0`; kept by kind 4, bit 0x20000000, or a busy work = not `0x00B83E50` (`+0x2F4..+0x300`, `+0x304`, `+0x5D8`); `+0x3860` forces; else `!0x00B7A500`). When it fires: `+0x3188` = 180, vtable `+0x388(0)` (not identified), `0x00B8A040(0, 0, 0)`: the machine reset `0x00D82DE0` → `0x00D82D10` runs every root node's exit (slot 8, here `0x00BD2F70`, `Controller::zangeki_exit`; the exit requests no action), then the resume slot. Event-QTE Blade Mode (action `0x46`) does not run this input.
- `0x00BB8000` writes the work's `+0x188` = 1 and `+0x3EC` = 0xB off the ground; `0x00BB6DA0` (landing exit) clears both. So a Blade Mode entered in the air resumes the fall `0xB` unless it landed inside it, whether or not Raiden is still in the air.
- Forced leaves (`0x00B92BE0(100, 1)` from the root execute's no-life test, `ZangekiChance` `0x00BF89B0` and `ZangekiIntercept` `0x00BFF980`) request the work's node `0xB`, which is `DeadStatePl0010` (factory `0x00B91CC0` case 0xB, `0x00B812F0`: base-only slots). *Not found*: what ends action `0x45` after that (`0x00B89F80` still waits for LT; action `0x45`'s handler thunk is `0x00B95300`, a generic step). The port leaves through `0x00B8A040(0, 0, 0)` there.
- `0x00B89E20` is live in the typed inputs (`exe_inputs::blade_allowed` → `blade_allowed_exe`); its mode / `+0x1400` / `+0x3450` / `+0x3860` / `+0x405C` / `+0x40B8` inputs have no port home (0). The port has no work `Dead` node, so its state-0xB reset never fires. The other homemade `blade_wanted` gates (`tick.rs` jump / fall / air attack / attack cancels, `attacks.rs`, `freestrong.rs`, `action_inputs.rs`) are unchanged.
- Not wired: `0x00B8A140` (callers `0x0058D0B0`, `0x00584F50`, not ported), `0x00B87BD0` (`Pl0000` slot 226, no caller in the port), and the `raiden_calls.rs` wrappers: their callers (`0x00BBDEC0` post-update, `0x00B8FF70` Zangeki set-up, `0x00C02660` init, the vtable slots) have no Controller host.

### Raiden rows, batch 14 raiden 8: the action inputs' Blade Mode gates (2026-10-20)

- `0x00B89F30` (`Controller::blade_wanted_exe`, gate `blade_in_out::wanted_gate`): no `DAT_01BEA090` bit 15; motion flag 0x17 or 1, or `+0x341C` (m_ChanceSlowTime) > 0; then `0x00B89E20`. `+0x341C` is the port's `Slow::timer` (not a script's group scale); the old code read the hit stop `+0x343C` there.
- Callers that use `0x00B89E20` directly (no motion-flag gate, no ground test): idle `0x00C0EB60`, walk `0x00C0ED60`, run `0x00C0EEF0` (after the forced event `vtable +0x34C`, `0x00B7C5B0` and the 20-air-frame fall), jump `0x00BBF3B0` (actions 4 / 5; phase `+0x61C` ≥ 1, after the forced event), fall `0x00BC02D0` (actions 0xB **and 0xD**). In the port: `ground_choice` (idle / walk / run / stop / guard / parkour landing) and the jump / fall arm.
- Callers that use `0x00B89F30`: the attack inputs `0x00C088E0` (0x4F), `0x00C08B10` (0x50), `0x00C0FFA0` (0x51), `0x00C09080` (0x52) after the parry and with phase ≠ 0; `0x00C09520` (0x5D) and `0x00C0AD40` (0x7B) inline; `0x00C096E0` (0x5E), `0x00B8D3B0` (0x60), the landing `0x00C0F180` (0xC / 0xE, phase ≠ 0, after the parry), the free-run strongs `0x00C0B820` / `0x00C0B9F0`. In the port: the attack arm, the air-attack arm, `Act::Land`, `freestrong.rs`, `action_inputs.rs` (via `blade_gated`), `exe_inputs::blade_air`.
- Dispatcher `0x00C104B0`: 0 → `0x00C0EB60`, 2 → `0x00C0ED60`, 3 → `0x00C0EEF0`, 4 / 5 → `0x00BBF3B0`, 0xB / 0xD → `0x00BC02D0`, 0xC / 0xE → `0x00C0F180`, 0x4F → `0x00C088E0`, 0x50 → `0x00C08B10`, 0x51 → `0x00C0FFA0`, 0x52 → `0x00C09080`, 0x5D → `0x00C09520`, 0x5E → `0x00C096E0`, 0x60 → `0x00B8D3B0`, 0x61 → `0x00C09930`, 0x7B → `0x00C0AD40`.
- `0x00B89E20` inputs: the mode is the player manager's slot 2 (`sub_weapon_kind`, `0x00C13600`), `+0x1400` the pad work's `f1400`. Writers (instruction search over `0x00400000..0x01200000`): `+0x405C` only the constructor `0x00C02660` (0) and its countdown in `0x00C064C0` (clamped at 0), so 0 is exact; `+0x3450` = argument 4 of `0x00B85350` (cleared with time 0; `Slow::start` does not carry it, 0 in the port); `+0x3860` = 1 only in `0x00B7CCC0` (a vtable slot: `vtable +0x3E0(0xF0, +0x3870)`, "core_se_btl_overheat_in"; no direct caller, not ported); `+0x40B8` = 1 in `0x00B95140` when the event-QTE return action `+0x3DF4` is 0xB, cleared by `0x00C064C0` on `0x008E2740` (the port's return is the caller's scripted event, so 0).
- Not found: what ends action 0x45 after the forced leaves (`0x00B92BE0(100, 1)` → work node 0xB `DeadStatePl0010`); not looked at again this batch.

### Batch 15 (raiden): speed object, 0x5E callees, Blade Mode gate fields (2026-10-20)

- `0x00B87120` (Raiden vt `+0x214`, `Pl0000::vftable` `0x0169C8EC`): with `frames` 0 the set goes to `0x00E04A00(target b, in a, hold 0)` + `0x00E049A0` on Raiden's own speed object and on the speed objects of the attached bodies (`0x00A81330` / `0x00A7C8A0` with `+0x4F0`). `0x00E04A00`: `+0x1C` = (in ≥ 1 or hold ≥ 1); `+0x14` = target when in ≥ 1, else 1; `+0x10` = 1 when hold ≥ 1, else `+0x14`; `+0x20` / `+0x24` = in / hold. `0x00E03BD0` refresh: `+0x18` = `+0x10` × `+0xC` × channel factor (`DAT_01DD9160 + 0x48 + ch*0x10`; channel > 3: 1). Per-frame fade `0x00E087F0` (only caller `0x00A4B210`): hold counts down with `+0x10` = 1, then `+0x20` counts down with `+0x10` = `+0x14`; when it runs out `+0x14` = 1, `+0x1C` = 0. Retail record 0x100 `(3, 0.01, 0)`: Raiden at 0.01 for the set frame and the next two. Ported live as `player/raiden_speed.rs` (`RaidenSpeed`, `Controller::player_rate` = `Slow` rate × object part; the `Slow` stands for the channel factor). Stepped at the start of Raiden's tick: the order of `0x00A4B210` relative to Raiden's update is not traced. The attached bodies' objects are not modelled separately (they run on Raiden's rate). `0x00B87260` (the deferred-set timers) is vt `+0x218`; its caller is not traced, so `ColourSet::tick` stays unwired (retail `frames` is 0, the deferred path is never taken by the cut set).
- 0x5E (`0x00B99D60`, thunk `0x00C05121`) Raiden vtable callees: `+0x308` `0x00A984B0` (`obj_base_a9::turn`), `+0x30C` `0x00B94640`, `+0x314` `0x00AC0C90` (`+0x884` = 0; proxy `+0x764`.`+0x104` = 0), `+0x318` `0x00AC0CC0` (`+0x884` = 1; proxy `+0x104` = 1 and its `+0xD0` object's `+4` = 0 on change), `+0x324` `0x00B7AD80` (returns `+0x8A0`, the landing test), `+0x388` `0x00B87BD0` (`blade_in_out::back_to_idle`). `0x00B884C0`: `+0x1404` = 1; if the held object `+0x1370` casts to `DAT_01BE9F20`, `0x00C11F90()`. The 0x5E host is still missing: the `+0x890..+0x898` velocity / `+0x1024` fall and `0x00B94790` (partial) are not mapped onto the Controller's body (DEVIATION in `controller/air.rs` updated).
- Sub-weapon aerial actions (`0x00C054D4` table, thunk targets): 0x9A `0x00BA0CA0`, 0x9B `0x00BA0FF0`, 0x9C `0x00BC5880`, 0x9D `0x00BDB200`, 0x9E `0x00BC61C0`, 0x9F / 0xA3 `0x00BA1C30`, 0xA0 / 0xA4 / 0xA5 `0x00BA1D80`, 0xA1 `0x00BC6760`, 0xA2 `0x00BA1F00`, 0xA6 / 0xA7 no handler (`0x00C054D2`), 0xA8 `0x00BA25C0`, 0xA9 / 0xAA `0x00BA28D0`, 0xAB / 0xAC `0x00BA2F20`, 0xAD `0x00BA30A0`, 0xAE `0x00BA3760`, 0xAF `0x00BA7060`, 0xB0 `0x00BA7290`, 0xB1 `0x00BA74D0`, 0xB2 `0x00BA7770`, 0xB3 `0x00BA79C0`, 0xB4 `0x00BA7D80`. Not decompiled this batch (not ported).
- `+0x3450` is `Slow::flag` (only writer `0x00B85350`: argument 4 at `0x00B853AF`, 0 on the reset at `0x00B85372`); now fed to `0x00B89E20` (`AllowedIn::v3450`). `+0x3860`: the only `MOV` writer is `0x00B7CCC0` (= 1; no direct caller, vtable slot not found). `+0x40B8`: set 1 by `0x00B95140` (`0x00B95255`, return action `+0x3DF4` == 0xB), cleared by `0x00C064C0` (`0x00C066C8`) when `0x008E2740(+0x764)` is true; init 0 in `0x00AC2180` / `0x00C02660`. Neither ported (no port home for the event return to the fall).
### Batch 15 (blade): forced Blade Mode leaves and the root `+0x34` (2026-10-20)

- `0x00B92BE0(ctx, node, prio, force)` (listing: the context is the first stack word, the node the second, `ECX` = the node at the `0x00D82510(0xB, prio)` call): the *calling node* asks for work node 0xB when the work is idle (`0x00B83E50` tests) or forced. Callers: the root `Zangeki` execute `0x00BD2570` (life `+0x870` < 1, `+0x40C8` ≠ 8; node = the root), `ZangekiChance` `0x00BF89B0` (two calls: `0x00BDA020` = 0, `+0x341C` ≤ 0; node = Chance itself, `EDI` = `ECX`), `ZangekiIntercept` `0x00BFF980` (node = Intercept itself, `[ESP+0x14]` = `ECX`). All pass (100, 1).
- Work node 0xB = `DeadStatePl0010` (factory `0x00B91CC0`, ctor `0x00B812F0`, vtable `0x016A1608`, 10 slots): slot 2 init `0x00B90E10` (after `0x00D82210`, which always returns 1: context `+0x324` = `+0x328` when `+0x324` > 0, `+0x32C` = 1, `+0x2F4` / `+0x2F8` / `+0x304` = 0, `+0x2F0` = 1); slot 4 execute `0x00B90EA0` (`+0x2F0` = 1, base execute); the rest base (`0x00B81280` enter, `0x00B81290` / `0x00B812A0`, `0x00B812B0` exit, `0x00B812D0`).
- The switch `0x00D82410` replaces the requesting node in place (a child under its parent, a root in the machine's list), running its slot 8 exit and the new node's init. `0x00D82980` / `0x00D827E0` search the roots and their children, so a child `Dead` still leaves the machine "in 0x44".
- What ends action 0x45 (the open item of batch 14): `Dead` raises the hold `+0x2F0` every frame, so action 0x45's input `0x00B95270` → `0x00B89F80` fires on the next frame (held LT: the hold forces it; released: the hold drops and `!0x00B7A500` fires, unless kind 4 / bit 0x20000000 / a busy work). It then runs Raiden's vtable `+0x388(0)`: `Pl0000::vftable` `0x0169C8EC` + 0x388 = `0x00B87BD0` (reset to idle, action 0 / 1 via `0x00A8CAF0`, which only stores `+0x618` and moves the old one to `+0x628`), then `0x00B8A040(0, 0, 0)`:
  - Chance / Intercept → child `Dead`: the root is still 0x44, so `0x00B8A040` resets the machine and stores the resume action over the idle one (same as an LT release); the hold stays 1 (Dead set it) and blocks `0x00B89E20` until LT is let go.
  - root → `Dead` (no life): not in 0x44, so `0x00B8A040` only clears `+0x3BCC`; Raiden goes to action 0 (idle). The machine stays in root `Dead` (hold raised every frame) until `0x00B89E20` sees state 0xB and resets it (`0x00D82DE0`).
  - Other `0x00D82510(0xB, 100)` requests (the event QTE end, the Zangeki jump / vault ends: `zangeki_event_rows`, `zangeki_jump.rs`, `zangeki_vault.rs`) are the same `Dead` node, not the fall action; they run under action 0x46 (input `0x00B95140`, which watches `0x00D82980(0x44)`); not re-checked this batch.
- Port: `controller/work_dead.rs` (`dead_request`, `dead_init`, `dead_execute`, `zangeki_root_to_dead`, `zangeki_child_to_dead` with the Chance exit `0x00BCD2C0` / Intercept exit `0x00BB6B30`), `blade::Child::Dead`, `Controller::work_dead`; `BladeIo::in_state(0xB)` and the reset clear it; action 0x45's input now runs `0x00B87BD0` (its action deferred: the last `0x00A8CAF0` of the frame wins). Context `+0x324` / `+0x328` have no port writer (0), so the init's `> 0` branch never takes. Intercept's own no-energy leave (`0x00BFF980`) is not wired: Intercept is unreachable in R-00 and its energy-sum loop was not re-read.
- Root `Zangeki` `+0x34` (`zangeki_ctx_fields::root_lock`): no writer. The node is `0x64` bytes (factory `PUSH 0x64`, ctor `0x00B838B0`: base `0x00D82530` sets `+4..+0x2C`, `0x009003E0` zeroes `+0x38..+0x44`; `+0x30` / `+0x34` untouched); the root's slots (`0x00BF1210` init, `0x00BE5120` enter, `0x00BD2570` execute, `0x00B83870` / `0x00B83880`, `0x00D82320`, `0x00BD2F70` exit, `0x00B83890`) only read `+0x34` (`0x00BD2570`); nodes have no parent link and the node searches (`0x00D821D0`, `0x00D827E0`) return booleans, so no outside code holds the root; the sweep of `MOV [reg + 0x34], 1 / reg` over `0x00B70000..0x00C20000` hits only other objects (`0x00BDF6E0` MiddleOverJump's own node, `0x00BFFF20` OnParts' own node (`EDI` = `ECX`), the context ctor `0x00BF1BA0`, stack slots). `+0x30` is likewise never cleared, so the heap (`0x00DD3500`, allocator `vtable +0x38(size, 0x20)`) presumably hands zeroed blocks (*inferred*); the port keeps 0.

### Batch 15 (fx): gut glow tint, motion blur / DOF re-check, UI / wind writers (2026-10-20)

- Mesh colour chain (0x70-byte mesh records of a model, `render/mesh_colour.rs`): `0x00A08F70` starts the source colour `+0x10..+0x1C` and multiplier `+0x20..+0x2C` at 1; each frame `0x00A19070` → `0x00A0BFF0` → `0x00A09090` copies them to `+0x40..+0x5C` (colour × the model's colour-table row, multiplier alpha × the model alpha `+0x45C`, packed bytes `+0x68` / `+0x6C`, flags `+0x38` bits 1 / 2); `0x00A0ACC0` puts `mesh + 0x40` in the draw builder (word 0; word 1 = material `+0xF0` = the constant block, word 2 = material `+0x470` = the shader setting), `0x00A0AD80` copies it to the draw item (`+4`), and the draw `0x00A16950` calls the shader setting's vtable `+0x24` with (model `+0x250`, `mesh + 0x40`, block); the upload `0x00FC9CE0` → `0x00FB0190` turns it into PS c76..c79.
- `0x00FB0190` translated (`mesh_colour::prefog_enhance`): c76 = block `+0x330`; setting byte `+0x78A` < 0 and `+0x7B8` = 0: c77 = colour × multiplier (RGB × block `+0x320..` when setting `+0x44`), w forced 0 when it is 1 and none of block `+0x36C` bit 0x2000, setting `+0x2C` / `+0x10` / `+0x54`, `DAT_01BE1F40` is set (c78 / c79 untouched); `+0x7B8` ≠ 0: c77 = colour; `+0x78A` ≥ 0: c77.rgb = l + colour · (1 − l) with l the first float of block row `+0x78A`, w = colour.w; both of these then c78 = multiplier (× `+0x320..` with `+0x44`) and, with `+0x7B8`, c79 = block `+0x300`. (Not an R-00 TSV row.)
- `0x00AC6A70` now reaches the screen: `combat::spawn_gut` marks the gut's glow draws (names containing `glow_meshes(kind)`) with a `MeshTint`; `spine_pose` writes the tick's colour through `0x00A09090` (no colour row, alpha 1) and the multiply form of `0x00FB0190` into each draw's own material copy (c77). The old static `prefogcolor_enhance` tint in `enemy::load_gut` (*inferred*) is gone. DEVIATION: the shader setting words are not decoded per shader (multiply form, as `render::d3d`); the colour-table row of the gut models (`0x00A19070` argument) not traced (none).
- Motion blur / DOF re-checked: `x:` of `0x00EBA2B0` / `0x00EBB5E0` empty again; `ModelShaderBlur` `0x01F8BB78` is referenced only by its init (`0x00A3B200` → `0x00FBDA70`), its release (`0x00A26BB0` → `0x00FC53E0`), `0x00A208E0` and the CRT pair `0x015FB5B0`. Effect-texture survey over **every** effect pack in the install (`mgrr-tool est-survey -1000 3 4 h all` / `... 3 6 ...`: TEX texture and mask ids): no record uses 0xFC (depth) or 0xFD (the velocity / motion-blur target); frame-buffer ids in use are 0xFE (stage r100 / r300 / ba5003 ...), 0x100..0x102, 0x114..0x119 (em0220, em0310, stf, bm). Raiden's Blade Mode / Zandatsu / ninja-run blurs are effect objects (`EspShaderScreenBlur` / `EspShaderBlurMask`, already in `mgrr_fx::esp_screen`), so no R-00 path draws the motion-blur or DOF passes: nothing to port.
- UI screen colour `DAT_01DC2050`: the image never stores to `0x01DC2020..5C` by address (memory-operand search; reads only: `0x005FF560`, `0x00983F60`, `0x009AD850`, `0x009BC940`, `0x00A53ED0`, `0x00C16xxx`, `0x00C29xxx`); of the 37 manager methods called with `ECX = 0x01DC2010`, only the init `0x00D0D500` writes `+0x40..+0x4C`: fade `+0x10` (1,1,1,1), override `+0x20` (1,1,1,0), tint `+0x30` (1,1,1,0), screen `+0x40` (1,1,1,1) (`ui_ctrl::MANAGER_COLOURS_INIT`, `SCREEN_COLOUR`). A writer through a held manager pointer was not found. Note: the tint's init alpha is 0 while `prim_work::PartGlobals` defaults it to 1; its runtime writer is not traced, so the default is unchanged.
- World wind `DAT_01BE8EA0`: no xref, immediate or memory operand in `0x01BE8EA0..BF` writes it; the only store into the block is the CRT static init `0x014AFA60` (an uninitialised stack float to `0x01BE8EBC`, then constructs `0x01BE8EC8` via `0x0092D400`). `0x01BE8E40` (124 `MOV ECX` sites) is the phase manager (`0x00A4AC40` phase requests), not the wind. The mode stays 0 in the PC exe: no world wind (port unchanged, notes in `cloth_wind_drive.rs`).
### Batch 15 (raiden 2): aerial `0x5E` hosted, sub-weapon aerials unreachable (2026-10-20)

- `0x00B94790` holds nothing of the body: the `+0x118C` object's `+0x280` bits (bit 0 set, bit 1 cleared, bit 0 cleared again with `+0x3184` = 1), `0x00B87970` when `+0x1404` (the motion rate `0x00E36720(0, r)` of `+0x118C` and of the held object by manager `vtable +0x58`: 3 → 0.9, 7 → 1.15, 5 / 6 → 1.1; skipped in mode 5 with `+0x1400`), then the motion bookkeeping `0x00AA36F0`. All three parts were already ported (`raiden_pad::RaidenWork::sound_bits`, `gates_b86::voice_pitch`, `obj_base_aab`); it was never a motion host, so it no longer blocks `0x5E`. The `+0x118C` object itself is not modelled, so the controller does not call it.
- Field map of `0x00B99D60` onto the Controller (the dive `0x5D`'s, `0x00B99960`, uses the same words): `+0x890..+0x898` = `air.vel` (`0x00B7ADE0`'s velocity), `+0x1024` = `homing.y` (the `+0x1020` homing, added × r then × 0.7^r by `0x00ABB300`), `+0x910` the player rate, `+0x920` `air_attack.lift`, `+0x924` `air.rise_left`, `+0x61C` `air_attack.step`, `+0x2620` / `+0x2654` `air_attack.light_next` / `.flags`, `+0xB74` = `!drawn`, `+0x8F4` `air_attack.face_yaw`, `+0x90` the new `Controller::pitch` (in `body_rotation`, cleared by `level_rotation` `0x00BBC960`), `+0x8A0` `air.landed` (writers: the integrator `0x00B7ADE0` at `0x00B7B008` / `0x00B7B048` and the landing test `0x00B86EA0`), `+0x27D0` `Controller::hit_word` (the result word `0x00BDA310` stores; `combat.rs` now writes it). The phase-3 push `+0xBE0` is added to the swept position `+0x50` and is moved through the proxy (`air.push_step`).
- Phase-3 aim (listing `0x00B9A12E..0x00B9A18A`): `0x00B7B230` target, `D3DXMatrixInverse` (`0x01436F50`) of `+0x10` into `ESP+0x40`, `D3DXVec3TransformNormal` (`0x01436F2C`) of the target by it, plus `ESP+0x70..0x78` = the inverse's translation row: the target in Raiden's frame as a point; the old "addend taken as zero" DEVIATION is removed. `0x00DDE510(&p, &yaw, t, pos)` (listing): p = atan2(dy, √(dx² + dz²)), yaw = atan2(dx, dz); `0x5E` stores −p in `+0x90`, so a target below pitches the nose down as the untargeted 30° does.
- Input `0x00C096E0` (also `0xB4`'s `0x00C0E940`): `+0xB78` = !flag 0, `vtable +0x1D4(1)`, parry `0x00B8CD60`; phase 3: `vtable +0x34C` (forced event) → `vtable +0x314`, `+0x890..+0x89C` / `+0x1020..+0x102C` × 0, `+0x90` = 0, action `0xB`; `+0x27D0` bit 0 → phase 6; `vtable +0x320(1/60)` → phase + 1; other phases call `+0x320` for its side effects; `0x00B89F30` → `+0x90` = 0, `0x00B7E090(0)`; phase 5: chooser `0x00C070A0` with config `[0,1,1,1,1,0,1,0,1,1]` (listing `0x00C0985E`, `EDI` = 0 / `EBX` = 1), flag 0 → `0x00B94500(1,1,1)`, flag 0 and stick² > 90000 → walk 2 (≤ 810000) / run 3; phase 7: `0x00B86B00(1,1,1,1)`.
- Port: `controller/aerial_5e.rs` (`Controller::aerial_5e_tick`, engine `Host`), `RaidenWork::aerial_5e`, `ExeInput::Aerial5E`; `air_attack_choice` now starts `0x5E` (DEVIATION removed). Not modelled (no-ops in the host): the proxy switch `vtable +0x314` / `+0x318`, `0x00B884C0` (held object `0x00C11F90`), `0x00B94FC0` (as for `0x5D`), `0x0041CC40` on `+0x118C`, `+0x11A4` = 1, `vtable +0x34C` (the port's `CtlInputs` reports no forced event); `0x00B7B200` (linked object) is false as in `air_attack_choice`, so the rise pitch is the untargeted 30°; `0x00B7B230` reads the combat target. R-00 free play still never starts `0x5E` (skill `0x2000` not owned).
- Sub-weapon aerial / custom-weapon actions `0x9A..0xB4`: every Raiden requester is gated on a custom-weapon kind 1..5 (manager `vtable +0x68`): `0x00B86B00` (kinds 1..5, `0xB1` / `0xB3` / `0xB4` through `0x00B80980` = kind 5), the chooser `0x00C070A0` (`0xA6`, `0x9C`, `0xA1`, `0xA8`, `0xAB`, `0xAC`, `0xB0`: kinds 1..5), the light chooser `0x00C059E0` (`0xAF`: `vtable +0x68` == 5 and `+0x1400`, listing `0x00C05AA5`), the free-run input `0x00C07A90` (`0xB1` after `0x00B80980`), and the handlers' own chains (`0x00BA1AF0` → `0xA0` / `0xA4` / `0xB1`, `0x00BA1F00` → `0xA3` / `0xA4`, `0x00BA2F20` → `0xAA`, `0x00BA30A0` → `0xAE`, `0x00BC6760` / `0x00BDB200` → `0x9F` / `0xA0`, input `0x00B8F060` → `0xAD`). R-00 (category 1) sets slot 2 to 0 (`wp10f0`), so **none of them is reachable in R-00**; not ported. Their behaviours (dumped this batch) drive the custom weapon's own model (`0x00B7D0C0` + `0x494`, `0x00A9F3C0` motion requests; e.g. `0xB4` `0x00BA7D80` is `0x5E` with the weapon's motion `0xD` and `+0xB74` = 1), which R-00 never loads. `0x00BA0CA0` (0x9A), `0x00BA25C0` (0xA8), `0x00BA28D0` (0xA9 / 0xAA), `0x00BA7770` (0xB2) are not Ghidra functions (thunk-only entries; listings start with the usual `vtable +0x314` prologue); not decompiled. The A8CAF0 calls with these ids at `0x00B049F5`..`0x00B26DAB` and `0x00C0D5B9` / `0x00C0D9E1` are other classes' own action numbers, not Raiden's.
### Batch 15 (raiden 3): Raiden partial-row leftovers (2026-10-29)

- `0x00B87260` = Raiden vtable `+0x218` (`Pl0000::vftable` `0x0169C8EC`, slot `0x0169CB04`; also in a second table at `0x0169E86C`). Its caller is the object update `0x00ABB300`, every frame, right after vtable `+0x3C0` (`0x00ABB31D`, `MOV EDX,[EAX+0x218]; CALL EDX`). Gated on `+0x4F0`: `+0x73C` / `+0x748` count down and on reaching 0 store their `a` in `+0x730` and apply `(b, a)` with hold 0 (`0x00E04A00` + `0x00E049A0`) to Raiden's speed object and the attached bodies; then `+0x734` does the same with `(+0x738, +0x730)`. Back in `0x00ABB300`: with `+0x734` ≤ 0 a positive `+0x730` counts down by one (`0x00ABB329..0x00ABB33C`). Ported live: `ColourSet::tick` / `ColourSet::count_in` in `controller/tick.rs`, applied to `RaidenSpeed`.
- `0x00B87FF0` (from `0x00ABB300` at `0x00ABBAE4` and `0x00C064C0`), listing traced: bones in the order 0x12, 0x16, 0x91, 0xD1 (slots 2, 3, 0, 1); for a found, flagged bone the drift `stored − bone` (four words) has xyz rotated by `+0xF0` (`D3DXVec3TransformNormal`), the `+0xF0` translation x / z added and y = 0, then rotated by `+0xB0` with its translation (`+0xE0..+0xE8`) added; that goes onto `+0x50..+0x58`, the drift's w onto `+0x5C`, and `(vector, w)` to `0x00A12310` (thunk of `0x00A07870`). The flags `+0x2370..+0x237C` are never raised: the only stores in the image (instruction search `0x00400000..0x01500000`) are the zeroing in the constructors `0x00AC2180` / `0x00C02660` and at the end of `0x00B87FF0`; so the pin never applies in retail. `BonePins::pin` fixed (order, w, the `0x00A12310` vectors).
- `0x00B7CCC0` (`+0x3860` = 1, `+0x3838` = 300, `+0x384C` = 0, vt `+0x3E0(0xF0, +0x3870)`, "core_se_btl_overheat_in"): no xref, no `JMP` thunk and no copy of its address anywhere in initialised memory (new `Dump.java` command `m:<hexword>`, a raw 32-bit word search; it finds the vtable slots of `0x00B87260`). Dead code in the PC exe, so `+0x3860` is always 0 for `0x00B89E20`.
- `0x00B808D0` (callers `0x00BF75D0` QTE-area mapper, `0x00884EF0`, `0x008BB8D0`; `ECX` = Raiden, argument = the area message): with the message `+0x58` = 0, Raiden `+0xFE0` = the handle (`0x00A7C7F0` → `0x00A7C960`) of the message's `+0` object if it resolves (`0x00A81330`), else of its `+4` object. The port has no area handle / `+0xFE0` (its reader, contact pass `0x00BDA8A0`, is not live): stays partial.
- `0x00B87970`: the player manager's vtable `+0x58` is `weapon_kind` (`+0xE0`), 9 for R-00 (category 1), so none of the 3 / 5 / 6 / 7 rates applies in R-00 (the gate is vtable `+0x68` = `sub_weapon_kind` with `+0x1400`). Translated as the pure choice (`voice_pitch`); its caller `0x00B94790` is not live.
- `0x00BD6860`: air poses (`0x528` / `0x119`) when context `+0xE4` = 0 and (`0x00BBC850` or not standing `0x00BBB570` with `+0x188`); the port now uses `zangeki_bbc::air_stance` (the old `b.air && !b.landed` test while grounded is gone). Above amount 0.5 the "ZangekiHold" node parameter (`0x00A947E0`) is `2a − 1` while below 1, else 0.99 (port capped at 1 before). Not modelled: the kind-8 / `+0x330` sound-node `0x00E36AC0` writes and the per-slot rates (`param_6 / 60`), outside R-00's events.
- `+0x40B8` (`0x00B95140` / `0x00C064C0`): unchanged; `0x00B95140` is action 0x46's return (input `0x00BC3FA0`), set only when `DAT_01BEA060 & 0x2000000` and the return action is 0xB or 0, which the port's scripted-event return never is.
- Rows with empty notes refreshed from their functions.md entries (`0x00BB2F50`, `0x00BC27A0`, `0x00BCD390`, `0x00BCD870`, `0x00BE6620`, `0x00BE9590`, `0x00BF0530`, `0x00BF75D0`, `0x00C05000`, `0x00C088E0`, `0x00C08B10`, `0x00C09080`, `0x00C0EB60`, `0x00C0FFA0`, `0x00C104B0`, `0x00C1B9A0`, `0x00C29A50`). Not reached this batch: the other ~170 partial rows of `0x00B70000..0x00C2FFFF` (event QTE / Intercept / OnParts / DLC rows unchanged).

### Batch 15 (gekko): Em0030 partial rows re-checked, hit handler gates live (2026-10-29)

- Em0030 vtable base `0x01678644` (from `0x00B6DE50` at slot `0x01678794` = +0x150); slots seen: +0x6C / +0x70 feet (`0x00B61760` / `0x00B617C0`), +0x110 visible (`0x00B62900`), +0x150 start grab, +0x158 may release (`0x00B62610`), +0x15C (`0x00B62680`), +0x19C hit relay (`0x00B6B790`), +0x208 lock-on point (`0x00B61730`), +0x258 / +0x260 legs (`0x00B69290` / `0x00B69340`). Em0030Wire's `0x00B62C70` sits at `0x0167F2B0`.
- Think dispatcher `0x00B73B40` (after `0x00A8D560(1)`, then always `0x00B67880`): 0x10000 `0x00B6A200`, 0x10001 `0x00B6A270`, 0x10002 `0x00B6A310`, 0x10005 / 0x10006 `0x00B6A530` / `0x00B6A780`, 0x10008 `0x00B6A8D0`, 0x30001 `0x00B632F0`, 0x40000 `0x00B73040`, 0x40001 `0x00B737E0`, 0x40002 `0x00B73910`, 0x40003 `0x00B6B350`, 0x40008 `0x00B60F60`, 0x50000 `0x00B6BB80`, **0x50007 `0x00B61920`** (the old "legless think" name is wrong), 0x50008 `0x00B619D0`, **0x80000 `0x00B62140`**, 0xB0000 / 0xB0001 / 0xB0002 `0x00B6D590` / `0x00B6D610` / `0x00B6D690`, 0xB0004 `0x00B6DE30`. Exec dispatcher `0x00B73E60`: 0x10005 `0x00B6A560`, 0x10006 `0x00B6A7B0`, 0x10009 `0x00B63170`, 0x50007 `0x00B71740`, 0xC0001 `0x00B6A9A0` (others as in the TSV).
- `0x00B6BE30` (hit): the stagger meter `+0x1A08` (window `+0x1A04` = `+0x1A00`, limit `+0x1A0C`) only runs while `0x00B62B50` (`+0xE68` bits 0x10000 / 0x4000000 clear); staggered already it empties; the blow bits 0x800 and 1 (1 also plays control effect 0x18E) request 0x60004 only when not hidden; 0x20000 → 0x60002. The writers are live in the port: 0x10000 by the leg-cut fall `0x00B6CE60`, 0x4000000 by the request `0x00B66B20` for the 0x70000 family (cleared by the next non-0x80000 request with mask `0xEBFF17FF`). At 0 hp it calls vt+0x15C (self, and the partner `+0xA84` when linked to us) before requesting 0x80000; `0x00B6CFB0` / `0x00B6D4C0` do the same at step 0. Now live (`Gekko::on_hit` / `take_hit` / `death`); the earlier "meter off in jump slam / land / leg cut" stand-in is gone.
- `0x00B6FDE0` picks the incoming hit and sends it to `0x00B64880` instead of `0x00B6BE30` once `+0x4E4` is up (0 hp, death bodies): hit stop, vt+0x220(10) and the relay with word 1, no damage. Live in `Gekko::on_hit`.
- `+0x183C` (wall check `0x00B6F890`, stored by `0x00B6FC90`) readers: `0x00B6F6A0` (side reaction: with `+0x183C` clear and `+0xE68` 0x20000 nothing; past step 0, |yaw| 70°..135° → 0x40004, behind → 0x40005, param 3 / 4 by the sign of `+0xA9C`), the wait think `0x00B73040` (walk 0x40002 only with `+0x183C` clear and dist² > 64 or `+0x17F4` = 0), the walk think `0x00B73910` (past 3 m it keeps walking only with `+0x183C` clear, else SetWait; `0x00B6F6A0` after the turn branch). Wired: walk think (both) and the wait think's walk gate; the wait think's `0x00B6F6A0` call is not placed (the port's wait think is restructured).
- `+0x17FC` is the attack line `0x00B671A0` result, written every frame by `0x00B6FC90`, read by `0x00B629F0`, `0x00B62A10`, `0x00B62A40`, `0x00B68060`. `0x00B62A10` gates the turn end's roll 0 / 2 → 0x50007 (dist² < 225); not wired because 0x50007 (`0x00B71740`, think `0x00B61920`) is only a pure plan. `+0x182C` (path ray `0x00B66D60`): no reader in `0x00B60000..0x00B78000`.
- Not reachable / not found: a vt+0x208 consumer for enemies, vt+0x158 / vt+0x19C callers (holders, hit system), Em0030Wire hit-kind queries, the partner object `+0xA84`, the voice object `+0xA50` / `+0x7B0`, the cut-control object `+0x370`, routes (PathNo default 0 vs the port's -1 still open; route setup `0x00AA0BA0` is called from `0x00B69F50` and ~40 other classes), the group queue consumer.

## Batch 15 (game work)

Partial rows 0x00C30000..0x00CFFFFF re-checked against the exe (2026-10-29).

- `0x00C58490` (best lock part in a direction): the exe runs the radius `+0x10` + extra pass first (the code after the begin == end test) and the reach `+0x18` + extra pass only when it finds nothing; the port had them the other way round (fixed). Every part must pass `0x00C414C0` (active, `+0x64` non-zero, `0x00C26190` for the owner, flag 4 clear), the asker's own owner is skipped, a strictly higher priority wins when its |angle| < the half angle, an equal one when its angle is smaller, then the asker's vtable `+0x280` line-of-sight (0 = clear). The winner's owner (`0x00A81330`) goes to `0x00C4E8F0` with the asker's point; a non-null result replaces the winner. Wired in `player/targeting.rs Ctx::best` through `LockOnParts::screen_pick` (DEVIATION: its window, halves of the sizes `0x00F98A90` / `0x00F98AA0`, is the viewport test of `screen_x`).
- `0x00C414C0`: its R-00 caller is the target switch `0x00C57F00` (from `0x00B856E0`); the other caller `0x008D0BF0` is outside R-00. `+0x64`'s writer was not found (taken as set).
- `0x00C4D1A0` (owner, v): writes `+0x34` of every active record of that owner under the manager's lock; the port derives `+0x34` from alive each tick, the explicit 0 / 1 calls are not kept (partial).
- `0x00C5E350`: the enemy manager's message queue (id counter `+0x8645C`, a pool slot `0x00C5A1D0` linked by `0x00C56A80`, 9 target words + 12 message words, byte `+0x27` set when there is no sender, else the sender's `+0x4F0` refreshed through `0x00A7C960(0x00A7C7F0())`); the dispatch side was not traced (partial).
- UI helpers `0x00CAC330`..`0x00CAD560` matched against the exe; `0x00CAD560` (cursor y in UI units, full screen) subtracts the display-settings word `+0x5C`, not the x margin `+0x58` (fixed: `CursorSpace::margin_y`). `0x00CAD2A0` is an interlocked test-and-set of the UI manager's `+0xD50` (returns the old value; 21 callers, among them `0x00438910`), ported as `take_flag_d50`.
- Alert director queries `0x00C3C970`..`0x00C3D150` (callers: `0x00C49270`): `0x00C3C970` starts its minimum at `DAT_016A6640` = 1.0e8 (fixed) and filters on the soldier's `+0x4E4` = 0; `0x00C3CA80` / `0x00C3CC30` skip a soldier whose `+0x4B0` is 0x20040 while `DAT_01BEA094 & 0x20000`; `0x00C3CF00` returns 0 for `0x00A82EC0(4)` or action 0x20040 (bit clear) / 0x20060 / 0x20080 / 0x20081 / 0x20190 / 0x20220; `0x00C3CFE0` returns 1 for those actions at the levels given, or when `0x00C20560` gives 0 and the level is 4; `0x00C3D150` needs every soldier within `+0x3C` of the player to be action 0x21010 at level 1. The port's `SoldierView` has no action id, so these branches stay out (partial).
- Sound tables `0x00C76440`..`0x00C771B0`: the index words `DAT_01DBD180` / `DAT_01DBD184` are written only by `0x00C76270` and `0x00C76D60`; the tables are never filled in the port and the emitter setups `0x00C76FC0` / `0x00C77040` are Wwise calls (partial).
- Set slots `0x00C9E8B0`, `0x00C9EA70`, `0x00C9EAB0`, `0x00CA12C0`, `0x00CA36D0` and `0x00C3D2A0`, `0x00C3D9D0`, `0x00C40800` match their ports (translated). `0x00CA01F0` also re-attaches a stale `+0x10` handle through `0x00A18D70(+0x10, +0x14)` (not in the port). `0x00C81FB0` returns a read result other than 0 / 1 unchanged. `0x00C420C0` ends by calling `0x00C29A50`. The collectibles `0x00C3D870` / `0x00C49970` match `game_mgr.rs` but the pick-ups use `enemy/item_collect.rs`.
- Path walker `0x00C6C950`, `0x00C70CA0`, `0x00C73380` (+ thunk `0x00C73E90`): ported in `enemy/path_walker.rs` but the object-base callers' ports hold no `PathWalker`, so they are not called (partial).
### Batch 15 (engine): Engine partial rows 0x00D00000..0x00EFFFFF re-checked (2026-10-29)

- `0x00E30220` (root-motion apply): the word `+0x58` is a matrix pointer (the listing does `TEST EAX,EAX` on it and passes it as the matrix of `D3DXVec3TransformNormal`), not a yaw. The rotation is built from the identity with each non-zero angle *pre*-multiplied (`D3DXMatrixMultiply(M, R, M)`: Z, then Y, then X), then `M × base(+0xB0)`: row-vector product Rx·Ry·Rz·base. `apply_root_delta` fixed (it had Rz·Ry·Rx and a Y-turn by a float). Its only caller `0x00E3F050` (model motion update) is not ported.
- `0x00E2D850`: the same body as `0x00E2D7E0` (thiscall on the node; snap flag `+0x64` of `+0x10` & 0x100000); `seconds_to_frames` covers both, used by `motion_owner` (`0x00E37190` / `0x00E37790`).
- `0x00DA8EA0` (StateNormal reset): offset vector (0, 0, `+0x4F4` × −1.0 (`0x0163B73C`)), pivot y + 1.4 (`0x0163C148`), `+0x4E0..+0x4F0` = (0, 1, 0, w, 0) up, fov `+0x4F8` = 50°, Euler order 5 (`0x00DDC1D0`), × frame `+0x390`, eye = R·offset + frame translation + pivot; view record copied to `+0x410` and `+0x460` (`0x00DA01F0` twice). The subject: `DAT_01BEA094 & 0x20000` → `0x00C13920` vt+0x28(1), else `0x00A81330`; then `0x00A7C8A0`.
- `0x00DDF0F0` (used by `0x00DE5B60`) read: matches `camera_hw::project_raw` (|−z| < 1e-6 → viewport centre, depth 0).
- `0x00DE01A0` / `0x00DE05B0` look-at: the degenerate threshold `PTR_0163B564` and the translation factor `DAT_016C4358` (f64) read 0 in the image and no instruction stores to them (`m:` / `g:` searches); left inferred (1e-12, −1).
- `0x00EB5C50` / `0x00EB5760` (filter / fog Work blend): start stores the forced weight `+0x442C`; same (room, no) pair → nothing; a running blend (timer `+0x4428` < 0) forces frames 1; the from-Work is the current (`+0x1180`, weight ≤ 0) or the last target (`+0x3A00`); timer `+0x4424` = 0. Step (forced weight < 0, timer ≥ 0): timer += `DAT_01640380` (0 in the image: a runtime step) *before* w = timer / frames (frames 0 → 1); w > 1 → 1, timer −1, the target copied; then `0x00EAC200(+0x2FE0, +0x3A00, w or forced weight)`; the rest of the step is the area debug print (`C:R%03x_%d`), the `+0x4494` toggle, `0x00EB50C0`, `0x00EACEB0`, the colour scale reset `+0x580..+0x58C` = 1 under the critical section.
- `0x00DDB140` is the DirectInput device setup (cooperative level, data format, enumeration callback `0x00DDA0E0`): `0x00DDB2A0` / `0x00DDB430` marked translated with `DEVIATION` (OS input layer).
- `0x00DE21A0` (Euler slerp) from the listing: band constants are f64 `0x016C4FC0..0x016C4FE8` (∓89.5°, −90.5°, −90°, +90.5°, +90°); the inner band branch compares the pitch with the zeroed offset register (0), so `y ≤ 0` → −89.5° − y, else +89.5° − y. Past t = 0.5 it tests `b`'s pitch, compares wrapped differences (`0x00DDEF80`) of (a, b) and (equivalent of a (`0x00DE34C0`), b), takes the nearer one into the order-5 quaternions; up to 0.5 the same with `b`'s equivalent. A zero difference returns the nearer end unshifted. The reference of the final `0x00DE13C0` is `a` past 0.5 and `b` up to it (stack offsets of the `D3DXQuaternionSlerp` output and the `0x00DE13C0` arguments); then y − offset, wrapped. `mgrr-anim::motion::slerp_euler` had the reference the other way round.
- `0x00DA0690`: forward point = (0, 0, 1) through the order-5 Euler of `+0x1E0`, the frame `+0x390` rotation, plus `+0x3C0` translation, × scale. `0x00DA9660` (point request, slot `+0x6E8 + 0x270 + i×0x40`: flags |= 1, point `+0x10`) drops the request when gate > 0 and the clamped acos angle between that vector and `point − +0x460` exceeds the gate. Callers: `0x00C775F0` (trigger camera flag 4 with `0x00DA9760`) and many enemy routines.
- `0x00D7DEA0`: `CollisionCapsule` factory (0x5A0 bytes from `DAT_01B7C0B8`, `0x00D7C050` init, setup `0x00A6B690`).
- `0x00EB0240` re-read: matches `DofState::area`.
- `0x00DC1300`: `+0x8B4` = mode; kind `+0x8C8` == 1 → warning `DAT_016C42F8`, else kind 0 with `+0x8C0` = 10, `+0x8C4` = 5; `+0x790` / `+0x794` = 0; `+0x880..+0x88C` = (0, 0, 1.4, 0).
- Not resolved: the `0x00DE01A0` globals (above); the `DAT_01640380` step of the fog blend; `0x00E278A0` / `0x00E28240` mirror and direct-read paths in `mgrr-anim`.

## Batch 16 (enemies): enemy message queue, Gekko object fields (2026-10-29)

- Queue object (the `this` of `0x00C5E350`): a lock at `+0x00` (used while `+0x18` is set), the active list (head `+0x34`, end `+0x38`), the free list (head `+0x50`, end `+0x54`), 0x100 records of 0x864 bytes at `+0x58`, id counter `+0x8645C`. `0x00C5E290` allocates both list blocks, links every record into the free list and zeroes the counter. `0x00C5A1D0` takes the free head and clears `+0x5C`, `+0x60`, the id (-1) and the 0x800-byte bit set; none left gives -1 from `0x00C5E350`.
- Record: `+0x00` id; target words `+0x04` delay (s), `+0x08` duration (s), `+0x0C` receiver count wanted (-1: the record ends after its first dispatch because the end test is `count <= taken`), `+0x10` corps (< 0 all 32), `+0x14` group (< 0 all 16), `+0x18` member slot (-1 group object only, -2 group object and all members), `+0x1C` receiver `+0x80C` filter (0 any), `+0x20` receiver action `+0x4B0` filter (-1 any), bytes `+0x24` deliver again, `+0x25` sender may receive, `+0x26` (unread), `+0x27` no sender check (forced without a sender); message words `+0x28` id, `+0x2C` area kind (0 none, 1 box `0x00C15BE0`, 2 sphere `0x00C283D0`, 3 cylinder `0x00C28410`; params from `+0x30`), `+0x48..+0x50` point, `+0x54` extra word; `+0x5C` dispatched time, `+0x60` receivers that took it, `+0x64` one bit word per (corps, group): `0x80000000 >> slot` per member, `0x8000` for the group object.
- Update `0x00C61D10` (from the manager update `0x00A54490`, after its spawn passes and before the alert director `0x00C49270`): per record `0x00C5E5E0`: delay > 0 counts down by time scale × 1/60 (`DAT_0163BB98`); else, with the sender check, the sender must resolve with `+0x4E4` clear or the record ends; then `0x00C59EB0`, the duration counts down, `+0x5C` up; ends at duration ≤ 0 or count ≤ taken. `0x00C62090` (drop a sender's records) has no caller.
- Dispatch `0x00C59EB0`: corps < 0 → every corps × group through `0x00C4F330` (the group loop breaks when the count is reached, the corps loop goes on); group ≥ 0 → `0x00C4F330` once; else every group of the corps (returns when the count is reached). `0x00C4F330`: the group object (`0x00C9EA70`: group word `+0x660` = 1 and its handle live) first unless member ≥ 0, -1 returns after it; then member slots 0..15; a member or kind filter returns at the first match. Each receiver must pass `0x00C41910` (action filter, not the sender unless `+0x25`, inside the area on its `+0x40`) and is called through vt+0x268 (sender, `+0x5C`, message words); a true return sets its bit once and counts it.
- Senders in R-00: `0x00A85670` (delay 0.5, duration 0, the sender's corps `+0xB9C`, group -1, member -2, no area, point = `+0xD30` or the sender's position, bytes 0/0/1/1, word -1); `0x00A85780` (delay 0.5, duration 180, all corps, cylinder radius = caution manager `+0x138` (30.0), height 40 from 20 m under the sender); both from the level-4 entry `0x00A87550` (message 2), `0x00A85670` alone from the level-2 entry `0x00A87430` (message 1); `0x00C88350` (`cActEmMsgDirectByNumber`: delay 0, no sender, the trigger's corps / group / member, word = trigger `+0xC`). Other senders (`0x00B07FF0`, `0x00B11540`, `0x00B40AF0`, `0x00B697A0`, `0x00B69840`, `0x00BA3EF0`, `0x00C60BC0` dash / touch sense, `0x00C874C0`, `0x00C87590`) are not traced.
- Port (`enemy/msg_queue.rs`, live): the queue runs every frame in `enemy_tick`; member slot = `SetNo` (the port's mapping of the corps table), no group objects, receiver action / kind filters not mapped (all R-00 senders pass the any values). Receivers' returns: Em0030 `0x00B675F0` exactly (`decisions::message`); soldiers take while live (their per-message returns only matter with a receiver count, none in R-00). The group alarm now arrives 0.5 s after the send (was next tick, inferred) and message 2 also reaches other corps' members within the cylinder.
- Em0030 `0x00B675F0`: message 1 → caution level 2 at the point (`0x00A883F0(2)`) is not hosted (the Gekko has no caution manager in the port); 2 → level 4 (port: `Brain::found`); 9 / 0xF → `+0xBE8`; 0x15 → `0x00AC4710(word)` + `0x00A8D710`. Rejects everything while `+0x4E4`.
- Gekko fields: `+0x7B0` is a `RigidBodyCollision` (0x3C bytes, ctor `0x008F4670`, made in `0x00B722B0`), not a voice object; `0x00B60B80` / pause / resume call its vt+0xDC. `+0xA50` = 1 once `0x00ACF600` (in `0x00B722B0`) has made the body child `Em0030Body` (0x20031; Em0033Body 0x20034, Em0035Body 0x20036), handle `+0xA4C`. Every `+0xA50` test in Em0030 guards the kill registration vt+0x344 = `0x00AC8710(3, kind, notify)`: hit at 0 hp `0x00B62B20(kind 4 if hit +0x90 & 0x200 else 0, notify = bit 0x800)`, `0x00B634D0` (3,0,0; `+0x6BC` = 1), `0x00B69220` (3,1,1 + vt+0x364(0x20030)), `0x00B693B0` (3,1,1 before 0x80001 / 0x80004), exec 0x80002 step 0 `0x00B64C10` (3,3,1), `0x00B6CDB0` (3,0,0). Registration is once (`+0x4E8`), so a hit death without bit 0x800 is never counted by the game work. Not wired: the port's `kill_reg` counts every death and `GameWork::kill` has no kind; the hit record's `+0x90` bits are not passed to the Gekko.
- Still open: the partner `+0xA84` (the grab bodies' partner; no writer traced in this batch), the cut-control object `+0x370` (written at `0x00B77D97` with the result of `0x009F8B40`; class not identified), the item holder of vt+0x158, path walker callers and the `PathNo` default (not reached), model motion update `0x00E3F050` (not reached).
### Batch 16 (raiden)

- `+0x40B8`: writers `0x00B95140` (= 1) and the inits `0x00AC2180` / `0x00C02660` (0); cleared by `0x00C064C0` (`0x00C066C8`) once `0x008E2740(+0x764)` holds (the ground proxy's flag 8 with state 2: standing). Readers (instruction search `0x00400000..0x01200000`): `0x00B89E20` (Blade Mode allowed), `0x008649D0`, `0x008A8CB0` (other characters' copies), `0x00C064C0`. `0x00B95140` sets it only with `DAT_01BEA060 & 0x2000000` (the QTE bit: `0x00BEE830` sets it, `0x00B96B30` / `0x00BA6810` clear it) and return action `+0x3DF4` = 0xB. The `0x00B89C20` callers that pass 0xB are `0x00B66210` and `0x00B660AD` (event types 0xD / 0xE); R-00's are `0x00C0B9F0` (0x79, type 8), `0x00C07A90` (0, type 9), `0x00BC78E5` (0x44, type 0x16) and `0x00548800` (0xF8, type 0x24). So `+0x40B8` stays 0 in R-00 (Blade Mode never blocked by it); not ported.
- `0x00B95140`'s `+0x10A8` branch (word, signed): ≥ 1 → `0x00A8CAF0(0x49, 0, 0, 0)` (sets action `+0x618` / step `+0x61C`, the old pair to `+0x628`) and `+0x10A8` kept; else the return action / step. `+0x10A8` writers: `0x00B7DF20` (its unit argument: 0x2AA for the Zangeki jump, 0x52A for the vault Zangeki), `0x00B7DBE0` (−1), `0x00BC14E0` (−1), `0x00C02660` (−1), `0x00BCD390` / `0x00BCD870` (Datsu enters; value register not traced). Both R-00 events that end through action 0x46's return (`0x00BC3FA0`) set it first, so they end in action 0x49, not in the fall (the old port entered `Act::Fall`; their execute ends' `0x00D82510(0xB, 100)` is the work's node 0xB = `DeadStatePl0010`, not action 0xB).
- Action 0x49 = `0x00BC14E0` (handler table `0x00C054D4` entry `0x00C055F8` → thunk `0x00C050EF`): `vtable +0x314` (`0x00AC0C90`, gravity off); step 0: `0x00AA4080(+0x10A8, 0, 0, 1.0, 0x8000000, 0, 1.5)` (unit 0x2AA = `7502`, 0x52A = `6066` in `pl0010_animationMap.bxm`), step 1; step 1 (also the first frame): `0x00E26E90` / `0x00E22F10(0)` / `0x00AA36F0` on the motion player, then when the three slot words `+0xB8 + +0xC4 + +0xD0` = 0 or `0x00E36060(0)`: `+0x10A8` = −1, `vtable +0x388(0)`, `0x00BA6810(1, +0x3DF0 != 8)`, `0x00DA8810(0)`, `0x00DB3E80(0, 1, &DAT_01BEA1D0)`. Ported as `Act::EventUnit` (`controller/event_unit.rs`); not made: the QTE exit, the camera calls (no `DAT_01BEA060` 0x2000000 bit live in the port), the one-frame delay (the port enters on the event's last frame).
- `0x00BD6860`: the "sound node" writes are `0x00E36AC0` = a motion node's **speed** `+0x68` on the Hold slots (`param_2` = `+0x3C`, `param_3` = `+0x40`, `param_4` = `+0x44`), each behind `0x00E26E90`: amount a ≤ 0.5 → `+0x3C` 1 − 2a (0 above 0.5), `+0x44` / `+0x40` a (1 above 0.5), with `+0x330` = 1 slot 0 at 1 − a (0 above 0.5); event kind `+0x40C8` = 8 (the Zangeki jump, reachable) adds `+0x3C` at 1 − a; kind ≠ 8 or `+0x330` in 3..5 first `0x00A95E60(+0x3C, 0)` / `0x00A96030(+0x3C, 0)`. Not modelled: the port draws one blended angle pose and has no per-slot speeds.
- `0x00DA9820` callers: the engine camera states `0x00DBE570` (2), `0x00DCA7C0`, `0x00DC1740`, `0x00DC3170`, `0x00DC48D0`, `0x00DCC900`, `0x00DD1CF0`; none is Raiden's. `0x00DA9660`'s only R-00 caller stays the trigger camera `0x00C775F0` (flag 4): camera group, not wired here.

### Batch 16 (game work): kill gate, path walker chain, trigger word (2026-10-29)

- Gekko kill registration live: `0x00B62B20` (hit at 0 hp, from `0x00B6BE30`) passes kind 4 when the hit record's `+0x90` has 0x200 (else 0) and notify = `+0x90` bit 0x800; `0x00B6CDB0` (3, 0, 0); the cut `0x00B693B0` (3, 1, 1). `Gekko::kill_reg` keeps the first call (the registration runs once, `+0x4E8`); `enemy/mod.rs` counts it through `GameWork::kill_as(3, kind)` only with notify. `+0xA50` taken as set (every placed Gekko has its `Em0030Body`). Not ported: `0x00B69220` (vt+0x338, 3,1,1 + drop), `0x00B634D0` (vt+0x2F8, 3,0,0), exec `0x80002` `0x00B64C10` (3,3,1): no port of those paths. Raiden's hit records always carry 0x800 (`raiden_hits`), so his kills count; `take_hit` deaths (no record) keep the counted kind-0 stand-in (DEVIATION).
- `0x00C1B7F0` (game work `+0x44(class, how)`): how 3 first calls `+0x34(0)`; `+0x88` += 1, `+0x38 + class·4` += 1; `+0xC` (chain refresh) only for class 0..2, so a Gekko kill (class 3) does not restart the chain; how 0..4 → `+0x74`/`+0x78`/`+0x7C`/`+0x80`/`+0xB4`.
- `PathNo` default: `0x00CA1790` writes 0 to `+0x58` before the reads (port now 0). Only the Gekko placement `0x00B69F50` reads `+0xB08` (`0x00AA0BA0(PathNo, corps)`, route start when != -1 and `SetRtn` 1). R-00's Gekkos (pa10, 4) name `PathNo` -1, `SetRtn` 0 (ignored test `r00_gekko_routes`): no route start.
- Path walker chain: `0x00B69F50` → `0x00AA0920(WaypointNo +0xB0C)` makes the walker `+0x7D8` (WaypointNo < 0 → graph `DAT_01D64500`, else `0x00C68660` layer) for every Gekko; the base pre-update `0x00A9D2F0` runs `0x00C73380` (thunk `0x00C73E90`) each frame; `0x00B67D50` (from `0x00B6FC90`) calls `0x00A8D330` → `0x00C6C950` when no search runs (`0x00A979D0`) or `+0x18D4`, then `0x00AA09C0` (→ `0x00A8D640` → `0x00C70CA0` every 10 steps) with radius 1.5 (4 in 0x40002), arrival `0x00A8D380` → `+0x18D0`, node changes of `0x00A8D400` → `+0x18D4`, steer point `0x00A979F0` → `+0x18E0` (used unless arrived / `+0x17F4` with `+0xA8C` > 400 or link bit 6 / `+0x1830`), `+0xE68` 0x20000 while steering by node, `0x00A8E880` the move target. Not wired: the port has no per-enemy walker and loads no phase graph at runtime (`0x00C75F70` only in tests), so the Gekko still walks straight at the target (inferred arrival distance).
- `cActEmMsgDirectByNumber`: init `0x00C80B80` (vtable `0x016B0260`, factory `0x00C99A70` case 0x89, 0x10-byte object): `+8` = message id from the name (`0x00C15C50`), `+0xC` = block `+0x34` when the block is 0x38 bytes. `0x00C88350` sends `+0xC` as the message's last word: now carried (`Out::EmMsg::word`).
- `0x00C81FB0`: returns the read result unless 0 (copy only on 1); ported.

### Batch 16 (raiden 2)

- `+0x10A8` is a 16-bit field (every access is `word ptr`; `0x00B95140` tests it with `TEST AX,AX` / `JLE`). The Datsu inits both end with `+0x10A8` = −1 (`OR EDX,-1` → `0x00BCD817` in `0x00BCD390`, `OR ECX,-1` → `0x00BCDBA5` in `0x00BCD870`, after `+0x3DF4` / `+0x3DF8` = 0), so no event unit follows a Zandatsu.
- Action 0x49 step 1's engine calls are the motion player's own tick: `0x00E26E90` tests the node's valid bit `+0x94 & 1` (engine error print otherwise), `0x00E22F10(arg)` sets the play state `+4` = 1 (3 for a non-zero argument), `0x00AA36F0` refreshes the object's motion-event list `+0x774` (12-word entries, speed from `0x00E36970` or −1). The end's camera calls `0x00DA8810(0)` / `0x00DB3E80(0, 1)` are now made.
- `ZangekiOnParts` part type (state `+0x38`, `0x00BB75F0`): from the context's part bone `+0x408` (written by `0x00BE8F50` with `0x00BF5600`'s bone argument; the target handle goes to `+0x404`): −1 → 0xC, 6 → 1, 0xE → 0xD, 0x18 → 0xE, 0x20 → 6, 0x26 → 5, 0x2B → 4, 0x3A → 8, 0x110 → 3 (target `0x20200`) / 0xB (`0x2020A`), 0x111 → 2 / 10, 0x112 → 7, 0x114 → 9, 0x409 → 0xF, 0x509 / 0x609 → 0x10, else 0. Phase 0xC of `0x00BFFF20` reads it (camera return 5 for 0xC else 25; 0xF calls vt `+0x6C`, 0x10 `0x00A92F90` + `0x00E36B80(0)`, others `0x00DA8EA0`). RAY's part bones never give 0xC, so the R-00 return is always 25 (the port used RAY's area kind 0xC: fixed). The enter also posts the tutorial message `DAT_01D61384` = 0x10 when `DAT_01BEA090` bit 31, 0 < type < 0xC and difficulty < 3.
- `0x00B7AA80` (slow stop): slow-out sound only with `+0x3438`, timers `+0x341C` / `+0x343C` / `+0x3454` = −1, `DAT_01DC08D4` / `+0x3458` = 0, `0x00EAA6E0(10, 0)`, time groups 0..2 at 1, `+0x3434` = 0. `ZangekiOnParts` calls it in phase 0xC and again in its exit `0x00BD0590` (port: `on_parts_exit_ctx`).
- `0x00BBC7F0` (exit hook): clears `DAT_01DC08BC` unless the request is 0x32 / 0x33 (the Datsu states).

### Batch 16 (raiden 3)

- `0x00BE9590` (whole function read, 1611 bytes): `+0x2C14` (lock-out, float) counts down by `+0x910` and blocks the check while > 0 (writer not found by instruction search); no check with `Flag0` bit 7 or the QTE bit. Per hit record (`+0x67C`, count `+0x684`, 0x150 bytes): kinds 0 / 1 / 2 / 0x1B0 / 0x147 and `+0x8C` 0x2000 skipped. `+0x8C` 0x400000: `+0x2824` = 1, record `+0x130..+0x140` → `+0x2830..+0x2840`, relay word 2, action 0x4D (not ported). Else: `+0x2C18` = level `+0x11` > 5; sword lock when the attacker's `vtable +0x17C` and `+0x184(kind, +0x4F0, rec)` = 3 with the attacker in 60° (`0x00B87DF0(+0x1070)`) or in the lock list (`0x00BC4610`), stance and step < 2 and the attacker's `+0x14C(0x10, 0)`: QTE bit, `0x00B8A040(0,0,0)`, message 0x10 both ways (no port enemy answers ≠ −1). Parry when the reply is −1 and either (`vtable +0x360` = `0x00AC0B30` and step `+0x61C` < 2 and `+0x940` (Flag0 bit 11) and `+0xB90`) or (not `+0x360`, `+0xB90` and Flag1 bit 1 = flag 0x21); the front test does not gate the parry. Then `+0x90` = 0.0, `+0xB90` = 0, attacker handle → `+0x2C1C`, perfect = flag 0x2C / 0x2D / 0x2E by difficulty 0 / 1 / 2..4, `0x00BC31D0(0)` (energy take of 0 unless `DAT_01BEA090 & 2` or `+0x3854` > 0), game work `vtable +0x40`. Record `0x100` (guard break): action 0xBB (0xBC with `+0x2C18`; air `+0x68C` → 0xC0), `0x00DDA360(0, 1, 1, 8)`, relay word 8, no hit stop / invincibility / sound. Else sound object `0x00C209F0` `+0x14(0xD)`, action 0xB9 (0xBA with `+0x2C18`; air 0xBF), word 2; perfect without record `0x1000`: 0xB8 (air 0xBE), word 4, `0x00D450C0` (RAY's hint on sub-phase 0x118, difficulty < 2); rumble `(0, 1, 1, 8)`, relay, hit stop `0x00B7AB80(15, 0.1)`, screen slot `0x00DA0F50(1, 15, 1)` on `DAT_01BEA1D0`, `vtable +0x220(30)`. Both paths end with `0x00B80980` (sub-weapon mode 5 with `+0x1400`) → `vtable +0x30C(damage / 2, 1)`.
- `0x00C04430` runs `0x00BE9590` before the invincibility (`0x00A8EF10`: `+0x8D8` > 0, or `Flag0` bit 6 → `0x00BBDC50` and out): the port now checks the parry first and no longer ignores every hit during `Act::Parry` (only the 30 invincible frames).
- `+0xB90` (int): `0x00B8CD60` sets 90 (and `vtable +0x220(0)`), the pre-update `0x00BF2740` decrements it in every action; `0x00B96BD0` reads it. `0x00B8CD60` enters 0xB7 (air 0xBD) only without Flag1 bit 1; with it only the counter is armed (port: `Controller::parry_arm` from `enter(Act::Guard)`). Port fixes: the plain parry unit is 0x3DA / 0x3DB by level > 5 (was alternating), the perfect parry honours record `0x1000`, guard break plays 0x3DC (`HitResult::GuardBroken`), the rumble and chip damage are made.
### Batch 16 engine notes (2026-10-29)

- `0x00DA9820` (x87 trace): output 0 is the **negated** pitch (the routine stores `-pitch` over its pitch slot before writing), output 1 `wrap(atan2(-dx, -dz) + pi)`, output 2 `atan2(-u.x, u.y)` of the up vector after `Ry(-yaw)` then `Rx(-pitch)`. `0x00DE5380` (same order, via `_CIatan2`) keeps the pitch positive.
- `0x00C775F0`: three requests, all to slot 2, in order: flag 1 pitch `+0x04` (`0x00DA9760`), flag 2 distance `+0x2C` (`0x00DA9790`), flag 4 pitch `+0x20` + point `+0x10` with gate `+0x24` (`0x00DA9660`); frames `+0x08` / `+0x34` / `+0x28`, each counting down only when non-zero. Flag 4's setter `0x00C783E0` is called only by `0x00C887A0` (vtable `0x016B0914`, act `CameraFocus`), absent from R-00 trigger files.
- `0x00E3F050`: passes when `+0x94` bit 1 and `+0x9C`; the passes (control nodes `0x00E418A0` over `+0x32C`, pose `0x00E3EF70`, expressions `0x00E35750` if bit 4, constraints `0x00E3C3B0` if bit 8) are skipped when `+0x90` bit 4 is set and the owner `+0xA0` is missing or has `+0x470` set; root by `+0x334` unless `+0x90` bit 1 (1 `0x00E2CE30` + `0x00E30220`; 2 / 3 `0x00E36D20` + `0x00E26D90` / `0x00E26DF0`; 4 `0x00E332B0` only; other `0x00E332B0` + `0x00E30220`); the camera step `0x00E3A2C0(+0x98)` only after the passes.
- `0x00EB5C50` (listing): new frames forced to 1 when the **stored frames** `+0x4428` are negative (not the timer); weight < 0 / NaN copies the current blended Work `+0x1180` into the from-Work `+0x2FE0`, weight ≥ 0 the old target `+0x3A00`. `0x00A45590` always passes −1. `0x00EB5760` is called from `0x00A4B080`; its step runs while the timer is ≥ 0.

### Batch 17 (raiden)

- `0x00AC0B30` (vt+0x360) covers 0xB7..0xBA / 0xBD..0xBF at step <= 1. `0x00B96FA0` never passes step 1, so 0xB8..0xBA count as the stance for their whole length; 0xBB / 0xBC do not. `parry_check` follows this (`Controller::parry_broken`).
- `+0x790` is only written by `0x00A96270`, called only from `0x00AA36F0` (a per-object vtable slot plus class wrappers). `0x00AA4080` and `0x00B96FA0` do not call it, so the parried action's first frame reads the old motion's flags.
- `0x00B8CD60` spends no press; the stance's step 0 does through vt+0x394. The port's inferred clear in the Flag1 bit 1 path is gone.
- `0x00B8CD60` flag 31 exception: action 0xC6 with `+0x27E0` != 0. `0x00BF35C0` step 0 adds 1 to `+0x27E0` while `+0x27E4` > 0, then sets `+0x27E4` = 30. Live as `flinch_repeat` / `flinch_timer`. Angle pi for class 0x20600 (Sam, `Controller::duel`); skill 0x1000 in the air gates `parry_wanted`.
- `+0x2C14`: the only stores are the three class copies' own `-=` in `0x00885750`, `0x008BBC10`, `0x00BE9590`. The `0x00A476E0` store is another class (a stage settings parser). So it stays 0 and the lock-out never runs. `+0x2C18` holds the level > 5 bool; the old note's `+0x2C1C` handle is not in this function.
- Record `0x400000` is not a grab: action 0x4D `0x00BE9BE0` plays 0x3D8 (blend 0.0667), runs `+0x920` from 60 down, turns to the point and moves Raiden away from `+0x2830` at 1 - 0.1 d (minimum 0.2), no damage. Built by RAY `No` 0x12 (kind 0xB7, `0x00AEBC09`) and Sam's `0x00413B80` / `0x00415050`. Not ported: the point is hit entry `+0x130`, past the 0x110 record, and its writer was not found (searches of `+ 0x130],` and `+ 0x684]`).
- Air parry: 0xBD = `0x00B97340` (0x3E2, 0x3E3 at step 2). 0xBE..0xC0 share thunk target `0x00B976E0`, which Ghidra has no function for. Not ported.
- `ZangekiNormal` vtable `0x016A1FA4`, init `0x00BB7550`: `+0x40C8` = 1, `+0x30` = 0xB4, `+0x34` / `+0x38` = 0, `+0x3C` = 1, child 0x43, no BGM. `0x00BBC1E0` (BGM by kind 0..4) has no call or pointer in the exe; Ghidra leaves it undisassembled. The port's plain enter BGM is removed.
- `0x00EB5C50` fog snapshot left open: copying the blended Work needs a field blend of `0x00EAC200`, and every `fog_works` reader takes indices. `0x00EB2490` is a 4.5 KB light / constant builder, not read further. `0x00E3F050` stays unwired: mgrr-anim has no cModel block.

