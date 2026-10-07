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
| `0x00E7C560`, `0x00A28A20` (→ `0x00A45590`, `0x00A28C40`) | Graphic rate ease → lighting blend stage → event GAD | partial | `cutscene::graphic` + `blend_filter` (the screen filter); material lights / fog not blended |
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
| `0x00DAEB80` | entry selection | partial | `CamFactors::select`: `Flag` bit 31, motion / phase ranges; object ids, areas, situations, sub-phases not evaluated |
| `0x00DB17F0` | factor work init | translated | `FactorWork::new` (collapse 60 f, limits from `<Common>`, first update resets) |
| `0x00DC25C0` | factor work update | translated | `FactorWork::update`: ease / delay clocks, AngX control delay, limit ease |
| `0x00DBAFD0` | current values | translated | `FactorWork::compute` |
| `0x00DB51C0` | ease value | translated | `Ease::value` (`_CIpow` cases included) |
| `0x00DA58C0` | S curve | translated | `s_curve` |
| `0x00DD1F30` | `CameraStateNormal_update` | translated | `FollowCam::tick` order |
| `0x00DD0E40` | automatic pitch / yaw | partial | `auto_follow`; the high-target pitch case and `0x00DCC900` not |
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
| `0x00DCC900`, `0x00DCA7C0` | wall steering while running | not started | |
| `0x00DBE570`, `0x00DA5CD0` | camera override slots | translated | `follow_cam::apply_overrides`: 3 slots × 0x40 (pitch goal / rate, a point the yaw turns halfway to, distance goal / rate), step limits `0x018BC3FC` (30°, 30°, 2°); not driven: their writers were not located |
| `0x00DB8AD0`, `0x00DA0060`, `0x00DA6B30` | state blend | translated | `state_blend_weight` / `state_blend_curve` (linear, or the S curve at 1.4 in mode 2, `+0x8C8`); not driven (the port has no state change besides the aim / lock-on overlays) |
| `0x00DBE1B0` | hand-held sway | translated | `follow_cam::Sway`: new goals every 18 frames (rand × `+0x30`, 0.25° under `0x00DB5740`), angles × 0.95 + goal × 0.05, the target turned about the eye; not driven (its switch is set by no state the port runs) |
| `0x00DD1CF0`, `0x00DC6F70`, `0x00DB2B80`, `0x00DC6ED0`, `0x00DBC080`, `0x00DBC340`, `0x00DD0900`, `0x00DD0AC0`, `0x00DCC340`, `0x00DCC620` | `Camera::StateLockOn` (vtable `0x016C3F34`) update | translated (`lockon_cam.rs`; with `0x00DC3EA0`, `0x00DC4030`, `0x00DC3B10`, `0x00DBBE30`, `0x00DBBD10`, `0x00DC3A00`, `0x00DBF6E0`, `0x00DC0240`, `0x00DCBF70`, `0x00DBBF50`, `0x00DB72F0`, `0x00DA73A0`, `0x00DC04C0`, `0x00DC0730`, `0x00DC05D0`, `0x00DB75F0`, `0x00DB71A0`, `0x00DB6E20`, `0x00DB6FD0`, `0x00DB6590`, `0x00DC3840`, `0x00DC41E0`, `0x00DC4260`, `0x00DB28B0`); `0x00DBFFB0` inferred, `0x008E2740` pull-back not driven | structure traced: target / player velocity smoothing 0.8 / 0.2 (`0x00DB2B80`), prediction by `MovePredictiveRate` (`0x00DBC080`), the yaw toward the line + `IntoTurnY` (`0x00DC3EA0`, `0x00DD0AC0`), pitch from the upper / lower look screen bounds (`0x00DC4030`), distance `DistMin` + pull-back (`0x00DC3B10`), height (`0x00DBBE30`, −1.2..0 by the height difference), obstacle sphere casts at ±10° / ±30° (`0x00DCC340` / `0x00DCC620`, 15 m / 30 m), the 0.08-eased view blend (`0x00DC6F70`); its screen-space helpers (`0x00DBF6E0` 1.9 KB, `0x00DC0240`, `0x00DBFFB0`, `0x00DBFE60`, `0x00DC0730`, `0x00DC05D0`) not translated: the inferred overlay is kept. Part 3 read the frame (`0x00DD1CF0`: the `+0x6E4` clock up to `+0x6E0`, the player / target smoothing, the line, the obstacle casts flipping `+4` into the avoiding state `+0x2F0` for 15 frames (`+0x6F0` / `+0x6F4`), then the view blend `0x00DC6F70` with its `0x00DB51C0` ease × `DAT_0163CF84`; `0x00DB2B80` velocities = old × 0.8 + step × 0.2) but did not translate it |

### Raiden — 25 / 42 translated, 15 partial, 2 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00C104B0` | `Pl0000` action dispatcher (input handlers) | partial | the attack / parry handlers below; others in `controller.rs` as before |
| `0x00C05000` (+ table `0x00C054D4`) | action behaviour jump table | partial | mapped for 0x4F..0x53, 0x61, 0x69..0x6E, 0x74 / 0x75, 0xB7..0xBC, 0xC5..0xDA |
| `0x00C070A0` | attack chooser | partial | light → `0x00C059E0`, strong → `0x51`; the skill attacks: forward double tap + X `0x69` / + Y `0x6E`, reverse tap + X `0x74` / + Y `0x75`, stick rotation + Y `0x77`, each gated by its skill bit (`cPlayerManager +0xAC`: 1 / 4 / 2 / 8 / 0x20; none owned on a new save); sub-weapon types 1..5 (`vtable +0x68`) not |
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
| `0x00B9B1D0` | `0x6B` / `0x6C` specials | partial | unit only; the hold extension `0x27A` / `0x27B` not |
| `0x00C088E0`, `0x00C08B10`, `0x00C0FFA0` | light / link / strong handlers | partial | combo windows (bits 1 / 25), move cancel at stick 300 / run 900 |
| `0x00B8CD60` | `Pl0000_tryParry` | translated | buffer + target within 60° |
| `0x00A9A4C0` | `Pl0000_updatePadInput` | partial | press buffers, parry buffer (stick 1–14 f), the stick commands; other buffers not |
| `0x00B96BD0` | parry stance `0xB7` | translated | snap, bit-11 window |
| `0x00B96FA0` | parried `0xB8..0xBC` | translated | units `0x3E0` / `0x3DA` / `0x3DB` / `0x3DC`, bit-11 slow |
| `0x00BE9590` | `Pl0000_enemyHitCheck` | partial | parry window, perfect = Flag1 bit 12/13/14 by difficulty; the record flags `0x100` (guard break) / `0x1000` not produced by our enemies |
| `0x00C04430` | Raiden's damage handler | translated | `player::damage`: hit level → reaction (`<4` 0, 4–5 1, 6–7 2, 8–10 4, > 10 none), 10 light hits → 1, 6 flinches → 2, the weights 1/2/2/3/3 over a 300-frame window → stagger `0xD0` at 8, air hits (5th or level ≥ 2 → `0xD5`), `Flag0` bit 8 = no reaction, low life (< 30 %) and death hit stops 45 f at 0.1, death `0xDA`; the hit's flag words (`+0x8C` / `+0x90`: guard, knock-back, special kinds `0xE2` / `0xD9`) are not produced by our attacks |
| `0x00BF33A0`, `0x00BF35C0`, `0x00BF39D0`, `0x00BF3C30`, `0x00BC1790`, `0x00BC1880`, `0x00BF3E10`, `0x00BF46D0`, `0x00BF4950`, `0x00BF4B50` | reaction behaviours `0xC5`, `0xC6`, `0xC9`/`0xCA`, `0xCB`, get-ups `0xCD` / `0xCE`, stagger `0xD0`, air down `0xD5` / `0xD6`, death `0xDA` | partial | units by side (`damage::side_unit`), knock-back pairs, get-ups by blade state, stagger hold 300 f; the air overlay `0x451`, the knock-back velocity of `0xD5`, `0xD6`'s end (*inferred*: its loop's first cycle) not |
| `0x00BF4070`, `0x00BF4280`, `0x00BF4480`, `0x00BF4570` (stubs `0x00C052BB`..`0x00C052CA`) | knock-flying `0xD1` / fall `0xD2` / down `0xD3` / landing `0xD4` | partial | the handler's rules (level 7 → `0xD1`, 8 / 9 → `0xD4`, `+0x90` bit 24 in the air → `0xD3`; `DamageWork::react_level`) and the behaviours' data (`damage::KNOCK_FLY*`: units `0x448` / `0x449` / `0x44B` / `0x44C`, launch 0.432 (0.54) m a frame, push × 0.2 / 0.15, fall −0.3 then −0.05 a frame, 15 frames then `0xCD`); not driven: the levels come from the hit flag words our attacks do not set |
| `0x00B36ED0`, `0x00B63500`, `0x00AEBA00`, `0x0041EE70`, `0x004105D0`, `0x00A9F960` (part) | enemy attack builders (vtable +0x130) of soldier / Gekko / RAY / Sam, the record's defaults, the attack collision that calls them | translated (level + flag words) | `enemy::hits::hit_spec`; the record types (`+0`) and `+0x84` not kept |
| `0x00D75D00` | battle parameter column names | translated | `AtkPower`, `AtkHavokMulScalar`, `AtkHavokPow`, `HitStopTime`, `Int0..5`, `Float0..3`, `No`, `EASY` / `HARD` / `VERYHARD` / `GOD` (the 4th int is `HitStopTime`, not a hit level) |
| `0x00B7AB80` | hit stop (`+0x343C`) | translated | `Slow::hit_stop` |
| `0x00ABB5E8` | `Flag0` bit 14 / 15 / 16 hit stops | translated | 0.01 / 0.05 / 0.1 |
| `0x00BC27A0` | `Pl0000_updateSlow` | partial | hit-stop group scale added; groups as before |
| `0x00B8AE90`, `0x00B8AD30` | `Pl0000_jumpVelocity` | translated | |
| `0x00BAB8B0`, `0x00BAB960`, `0x00BDEE30`, `0x00BABA60`, `0x00BABBC0` | `JumpStatePl0010` | translated | `JumpWork`: take-off on the ground (`0x5C` / `0x5B`), the air motion's root lift, the proxy's gravity compensated for the first 10 frames of air (`min(22/60 − t, 10/60)`), landing from `GroundTest` ≤ 0.36 m once descending or after the air motion, FreeFall below the start height |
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
| `0x00BC4200`, `0x00B7D1B0`, `0x00B7D560` | ninja-run deflect: hit filter + deflect machine + reset | partial | `ninja_deflect`: `+0x2BFC` 30, blade drawn; block pose `0x49F` layer 1 + hips `0x4A5` layer 2 for 30 frames (renewed), then the sheathe (`+0x2C00`); the record-type filter, `vtable +0x198`, event `0x2B`, rumble, the `0x4A5` / `0x4A6` per-frame swap and the effect stop at state 0 not |
| `0x00BB8DD0`, `0x00B827D0`, `0x00BB1EB0`, `0x00BB1F30`, `0x00BCCAD0`, `0x00BB1FB0`, `0x00A8EC30` | free-run turn request + `TurnStatePl0010` | translated | ≥ 45° (`DAT_0163DB48`) between the facing and the stick → a one-frame snap, then the run (`Controller::idle_turned`) |
| `0x00B95B30`, `0x00D89720` | the free-run analyzer's query and entry (`FreeRunActivity` at `Pl0000 +0x4250`, records at `+0x4268`) | partial | `player/freerun.rs`; every frame (exe: in free-run mode); the ledge edge `0x00D87F90` / `0x00D87BA0`, the drop `0x00D87200`, the cliffs `0x00D883A0`, sliding `0x00D85E10` / `0x00D863E0`, the dive roll `0x00D85B80`, `0x00D85790` / `0x00D859E0` not started |
| `0x00D85250` | wall ahead (record 12: `+0x544` / `+0x548` distance / `+0x54C` height / `+0x554` thickness) | partial | thickness measured as the same body's exit distance (`0x00A8A0A0` casts out of a convex shape and back) |
| `0x00D89130`, `0x00D87330` | obstacles: a ray at `kMinHeightOfLowObstacle`, the foot of the face, records 5 low / 6 middle (`kMin/MaxDistance` + 0.5) / 8 middle cat leap / 9 high, record 10 from the wall's height when the high one is too tall (< `kMaxHeightOfMostHighOBstacle` → high, ≤ 6 m → anyway-high) | translated / partial | `0x00D87330` codes 1..5, top rounded by `0x00DDB510(x, −2)`, far-side hop test; the collidable flag `+0x28` and `+0xE10` limit not read |
| `0x00B8B610`, `0x00BB8AE0` | the parkour kind (stick past `kLowerLimitOfWalk` + ninja-run button) and its state request | partial | the ported records' priority; kinds 3..6 request states the port lacks (nothing happens) |
| `0x00BAC520`, `0x00BDF470`, `0x00BCADE0`, `0x00BAC670` | LowOverJump 0x15 enter / execute / end / exit | translated (execute partial) | `0xA6` with the root lift × height / `kBaseHeightOfLowObstacle`, collision off until frame 10, parkour turn constants, end → FreeFall / dash / idle; the foot effects (`0x00BD3730`..) not |
| `0x00BAC920`, `0x00BDF6E0`, `0x00BCB0F0`, `0x00BACA50`, `0x00BACB00` | MiddleOverJump 0x17 | translated (execute partial) | `0xA8` → `0xAA` (lift × height / `kBaseHeightOfMiddleObstacle`) → `0xAB`, or `0xAC` (far side high and thicker than 2 m), `0xB0` running on (stick, or a parkour ahead in `0xAB`'s first 5 frames); end → FreeFall / Landing; `0x00BD3620` (wall-edge grabs / wall run `0x2D`..`0x2F`) not |
| `0x00BB90C0`, `0x00BB8D00` | parkour end (FreeFall / Landing), request dash or idle | translated | |
| `0x00BABD30`, `0x00BCAA10` | Landing enter / [14] | partial | the parkour units' landings, the hard landing → `0x6F` with a wall within 3.5 m, `0x6D`, per-unit dust; [14]'s parkour / dash / idle requests; the ledge edge, the previous-state cases and the context flag not |
| `0x00B95720` (`+0x41C0` / `+0x41E8`) | `GroundTest`'s last hit and signed drop | translated | `Controller::last_ground` / `ground_drop` |
| `0x00BBF670`, `0x00BBF3B0`, `0x00B7ADE0`, `0x00B86EA0`, `0x00BC03D0`, `0x00BC02D0`, `0x00BC0630`, `0x00C0F180` | action jump 4 + input, the velocity integrator, the landing test, fall `0xB` + input, landing `0xC` + input | partial (ported) | see `docs/player.md` "The action jump": velocity rise 0.03 + 0.03 / held frame (4..7 frames), gravity `+0x8A8` 0.01, decay 0.999 / 0.99; landing units by `+0x2C60`; the port uses the free-run jump |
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
| `0x00BDD4E0` (sheathe timer) | the run's post-slash sheathe | translated | `+0x90` = 2.0 s (`DAT_0163B740`) when a slash ends without a press, counted down by the frame time, then `0x00BA9BF0`; `+0x1078` = 5 freezes it and `+0x2C00` sheathes at once (deflect, not in the port) |
| `0x00BA9A40` | slash hip layer | translated | `play_dash_hips`: `0x4F` during the gear-up, `0x4D` / `0x4E` by gear, base frame + 1 |
| `0x00BA9990` | sheathe veto | translated | phases `0x740` / `0x750` in mode 5 only: never in R-00 |
| `0x00B94810`, `0x00B7D840`, `0x00B95ED0`, `0x00B88590` | other `+0xB74` writers | not started | phase start (`0x00D5E1A0`, phase field `+0x1AC`), message handler (`+0x108`: 1 draw, 2 sheathe), codec walk `0x21` (`DAT_01BEA090` bit 30), weapon setup (sheathed) |

### Zandatsu and the Blade Mode cut — 2 / 7 translated, 4 partial, 1 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00BE6620` | Zandatsu request | partial | targets within 10 m (distance² ≤ 100), the B prompt while in reach (`+0xBB8` = 2, hint kind 2), short (state `0x33`) when grounded with the spine ≤ 1.8 m up, else the jump (`0x32`); the Zangeki sub-states that force the jump and the `datsuTransitionCheck` rays not |
| `0x00BCD870`, `0x00BB2F50`, `0x00BF0530` | `ZangekiDatsuShortStatePl0010` | partial | the `Datsu_Blend` node: children `0x509` / `0x508` / `0x507` at 0 / 1 / 2, parameter 0 below 0.6 m, h × 1.25 up to 1.6 m, else 2 (played as the 1-D node around `0x508`, `MotionPlayer::lean` at (p − 1) × 60); above 1.6 three in five the `0x525` grab; crush at `Flag0` bit 11; the gut's own motions `0x537` / `0x539`, the camera presets (`0x00DA8810` / `0x00DB3E80` 20 or 40, 80), the ground probe `zangekiDatsuJumpSafeCheck` and the chain Zandatsu not |
| `0x00BCD390`, `0x00BEF020`, `0x00BEF4C0` | `ZangekiDatsuJumpStatePl0010` | partial | `8550`, crush at 3.0 s; the jump toward the spine not |
| `0x00BD43F0` (+ `0x00B83EE0`, `0x00B83FB0`) | the cut's plane (effect request kind 5) | translated | `blade::plane_frame` / `cut_command`: the screen line pushed 100× out and clipped to a 10000 circle, its angle `acos` against +x (negative when it runs up), origin Raiden's root + 1.35 m along his up axis (shifted by the line's middle / 900 when it passes within 200 of the centre), rotation roll (angle + π) · pitch `+0x374` · Raiden's; the plane = the frame's XZ plane; sent as the plane effect scaled 2.0 (`0x00DFFB90`). It is the plane *effect*: the cutter that slices (the sword's sweep) was not located, the port cuts with this plane and the *inferred* reach |
| `0x00BD5700` | the cut's line effects `0x5F` / `0x60` | partial | same line angle; origin 1.35 × `0x00A926E0` + 3 × `0x00A925A0`, rotated π about Y and by the camera angles `0x01BEA3B0..B8`; not spawned |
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
| `0x00A85670`, `0x00A85780`, `0x00C5E350` | group messages | partial | addressed to the corps (`+0xB9C`), the point = the target's last position; the queue's dispatch and its fields `0.5` / `0` or `180` not traced (*inferred*: delivered next tick) |
| `0x00B403F0` | enemy message handler | partial | 1 → `0x00A883F0(2)` notice at the point, 2 → battle (`Brain::group_message`); 4, 9, 10, 0xF, 0x15..0x21 not |
| `0x00A883F0`, `0x00A88180` | message → level | translated | level 2 only from below, no message passed on |
| `0x00A85AA0` | target height 2.1 m | translated | |
| `0x00A853D0` | line of sight | partial | a ray to the body's middle |
| `0x00B48ED0` | `Em0010_onNotice` | partial | action 4 |
| `0x00B490E0`, `0x00B491F0` | drop-back callbacks (`0x20` / `7`, `0x21`) | not started | `0xB000A` when `+0x1744` = 1, else look (`7`) at the last point or `0x20` / `0x21`, `0xC0007` |
| `0x00A88620`, `0x00A87BA0`, `0x00A82D70`, `0x00A87B00` | the search-point stack and its timer | translated | `caution::SearchStack`: push (level, frames) sets the timer (negative = forever), the timer runs down by the time scale and pops at 0; the search's end `0x00B40AF0` pushes (4, 600) + (2, 600) or (3, 600) + (2, 600). Not fed (the search action is not ported); the reader of the entries' level (the drop back itself) not located |
| `0x00B3FF10`, `0x00B40AF0` | search run / search end | not started | the run to the point (pops on arrival within 0.5 m, 2.5 m for kind 3, or facing it within 90° under 1 m), the end's look units `0x44B` / `0x44C` (`0x4` / `0x24E` for type 1) |
| `0x00C46EF0` | noise test | not started | counts the noise sources (manager `+0x40` list, entries 0x44: position `+0x10`, velocity `+0x20`, radius `+0x30`) whose sweep (pos → pos + vel) meets a 10 m sphere round the enemy (`0x00D92360`); any → level up. The sources' writers not traced |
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
| `0x00AD7100`, `0x00ACC460`, `0x00DE2BC0`, `0x00ACB320` | rocket behaviour (kinds 0xE / 0xF) | translated | 2 frames at speed × 0.96^dt + 0.005·dt, then + 0.02·dt (0.01 twice for 0xF), 3° a frame roll, homing beyond 3 m ahead: turned by min(0.1·dt × angle, 3°·dt²); hit sweep 0.15 m (`"Bullet"`); at the end of its range it explodes |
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
| `0x00B57760` / `0x00B57F20` | wait thinks | partial | patrol, lost weapon, blade / weapon switch not |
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
| `0x009EC4B0` | request → `0x009E5FD0` → effect | partial | stage remap, repeat limit not |
| `0x009E5FD0` | `AttrList` attribute → category (else `_All`), else `AttrAll` | partial | `AttrTable::hit` |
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
| `0x00C5E350` | enemy message queue | partial | `EnemyMessages` (dispatch next tick to corps / group / SetNo, inferred) |
| `0x014B13F0` | message name table | translated | `enemy::MESSAGES` |
| `0x00B403F0` | Em0010 message handler | partial | `Brain::group_message`: 1, 2, 0xA (`Soldier::start_attack`); 4 / 9 / 0xF / 0x15..0x21 not |
| `0x00B29440` | Em0010 action 0xA (start-attack run) | translated | `action::START_ATTACK` |
| `0x00A82D70` | caution stack push | translated | `SearchStack::push` (used by `start_attack`) |

### RAY on the roof (`Em020a`) — 22 / 102 translated, 38 partial, 42 not started (with Raiden's event QTE)

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x005473C0` | `Em020a_think` | translated | the 13-entry cycle (`ray::think2`) |
| `0x00559860` | `Em020a_dispatchAction` | translated | 6 / 7 → `0x00555980`, 8 → `0x00556010`, 9 → `0x00557130` |
| `0x00555980` | side steps (actions 6 / 7) | partial | `R2_STEP` / `R2_STEP_MID`: `6220..6222` / `6228..622A`, the bit-0 slide (x toward Raiden + 3 within 300.5..318.5 or 310, ≤ 0.5 m / f; z to 116.5), the wait by difficulty; the step's proportional rate and the `+0x20E0` beam flags not |
| `0x00556010` | pod salvo (action 8) | partial | `Ray::salvo`: `0x14` easing to x 318 / z 116.5, `0x15` up to 720 frames: after 90 frames a pod bullet from `0x806 + n` every 6 / 12 frames (4 / 8 above Hard), 60 after sixteen, two rounds, 0.3 m a frame; the gun bone `0x12` pitched toward Raiden (`Ray::aim_gun`, 0.2^dt), `0x15` 120 frames while the pitch returns 0.5° a frame, `0x16`, the wait; phase flag 0x33. Its steps 4 / 5 (a second salvo at 0.15 m a frame drifting to x 311.5; not entered from here), the y ease to `+0x20E8`, the lane effect `0x00551C80` and the aborts on Raiden's `+0x354` / `+0x1FC` not |
| `0x00557130` | arm shots (action 9) | partial | `Ray::arm_shots`: side by `Lcg(0, 1)` (`0x19..0x1E` / `0x20..0x25`), the lane x toward Raiden (319..337, then 300.5..318.5 in `Flag0` bit 0), aborted when he is on the other side, eight bullets every 15 frames (8 above Hard) from the side's pods, 0.3 m a frame aimed 30 m along the pod, then 90 frames; the end easing to x 310 / z 116.5 by 0.05. *Inferred*: the x eases' `_CIpow` bases (taken from action 8); the stream interrupt `+0x20FC` and the part toggles `0x00C4D210` not |
| `0x00A981B0` | approach with a step cap and a snap | translated | `ray::approach` |
| `0x0054F6A0` | `Em020a` hit handler | partial | the run rule (`Ray::start_run`): hit points below 11 → 10, action 0xB then `0x00547EB0` (0xE, `+0x4A0` = 1), RAY to (310, 17.45, 212.5), phase event 2, `+0x4E4` = 1. Not: the tail pools `+0x1D8C` / `+0x1D94` (`back_tail` / `front_tail` off, `Em020aTail` `0x20202`), the head pool `+0x1D84` → action 0xC with QTE area 0xC (`0x00548600`, `0x0054AF90`), the bullet hits `0xBB` / `0xBC` → `+0x20FC` (`0x00547CB0`) |
| `0x00547250` | message handler (vtable `+0x150`) | partial | 0xE → action 0x16 (the director's `start_arm_qte`), 0x11 → 0x17 (the end), 0x12..0x14 → 0x19; the messages come from `boss_tick`, not Raiden's QTE areas |
| `0x0054B430` | the run's first salvo (action 0xE) | translated | `Ray::run_pods`: unit `0x52` (`4f28`); in `Flag0` bit 10 a missile every frame, every 10 in bit 25, pods `0x806`.. in turn, lane points 0..26 (`ray::run_point`, the stack table rebuilt from its x87 stores), 0x3B003 at 0.33 m a frame, range 200, damage 50; at the unit's end 0xF. The global `DAT_01B7B914` bit `0x1000` end not |
| `0x0054BC30` | the run's loop (action 0xF) | partial | `Ray::run_loop`: `0x3A` (`2068`); a missile every 14 frames toward the 30 points 5 m up, 20 skipping a pod with Raiden within 25 m (`+0xA90` ≤ 625). Its steps 2 / 3 (range 40, every 7 frames) not |
| `0x00AD97E0` | `BehaviorBulletBase` kind 4 (RAY's arm missiles `0x3B003`) | partial | `Missile::step` (`Arm`): 10 frames along the pod's axis, homing on Raiden (rate 0.06, ≤ 3° a frame) until within 15 m, range / speed frames, then the end; landed on (states 4 / 5): velocity zeroed, fall speed (v − 0.003) × 0.94 a frame, 190 frames. The `0x27` variant's run-target registration (`0x00D7DEA0`), the effects and the state-0 velocity scale not |
| `0x00D59630` | `pa15` script of `btl_ray02_2_start` | partial | Raiden riding past z 182.5 → `0x00B8FBA0` (message 0xE to both) = `start_arm_qte`. Not: the tower object `0xF0017` toggles at z 117.5 / 102.5, the forced hop targets on RAY's bones `0x10C` / `0x110` / `0x101` (by RAY's frame windows, within 1.396 rad² of Raiden's facing, `0x004F9DC0`), the wait for phase event 3 and Raiden's fall `pl0010_908a` from (270.53, 191.64, 259.23) |
| `0x00558D60` | left-arm QTE, RAY's side (action 0x16) | partial | `Ray::arm_qte`: `0x65` `9050`, `0x66`, `0x67`, `0x68`, `0x69` `9054` (frame 8: the arm off), `0x6B` `907f`, `0x78`..`0x7B` `9080`..`9083`, then phase event 3 (`RayEvent::ArmCut`). Not: the `Em020aLeftHand` (`em0205`) / `Em0200 Sho` (`0x20208`) / `Em0200_PlBlade` (`0x10102`) objects and their motions, the steps set by Raiden (`FUN_00A8CB60`), the hit-body removal, the `+0x58D` flag at `907f` frame 260 |
| `0x00548800` | left-arm QTE, Raiden's side (`Pl0000` action `0xF8`) | partial | Raiden plays the partner unit of RAY's motion (`Pl0010_9050`..`9083`) on RAY's locator `0xF00` (40-frame blend). Step 1's Blade Mode window (flag 0x20 of `9050`, count `+0x40A4` from battle parameter `0x104`, the 140-frame 0.01 slow, LT in (1, 90)) → the event QTE `0x24`, and step 4 setting RAY's step 4 (`boss::arm_window`). Not: the face unit `0x75` (`Pl0106_907f`), the `TOWER` placement at `9083` |
| `0x00BA5950` | the missile ride (`Pl0000` action `0x3D`) | partial | 0.2 m over the missile (`DAT_0163B7D4`); facing along it not |
| `0x00B89DB0` | the event window's slow | translated | `+0x341C` = 0, then `0x00B85350(140, +0x40A0, +0x40A0, 1, 斬 on, ease)` (`boss::arm_window`) |
| `0x00B7AB30` | holds the slow's timer | translated | only while a slow runs (`boss::arm_window`) |
| `0x00B7DBE0` | event QTE start: `Et000d`, slow reset | partial | `Et000d` (`0x4000D`) found / made and its handle in `0x01D61AB8`; event → its action (`0x24` → 0x1E); unless 5: slow timer 5, rates 1, 斬 off; `+0x10A8` = −1. Here: the slow reset (`Controller::start_event_blade`) and `Et000d`'s 0x1E timing (`boss::EtCam`); its placement / camera not |
| `0x00B89C20` | event QTE request | translated | `+0x3DF4` / `+0x3DF8` return action / step, `+0x3DF0` event, the target handle, `+0x3E00`, action 0x46, the context's `+0xF4`.. (`Controller::start_event_blade`) |
| `0x00B896F0` | action 0x46 → `Zangeki` | partial | kind `+0x40C8` = 8, the context's timer `+0x328` = `+0x3E00` (100 when 0), state 0x44 asked. Not: event 4's unit 0x35 |
| `0x00B95140` | event QTE return | partial | `Zangeki` left → action `+0x3DF4` step `+0x3DF8`; for `0xF8` the target's step too (`boss::arm_window`); the `+0x10A8` > 0 branch (action 0x49) not |
| `0x00B93090` | EventQte stance choice | translated | the context's `+0xDC`: Idle (0x3D) when set, else Ready (0x43) |
| `0x00BCDBC0` | `ZangekiEventQte` enter | partial | event `0x24`: the Blade Mode slow (`0x00BBC0E0`, ease 0.3), flags `+0xDC` / `+0xE0` / `+0xEC`, `ZangekiIdle` (`Controller::start_event_blade`); the other 35 events, the camera pitch `0x00B8BB40`, the `+0x1C0`.. work not |
| `0x00C05F10` | `ZangekiEventQte` execute | partial | the per-event function (`0x24` → `0x00BFDBD0`); the target handle's `+0x500` flag, the `+0x10C` effects and the bone line `0x00B7DAB0` not |
| `0x00BCE980` | `ZangekiEventQte` exit | partial | kind `+0x40C8` = 0 (`Controller::end_event_blade`); the camera / grab release and the `+0x1C0` work not |
| `0x00BE2090` | event set-up | partial | per event (`0x24` → `0x00BB4A90`: the target = `Et000d`, the camera locks); not ported beyond the target |
| `0x00BFDBD0` | event `0x24` execute | partial | Blade Mode while `Et000d` lives and its `+0x87C` is 0; then the slow off and `0xB` at priority 100 (`boss::arm_window` → `end_event_blade`). Its aim `0x00BCF3E0` (±30° around the camera) and the camera calls not |
| `0x00BB4A90` | event `0x24` set-up | partial | the context's target = `Et000d` (`0x01D61AB8`); the camera (`0x008E5C50(0x1F)`) not |
| `0x005CEA30` | `Et000d` action 0x1E | partial | motion `9051`; waits for its end while Raiden (kind 8) holds LT, else on at once; then 15 frames (`0x005CBEF0`), then action 0x37 (`+0x87C` = 1) (`boss::EtCam`). Its camera placement not |
| `0x00546E40` | camera call wrapper | not started | `0x00E36AC0` on the game camera; not ported |
| `0x00546F50` | stops the `+0xDD0` effect slot | partial | fade 10; RAY's effects end with its actions here |
| `0x00547010` | handle set | translated | Rust reference |
| `0x005470E0` | hit hook: the record, flag `0x1000000` while `+0x7D8 +0x810` | not started | not ported |
| `0x00547120` | position hook keeping `+0x1D50` / `+0x1D60` | not started | the tail points) in step (not ported |
| `0x00547170` | position hook | partial | as `0x00547120` |
| `0x005471F0` | move hook | partial | as `0x00547120` |
| `0x00547240` | empty vtable slot | translated | returns 0 |
| `0x00547350` | damage kinds 0x12..0x14 taken only while `0x00AC82F0` is 0 | not started | not ported |
| `0x00547380` | vtable slot | translated | returns −1 |
| `0x00547390` | handle reset / set | translated | Rust reference |
| `0x00547550` | the roof's 13-entry cycle | translated | `+0x20B0`; 5, 6, 8, 7, 9, 1, 4, 6, 1, 7, 9, 1, 4) when `+0xE84` < 0 (`ray::think2` |
| `0x00547760` | action 10: unit `0x51`, then action 0 with `+0x20E8` = z | not started | not ported |
| `0x00547800` | action 0xD: unit `0x35`, effects off, `+0x58D` = 1, then the action end | not started | not ported |
| `0x00547930` | a point in `NEWTOWER`'s | not started | `0xF0015`) frame (the tower; not ported |
| `0x00547990` | a point in `NEWTOWER`'s bone 1 frame | not started | the tower; not ported |
| `0x00547BD0` | sends RAY's distance to Raiden | not started | `0x00B74960`; not ported |
| `0x00547EF0` | action-end callback: action 0, 2 with `+0x20E0`, 0xF with `+0x4A0` 1, 0x10 with 2 | partial | 0xF in `Ray::run_pods` |
| `0x00547F50` | the lock-on point: bone 6 − 1 m | not started | ≥ a floor), per action (6 / 7 / 0xC: + 1 m; 8 / 9: bone 0x13; the tower) (not ported |
| `0x005483F0` | starts stream 2 | not started | `+0x2268` = 2, `+0x2278` = 3) (not ported |
| `0x00548420` | `NEWTOWER` | not started | `0xF0018`) tilt camera from Raiden's height (not ported |
| `0x00548500` | clears the three head-pool slots and their effects | not started | not ported |
| `0x00548550` | any head-pool slot both set and hit | not started | not ported |
| `0x005486C0` | the `+0x2100` effect timer: ends the `+0xDD0` slot | not started | not ported |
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
| `0x0054A4F0` | action 2: unit 8, z = `+0x20E8` − `0x0163C0FC` | partial | `R2_WAIT` plays its unit; the z step not |
| `0x0054A8E0` | action 0x10 | not started | tower): unit `0x3F` on `NEWTOWER` (not ported |
| `0x0054A9A0` | action 0x11 | not started | tower): unit 8 on `NEWTOWER`, 60 frames, then the action end (not ported |
| `0x0054ADC0` | the head-pool slots' bones `0xE00` / `0xE10` / `0xE11` | not started | not ported |
| `0x0054AE90` | head-pool slot state 0 | not started | not ported |
| `0x0054AF10` | head-pool slot state 2: 15 frames | not started | not ported |
| `0x0054B090` | action 0xC: the head hit | not started | not ported |
| `0x0054C680` | action 0x15: unit `0x47`, an effect at its frames | not started | not ported |
| `0x0054C820` | hit relay to the parts | not started | `core_se_impact_kick` for flag `0x20000000`) (not ported |
| `0x0054C910` | arms a head-pool slot at a point | not started | not ported |
| `0x0054D190` | `Em020a` startup: hit points, hit bodies | partial | `Ray::new` roof body); the parts' collisions, cameras and objects not |
| `0x0054FF60` | action 1, the move | partial | `ray::execute2` `R2_MOVE` |
| `0x005502E0` | action 3 | not started | not ported; not in the think's cycle |
| `0x005509C0` | action 4, the missiles | partial | `ray::execute2` `R2_MISSILES` |
| `0x00551070` | action 0xB: unit `0x2F`, phase event 2 at its start and end | partial | `R2_STAGGER`; the effects not |
| `0x005511C0` | actions 0x12 / 0x13 | not started | tower; not ported |
| `0x005515F0` | action 0x14 | not started | tower; not ported |
| `0x00551900` | the layer unit `0x58` by `+0xE88` / flag 0x35, the `+0x1630` meshes | not started | not ported |
| `0x00551B80` | event camera call | not started | `0x20200`) (not ported |
| `0x00551BF0` | event camera call at a point | not started | `0x20200`) (not ported |
| `0x00551D10` | stream 1 | partial | `+0x2268` = 1): the shoulder missiles (`R2_STREAM`, not started by the think |
| `0x00552BE0` | stream 2 | not started | `+0x2268` = 2) along `NEWTOWER` (not ported |
| `0x005549F0` | head-pool slot state 1 | not started | not ported |
| `0x00554D40` | action 0x19: the head down | not started | `head_down` / `in_head_down`) (not ported |
| `0x005552E0` | action 5, the laser | partial | `ray::execute2` `R2_LASER` |
| `0x00557E00` | `em0200_ray` effect / object set-up for the head | not started | not ported |
| `0x00558280` | removes every object of a type | not started | the arm QTE's `0x20208`; not ported |
| `0x00558300` | action 0x19's think | not started | not ported |
| `0x00558760` | head-pool helper | not started | not ported |
| `0x00558D10` | the three head-pool slots' update by state | not started | not ported |
| `0x005599B0` | `Em020a` update: think by action | partial | 0 → `0x005473C0`, 2 → `0x00547550`, 0x10..0x13 → `0x0054A690`, 0x19 → `0x00558300`), the dispatcher, the layer unit, the head pool (`ray::think2` / `execute2` |
| `0x0055B4F0` | empty vtable slot | translated |  |
| `0x0055B500` | empty vtable slot | translated |  |
| `0x0055B520` | empty vtable slot | translated |  |
| `0x0054A690` | the tower think (actions 0x10..0x13) | not started | by Raiden's height (`+0xA84 +0x44`): ≤ 178 the `NEWTOWER` (`0xF0018`) tilts, ≤ 151 action 0x12, ≤ 90 action 0x14 and the stream off |
| `0x00551D10`, `0x00552BE0` | the stream (modes 1 / 2 of `+0x2268`) | not started | shoulder missiles `0x3B002` kind 9 (BulletId `0x57`, damage 100) at 1.3 / 1.1 / 0.9 / 0.5 / 1.1 / 0.9 m a frame along the `NEWTOWER` paths; set by actions 0x12 / 0x13 (`0x005511C0`) — the port's `R2_STREAM` is the old inferred stand-in, no longer started |
| `0x0054AAD0` | arm-cut restore (`btl_ray02_3_start`) | not started | the left arm off without the QTE (`qtelh` on, `kata_L` / `left_arm` / `missilepod_L` off), `+0x4A0` = 2, action 0x13 |
| `0x00D59E90` | `pa15` script of `btl_ray02_3_start` | not started | sets up the end after the tower |
| `0x0054C9B0` | the end, RAY's side (actions 0x17 / 0x18) | partial | the port's `Stage::Final` plays its units `0x88`..`0x8A` |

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
| `0x00B01870` | RAY update | partial | (head IK / look-at not) |
| `0x00AFA7E0` | RAY foot planting | partial | (not ported: foot IK) |
| `0x00B00540` | RAY tail chain bones 0x900.. | partial | (not ported: physics chain) |
| `0x00AFF410` | RAY debris removal by object id | partial | (boss part_done) |
| `0x00AFFF60` | cFixedList insert | translated | (container helper, no port needed) |
| `0x00AE90B0` | empty vtable slot | translated | `enemy/ray.rs` |
| `0x00AE9FA0` | empty function | translated | `enemy/ray.rs` |
| `0x00AEA040` | empty function | translated | `enemy/ray.rs` |
| `0x00AEA4A0` | empty function | translated | `enemy/ray.rs` |
| `0x00AE9080` | RAY parry kind | translated | `enemy/ray.rs` |
| `0x00AE9030` | RAY event filter for cuts 0x12..0x19 | partial | `enemy/ray.rs` |
| `0x00AEA310` | plays 90c5 on a cut-arm object | not R-00 | (em0201 not ported) |
| `0x00AEA390` | plays 90c6 on a cut-arm object | not R-00 | (em0201 not ported) |
| `0x00AEA3C0` | plays 90c7 on a cut-arm object | not R-00 | (em0201 not ported) |
| `0x00AEA8A0` | cRayArmor attach | partial | (armour debris rides RAY's bone in boss.rs) |
| `0x00AEA930` | cRayArmor bone copy start | partial | (0x00ACF8B0) |
| `0x00AEA9D0` | cRayArmor fade-out update | partial | (alpha fade 1/60 not) |
| `0x00AEF570` | RayArmorDebris kick impulse | partial | (pieces dropped, impulse not) |
| `0x00AEF4C0` | RayArmorDebris collision filter pairing | partial | `enemy/ray.rs` |
| `0x00AE11F0` | BehaviorDatsu ride on the cut piece | partial | (enemy/cut.rs spine; cloth not) |
| `0x00AE2430` | BehaviorDatsu glow EST 0 by kind | partial | (enemy/cut.rs) |
| `0x00AE24F0` | BehaviorDatsu motion ids by kind | partial | (enemy/cut.rs) |
| `0x00AE4160` | BehaviorDatsu motions 0001 / 0002 | partial | (enemy/cut.rs) |
| `0x00AE4460` | BehaviorDatsu glow colour by kind | partial | (enemy/cut.rs) |
| `0x00AE8B50` | BehaviorDatsu update dispatcher | partial | (states 0..2 in enemy/cut.rs; 0x00AE1C40 by the enemies pass) |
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
| `0x00AAFF30` | `Ba0012` ctor | documented | `TOWER`: nothing of it moves in R-00 (constant motions, one mesh) |
| `0x00AB8D90` | `Ba0012` destructor | documented | — |
| `0x00AAFF90` | `Ba0012` type | documented | — |
| `0x00402820` | `Ba0012` startup | not started | 400 hit points `+0xB30` / `+0xB34` |
| `0x00403910` | `Ba0012` teardown | not started | — |
| `0x00403C70` | `Ba0012` hits | not started | `0x00403A90` + the `HASHIRA1..4` links |
| `0x00403A90` | `Ba0012` hit records | not started | RAY01's blows (kinds ≠ 0 / 1 / 2 / `0x1B0` / `0x147`) → action 1, hit points down; at 0 the `_BF` → `_AF` mesh swap (absent in R-00's model) |
| `0x00404180` | `Ba0012` update | not started | action 2 while RAY01's action 0x2B with `+0x1FF4` (never set in R-00's code); actions 0..3 |
| `0x00403440` | `Ba0012` action 0 | not started | `0000`, `0x00402AA0` |
| `0x00403E30` | `Ba0012` action 1 | not started | `0003`, EST 1, then action 0 |
| `0x00403F10` | `Ba0012` action 2 | not started | `0003`, the mesh swap, `0x00403560` |
| `0x00403490` | `Ba0012` action 3 | not started | `0001`, then hidden |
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
| `0x00BB9F50` | slash cut set-up | partial | the plane matrix (`player::blade::plane_frame`); `DAT_01D61850`.. globals, the 0.0011 camera terms not |
| `0x00B93000` | cut request to the blade | translated | `0x005EE330` on Raiden's blade |
| `0x005EE330` | blade: arm the cutter | translated | matrix `+0x880` turned 90° about the normal, mode, `+0x984` (`CutCommand::in_cutter`) |
| `0x005EDD30` | `Pl001c` startup | partial | state; the angle table `+0x8F0`.. not used |
| `0x005EFB40` | `Pl001c` update | partial | actions 0..9; only action 1 (`0000`) as the disc |
| `0x005EE4D0` | `Pl001c` action 1 | partial | placed at the matrix, `0000` at the world / player rate ratio (`in_cutter`) |
| `0x005EFBF0` | `Pl001c` attack volumes | partial | shape 3 hits → the cut request (`+0x94`, matrix, 3.0, 30°, mode); the disc test only |
| `0x005EFA10` | `Pl001c` hit callback | documented | signals 0x13 / 0x14 (first hit, datsu target) |
| `0x00A1CD90` | `ModelCutCtrl` job stages | partial | the staged pipeline; `mgrr-cut` slices at once |
| `0x00A1A540` | `ModelCutCtrl_execute` | replaced | `mgrr_cut::slice` |
| `0x00978340` | `MeshCut_cutModel` | replaced | `mgrr_cut::slice` |
| `0x00977DD0` | `MeshCut_createCutMeshData` | replaced | `mgrr_cut` |
| `0x00A1C910` | `ModelCutCtrl_createCutObjects` | partial | `blade::apply_cuts` spawns the halves; signals, the `0xD024F` phase event not |
| `0x00A1BAF0` | `CutModel` / `CutParts` creation | partial | object `0x42000` per piece (`pieces::spawn_piece`) |
| `0x00A1C790` | cut faces → effects / parents | documented | per piece `0x00A1C5B0`, parent links |
| `0x00A1C5B0` | `ModelCutCtrl_callCutFaceEffect` | documented | an `EffectAttr` call per cut face; call id per face not traced |
| `0x005DF3A0` | `BehaviorDebrisBase` startup | partial | timers, the `_DEB0` alpha, the body (`0x00923FF0`); explosion / discreate slots not |
| `0x005DDA00` | `BehaviorDebrisBase` update | partial | life, fade, collisions off, removal (`blade::step_pieces`); the fade not drawn |
| `0x005D9DB0` | debris life | translated | 10 s (`DEBRIS_LIFE`; setting *inferred* 0) |
| `0x005E1870` | debris activation push | partial | `pieces::cut_push`; the phantom contact test not |
| `0x005D95E0` | mean cut-face normal | partial | the plane normal of the cut (one face) |
| `0x00923FF0` | debris body build | partial | friction / restitution / damping / min mass (`blade::physics`); the parts' masses not |
| `0x005E04A0` | `BehaviorDebrisObject` startup | partial | per-id cases not R-00 |
| `0x005DDE10` | `BehaviorDebrisObject` update | partial | → `0x005DDA00` |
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
| `0x00B35B80` | soldier cut entry | partial | gate = the cutter disc; record flags not read |
| `0x00AC8CD0` / `0x00A9F890` / `0x00A1B020` | cut permission | partial | one cut per command; controller state / block not modelled |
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
| `0x00AEF8F0`, `0x00ACF8B0`, `0x00ACA990` | `RayArmorDebris` init, attach, bone copy | partial | `boss::spawn_debris`: baked at RAY's bone (one bone per object), a fixed piece riding it; its collision parts and `+0x87C` not |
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
| `0x00D51790` | `pa50` sub-phase script | partial | `radio::pa50_script`: half life, the duel flag, Raiden at 1; the camera (`0x00A4D790`) and Raiden's `0x00D44940` / `0x00B8A040` not |
| `0x00D47A60`, `0x00D47AA0` | `pa50` steps | translated | flag 0xE once `0x0041DBB0` holds |
| `0x0041DB20`, `0x0041DBB0` | after the finish; fight 2 over | translated | `start_after_finish`, `second_fight_over` (Raiden's vtable +0x1FC taken as true) |
| `0x004198F0` and the `0x2000xx` handlers | paired events with Raiden | not started |  |
| `0x7xxxx`, `0x1000xx` | QTEs, guard breaks | not started |  |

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
| `0x00F430B0` / `0x00EAA5B0` / `0x009E8560` | owner stops (manager list, by owner / id; `0x009E8560` all but type 101) | P | `EffectInstance::fade_out` / `stop_objects`, `Effects::fade_owner` / `stop_id`; `0x009E8560` not; callers: `docs/fx.md` "Owner stops" (no 10 s cleanup any more) |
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
| `0x00F430B0` / `0x00EAA5B0` | owner stops (all / by owner / by controller list `+0x84` → `+0x98`) | T / T | `Effects::fade_owner` / `stop_id`; Raiden's call sites (`0x00A8C9B0` from `IdleStatePl0010_enter`, `RunStatePl0010_enter`, `ZangekiStatePl0010_exit`) wired |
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
| `0x009F26B0` → `0x009E5FD0` / `0x009E5D90` | attribute lookup, effect matrix | P | attribute = the body's `M###`; repeat limit, stage remap `0x01B7A938`, follow flag not applied |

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
| `0x00EB0240`, `0x00EB5C50`, `0x00EB5760` | fog / filter Work blend | partial | linear (shape inferred) |
| `0x00EB1010` | filter00 upload | translated | `filter::prepare_filter` |
| `0x00EB84F0` | filter00 draw | translated | `filter::filter_pass` |
| `0x00A20B10` | final filter driver | partial | the colour-shift wobble (`0x01B83D40..`) not ported |
| `0x00A3AEC0` | frame pass registration (slots 7, 0x5E, 0x62) | partial | located; our `Core3d` order mirrors it |
| `0x00A3AB10` | final composite | not started | |
| `0x00EBBFD0`, `0x00EBDF20` | glare chain (320×176, 80×48, 48×32 targets; kido passes) | not started | |
| `0x00EB0A90` | glare blur / accumulate step | not started | |
| `0x00EAE060` | filter quad (Filter01/02/03/05/06/07; blend none / alpha / add) | not started | |
| `0x00A476E0` | GAD `<Filter>` reader (`kido_*`, `glare*`) | partial | colour, saido, add colour, tone curve, `hdr_range`, `glareRange` used; `kido_*` read, unused |

### Effect models

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x009ECCA0` / `0x00F15F30` output | effect model draw (types 11 / 12 / 32) | partial | `render::fx_models`: colour c40, jack constants c41.. (order inferred), maps by sampler name |
| `0x009F6260` | batch range | translated | `first..=last` |
| `0x009F23B0` | shells (type 60) | not started | `Effects::shells` not drawn |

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
| `0x005D83B0` | documented | `BehaviorDebrisBase` +0x50 post-update: while `+0x888` (waiting on its motion) and the motion's frame reaches its last frame: body motion type 4 (`0x0091C6C0`, becomes dynamic), `+0x888` = 0, `+0x88C` = 1 (life clock starts); while body and in world (`+0x880`) the model follows the body (`0x0091EA00`) |
| `0x005D8490` | documented | debris +0xC8: body `+0x7B4` → `0x0091ACF0` (activate) |
| `0x005D84B0` | documented | debris +0x20 (hide): base `0x00A92550`, then vfunc +0xC8(0) |
| `0x005D84D0` | documented | debris +0x1C (show): base `0x00A92520`, then vfunc +0xC8(1) |
| `0x005D84F0` | documented | debris set life: `+0x88C` / `+0x894` set if 0, `+0x89C` = 1 (override), life `+0x924` = arg, `+0x928` = 0 (callers: debris spawners `0x0093E740`, `0x009408B0`..) |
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
| `0x005D93F0` | documented | spot-clear test (caller `0x005DF3A0`): query at the body (or `+0x40`) position, layer 0x400, up (0,1,0) through `0x009EC6B0`; true when nothing is found |
| `0x005D9490` | documented | explode: `+0x8FC` = 1; the explosion at the body (or `+0x40`) position, layer 0x400 (`0x009EC4B0`); hide (vfunc +0x20); shadow off (`+0x364` bit 22), `*(+0x370)` = 1 |
| `0x005D97E0` | documented | debris +0x1BC copy from the cut source: base `0x00A964F0`; source id 0x20140 → scale 1.1, 0x20150 → 1.2, 0x20160 → 1.1, 0x20170 → 1.3, else 1 (vfunc +0x90); except ids 0x2022F / 0x30370 / 0x20112 / 0x20220, meshes named as `DAT_0163D9A8` get flag bit 0; copies the collision flags `+0x840` / `+0x844`; model matrix from the source |
| `0x005D9950` | documented | debris +0x48 add to world: when the body is pending (`+0x898`): free heap under 1 MiB → warn, `+0x944` = 1, life 0.4 s (world rate < 1) or 1 s (`0x005D8530`), body freed; else added to the world `DAT_01885D20` (`0x00912890`), `+0x880` = 1 |
| `0x005D9A30` | documented | debris +0x30 draw params to the model work `+0x588`: `+0x8E4` → work `+0x90` / `+0x94` (alpha), colours `+0x694`..`+0x6B0` → `+0xC4`..`+0xE0`, work refcount +1 |
| `0x005D9B40` | documented | mean of the mesh parts' world translations (bone matrix × part offset), the debris centre |
| `0x005D9D00` | documented | removal score term: 1 when the player (RTTI `0x01BE9DB8`) is more than 5 m from the debris centre |
| `0x005DBB10` | documented | `BehaviorDebrisBullet` +0x1BC: `0x005D97E0`, then body transform from the model |
| `0x005DBB40` | documented | `BehaviorDebrisBullet` +0x48: `0x005D9950`, then vfunc +0x300 |
| `0x005DBB60` | documented | `BehaviorDebrisBullet` +0x300 launch (once, `+0x970`): impulses −0.3·m·n (n mean cut normal), −4·m along the cut plane's x axis (`DAT_01D61860`), 2·m toward the point `DAT_01BEA380` (normalised; (0,1,0) when too close), a point impulse −0.2·m; unless id 0x3C001: life 5 s, age 1, vfunc +0xC8(0) |
| `0x005DBE60` | documented | `BehaviorDebrisBullet` +0x30: copy of `0x005D9A30` |
| `0x005DBEC0` | documented | `BehaviorDebrisBullet` +4: class info `DAT_01B35320` |
| `0x005DBEE0` | documented | `BehaviorDebrisBullet` destructor |
| `0x005DC230` | documented | `ExplosionSlot` callback: signal 0x1E from the owner's model work → explode (`0x005D9490`) |
| `0x005DC290` | replaced | `DebrisPhantomListener` overlap filter (Havok callback): counts an overlap only for a type-5 collidable on a layer other than 1 not owned by object 0x700000 |
| `0x005DC340` | documented | removal score `+0x954` (and `+0x524`): −1 when kept (`+0x950`, flagged, dead `+0x928`, life override, not in world), else the sum of `0x005D9D00` + `0x005D8650` + `0x005D8680`; re-scored every (rand + 1) × 5 frames (`+0x958`) |
| `0x005DE320` | documented | `BehaviorDebrisBullet` +0x4C: copy of `0x005DDA00` (life: `+0x920` → 6 s; ids `0x009F9400` → 3 s; `0x009F93B0` ids: 0x20030 / 0x20180 / 0x20190 → 180 s, 0x2022F → 10 s, else 3 s; `+0x89C` override; explode branch `+0x890`: explodes at `+0x900`, removed 7 s later; `_DEB0` meshes fade by 1/90 per frame while `+0x8E4`; `DAT_01B372F8` deletes all) |
| `0x005E1730` | documented | `BehaviorDebrisBullet` +0x40 startup: `0x005DF3A0`, clears `+0x364` bit 1, `+0x970` = 1 (launch pending), `0x009FD240`, every mesh colour (1,1,1,1) |
| `0x005E1820` | replaced | `hkpAllCdBodyPairCollector` destructor (Havok) |
| `0x005E2C20` | documented | `BehaviorDebrisBullet` +0x54: copy of `0x005E1870` (also: id 0xE00A7 never pushed; ids of `0x009F9460` / `0x009F94A0` / `0x009F9480` nudged −0.01·n and 0.02 along n turned 90° about z; collision layers 1 / 2 off unless `+0x840` / `+0x844`) |
| `0x005E2DD0` | documented | body collision flag 1 off (`0x0091ADF0(1)`), caller `0x009484D0` |
| `0x005E3F70` | documented | `Em0010DebrisActor::ExplosionSlot` +0x10: empty |
| `0x005E3F80` | documented | `Em0010DebrisActor::ExplosionSlot` +0x14: empty |

### Enemy debris (`Em0010DebrisActor`, `Em0010DebrisTest`, `BehaviorDebrisEm*`)

| Address | Status | What it does |
|---|---|---|
| `0x005E3FC0` | documented | `Em0010DebrisActor` +0x114: as `0x005D8280` |
| `0x005E4070` | documented | `Em0010DebrisActor` +0xC8: body activate (as `0x005D8490`) |
| `0x005E4090` | documented | `Em0010DebrisActor` +0x20 hide: as `0x005D84B0` |
| `0x005E40B0` | documented | `Em0010DebrisActor` +0x1C show: as `0x005D84D0` |
| `0x005E41A0` | documented | `Em0010DebrisTest` +4: class info `DAT_01B35364` |
| `0x005E41B0` | documented | `Em0010DebrisTest` +0x40 startup: base `0x00AA94C0`; sets bit 31 of `+0xA78`, `+0xA70` = 0 |
| `0x005E41E0` | documented | `Em0010DebrisTest` +0x44 cleanup (thunk of `0x00AA12D0`, the set-object cleanup): stops the loop SE `+0x89C` (3-frame fade), plays `<name>_se_setobj_stop` at the position when `+0x898`; releases `+0x7B8`, `+0x7B0`, the body `+0x7B4`, the effect `+0x888` (fade 1.0), `+0x884` (`0x0092B460`), `+0x9F4` (`0x00983FD0`), the lock-on entries `+0xA58` / `+0xA5C`, `0x009841C0`, the child object; base `0x00A9D130` |
| `0x005E45D0` | documented | RTTI test: returns the object when it is the class `0x01BE9C58`, else 0 (caller `0x005E6080`) |
| `0x005E4600` | documented | `Em0010DebrisActor::ExplosionSlot` destructor |
| `0x005E4650` | replaced | `Em0010DebrisActor::DebrisPhantomListener` +4: empty (Havok listener) |
| `0x005E46A0` | replaced | `Em0010DebrisActor::DebrisPhantomListener` destructor (Havok) |
| `0x005E46D0` | documented | mean cut-face normal of an enemy piece: averages the cut faces' normals (`+0x330` → `+0xC0`, 0x70-byte entries), normalised; (0,1,0) when degenerate (callers `0x005E6620`, `0x005E7680`) |
| `0x005E4AB0` | documented | `Em0010DebrisActor` +0x44 cleanup: explosion slot `+0x8F4` (signal 0x1E) disconnected and deleted; phantom `+0x870`; body `+0x7B4` freed; buffer `+0x788` freed; base `0x00A9D130` |
| `0x005E4B60` | documented | `Em0010DebrisActor` +0x30 model work update: keeps the work `+0x588`'s motion name (5 chars), frame (current + rate / 60) and blend values across a motion reset (`0x00A8B6E0`, vfunc +0x118(0)); id 0x20010 copies colours `+0x694`..; colours `+0x6A0`..`+0x6B0` → work `+0xD0`..`+0xE0`; work kind 2 when it was 1, else 1; phantom released when `+0x870` |
| `0x005E4E40` | documented | `Em0010DebrisTest` destructor |
| `0x005E4E90` | documented | `Em0010DebrisTest` +0x4C update: base `0x00A99040`; with `+0xA78` bit 26 its timer `+0xA70` counts down by the world rate and the object is deleted at 0 |
| `0x005E4EE0` | documented | `Em0010DebrisTest` +0x50: `0x00A93170`; once `+0xA84` (unless `+0xB28`): sets the process flag `+0x4F0`→`+0x54`; then `0x00AA15C0` |
| `0x005E56B0` | replaced | `Em0010DebrisActor::DebrisPhantomListener` overlap filter: as `0x005DC290` |
| `0x005E5760` | documented | `Em0010DebrisActor` +0x50 post-update. A piece riding its motion (`+0x8F8`): motion step only. Else, for the soldier's main piece (id 0x20010) once free (`+0x880` = 0, body): kind `+0x8E0` = −1 → picks a fall motion from the player's direction against the piece's axes (front / back by the sign along x, `DAT_01644B9C` with mirror flag 0x40 when sideways, or `DAT_01644BA4` / `DAT_01644BAC`; checks the body's parts' material ids 0x10..0x16), then frees the body, `+0x8C4` = 1; kind 1 → the stand-up motion `DAT_01644278` once the motion is past 0.5, adds the body to the world, else nudges ±0.01 along the cut normal; kind 2 → adds the body, impulse m × n (cut source kind 2: × rand(−1, 1), else 2·m·n + up) and an angular impulse m × n × that factor (10 otherwise, `0x0091AC60`). Kind 3 + a shared work used by more than one piece: `+0x8E4` = 1 once the motion is within 4.17 frames of its end and the mass < 0.5. Then as `0x005D83B0` (motion end → dynamic, model follows body) |
| `0x005E6080` | documented | `Em0010DebrisTest` +0x48: base `0x00AA14B0`; on break (flag `+0xA78` bit 27 → 26): child hidden, effect 10 stopped (4 s fade 240), `Play_HAKO_bhb00N_se_Break00` for ids 0x110EB000..4; with bit 29 a debris burst at the model (`0x00A82090`); id 0x110E0110 spawns object 0x110F0127 within 1000 and links it (`0x005E45D0`) |
| `0x005E6290` | documented | `Em0010DebrisTest` +0x34 break: effect 10 at the model; a 0x110 request (`0x00D73030`: kind 0x18A, 50 / 100 / 500, flags) spawns object 5 (`0x00602CB0`) at the model with 1.667 rate and a 0.1 / 4 / 0.25 burst (`0x00D77580`); then hides itself, `+0xA84` = 1 |
| `0x005E6520` | documented | enemy debris explode: `+0x8EC` = 1; Gekko core (0x20030) → `em0030_se_dmg_exp_s` and effect 3, id 0x40050 → effect 11, else 10 (`0x004039A0`); the class's explosion (`0x00E00B40` → `0x00A8C930`) at the body or `+0x40` position; hide, shadow off |
| `0x005E6620` | documented | `Em0010DebrisActor` +0x4C life: base `0x00A8B7F0`; explosive ids (0x40050, 0x20030, 0xD006F, 0xD0080 / 82 / 84 / 85): the clock `+0x884` (world rate × motion rate) explodes at `+0x8F0` (3 + rand(0..10) × 0.1 s) and removes 7 s later; others once loose (`+0x88C`): alpha 1 − (age − 2), at alpha ≤ 0.3 hidden (vfunc +0xC8(0)) and body made inactive (`0x00917560`), removed after 3 s; also removed when `+0x890` and the model flags say off-screen; meshes named `DAT_0164425C` fade by 1/90 a frame (`+0x8D0`); a piece riding a motion (`+0x8F8`) nudged −0.000625·n per frame for its first 60 frames |
| `0x005E69D0` | documented | `Em0010DebrisActor::ExplosionSlot` callback: signal 0x1E from the owner's model work → explode (`0x005E6520`) |
| `0x005E6A30` | documented | `Em0010DebrisActor` +0x40 startup: model / motion set-up (`0x00A91E90`, `0x00AA3EB0`, `0x00AA4980`), clears the state words, reads ride flags from the shared work (`+0x48` / `+0x4C`); the explosion slot on signal 0x1E; mesh colours (1,1,1,1); the soldier piece (0x20010) gets 8 hit-part ids (0xA0006, 0xB0007, 0xC0008, 0xD0009, 0x13000F..0x160012); without a world (`0x009F8D30`) only the `DAT_0164425C` mesh alpha from the work (`+0x90` / `+0x94`) and hides; else builds the body (`0x00923FF0`; zero mass → delete): motion type 6, flags 4 / 1 / 2 / 0x20 / 0x200000 off, 0x80 on, mass from the work `+0x30` or the class, transform from the work, damping 0x21 / 0x22 from work `+0x9C`; copies colours; a phantom with `Em0010DebrisActor::DebrisPhantomListener` when free; explosive ids: life 3 + rand(0..10) × 0.1 s |
| `0x005E7680` | documented | `Em0010DebrisActor` +0x54 activation (the enemy twin of `0x005E1870`): body contact queries (point / pair collectors); the soldier piece: no contact → kind 0..2 by \/n.y\/ of the mean cut normal (> 0.8 → 0, < 0.3 → 2, else 1; 2 when the work's kind is set), restarts its motion; contact → added to the world, kind 3, the motion restarted 5..15 frames later when the work is shared, nudge −0.075·n; ids of `0x009F9460` / `94A0` / `9480`: −0.01·n and 0.02 along n turned 90°; added to the world; the push −m·(n.x, 0.2 n.y, n.z) when it touches nothing |
| `0x00AB84C0` | documented | `Em0010DebrisActor` destructor |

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
| `0x005D8210` | documented | object delete request (thunk of `0x009FDDE0`, ~12 callers): with a process `+0x4F0` → `0x00A805F0`; else once (bit 2 of `+0x4C8`) vfunc +0x20 (hide) and +0x0C (end) |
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
| `0x005FA060` | documented | `Em0010` scripted step (caller `0x00B5F290`): plays `Em0010_<DAT_0163F42C>` (step 0) or `<DAT_016457D4>` (step 2) with the motions from the player class (`0x01B35420`) when present, else only for language 0x230; then motion at rate 1 until done (`0x00A94CE0`), step back to 0; sets `+0x168C`, `+0xDD8` bit 21 |
| `0x005FA210` | documented | `Em0010` scripted step: `Em0010_<DAT_016457D4>` once, `0x00B345B0(+0x1748, 2.0)`, then the motion at rate 1 |
| `0x005FB330` | documented | `Em0010` scripted sequence (caller `0x00B5F290`): steps 0–1 `Em0010_<DAT_01645814>` (the partner object follows the soldier's frame while flag 0x1C is off; `0x00A5C570` once after frame 0x115 when `DAT_01BEA060` bit 6), at the end → action 0xA0020; steps 2–3 `<DAT_0163F42C>` looping with a 1-in-5 chance to go on; steps 4–5 `<DAT_016457D4>`; `+0x824` = 4, `+0x828` = 120 |
| `0x005FF620` | documented | `+0x870` = 0 (callers `0x0064FA80`, `0x007435C0`, `0x00B66A90`) |
| `0x00A18BE0` | documented | add an object to the work's list `+0xAC` (under the lock) |
| `0x00A18C30` | documented | remove an object from the list `+0xAC` |
| `0x00A18D70` | documented | find a listed object by `+0x4EC` (set id) and `+0x4B0` (object id), returns its process `+0x4F0` (~50 callers) |
| `0x00A1F620` | documented | `cObject` +0: class name |
| `0x00A1F630` | documented | `cObject` destructor |
| `0x00A802E0` | documented | handle table: allocate a handle for an object (8-byte slots, generation byte in the high bits, never 0) |
| `0x00A803A0` | documented | handle table: free a handle (checks index and generation; three warnings) |
| `0x00A805F0` | documented | process end (~320 callers): once (bit 1 of `+0x28`): the behaviour's vfunc +0xC; the object hidden and ended (vfuncs +0x20 / +0xC); its sound object `+0x40` released; without an object the process is marked done |
| `0x00A80900` | documented | create the handle table (4096 slots) |
| `0x00A80CF0` | documented | allocate a 12-byte-element work array (32-aligned) |
| `0x00A80E70` | documented | process create: name, id, handle; the object's DAT / model resources (`0x00A01170`); a behaviour (`0x00AA4D20`) built from the class id or from an existing object (`+0x494`), its model (`0x00A008C0` / `0x009FD5E0`), sound bank (`0x00E3FB10`) and motions, then the behaviour's init (vfunc +0x40); custom processes call their factory (vfunc +4) |
| `0x00A81290` | documented | process destroy: behaviour freed (`0x00AA12A0`), bank released, sound object, handle freed |
| `0x00A81330` | documented | handle → process (generation checked; ~2100 callers) |
| `0x00A81410` | documented | remove an object from a locked list (`+0xFC`) |
| `0x00A814D0` | documented | collect the live processes of an object id into an array (callers incl. the gut watch `0x0095F260`) |
| `0x00A81540` | documented | collect processes of a kind (`0x009F94A0`) within a horizontal radius of a point (caller `0x00948180`) |
| `0x00A816F0` | documented | fixed list insert ("cFixedList<tC>::insert list max over!") |
| `0x00A81B80` | documented | object create (~11 callers incl. `CutModel` creation `0x00A1BAF0`): a process record (0x60 bytes), `0x00A80E70`; ids 0x42000..0x42FFF register with the cut-model manager (`0x00C1C650`, which also limits its count over 90); `0x00A7D000` |
| `0x00A82090` | documented | create an object by name / id at a position (~200 callers) |
| `0x00A8B0F0` | documented | attach record: kind, two handles (owner, target), bone, mode; with "lock" the target bone gets flag 4 |
| `0x00A8B210` | documented | motion blend work defaults (rate 0.5, angle π, 0.8 / 0.4, ids −1) |
| `0x00A8B590` | documented | resolve a handle (result unused) |
| `0x00A8B6D0` | documented | `Behavior` +0x114: empty (~100 classes) |
| `0x00A8B6E0` | documented | release the model work `+0x584` / `+0x588` (`DAT_01BE9BF4` vfunc +0x10) |
| `0x00A8B740` | documented | attach the model's parts when it has some (`+0x490`, `0x009FEB00`) |
| `0x00A8B760` | documented | `Behavior` +0x240: show / hide the two attached weapons `+0x76C` / `+0x770` (`0x009FD040` test; `+0xBD4` = 1 when hidden) |
| `0x00A8B7F0` | documented | `BehaviorAppBase` +0x4C update head (~120 callers): vfunc +0x218, the hit-stop counter `+0x730` down while `+0x734` < 1, the effect-attr work `+0x7D0` |
| `0x00A8B840` | documented | `Behavior` +0x58: empty |
| `0x00A8B850` | documented | `Behavior` +0x5C: empty |
| `0x00A8B8A0` | documented | forward (Z) direction of the object's rotation `+0x90` (Euler order 5) in the parent frame `+0xB0`, plus `+0xE0`, × a scale (~130 callers) |
| `0x00A8B9B0` | documented | right (X) direction, as `0x00A8B8A0` |
| `0x00A8BAC0` | documented | up (Y) direction, as `0x00A8B8A0` |
| `0x00A8BDD0` | documented | rotate a vector by the object's rotation and parent frame (plus `+0xE0`) |
| `0x00A8BF30` | documented | `Behavior` +0xA4: empty |
| `0x00A8BF40` | documented | `Behavior` +0xA8: returns 0 |
| `0x00A8BF50` | documented | `Behavior` +0xAC: returns 0 |
| `0x00A8BF60` | documented | `Behavior` +0xB0: returns 0 |
| `0x00A8BF70` | documented | `Behavior` +0xC4: set the character proxy `+0x7B0` (`0x008F0F00`) and the body `+0x7B4` (`0x00917600`) transform |
| `0x00A8BFA0` | documented | `Behavior` +0xC8 enable / disable physics: the collision work `+0x764`, the proxy (vfunc +0xDC), the body (`0x0091ACF0`) |
| `0x00A8BFF0` | documented | `Behavior` +0xCC: proxy vfunc +0xE4 (set velocity) |
| `0x00A8C020` | documented | `Behavior` +0xD0: collision work `0x008E0AE0` |
| `0x00A8C040` | documented | `Behavior` +0xD4: collision work `0x008E0AF0` |
| `0x00A8C060` | documented | `Behavior` +0xD8: returns 0 |
| `0x00A8C090` | documented | `Behavior` +0xB4: transform the position `+0x50` by a matrix |
| `0x00A8C0C0` | documented | `Behavior` +0xB8: multiply the parent frame `+0xB0` by a matrix, clear `+0xE0`, store its inverse `+0xF0` |
| `0x00A8C100` | documented | `Behavior` +0xBC: returns 0 |
| `0x00A8C110` | documented | `Behavior` +0xFC save state: `+0x570` = 1 and the collision work's flags (`+0x114`, `+0x104`, `+0x10C`) or 1 |
| `0x00A8C180` | documented | `Behavior` +0x100 restore state: when vfunc +0xEC, re-apply the saved flags through vfuncs +0xC8 / +0xD4 / +0xD0 / +0xD8; `+0x570` = 0 |
| `0x00A8C1F0` | documented | `Behavior` +0xEC: returns 0 |
| `0x00A8C200` | documented | `Behavior` +0xDC: returns 0 |
| `0x00A8C210` | documented | `Behavior` +0xE0: returns 0 |
| `0x00A8C220` | documented | `Behavior` +0xE4: returns 0 |
| `0x00A8C230` | documented | `Behavior` +0xE8: returns 0 |
| `0x00A8C240` | documented | saved-state flag `+0x570` |
| `0x00A8C250` | documented | `Behavior` +0x108: empty |
| `0x00A8C260` | documented | `Behavior` +0x10C: returns 0 |
| `0x00A8C270` | documented | `Behavior` +0x2D8: empty |
| `0x00A8C280` | documented | `Behavior` +0x2DC: empty |
| `0x00A8C2E0` | documented | create the sound work `+0x7CC` (`0x00D82640`) |
| `0x00A8C370` | documented | effect-attr call on the object: list `+0x7A4` vfunc +8, `+0x374` = the result, registered with `0x00D773C0` |
| `0x00A8C420` | documented | proxy vfunc +0xE0 (move) when the object has a proxy (~26 callers) |
| `0x00A8C480` | documented | proxy `0x008F3C70` (enable) |
| `0x00A8C4B0` | documented | proxy `0x008F2B00` |
| `0x00A8C500` | documented | proxy `0x008F30E0` |
| `0x00A8C5F0` | documented | attach request (~70 callers): an attach record to the object's attach list `+0x7C4` |
| `0x00A8C640` | documented | attach request at a bone (by id, `0x00A07310`) |
| `0x00A8C6B0` | documented | forward to `0x008D7D70` |
| `0x00A8C720` | documented | append a (u16, u16) pair to the hit-part list `+0x788` (~20 callers) |
| `0x00A8C760` | documented | motion flag test: bit n of the `FlagsTrack` words `+0x790` (n < 64; ~2000 callers) |
| `0x00A8C7B0` | documented | `cEspControler` destructor (array form too) |
| `0x00A8C820` | documented | free the effect controllers (`+0x798`, `+0x79C` array, `+0x7A0`) |
| `0x00A8C890` | documented | effect controller slot n (`+0x79C` + n × 0xB0) |
| `0x00A8C8B0` | documented | start an effect attached to the object (~210 callers): the attach notification (`+0x7A0` vfunc +8) and the effect start `0x00E00FB0` |
| `0x00A8C930` | documented | start an effect at a point (~160 callers): notification, then `0x00E010C0` with position / rotation |
| `0x00A8C9B0` | documented | stop effects by EST id on the object's controller (`0x00EAA5B0`; ~260 callers) |
| `0x00A8C9F0` | documented | stop an effect by record: id −1 → `0x00DFFD60`, else by EST id |
| `0x00A8CA50` | documented | stop effects by id (second entry) |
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
| `0x00A8CD20` | documented | `Behavior` +0x1B8: fill N 12-byte entries with object id 0x42000 (the cut-model class) |
| `0x00A8CD60` | documented | is the material kind (`0x00A10040`) 1 or 2 |
| `0x00A8CDA0` | documented | `Behavior` +0x12C: returns 0 |
| `0x00A8CDB0` | documented | `Behavior` +0x130: new 0x110-byte effect-attr request (`0x00D73030`) |
| `0x00A8CE60` | documented | `Behavior` +0x19C: empty |
| `0x00A8CE70` | documented | `Behavior` +0x1A4: empty |
| `0x00A8CE80` | documented | `Behavior` +0x134: returns 0 |
| `0x00A8CE90` | documented | root-motion bone 0xF00: its position `+0x50` and rotation `+0x90` (zeros without it) (~95 callers) |
| `0x00A8CF00` | documented | `Behavior` +0x164: `+0x658` set and `+0x65C` clear |
| `0x00A8CF20` | documented | `Behavior` +0x248: empty |
| `0x00A8D230` | documented | the object's target position: `+0x40`, or the bone `+0x6E0` (~60 callers) |
| `0x00A8D280` | documented | `+0x760` = the time-group 5 value (`0x00A4AED0`; ~450 callers) |
| `0x00A8D2A0` | documented | time group 5 refresh (`0x00A4AF30`) |
| `0x00A8D330` | documented | path / navigation move request (`+0x7D8`, `0x00C6C950`), goal `+0x7F0` |
| `0x00A8D380` | documented | navigation: arrived flag (`+0x83C`) |
| `0x00A8D3D0` | documented | navigation: point reachable (`0x00C68A70`) |
| `0x00A8D400` | documented | navigation: next point when a route exists (`0x00C6B9B0`) |
| `0x00A8D560` | documented | navigation: `+0x840` = arg |
| `0x00A8D580` | documented | navigation speed `+0x800` (and the path work's `+0x864`) |
| `0x00A8D640` | documented | navigation step (`0x00C68B80`), re-plan every 10 calls (`0x00C70CA0`) |
| `0x00A8D6C0` | documented | set work `+0x808`: request (`0x00CA02E0` / `0x00C9DA60`) |
| `0x00A8D710` | documented | set work `+0x808`: `0x00CA3140(arg, 1)` |
| `0x00A8D790` | documented | set work `+0x808`: its point (`+0xC` when fixed, else `0x00CA03B0`) |
| `0x00A8D980` | documented | `Behavior` +0x21C: forward a hit to itself and its rider (vfunc +0x214) |
| `0x00A8D9D0` | documented | collision work grounded (`0x008E29F0`) |
| `0x00A8DA30` | documented | `Behavior` +0xF4: empty |
| `0x00A8DE10` | documented | move the object by a local offset rotated by the given yaw / pitch through its parent frame (vfunc +0x70) (~23 callers) |
| `0x00A8E2B0` | documented | the player's `+0x39E0` flag |
| `0x00A8E4D0` | documented | set two vectors `+0x694` / `+0x6A4` and the flag `+0x6B0` = 1 (~46 callers: the enemy class startups, e.g. `Em0010_startup` `0x00B53390`, `Em0030` `0x00B722B0`; meaning of the pair not traced) |
| `0x00A8E520` | documented | the player's `+0x341C` timer is running (~80 callers) |
| `0x00A8E5D0` | documented | cut request from an attack record (~50 callers): `0x00D8C550` with the record's plane `+0xA0`, `+0xE0` / `+0xE4` / `+0xEC` / `+0xF0` (the cutter's radius / angle / mode words), whether the attacker is the player |
| `0x00A8E640` | documented | full cut request: `0x00D8C550` with radius 6.2832 (2π) and angle 300 (clamped to 2π by `0x00D8B880`), mode 1, 0xF0 |
| `0x00A8E680` | documented | cut request fallback (~10 callers): when the model's cut boxes miss the cutter (`0x00A1B0B0`), the cutter centre is moved to the given bone and its angle opened to 2π |
| `0x00A8E700` | documented | `Behavior` +0x2E4: `+0x848` = 1 |
| `0x00A8E710` | documented | `Behavior` +0x110: `+0x310` = arg |
| `0x00A8E720` | documented | `+0x784` = arg (motion rate; callers: the blade object `0x005EDC60`) |
| `0x00A8E730` | documented | `Behavior` +0x2F0: returns 0 |
| `0x00A8E790` | documented | `BehaviorAppBase` +0xFC: thunk of `0x00A8C110` |
| `0x00A8E7A0` | documented | `BehaviorAppBase` +0x100: thunk of `0x00A8C180` |
| `0x00A8E7B0` | documented | `BehaviorAppBase` +0xDC: collision work `+0x114` |
| `0x00A8E7D0` | documented | `BehaviorAppBase` +0xE0: collision work `+0x10C` |
| `0x00A8E7F0` | documented | `BehaviorAppBase` +0xE4: collision work `+0x104` == 0 |
| `0x00A8E830` | documented | `BehaviorAppBase` +0x114: vfunc +0x118 |
| `0x00A8E880` | documented | look-at point: store the point `+0x8E0` and its yaw from the object in the parent frame `+0x8F4` (~575 callers) |
| `0x00A8E960` | documented | look-at yaw `+0x8F4` = arg |
| `0x00A8E9B0` | documented | look-at work address `+0x8F0` |
| `0x00A8E9C0` | documented | yaw toward the stored look-at point (0 when within 1 mm) |
| `0x00A8EB50` | documented | pitch / yaw / roll toward a point (caller `0x00BDCEA0`) |
| `0x00A8ED10` | documented | yaw from a point toward another in the parent frame |
| `0x00A8EDF0` | documented | hit points: current `+0x870` and max `+0x874` = n (~57 callers) |
| `0x00A8EE20` | documented | current hit points = n |
| `0x00A8EE30` | documented | `BehaviorAppBase` +0x30C damage: hit points − n (min 0; 1 when "keep alive") |
| `0x00A8EE70` | documented | `BehaviorAppBase` +0x310 heal: + n up to the max |
| `0x00A8EEA0` | documented | current hit points (~125 callers) |
| `0x00A8EEB0` | documented | max hit points |
| `0x00A8EED0` | documented | `BehaviorAppBase` +0x220: invincibility timer `+0x8D8` = n |
| `0x00A8EEE0` | documented | `BehaviorAppBase` +0x328: invincibility timer − dt |
| `0x00A8EF10` | documented | invincible (timer > 0) |
| `0x00A8EF30` | documented | `BehaviorAppBase` +0x320 ground move: velocity `+0x890` × dt × 60; rising → 0; else the collision work steps it (`0x008E2740` / `0x008EB310`), `0x008E2760`; 1 when moved |
| `0x00A8F030` | documented | `BehaviorAppBase` +0x15C: clear a handle (`0x00A7C950`) |
| `0x00A8F040` | documented | hit history: is the attack id (`+0x88`) among the last 8 (`+0x8B8`..), then push it (~46 callers) |
| `0x00A8F0E0` | documented | hit info defaults (ids −1, scale 1, 100, −1 timers) |
| `0x00A8F420` | documented | class info by object id: the range table `DAT_018A4F30` (2 × 0x18 entries), else the id table `DAT_018A1D70` (0x317 entries), else the class (id & 0xF0000) table `DAT_018A4EE0`, else the default `DAT_018A4F20` |
| `0x00A8F590` | documented | queue a time-group change (object, group) into the 128-entry list (warning when full) unless it is the current group |
| `0x00A8F620` | documented | `Behavior` +0x308: `0x00C31470(1, arg)` |
| `0x00A8F690` | documented | `Behavior` +0xC8 (set objects): physics on / off for the collision work, proxy and body (twice) |
| `0x00A8F710` | documented | `Behavior` +0xDC: proxy flags (vfunc +0xEC) or'ed with the body's (`0x00916970`) |
| `0x00A8F760` | documented | `Behavior` +0xEC: returns 0 |
| `0x00A8F770` | documented | `Behavior` +0x1B4: empty |
| `0x00A8F780` | documented | `Behavior` +0x1D0 receive cut: unless `+0x8AC` (no cut) without the record's force flag `+0xEC`, the cut request `0x00A8E5D0` |
| `0x00A8F7C0` | documented | `Behavior` +0x114: vfunc +0x118 |
| `0x00A8F7E0` | documented | `Behavior` +0x304: proxy move (vfunc +0xE0) |
| `0x00A8F810` | documented | `Behavior` +0x300: proxy set velocity (vfunc +0xE4) |
| `0x00A8F9A0` | documented | `Behavior` +0x14C: returns 0 |
| `0x00A8F9B0` | documented | `Behavior` +0x154: vfunc +0x16C(arg2, arg3) |
| `0x00A8FAB0` | documented | `Behavior` +0x314: the record's `+0x18` = 0x42000 (cut-model class) |
| `0x00A8FAC0` | documented | `Behavior` +0x2F4: `+0xA68` = 1 |
| `0x00A8FAD0` | documented | `Behavior` +0x2F0: with a DRInfo work `+0x884` whose hit points are spent (≤ `PTR_0163B564`), returns `+0xA68` |
| `0x00A8FB00` | documented | `Behavior` +0xA4: empty |
| `0x00A8FB10` | documented | `BehaviorWeapon` +0xC8: physics on / off, the proxy re-applied |
| `0x00A8FE70` | documented | difficulty value: by the difficulty (`0x00B7EC80`) the data work `+0x754` vfunc +0x5C / +0x64 / +0x6C / +0x74 (0 for 1) |
| `0x00A90970` | documented | `vsprintf_s` into a 256-byte buffer |
| `0x00A90A70` | documented | copy an attack record (two handles + fields) |
| `0x00A90D80` | documented | lock-free push (next at `+0x10`) |
| `0x00A90DD0` | documented | lock-free pop (tagged) |
| `0x00A91A00` | documented | end every attached object (0x50-byte records) and free the list |
| `0x00A91B20` | documented | hide every attached object (flag 4 of `+0x4C0`) |
| `0x00A91B80` | documented | show every attached object |
| `0x00A91BE0` | documented | find the attach record of an object |
| `0x00A91C40` | documented | navigation release `+0x81C` (`0x00C6FCB0`) |
| `0x00A91C60` | documented | navigation release `+0x820` |
| `0x00A91CA0` | documented | small record constructor (handles, ids −1, scale 1) |
| `0x00A91E10` | documented | `Behavior` +0x118: get the model work `+0x584` (new from `DAT_01BE9BF4`, or a shared one with a refcount) and its motion work `+0x588` |
| `0x00A91E90` | documented | `Behavior` +0x40 base init (~75 callers): clears the motion / hit / effect state (`+0x600` = 0.1), cloth: `_0_0_clp.bxm` (or `_0_1_` for ids 0x60330 / 0x60332; 0x20110 loads both) → a 0xBE0-byte cloth work (`0x009FAD80`, `0x00A04230` at 0.5) with `_clw` / `_clh` (wind, hit), `+0x768` = 1; vfuncs +0x1F0(1), +0x1EC; `+0x83C` = `+0x51C`, `+0x840` = `+0x844` = 1 |
| `0x00A924A0` | documented | `BehaviorAppBase` +0x3C set room (`0x009F8AB0`): every effect-attr entry `+0x370`, the collision work, the proxy (vfunc +0x114) |
| `0x00A92520` | documented | `Behavior` +0x1C show: `+0x4C0` bit 0 |
| `0x00A92550` | documented | `Behavior` +0x20 hide: clear `+0x4C0` bit 0 |
| `0x00A92640` | documented | right (X) direction (no scale) |
| `0x00A92780` | documented | `Behavior` +0x68 position: the process's (or `DAT_01BE9C00`) |
| `0x00A927A0` | documented | `Behavior` +0x6C set position |
| `0x00A927C0` | documented | `Behavior` +0x70 move by |
| `0x00A927E0` | documented | `Behavior` +0x74 move up by a height |
| `0x00A928B0` | documented | `BehaviorAppBase` +0x78 warp (position, rotation, scale): the collision work teleported (physics off / on), the proxy, the two weapons |
| `0x00A92950` | documented | `Behavior` +0x84 rotation |
| `0x00A92970` | documented | `Behavior` +0x88 set rotation |
| `0x00A92990` | documented | `Behavior` +0x8C scale (or `DAT_018A4F80`) |
| `0x00A929B0` | documented | `Behavior` +0x90 set scale |
| `0x00A929D0` | documented | get the class's data work `+0x754` (`0x00D72970` vfunc +4 by id `+0x4B4`) |
| `0x00A92A00` | documented | release the class's data work |
| `0x00A92A90` | documented | release the item rate table `+0x758` (id 0x20071 → 0x20070, 0x20081 → 0x20080) |
| `0x00A92AE0` | documented | `Behavior` +0xC0 add physics: proxy (`0x008F0EA0`), body to the world |
| `0x00A92B10` | documented | ground support for parts (`Behavior::updateGroundSupportForParts`): a 0.15 m sphere cast down from 0.1 / 0.15 above to 0.35 × 1.1 below along the object's up; on a hit: the ground point, its body, the surface attribute (`0x00915990(9)` → `+0x590`), and the contact state 0 → 1 → 2 while within `+0x600` |
| `0x00A92EF0` | documented | free the lock `+0x638` and the work `+0x63C` |
| `0x00A92F90` | documented | the process's motion player (0 without a process; ~885 callers) |
| `0x00A92FB0` | documented | the process's time group (or `DAT_01BE939C`) |
| `0x00A92FF0` | documented | the object's time scale (`0x00E049B0` of its group) |
| `0x00A93020` | documented | time-group call `0x00E04A00` |
| `0x00A93060` | documented | world delta time: the group's scale / 60 |
| `0x00A93090` | documented | change the time group (queued) |
| `0x00A930C0` | documented | restore the previous time group |
| `0x00A930F0` | documented | `Behavior` +0xF8 pause: `+0x4C0` bit 2 and every attached object |
| `0x00A93130` | documented | `Behavior` +0x104: vfunc +0x64 when the motion is playing |
| `0x00A93170` | documented | pose update (~100 callers): plain models `0x00A17AA0`, objects with collision / proxy / weapons / riders the full one (`switchD_0080dbae::default` = `0x00A17A40`) |
| `0x00A931B0` | documented | free the sound works (`+0x7D4`, `+0x7CC`, `+0x7D0`) |
| `0x00A93220` | documented | collect the object's hit volumes (`+0x7B8`) that are attacks of kind 0, owned by another, not of ids 0 / 1 / 2 / 0x1B0 / 0x147, matching a flag bit, within a radius and within an angle of a direction (callers: Raiden `0x00BE9E40`, `0x00AA9120`) |
| `0x00A933E0` | documented | free the effect-attr list `+0x7A4` (unregister each) |
| `0x00A93450` | documented | free the list `+0x7AC` |
| `0x00A934C0` | documented | free the hit-volume list `+0x7A8` |
| `0x00A93530` | documented | effect-attr entry by id (`+0x380`) |
| `0x00A93660` | documented | collect hit volumes by name |
| `0x00A936D0` | documented | collect hit volumes by id |
| `0x00A93730` | documented | set a value on every hit volume (`0x00D771D0`) |
| `0x00A93780` | documented | disable hit volumes by name (`0x00D7ACC0`) |
| `0x00A937E0` | documented | disable every hit volume |
| `0x00A93820` | documented | enable every hit volume (`0x00D7B890`) |
| `0x00A938C0` | documented | disable hit volumes by id |
| `0x00A93910` | documented | enable hit volumes by id |
| `0x00A93A00` | documented | add a hit volume (~75 callers): to the list, bound to the object's id / set, unnamed ones named `DefenseCol`, registered (`0x00D773C0` vfunc +0xC) |
| `0x00A93B70` | documented | add hit volumes from a list (each `0x00D7E080` in the object's room, surface attribute, group 5 time, `0x00A93A00`; warning on failure) |
| `0x00A93C80` | documented | collision filter bits from `_param.bxm`: 16 flags (`DAT_01665228`.. `DAT_016651B8`), each missing or non-zero → its bit (1, 2, 4, 8, 0x10, 0x10000..0x2000000); all set → 0 |
| `0x00A93FC0` | documented | apply the `_param.bxm` filter bits `+0x7BC` to the proxy (`0x008F0FA0`) and the body (`0x0091E520`) |
| `0x00A94010` | documented | spawn an effect-attr object (`0x00602CB0` kind / id) with its hit volume set up (time rate, attribute, burst `0x00D77580` with the record's three values, id 0x187) (~18 callers) |
| `0x00A94360` | documented | attached object count |
| `0x00A94380` | documented | attached record n (0x50 bytes) |
| `0x00A943E0` | documented | attached record by id |
| `0x00A94480` | documented | attached object by id (process) |
| `0x00A944D0` | documented | end and free the attached objects |
| `0x00A94510` | documented | `Behavior` +0x25C: notify the rider / ridden (vfuncs +0x260 / +0x258) |
| `0x00A945C0` | documented | motion map entry by id (`+0x774`, 0x30-byte entries) |
| `0x00A94600` | documented | motion map entry by id (second copy) |
| `0x00A94640` | documented | play a motion by name (~4 callers): `0x00E3FEA0`; in phases 0xC00 / 0xD00 also its `<obj>_<name>` seq BXM |
| `0x00A947E0` | documented | set a blend parameter on the motion player (`0x00E36510`; ~220 callers) |
| `0x00A94BC0` | documented | motion player `0x00E35DE0` (blend nodes; ~150 callers) |
| `0x00A94C20` | documented | current motion id (`0x00E33270`) |
| `0x00A94C70` | documented | motion slot of a map id (`0x008D7D70` → `0x00E33270`) |
| `0x00A94CE0` | documented | motion finished (no layer playing, or `0x00E36060`; ~2700 callers) |
| `0x00A94D60` | documented | motion of slot finished |
| `0x00A94DB0` | documented | motion of map id finished |
| `0x00A94E10` | documented | frame crossed: the motion's frame (`0x00E36970`) went past t1..t2 (frames given in 60ths) |
| `0x00A94EE0` | documented | frame crossed with integer frames |
| `0x00A94F00` | documented | frame crossed for a slot |
| `0x00A95030` | documented | frame crossed for a map id |
| `0x00A950A0` | documented | frame passed: the motion's frame > t |
| `0x00A95120` | documented | frame passed (integer) |
| `0x00A95140` | documented | frame passed for a slot |
| `0x00A95200` | documented | frame passed for a map id |
| `0x00A95270` | documented | frame passed for a map id (integer) |
| `0x00A952E0` | documented | frame reached this tick: compares the previous frame (`+0x28` of the map entry) and the current one, honouring the play direction (`0x00E36840`) and loops (`0x0043F390`; ~120 callers) |
| `0x00A95540` | documented | frame reached (integer) |
| `0x00A955E0` | documented | frame reached for a map id |
| `0x00A95630` | documented | frame reached for a map id (integer) |
| `0x00A95680` | documented | motion length in frames (`0x00E36A50`, −1 without) |
| `0x00A957B0` | documented | motion length rounded |
| `0x00A95840` | documented | motion length of a map id rounded |
| `0x00A958C0` | documented | current motion frame (`0x00E36970`, −1 without; ~70 callers) |
| `0x00A95980` | documented | current frame of a map id |
| `0x00A959F0` | documented | current frame rounded (~107 callers) |
| `0x00A95CA0` | documented | motion map: slot of an id (−1) |
| `0x00A95CE0` | documented | motion map: id present |
| `0x00A95D20` | documented | seq flag bits of a motion: 32 tests (`0x00E3A1E0`) |
| `0x00A95DF0` | documented | current motion name (`0x00E366B0`) |
| `0x00A95E60` | documented | set the motion frame (`0x00E368B0`) |
| `0x00A95EE0` | documented | copy another object's motion frame |
| `0x00A95F70` | documented | motion player blend vfunc +0x1C |
| `0x00A95FB0` | documented | motion player scale `+0xE4..+0xEC` = s |
| `0x00A95FF0` | documented | motion player scale vector |
| `0x00A96030` | documented | motion rate (`0x00E36720`; ~150 callers) |
| `0x00A96070` | documented | stop the motion (`0x00E3A1A0`; ~260 callers) |
| `0x00A96090` | documented | stop a slot's motion |
| `0x00A96130` | documented | motion bone lookup (`0x00E33870`; callers incl. `Pl001c` `0x005EFBF0`) |
| `0x00A96170` | documented | mirrored bone id from the motion player's mirror table (`+0xD8`, `+0xDC` pairs) |
| `0x00A96270` | documented | read the motion's `FlagsTrack` words into `+0x790` / `+0x794` |
| `0x00A962D0` | documented | motion root-motion flags (`+0x280` bits 0 / 1) (~540 callers) |
| `0x00A96360` | documented | load `<name>_<variant>_seq.bxm` |
| `0x00A963E0` | documented | start an effect on the object's id (notification + `0x00E00FB0`; ~226 callers) |
| `0x00A96470` | documented | `BehaviorAppBase` +0x34: the process flag `+0x54` = 1 |
| `0x00A96490` | documented | `Behavior` +0x30: `+0x674` = 1; the model work `+0x588` gets its room (`+0x3C` / `+0x40`) |
| `0x00A964E0` | documented | `BehaviorAppBase` +0x2C: empty |
| `0x00A964F0` | documented | `Behavior` +0x1BC copy from the cut source: `+0x83C` owner id; the source's debris handle registered with the debris manager (`0x00942E00`) for `BehaviorEmBody` (class `0x01BE9CA0`) sources, and some ids per difficulty (0x2C08E / F, 0x2808E / F, 0x20133); collision flags `+0x840` / `+0x844` |
| `0x00A96660` | documented | `Behavior` +0x1D0: cut request (`0x00A8E5D0`) |
| `0x00A96670` | documented | bone aim angles: target in the bone's frame → pitch / yaw deltas (`0x00DDE510`), pitch negated |
| `0x00A96830` | documented | bone aim angles with a reference bone |
| `0x00A96A40` | documented | bone aim angles in the bone's own frame |
| `0x00A96C00` | documented | `Behavior` +0x1AC: hit effect by the hit's flags (`+0x8C`: 0x20000000 → 3, 0x800000 → 2, else 1; none for 0x10100000) via `0x009EC4B0` |
| `0x00A96C90` | documented | `Behavior` +0x168 ride / attach to another object's bone: physics off, time group after the parent's, room, `+0x670` bone, `+0x65C` = 1 |
| `0x00A96D80` | documented | `Behavior` +0x16C detach: physics back on, time group restored, root bone free |
| `0x00A96E10` | documented | `Behavior` +0x174 detach and fall: proxy limits (160°, 200°, 140°), velocity, gravity 1, 0.6, 120, 200 |
| `0x00A96F60` | documented | riding: world matrix = the parent bone × the local rotation / offset, bone flag 4 |
| `0x00A97030` | documented | `Behavior` +0x204 lock-on point: the player's chosen part (`0x00A86B20` in the screen centre) or the target bone `+0x6C4` offset `+0x6D0`, else `+0x40` |
| `0x00A97190` | documented | `Behavior` +0x208 lock-on point (second form): the chosen part or the bone `+0x6E4`'s position, else `+0x40` |
| `0x00A974F0` | documented | nearest bone to a point (its id; −1 without bones) (caller `0x00BA65D0`) |
| `0x00A979D0` | documented | navigation: route exists (`+0x82C`) |
| `0x00A979F0` | documented | navigation: the route's next point, or the goal `+0x7F0` |
| `0x00A97B30` | documented | navigation: next node unless a wall ("findnode" ray from 0.1 m up to the node; walls steeper than n.y 0.86 make it re-route `0x00C6BAA0`) |
| `0x00A97E60` | documented | set work `+0x808`: within a radius (horizontal only when asked) of its point → `0x00C9DA70`, 1 |
| `0x00A97EF0` | documented | `Behavior` +0x214 hit stop: with frames, store (rate `+0x730`, length `+0x734`, kind `+0x738`); else apply now through the time group (`0x00E04A00`) |
| `0x00A97F80` | documented | `Behavior` +0x218 hit-stop timers: three countdowns (`+0x73C`, `+0x748`, `+0x734`) each applying its time-group rate at 0 |
| `0x00A98280` | documented | damage blink: with `+0x4C0` bit 17: bit 18 counts 6 frames toggling bit 16 every two, then clears bits 16..18 |
| `0x00A982F0` | documented | `BehaviorAppBase` +0x30: `+0x674` = 1, model work room, vfunc +0x300 |
| `0x00A98340` | documented | `BehaviorAppBase` +0x40 init: base init (`0x00A91E90`), vfunc +0x304, rate 2.0, motion slots, ids 0x16 / 0x12, time group 3, identity matrix `+0x990`, 8 colour words 0xFEFEFEFE |
| `0x00A984B0` | documented | `BehaviorAppBase` +0x308 turn: yaw toward `+0x8F4` + offset; inside a dead zone nothing, else a speed scaled by the excess (×`DAT_0163D9D0` capped at 1), stepped at speed × time (or snapped) |
| `0x00A98630` | documented | `BehaviorAppBase` +0x200: alive (process and hit points > 0) |
| `0x00A98940` | documented | behaviour factory: class info by id (`0x00A8F420`), its constructor (vfunc +4), ids `+0x604` / `+0x608`, init (vfunc +0x40, deleted on failure) (caller `0x00AA4D20`) |
| `0x00A98E10` | documented | `BehaviorBgBase` +0x7C: move, then sync the body (`0x0091EA00`) |
| `0x00A98E40` | documented | `BehaviorBgBase` +0x78: warp, then sync the body |
| `0x00A98E70` | documented | `BehaviorBgBase` +0x28: `+0x4E0` = arg, proxy vfunc +0x124 |
| `0x00A98EA0` | documented | `BehaviorBgBase` +0x3C set room: base, body transform, proxy |
| `0x00A98EE0` | documented | `BehaviorBgBase` +0x2C break: the item drop (`0x00957480`) and the model work's collision flags `+0x2C` / `+0x30` and `+0x9C` / `+0x98` |
| `0x00A98F50` | documented | `BehaviorBgBase` collision: `_col.hkx` → a character proxy (`0x008F4670`, `0x008F6410`), static or keyframed with flag 0x200000 for fixed objects, its mass `+0x7C0` |
| `0x00A99040` | documented | `BehaviorBgBase` +0x4C update: hit-stop timers, the delete countdown `+0x8B4` (deleted at 0), `+0x818` = 1 when shown with `+0x9F4` |
| `0x00A990D0` | documented | `BehaviorBgBase` +0x30: model work room; unless the player is busy (`0x00B8C050`), the radar / map marker (`0x00C206D0` vfunc +4, kind 5) |
| `0x00A99170` | documented | `BehaviorBgBase` +0x1C show: flag, physics on, proxy refresh |
| `0x00A99210` | documented | `BehaviorBgBase` +0x20 hide |
| `0x00A99270` | documented | `BehaviorBgBase` +0x168: `+0x8A4` = 1, then ride (`0x00A96C90`) |
| `0x00A99280` | documented | `BehaviorBgBase` effect-attr volume from the proxy's first body (id 0x18A, 50, flags 7) |
| `0x00A993C0` | documented | proxy bodies: keyframed (`0x008F3030`) for filter bits 0x60000, else dynamic (`0x008F2A60`) when `+0x658` |
| `0x00A99500` | documented | RTTI test for class `0x01BE9C34` on a handle |
| `0x00A99600` | documented | `BehaviorBgBase` +0x30C: copy the handle and room |
| `0x00A99640` | documented | `BehaviorBgBase` +0x1B8 piece classes after a cut: without a source → every piece 0x42000; else per piece the class vfuncs +0x314 / +0x310 fill 0x24-byte records; the piece keeping the most of the source's DRInfo bits (or the lowest order) stays the source class (`+0x4B4`, flag 1), the others become cut models; none kept → the source is deleted |
| `0x00A999C0` | documented | `BehaviorWeapon` +0x40 init: `_col.hkx` proxy (layers 1 / 2 / 0x20 off) unless id 100; weapon SE states (`core_se_set_state_wep2_wp2000`.., `wep3_wp1000`.. for ids 0x31000..0x32040) |
| `0x00A99CA0` | documented | `BehaviorWeapon` +0xD8: physics on (proxy dynamic) or off |
| `0x00A99D80` | documented | `BehaviorWeapon` +0x20 hide |
| `0x00A99DA0` | documented | `BehaviorWeapon` +0x1C show |
| `0x00A99DC0` | documented | weapon drop body (caller `0x00AA1D30`): once: a rigid body (friction 0.4 / 0.4, restitution 0.8, damping 20 / 120 inferred field meaning) at the weapon with the given velocity / angular velocity, layers 1 / 2 off |
| `0x00A9BBC0` | not R-00 | `BulletBaseDLC` +0x304: kind 0x11 → action 2 (DLC class) |
| `0x00A9BE00` | documented | erase a 0x1C-byte entry from an array |
| `0x00A9C0B0` | documented | copy a 0x34-byte record |
| `0x00A9C200` | documented | return a 0x14-byte record to its pool |
| `0x00A9C270` | documented | rebuild a pointer array from a range |
| `0x00A9CBA0` | documented | attach record by id: set two words `+0xC` / `+0x10` |
| `0x00A9CC10` | documented | attach record by id: set `+0x40` |
| `0x00A9CCB0` | documented | attached objects (pre-motion pass): each follows its parent bone with the record's rotation (Z·Y·X) and offset, then its pose update |
| `0x00A9CEF0` | documented | attached objects (post-motion pass): the same for records with the late flag |
| `0x00A9D130` | documented | `BehaviorAppBase` +0x44 base cleanup (~108 callers): motion map, motion data `+0x75C`, class data `+0x754`, model work, set work `+0x808`, navigation `+0x7D8`, effect controllers, locks, attached objects, the two weapons, hit-part list |
| `0x00A9D2F0` | documented | `Behavior` +0x48 pre-update (~86 callers): sound work step (time 1/60 × rate), navigation (`0x00C73380`), clear the move vector `+0x860` |
| `0x00A9D380` | documented | `Behavior` +0x50 post-update: sound work, pose for objects with weapons and cloth, riding (`0x00A96F60`) |
| `0x00A9D3D0` | documented | `BehaviorAppBase` +0x60: damage blink (thunk of `0x00A98280`) |
| `0x00A9D3E0` | documented | `BehaviorAppBase` +0x54 late update: motion player blend steps (`0x00E30490` / `0x00E304B0`), attached objects pre / post, cloth step(s) (`0x00A01350`) when vfunc +0x244 |
| `0x00A9D8A0` | documented | free the hit volumes, effect-attr and `+0x7AC` lists and the hit work `+0x7B8` (~106 callers) |
| `0x00A9D9A0` | documented | rebuild the effect-attr list |
| `0x00A9DAC0` | documented | remove effect-attr entries of a group (`+0x354`) that are not active kinds |
| `0x00A9DD90` | documented | remove effect-attr entries by id |
| `0x00A9E060` | documented | attach list helper `0x004BDF70` |
| `0x00A9E0D0` | documented | detach an object from the attach list (`0x004B53D0`, `0x004BDE80`) |
| `0x00A9E120` | documented | attach record words (`0x00A9CBA0`) |
| `0x00A9E140` | documented | attach record word (`0x00A9CC10`) |
| `0x00A9E160` | documented | attach record of an object (0 when absent) |
| `0x00A9E1E0` | documented | motion map: set an entry's name (or add one) |
| `0x00A9E290` | documented | play a motion by name (~247 callers): `0x00E3FF90`, its seq BXM under `0x00D466F0`, map entry, scale 1, root flag off, vfunc +0x24C, `+0x778` = 1 |
| `0x00A9E440` | documented | play another object's motion by name (`<obj>_<name>`, 0x10100 as 0x10010) with its seq BXM |
| `0x00A9E6A0` | documented | play a motion of a given object id by name |
| `0x00A9EFB0` | documented | play a loaded motion as "Direct" (with its seq) (~57 callers) |
| `0x00A9F0E0` | documented | play `<name>.mot` + `<name>_<v>_seq.bxm` directly |
| `0x00A9F2B0` | documented | play a motion by name with flag 0x8000000 |
| `0x00A9F2F0` | documented | play unless already playing (or when the current one finished) |
| `0x00A9F3C0` | documented | play the motion of a looked-up name (`DAT_01665404` table) directly |
| `0x00A9F4C0` | documented | blend node: add a 1-D blend child (`0x00E36390`; ~120 callers) |
| `0x00A9F560` | documented | blend node: add another node kind (`0x00E36450`) |
| `0x00A9F600` | documented | play a mapped motion by id (`0x008D7D70` → `0x00A94640`; ~126 callers) |
| `0x00A9F6B0` | documented | motion slot playing and not finished |
| `0x00A9F710` | documented | motion playing by id |
| `0x00A9F760` | documented | motion playing by map id |
| `0x00A9F7D0` | documented | motion data window test: the entry's start / length (`0x008D7EB0` / `0x008D7F00`) in 60ths → frame passed / crossed |
| `0x00AA0920` | documented | create the navigation work `+0x7D8` (0x8A0 bytes) for a route (or the default `DAT_01D64500`) |
| `0x00AA09C0` | documented | navigation update toward a goal: re-path every 10 calls when blocked (`0x00A97B30`), arrival radius (or the node's), next node (`0x00C70730`) |
| `0x00AA0BA0` | documented | create the set work `+0x808` for a set / route |
| `0x00AA0C30` | documented | `BehaviorAppBase` +0xF4 ground info: the contact body's material (`+0x2C`) and its owner id (or 0x700000 for the stage) |
| `0x00AA0C90` | documented | `BehaviorAppBase` +0x48: pre-update, invincibility timer −1 frame (vfunc +0x328) |
| `0x00AA0CB0` | documented | `BehaviorAppBase` +0x50 post-update: sound, weapons, riding, the collision work's time `+0x170`, the motion frame into `+0x8B4`, pose when moved |
| `0x00AA0DE0` | documented | `BehaviorAppBase` +0x19C hit dispatch: with no hit bone (`+0x84` = −1) vfunc +0x1AC (hit effect), else vfunc +0x1A8 |
| `0x00AA0F30` | documented | add an object to its update group list (18 groups by `+0x604`; warning out of range) |
| `0x00AA1040` | documented | remove an object from its update group list |
| `0x00AA1290` | documented | register (thunk of `0x00AA0F30`) |
| `0x00AA12A0` | documented | unregister, vfunc +0x44, delete |
| `0x00AA12D0` | documented | `BehaviorBgBase` +0x44 cleanup (stage objects): loop SE stop and `<name>_se_setobj_stop`; hit volumes, proxy, body, effect `+0x888`, effect controllers, DRInfo work `+0x884`, `+0x9F4`, lock-on entries, child process; base cleanup |
| `0x00AA14B0` | documented | `BehaviorBgBase` +0x48 pre-update: when shown with a DRInfo work: its update and damage (`0x0092BCD0` / `0x0092B680`); destroyed → stop the loop SE and `<name>_se_setobj_stop` |
| `0x00AA15C0` | documented | `BehaviorBgBase` +0x50 post-update: riding; shown and moved: the body / proxy follow the model, or the keyframed proxy (`0x008F5990`) |
| `0x00AA1660` | documented | `BehaviorBgBase` +0x54 late update: the model follows the body / proxy, pose |
| `0x00AA16C0` | documented | `BehaviorBgBase` +0x60: flag 8 of `+0x4C0` from `0x00C1E240`, blink |
| `0x00AA16F0` | documented | `BehaviorBgBase` +0x16C detach (bodies back to dynamic / keyframed) |
| `0x00AA1760` | documented | `BehaviorBgBase` +0x174 detach and fall: proxy limits and velocity, state 3, effect-attr volume, 180-frame timer `+0x9F0` |
| `0x00AA18A0` | documented | `BehaviorBgBase` +0x178 detach and throw: as +0x174 with a stored velocity `+0x8C0` |
| `0x00AA1C50` | documented | `BehaviorWeapon` +0x44 cleanup: proxy, bodies `+0x8A0` / `+0x8A8`, base |
| `0x00AA1CE0` | documented | `BehaviorWeapon` +0x50 post-update |
| `0x00AA1D30` | documented | `BehaviorWeapon` +0x25C drop: notify rider / owner; else physics on, or a drop body with random velocity ±10 and spin ±1 (`0x00A99DC0`, 180) |
| `0x00AA2970` | documented | damage scale from the player's skill data (`0x96`, `0x00A8FE70`) when `+0xE80` |
| `0x00AA2A50` | documented | erase a 0x30-byte entry |
| `0x00AA3170` | documented | copy a 0x34-byte record |
| `0x00AA3680` | documented | `Behavior` +4: class info `DAT_01BE9C20` |
| `0x00AA3690` | documented | `Behavior` destructor body (caution / lock-on lists, buffer `+0x67C`, base `0x009F88E0`) |
| `0x00AA36F0` | documented | `Behavior` +0x64 motion bookkeeping (~200 callers): each map entry's frame `+0x28`, entries whose motion ended are dropped; motion player passes (`0x00E3E620`, `0x00E22E40`, `0x00E3F050`); effect records bound to finished motions are stopped (`0x00A8C9F0`); effect-attr entries whose motion window ended are unregistered; the `FlagsTrack` words (`0x00A96270`) |
| `0x00AA3920` | documented | create the effect-attr list (250 entries) |
| `0x00AA39C0` | documented | create the hit-volume list (64 entries) |
| `0x00AA3A10` | documented | set the id `+0x380` of hit volumes by name |
| `0x00AA3A90` | documented | rebuild the hit-volume list |
| `0x00AA3CE0` | documented | set a value on hit volumes by name (`0x00D771D0`) |
| `0x00AA3EB0` | documented | create the constraint list `+0x7C4` (32 attach records; "Behavior::initializeConstraint failed.") |
| `0x00AA3F60` | documented | play a mapped motion with its map flags (loop 0x10000, 0x20000, 0x8000000, 0x40, blend / start from `0x008D7E50` / `0x008D7DF0`) ("not found AnimationMap.") |
| `0x00AA4080` | documented | play a mapped motion by map id (~2570 callers) |
| `0x00AA4120` | documented | play a mapped motion unless already playing (~260 callers) |
| `0x00AA41C0` | documented | play a mapped motion with its flags and a given blend |
| `0x00AA42D0` | documented | play a mapped motion with its flags and a given start |
| `0x00AA4520` | documented | make another object play a mapped motion of this one (paired motions; ~190 callers) |
| `0x00AA45F0` | documented | make another object play a mapped motion of a given object id |
| `0x00AA4940` | documented | play unless playing, with flag 0x8000000 (callers: the debris `0x005E5760`, ..) |
| `0x00AA4980` | documented | create the effect works: the effect-integration list (32), the effect controller array `+0x79C`, the custom controller `+0x798` (`EspCtrlCustomImpl`) |
| `0x00AA4AC0` | documented | `BehaviorAppBase` +0x64: thunk of `0x00AA36F0` |
| `0x00AA4D20` | documented | create the behaviour for a process (`0x00A98940`) |
| `0x00AA51D0` | documented | `BehaviorWeapon` +0x54 late update: id 100 → pose; with a drop body: the weapon follows it (or its bone 0), pose; deleted when hidden off-screen with `+0x87C` |
| `0x00AA52C0` | documented | weapon drop fade: state 1 → 2, the meshes fade 1/30 a frame, then 3 → body removed and the weapon deleted; the model follows the body |
| `0x00AA5700` | documented | bullet object init (caller `0x00ABBB30`): `_col.hkx` proxy, effect 0 at the object, kind 0x11 effect (`0x00ACB220`, 4.0, 0.5), a 0.7 m phantom (layer 6) on the bullet's room |
| `0x00AA5A70` | documented | copy a bullet description (two handle refs) |
| `0x00AA5B30` | documented | copy a bullet description (handle refs, second form) |
| `0x00AA6170` | documented | `BehaviorDatsu` +4: class info `DAT_01BE9CA8` |
| `0x00AA68C0` | documented | `cPl0000Weapon` +4: class info `DAT_01BE9DBC` |
| `0x00AA7000` | documented | behaviour destructor body (a class with nav / effect members) |
| `0x00AA7180` | documented | behaviour destructor body (one effect member) |
| `0x00AA78A0` | documented | `BehaviorDatsu` destructor body |
| `0x00AA8F60` | documented | reset a free-list pool of 16-byte nodes |
| `0x00AA9010` | documented | `Behavior` destructor |
| `0x00AA9080` | documented | create both hit lists (250 effect-attr, 64 hit volumes) |
| `0x00AA9120` | documented | is an object among the attacks touching this one (`0x00A93220`, 32 max) |
| `0x00AA91C0` | documented | create the motion slots (16) and load the animation map `+0x75C` (`0x008D7570` by id) |
| `0x00AA9280` | documented | play a mapped motion with its own blend |
| `0x00AA92C0` | documented | start an effect by id on the object (`0x004039A0`, `0x00A963E0`; ~100 callers) |
| `0x00AA94C0` | documented | `BehaviorBgBase` +0x40 stage object init: base init; keyframed flag from `InstallationFixed`; collision `_col.hkx` (also ids 0x71000..0x71005); `_DRInfo.bxm` → the DRInfo work `+0x884` (`0x0092B4E0`) and an effect work `+0x888`; `_param.bxm`: `Carry` (carriable, hit lists), `CutZanMode` (`+0x8AC`: cut only by forced requests), `NeedlessApplyRigidBody`, `InstallationKeyframed` (bodies keyframed with their mass), `RideCheckActivate`, `AutoSePlay` (`<name>_se_setobj_play` loop), `ZanTargetDisp` with `ZanTargetRad` (10), `ZanTargetEnableRange` (3.0), `ZanTargetHomingRange` (1.0) → a Zandatsu target marker and its lock-on entry, `EnemyNoBreak`; per-id tweaks (0xE0056, 0xE0047 mass 50, 0xD0700 hides `Monitor_On`, flag 0x800000 for a list of ids, 0xD0300 no shadow); `_sco.bxm` scouting data; `0x009880B0` for stage id ranges |
| `0x00AA9D00` | documented | `BehaviorWeapon` +0x4C update: hit-stop timers, the drop fade (`0x00AA52C0`) or vfunc +0x64 for id 100 |
| `0x00AABB70` | documented | `Em0010` +0x140: 4.8 when `0x00B34D30` / `0x00B34D50`, else 4.0 |
| `0x00AABBA0` | documented | `Em0010` +0x144: 4.92 or 4.1 (same tests) |
| `0x00AABBE0` | documented | `Em0010` +0x1E0: shadow work `+0x370` words 0 / 1 |
| `0x00AABC10` | documented | `Em0010` +0x278: action 0xA0001 (heavy hit) |
| `0x00AABC30` | documented | `Em0010` +0x1E8: effect controller `+0x12F0` fade 10 |
| `0x00AABC60` | documented | `Em0010` +0x1EC: effect controller `+0x12F0` fade 10 |
| `0x00AABC90` | documented | `Em0010` +0x1E4: shadow work words 0 / 0 when alive |
| `0x00AABCC0` | documented | `Em0010` destructor body (members) |
| `0x00AAC060` | documented | `Em0020` +4: class info `DAT_01B34C30` |
| `0x00AAC070` | documented | `Em0020` destructor body |
| `0x00AAC1C0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x138: returns 0 |
| `0x00AAC1D0` | documented | bullet +0x24: `+0xF20` |
| `0x00AAC700` | documented | bullet class destructor body |
| `0x00AAE1A0` | documented | `Em0200` +4: class info `DAT_01BE9CC0` |
| `0x00AAE1B0` | documented | `Em0200` +0x20C: 5.0 |
| `0x00AAE1C0` | documented | `Em0200` +0x17C: returns 0 |
| `0x00AAE1D0` | documented | `Em0200` +0x1DC: returns 0 |
| `0x00AAE1E0` | documented | `Em0200` destructor body |
| `0x00AAE620` | documented | `Em020a` +4: class info `DAT_01B34F80` |
| `0x00AAE630` | documented | `Em020a` +0x20C: 5.0 |
| `0x00AAE640` | documented | `Em020a` +0x17C: returns 0 |
| `0x00AAE650` | documented | `Em020a` +0x1DC: returns 0 |
| `0x00AAE660` | documented | `Em020a` destructor body |
| `0x00AAEFD0` | documented | `Em0030Wire` +4: class info |
| `0x00AAF310` | documented | `cPl0000SaiWeapon` +4: class info |
| `0x00AAFF30` | documented | `Ba0012` constructor (six handles, an effect controller) |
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
| `0x00AB7D80` | documented | `cPl0000SaiWeapon` destructor |
| `0x00AB8D90` | documented | `Ba0012` destructor |
| `0x00ABA990` | not R-00 | `BulletBaseDLC` destructor (DLC) |
| `0x00ABABD0` | documented | `cRayArmor` destructor |
| `0x00ABAD90` | documented | create the attack work `+0x644` (0x3C bytes, scale 1, ids −1) and the 16-entry hit pool `+0x648` (caller `0x00AC2180`, `0x00C02660`) |
| `0x00ABAEC0` | documented | collect the attacks of hit volumes with an id (~5 callers): for each active attack of each volume: an attack record (power 0.01 default, layer 0xB, the volume's two points and radius, the attacker, its direction to the target → yaw; the player's skill damage scale for class `0x01BE9C3C` with `+0xE80`) appended to the list (0x150 bytes each) |
| `0x00ABBB30` | not R-00 | `BulletBaseDLC` kind 0x11 update (thrown projectile: spin, 120-frame life, contact → explode) (DLC class, caller `0x00AC31B0`) |
| `0x00ABC750` | documented | instruction array release |
| `0x00ABC7C0` | documented | collision pointer array release |
| `0x00ABC930` | documented | instruction array allocate (n × 0x40) |
| `0x00ABCA20` | documented | collision pointer array allocate (n × 4) |
| `0x00AC0A70` | documented | `Pl0000` +4: class info `DAT_01BE9DB8` (the player class) |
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
| `0x00AC1EE0` | documented | create the instruction list (32) and the signal work `+0x638` |
| `0x00AC1F70` | documented | free the attack work and the hit pool |
| `0x00AC2010` | documented | create the collision list `+0x7B8` (128 pointers) |
| `0x00AC2080` | documented | collect attacks into the object's list `+0x678` (~105 callers) |
| `0x00AC31B0` | not R-00 | `BulletBaseDLC` +0x300: kind 0x11 update (DLC) |
| `0x00AC3220` | documented | instruction array destructor |
| `0x00AC3280` | documented | collision pointer array destructor |
| `0x00AC35D0` | documented | `Pl0000` destructor |
| `0x00AC4140` | documented | `BehaviorEmBase` +0x30: base +0x30, the model work's id `+0xB0` = `+0xAB8` |
| `0x00AC4160` | documented | report to the HUD manager (`0x00C1B9A0` vfunc +0x34 with 0) |
| `0x00AC4190` | documented | `BehaviorEmBase` +0x50: base post-update, vfunc +0x128 |
| `0x00AC41B0` | documented | `BehaviorEmBase` +0x31C enemy gravity: proxy gravity on; unless `+0x884`: rising: speed −= g × 0.9 × dt (landing clears the jump flag `+0xA20`, timer `+0xA28`); falling: × 0.05 while the hang timer runs, else 1.1, times the decay; grounded → velocity y 0, `+0x8A0` = 1; horizontal velocity × 0.7 on the ground; moved through the proxy (`0x008E0C00`) |
| `0x00AC4490` | documented | distance / angle to the target `+0xA84`: squared distance, horizontal, height delta, yaw delta and their absolutes |
| `0x00AC45B0` | documented | the player (process from `0x00C13920`; ~100 callers) |
| `0x00AC46D0` | documented | `+0x4A8` bit 31 |
| `0x00AC4710` | documented | set a route on the set work (by the object's route set `+0xB9C` or the default) |
| `0x00AC4770` | documented | `DAT_01BEA074` bit 15 |
| `0x00AC4780` | documented | difficulty (`0x009C4BF0`; ~310 callers) |
| `0x00AC4790` | documented | difficulty value from the class data (`+0x754` vfuncs by difficulty 0 / 2 / 3 / 4) |
| `0x00AC4820` | documented | difficulty value from the class data, second set (`+0x754` vfuncs +0x60 / +0x68 / +0x70 / +0x78 by difficulty) |
| `0x00AC48E0` | documented | HUD manager vfunc +0x4C |
| `0x00AC48F0` | documented | bone on screen within the centre half of the viewport |
| `0x00AC4B50` | documented | `BehaviorEmBase` +0x248: vfunc +0x360 |
| `0x00AC4B90` | documented | `BehaviorEmBase` +0x228: not flag 0x1D |
| `0x00AC4BA0` | documented | `BehaviorEmBase` +0x33C: cut piece class 0x42000 |
| `0x00AC4BB0` | documented | `BehaviorEmBase` +0x340: `+0xA48` = 0 (cut request done) |
| `0x00AC4BD0` | documented | end the child process |
| `0x00AC4C70` | documented | material-swap texture by mode 0 / 1 / 2 |
| `0x00AC4D60` | documented | test a bit of the `+0xD94` bitset |
| `0x00AC4F70` | documented | `+0xA34` = −1 |
| `0x00AC5020` | documented | `+0xA1C` = 1 with two values |
| `0x00AC5490` | documented | `BehaviorPartsModel` +0x4C: resolve the parent object |
| `0x00AC54E0` | documented | `BehaviorPartsModel` / `cRayLeftHand` +0x50 post-update |
| `0x00AC5540` | documented | `BehaviorPartsModel` +0x54: sync the bodies to the model |
| `0x00AC55A0` | documented | proxy vfunc +0x114 |
| `0x00AC55C0` | documented | thunk: proxy enable |
| `0x00AC5700` | documented | attach to a bone with an offset |
| `0x00AC5790` | documented | `Wpc001` / `Wpb004` +0x118: the model work |
| `0x00AC57B0` | documented | `BehaviorBalkan` / `Pl1500Knife` +0x50: follow the owner's bone |
| `0x00AC5880` | documented | `BehaviorBalkan` / `Pl1500Knife` +0x54 late update |
| `0x00AC58F0` | documented | `Wpc001` / `Wpb004` +0x310: path ray (`0x00C770C0`) |
| `0x00AC59C0` | documented | `Wpc001` / `Wpb004` +0x318 |
| `0x00AC59F0` | documented | `Wpc001` / `Wpb004` +0x31C |
| `0x00AC5AA0` | documented | bullet kind 0x36 second step: request action 100 |
| `0x00AC5BA0` | documented | bullet kind 0x3A update (dispatch `0x00AE8970`) |
| `0x00AC5C10` | documented | `Wpc001` / `Wpb004` +0x324: empty |
| `0x00AC5C40` | documented | the player (caller the bullet kind 4 `0x00AD97E0`) |
| `0x00AC5C60` | documented | `Wpc001` / `Wpb004` +0xC8 |
| `0x00AC5CE0` | documented | `Wpc001` / `Wpb004` +0x1B8: piece class 0x4200B |
| `0x00AC5E20` | documented | player test (`0x00B7E570`) |
| `0x00AC5EA0` | documented | path ray toward a point (caller `0x00AE0640`) |
| `0x00AC66D0` | documented | `BehaviorDatsu` +0x48: empty |
| `0x00AC6F30` | documented | request action 1 |
| `0x00AC6FC0` | documented | stop an effect by kind |
| `0x00AC7150` | documented | RTTI test for class `0x01DC526C` |
| `0x00AC7C10` | documented | `BehaviorEmBase` +0x40 enemy init: base init (`0x00A98340`); flags `+0x364` bit 0x100000; the collision list; time group 2; locator `0xF00` flag 0x1000; hit points 100 (`0x00A8EDF0`); effect-attr list (8); `+0x894` −0.01 / `+0x8A8` 0.01; vfunc +0x314 (gravity off); `+0xA28` −1; effect works; the attack work and hit pool (`0x00A8D280`), lock-on parts (`0x00A7C950`); the caution work (`0x009FD240`) unless flag 2 of `+0x4C0`; datsu ids −1 |
| `0x00AC7E90` | documented | `BehaviorEmBase` +0x48 pre-update: the player (as `BehaviorAppBase`, class `0x01BE9C24`) into `+0xA84` / `+0xA88`; time scale `+0x910`; flag 0x15 → hit pool; vfunc +0x32C; the hit work's time; flag 0x18 off → the two neck / eye aim angles (`0x00A92B10`); the caution update (`0x00C3DAC0`); base pre-update |
| `0x00AC8050` | documented | `BehaviorEmBase` +0x128: copy the position into the shadow work `+0x900` and update it (`0x00A9F960`) |
| `0x00AC80A0` | documented | motion step with a root-motion scale: scale the motion player `+0xE4..+0xEC` by the first argument, motion bookkeeping, then the yaw change scaled by the second (~2600 callers) |
| `0x00AC8120` | documented | the player as `Pl0000` (class `DAT_01BE9DB8`) or 0 |
| `0x00AC8170` | documented | `+0x4C0` bit 4 of an object |
| `0x00AC8190` | documented | player vfunc +0x354 (action 0xD0) |
| `0x00AC81F0` | documented | player screen position of a point (`0x00BC3C20`, offset 0) |
| `0x00AC8270` | documented | player screen position of a point (offset 2.0) |
| `0x00AC82F0` | documented | player vfunc +0x32C (busy) |
| `0x00AC8350` | documented | player busy test `0x00B8C050` |
| `0x00AC8410` | documented | player test `0x00B8BB10` |
| `0x00AC84D0` | documented | class data int vfunc +4, overridden by the difficulty value |
| `0x00AC8520` | documented | class data int vfunc +8, overridden by the second difficulty set |
| `0x00AC8570` | documented | class data float vfunc +0x34, overridden by the difficulty value |
| `0x00AC85C0` | documented | class data float by kind 5..8 (vfuncs +0x34 / +0x3C / +0x44 / +0x4C), overridden by the difficulty value |
| `0x00AC8660` | documented | class data int by kind 0..4 (vfuncs +0x24 / +0x2C / +0x7C / +0x84 / +0x8C), overridden by the difficulty value |
| `0x00AC8930` | documented | `BehaviorEmBase` +0x360: room of the parent (or `+0x4F0`) |
| `0x00AC89D0` | documented | the `BehaviorEmBody` (class `0x01BE9CA0`) this object stands for (parent handle), else 0 (~160 callers) |
| `0x00AC8A30` | documented | model work `+0x330` of the body object or this one |
| `0x00AC8A50` | documented | model work word `+0xCC` (body object or this one) |
| `0x00AC8A80` | documented | attach-list helper `0x009F8AE0` on this object and its `BehaviorEmBody` |
| `0x00AC8AB0` | documented | attach-list helper `0x009F8B10` on this object and its `BehaviorEmBody` |
| `0x00AC8AD0` | documented | effect start `0x00A8C640` on the body object or this one |
| `0x00AC8B20` | documented | attach list `0x00A9E060` on the body object or this one |
| `0x00AC8B80` | documented | detach `0x00A9E0D0` on the body object or this one |
| `0x00AC8BB0` | documented | attached object by id on the body object or this one |
| `0x00AC8BE0` | documented | attach record word on the body object or this one |
| `0x00AC8C70` | documented | attach record of an object on the body object or this one |
| `0x00AC8D00` | documented | cut request (`0x00A8E5D0`) with `+0xA48` = 1, through the body object when there is one |
| `0x00AC8D40` | documented | shadow work `+0x370` value (`0x00A1ABE0`), body object or this one |
| `0x00AC8D80` | documented | shadow work entry n (0xC bytes) word 0 = value |
| `0x00AC8DD0` | documented | shadow work value (`0x00A1BD80`) |
| `0x00AC8E10` | documented | shadow on / off: word 0 of `+0x370`, flag 0x400000 of `+0x364` when off |
| `0x00AC8EB0` | documented | shadow work words 1 / 2 |
| `0x00AC95D0` | documented | after a 3-frame wait, pass a frame counter `+0xBF4` (wraps at 10000) to `0x00C45FD0` each frame |
| `0x00AC9720` | documented | store the set position (`+0x494` / `+0x498`) and up to two route handles (`+0xA6C`, `+0xA74`) (callers `Em0010_startup` `0x00B53390`, `Em0030` `0x00B722B0`) |
| `0x00AC9900` | documented | `BehaviorEmBase` +0x2F8: debug print of the object id, `+0x6BC` = 1, end (`0x009FDDE0`) |
| `0x00AC9CF0` | documented | `BridgeRun` blend node with three motions at −1 / 0 / +1 (caller `0x00BCB5B0`) |
| `0x00AC9D90` | documented | play an event motion `%s_%04x.mot` (seq `0x0165BFBC`) at a start frame (frames / 60); the player also plays `ET0002_%04x.mot` on his event object; warning for ids ≥ 0xD00 not found (callers `0x00BCB5B0`, `0x00BEC620`, `0x00C7E8A0`) |
| `0x00ACA490` | documented | `BehaviorPartsModel` +0x40 init: base, effect works, a `_col.hkx` proxy (keyframed), the default motion (blend 0.2), vfunc +0x64 |
| `0x00ACA650` | documented | `BehaviorPartsModel` +0x44 cleanup: 16 bodies `+0xA0C`, the proxy, effects, base cleanup |
| `0x00ACA6B0` | documented | `BehaviorPartsModel` / `cRayLeftHand` / `cEm0010Magazine` +0x32C pose: follow the parent (or its bone `+0xA50`) when `+0xA4C` bit 0; copy each bone's matrix from the parent's same bone (bit 1 off), with `+0xA54` also the local transforms; sync the proxy and bodies |
| `0x00ACA930` | documented | `BehaviorPartsModel` +0x1B4: resolve the parent and call its vfunc +0x1B4 with this id |
| `0x00ACABD0` | documented | `BehaviorBulletBase` / `Pl1500Knife` +0x40 bullet init: base init, caution work, lock-on parts, 4-entry collision list, hit pool, time group 3, effect works, kind `+0x930` = 0x3A, `+0x120C` = 100; HUD for ids 0x310A1 / 0x31011 / 0x31013 |
| `0x00ACAD60` | documented | `BehaviorBulletBase` +0x4C update: base, the kind's vfunc +0x304 unless kind −1, a target handle copy |
| `0x00ACADB0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x320: hit volume kind 8 (radius 0.1, angle π/2) on the bullet |
| `0x00ACAE60` | documented | bullet ended (`+0xF10`, or deleted) |
| `0x00ACAE80` | documented | copy a bullet description record |
| `0x00ACAF30` | documented | bullet attach to a bone of a carrier: id, carrier `+0x1208`, world matrix from the bone, vfunc +0x31C, kind 0x37 |
| `0x00ACB020` | documented | bullet hit volume: kind 0x1E on the room, length 1.5 × size, radius, a capsule along −Z of half the size (callers the bullet kinds) |
| `0x00ACB110` | documented | bullet hit volume (sphere form) with a radius |
| `0x00ACB190` | documented | bullet sound / tracking marker: `+0x6EC` = 1, a marker (`0x00C151F0` kind 4) at the bullet, kept in `+0xF30` (mode 2) |
| `0x00ACB220` | documented | bullet attack record `+0xF40`: attacker, kind, flags 0x10100000 / 0x2000000, power, scale (1 when power > 1), hit pool 10, attack id 5, room |
| `0x00ACB360` | documented | bullet off-screen ray ("BulletOutscreen", `0x0090FA30`) |
| `0x00ACB3A0` | documented | bullet kind setup: sphere hit 0.5, an effect-attr volume, `0x20040`'s motion played, marker 400 (caller `0x00AD0F70`) |
| `0x00ACB5C0` | documented | bullet kind setup: capsule 0.2 / 0.05, marker 400, attack by kind (0xE: power 3, scale 0.5, flag 0x800; 0xF: power 2, 0.5, flag 0x10; else 3, 2), position 0.3 m back (caller `0x00AD7100`) |
| `0x00ACB750` | documented | bullet kinds 0x11 / 0x29 second step: action 2 when alive and `+0xC00` |
| `0x00ACB780` | documented | bullet kind setup: random `+0xA34`, effect-attr kind 0xE, size 20 (kind 0xBD, `+0x111C` = 1) or 2.2, scale 3 for parent class 0x20600 else 1 (caller `0x00AD1950`) |
| `0x00ACB910` | documented | rocket setup: capsule 2.0 / 0.3, effect-attr volume (2.0, 0.5), `_col.hkx` proxy (layer 7, filter bits 0x20 / 8), marker 400, attack power 2 / 0.1, a 0.7 m phantom from −2.3 to 2.3 m (caller `0x00AE5AD0`) |
| `0x00ACBBE0` | documented | bullet setup: capsule 1.0 / 0.1 (caller `0x00AD8570`) |
| `0x00ACBC40` | documented | bullet setup unless kind 3: capsule 2.0 / 0.3, effect-attr volume, marker 400 |
| `0x00ACBD90` | documented | bullet setup: effect-attr volume (2.0, 0.5), marker 400 (callers `0x00ADA800`, `0x00AD97E0` kind 4) |
| `0x00ACBE80` | documented | bullet setup: capsule 2.0 / 0.3, effect-attr volume, marker 400 (caller `0x00ADAA00` pod bullet) |
| `0x00ACBFC0` | documented | bullet setup: hit volume kind 1 with 0.1 (caller `0x00AD1980`) |
| `0x00ACC070` | documented | bullet kinds 0x2D / 0x2E / 0x31 / 0x32 second step: action 2 when `+0xC00`, alive |
| `0x00ACC0A0` | documented | bullet end (~40 callers): HUD off, off-screen ray released, effects stopped (`0x00EAA6E0`), its two loop sounds stopped with their fade (3.0 default), hit lists, proxy, body, phantom, marker |
| `0x00ACC200` | documented | bullet silence: `+0xF24` = 0, HUD off, effects and loop sounds stopped, marker |
| `0x00ACC2F0` | documented | bullet fade out: effects and the sound stopped, hit lists freed, `+0xD98` frames with step 1/n (≥ 0.01), hidden unless kept; proxy / body / phantom freed |
| `0x00ACC6E0` | documented | bullet attached to its carrier (`+0x1200`): an "esp103" ray from the carrier's bone; a hit makes an effect-attr call (every 3 frames); the matrix from the carrier bone; aims the yaw / direction at the target (`+0x870`, 1.2 × beyond, 2 m lift when close), vfunc +0x24 counts down `+0xD80` |
| `0x00ACCBC0` | documented | bullet +0xD8 physics on / off: proxy dynamic, filter bit 0x20, the body handle |
| `0x00ACCCC0` | documented | bullet physics on / off with the `_hvk_hontai` / `_hvk_smoke` bodies (layer 0x18) |
| `0x00ACCEF0` | documented | `BehaviorBulletBase` +4: class info `DAT_01BE9C94` |
| `0x00ACCF00` | documented | `BehaviorBulletBase` destructor |
| `0x00ACCF70` | documented | bullet explosion attack volume: 1.25 × 1.25, 0.5, flags 0x400000 / 0x1000C0, ids 0x141, 100 / 100, 0x14, 0x500 (`0x00A94010`) |
| `0x00ACD060` | documented | bullet kind setup: random `+0xA34`, effect-attr kind 0xE capsule of the model scale (caller `0x00AD23E0`) |
| `0x00ACD0D0` | documented | bullet kind 0x3D second step: contact: the pending hit (`+0xC00`) or a ray from the last to the current position (`0x00907560`): an effect at the point, the hit record (yaw / pitch of the normal), vfunc +0x318, effect 0x65, bullet end |
| `0x00ACD520` | documented | copy a bullet launch record (description, matrices, attack record `0x00ACAE80`) |
| `0x00ACDC90` | documented | create a `BehaviorEmBody` (class `0x01BE9CA0`) for a process: owner handle, room, collision flags `+0x840` / `+0x844` copied (caller `0x00ACF600`) |
| `0x00ACDEA0` | documented | the parent as `BehaviorEmBase` (class `0x01BE9C78`) or 0 (~45 callers) |
| `0x00ACE300` | documented | delete once (`+0x61C`), warning when the process is gone (1 of 4 copies, caller `0x00AD3010`) |
| `0x00ACE350` | documented | delete once (2 of 4) |
| `0x00ACE3A0` | documented | delete once (3 of 4) |
| `0x00ACE3F0` | documented | delete once (4 of 4) |
| `0x00ACE6C0` | documented | `BehaviorEmBase` +0x20 hide: base, vfuncs +0xC8 / +0xD0 off, the body object too |
| `0x00ACE700` | documented | `BehaviorEmBase` +0x1C show: base, vfuncs +0xC8 / +0xD0 on, the body object too |
| `0x00ACE740` | documented | `BehaviorEmBase` +0x1C0 cut piece from a source: process ids, the body object; per class the motion data of the parent (0x20010 / 0x20050 / 0x20140.. → `0x20012` + `0x2014F` / `0x2015F`, 0x20030.. → `0x2003F`, 0x20071 / 0x20081 their parent's); the model work flag; copies from the source enemy (`+0x4E4`, its vfunc +0x1D8 → +0x1D4, flag 31 of `+0xD44` → lock-on, the hit lists, the datsu ids `+0xA30`.., `+0x4A8`, `+0xA58`); vfunc +0x334 |
| `0x00ACEC90` | documented | `BehaviorEmBase` +0x44 cleanup: aim angles, the child process, the buffer `+0x67C`, hit lists, attached objects, proxy, effects, two rays `+0xA5C` / `+0xA60`, `+0xD80`, base cleanup |
| `0x00ACED80` | documented | `BehaviorEmBase` +0x4C update: deleted when its body object is gone; unless paused (`DAT_01BEA070` bit 29): frame time, distance to the target, hit-stop timers, the push velocity `+0x980` added to the position and decayed (`0x00FDC1F0`), vfunc +0x31C (gravity), flag 7 → hit pool, flag 0x27 → HUD |
| `0x00ACEE90` | documented | `BehaviorEmBase` +0x54 late update: flag 0x25 → warp by the root bone's offset `+0x860`; flag 0x24 → move by the root motion (`0x00A8CE90`) through the proxy (`0x00A12310`) unless the player is busy; base late update |
| `0x00ACF0B0` | documented | bit 4 of `+0x4C0` of a process |
| `0x00ACF150` | documented | `BehaviorEmBase` +0x1AC hit effect on the body object or this one (`0x00A96C00`) |
| `0x00ACF190` | documented | `BehaviorEmBase` +0x1A8 hit effect by attribute on the body object or this one (`0x00AA07C0`) |
| `0x00ACF600` | documented | split into a `BehaviorEmBody` when `+0x4C0` bit 1 and no shadow model: create it (`0x00ACDC90`), `+0xA58` = 1, caution work, room, `+0xA50` = 1, owner ids |
| `0x00ACFB40` | documented | `BehaviorBulletBase` / `Pl1500Knife` +0x44 cleanup: the effect controller fades, two rays, the sound work, the buffer, the second effect controller, hit lists, proxy, body, phantom, marker, two phantom lists, effects, the child process, HUD (`0x00CD4630`), base |
| `0x00ACFCB0` | documented | `BehaviorBulletBase` +0x48 update: frame time, base pre-update; alive: vfunc +0x300 (the kind's update) or silence once when stopped; fading (`+0xDA4`): count down `+0xD98`, mesh alpha down by the step, ended → bullet end; the phantom's overlap update |
| `0x00ACFE20` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x314: start the bullet's loop sound (`0x00C771B0`) at its bone or stored point, sound id `+0x90C`, emitter flag 0x40 and position |
| `0x00AD0020` | documented | create a "bullet" object (`0x00A82090`), attach to a bone with an offset, kind 0x3A (~6 callers) |
| `0x00AD09E0` | documented | create a bullet carried by an object (`0x00ACAF30`) at a launch point (`+0x120`) (callers RAY / `Em0200` `0x005515F0`, `0x0054C680`, ..) |
| `0x00AD0A90` | documented | bullet stop: effect controller fade 30, loop sounds stopped (fade 3), fade out over 30 frames (~30 callers) |
| `0x00AD0B70` | documented | bullet kinds 0 / 8 / 0x1D / 0x1E / 0x3E second step (`0x00AE2910`): contact (with an explosion attack for kind 0x1E): the pending hit or a ray from the last position: effect at the point, hit record, vfunc +0x318, effect 0x65, end |
| `0x00AD0F70` | documented | bullet kind 0x33 update (dispatch `0x00AE8970`): target = the target object's bone + offset; steps 0 setup (10 frames, `0x00ACB3A0`), 1 / 2 wait the launch motion then `0x20040`'s motion, 3 fly (speed `+0xB90` decayed + 0.01 × dt, homing below 15 frames left, trail), 4 fly with spin (0.03 × dt, roll 3° a frame, homing after 5 frames), 5 end |
| `0x00AD15E0` | documented | bullet kind 0x1C second step: contact (plain form) |
| `0x00AD1950` | documented | bullet kind 0x37 second step (carried, `0x00ACAF30`): setup once (`0x00ACB780`), then follow the carrier (`0x00ACC6E0`) |
| `0x00AD1AD0` | documented | bullet kind 0xC second step: pending hit → effect at the point, effect 0x65, end, `+0xF10` / `+0x4E4` = 1 |
| `0x00AD1C80` | documented | bullet kind 0x2A second step: vfunc +0x128, end when a hit is pending |
| `0x00AD1CE0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x1A4 hit by: store the hit point / normal (`+0xC10` / `+0xC20`), pending; kind 0x27 stops its effect; with flag 0x2000 (kind ≠ 0x1D): deflected — warp to the point and a full cut request `0x00A8E640`; else vfunc +0x324 |
| `0x00AD1E00` | documented | bullet ray step (~12 callers): from the last to the current position (`0x00907640`); rigid bodies along the way pushed (`0x0092FD20` by distance × `+0xBF8` or `0x00930150` by velocity, `+0xBF4` mode); first contact not flagged 0x100 (or with 0x400000, or while the player is busy): hit point / normal out, the hit record with the target and its bone, vfunc +0x318, explosion attack, radar event 4 |
| `0x00AD22A0` | documented | bullet kind 0x23 second step: alive and the ray step hits (or a pending hit) → fade out over 180 frames, ended, explosion volume (`0x00ACCF70`) on a ray hit |
| `0x00AD2300` | documented | bullet kinds 0x21 / 0x22 second step: as kind 0x23 |
| `0x00AD2360` | documented | bullet kind 0x24 second step: as kind 0x23 without the alive test |
| `0x00AD23B0` | documented | bullet kind 0x3C second step: ray hit (or pending) → action 4 while below 3 |
| `0x00AD23E0` | documented | bullet kind 0x3D update: step 0 setup (`0x00ACD060`); step 1 velocity `+0x920` + gravity `+0xB94` on y, decayed (`0x00FDC1F0`), moved, life `+0xBF0` counted down with a "Bullet" ray (filter 0x15) each frame; life out → step 2: effect controller fade, end |
| `0x00AD2980` | documented | start a launch record's loop sound at its bone or stored point (as `0x00ACFE20` for a launch record) (caller `0x00AE0640`) |
| `0x00AD3A20` | documented | `BehaviorEmBase` +0x358: start an effect (`0x004039A0`) at the room (vfunc +0x360), with a colour, owned by the object id |
| `0x00AD3A80` | documented | `BehaviorEmBase` +0x354: start an effect at a point with a colour, owned by the object id |
| `0x00AD3B00` | documented | `BehaviorEmBase` +0x35C: start an effect at the room with a colour, no owner (`0x00A8C930`) |
| `0x00AD3C90` | documented | rifle round setup (kinds 0 / 8 / 0x3E, caller `0x00AD3E80`): random `+0xA34`; capsule kind 0xB (or 2 for kind 8, 0xC with flag 0x200000), radius 0.1 (0.75 for sound 0x73) of the model scale; kind 0x1E / id 0x30321 start effect 0; with a model, an effect-attr volume (1.1, 0.5) and the marker 400 |
| `0x00AD4130` | documented | homing bullet setup (kinds 0x1D / 0x1E): capsule 0.1 of the scale; kind 0x1E / id 0x30321: effect 0, attack power 10 / 0.5 / 0.1 with scales 0.1 / 0.2; effect-attr volume and marker |
| `0x00AD4300` | documented | bullet kinds 0x1D / 0x1E update: speed × 0.3 while the player is busy (× 0.1 more in `0x00B7E570`); target = the target's bone + offset; step 0 setup (homing angle `+0x1100` 30); step 1 fly along +Z at `+0xB90`; kind 0x1D steers by a lead point (`0x00A8CF30`) up to 0.1°·frame × angle (capped 30) until within 1.0, else turns toward the target 1.2°·frame while an "Em0080 Main" ray is clear and farther than 5; life out → step 2 end; a "Bullet" ray (filter 0x15) each frame |
| `0x00AD4930` | documented | missile setup (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): capsule 2.0 / 0.3, effect-attr volume (4.0, 0.8); kinds 0xD / 0x25 / 0x26 start effect 0 with the colour `+0xDB0`; kind 0x26 the marker 400 |
| `0x00AD4AD0` | documented | missile update (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): ended by vfunc +0x308; target = the target's bone + offset; kind 0xD × 0.3 / × 0.1 while the player is busy; kind 0x26 under flag `DAT_01BEA090` bit 25 drops `+0x6EC`; step 0 setup (10 frames) → step 1 launch: speed `+0xB90` decayed + 0.01·dt, homing below 15 frames (0.01·(15−t), 10°·dt) except kinds 0x1A / 0x26 (kind 0x26 sinks 0.025·dt); step 2 cruise: speed decayed + 0.03·dt (kind 0x26 max 0.5), roll 3°·dt, homing after 5 frames (kind 0x1A 1°, kind 0x26 after 25 frames and beyond 6.5 m at 2.25°, else the stored angle), trail (`0x00ACB320`), at life out a 2 m spot effect (`0x00C630C0`, 0.6, 3.0) → step 3 end |
| `0x00AD5210` | documented | missile second step (kinds 1 / 0xD / 0x25 / 0x26 / 0x28): ray hit or pending → fade out 180, ended |
| `0x00AD5260` | documented | bullet kind 0x33 second step: vfunc +0x64, pose, end on a ray hit |
| `0x00AD5290` | documented | bomb setup (kinds 0x34..0x36): id 0x20046 → sphere hit, a 0.2 effect-attr volume and effect 2 with the colour; else capsule 0.8 / 0.3 0.6 m forward and a matching effect-attr volume; marker 400 |
| `0x00AD5570` | documented | bomb update (kinds 0x34 / 0x35): step 0 setup (10 frames); step 1 fly forward at `+0xB90` decayed, at 0 → the attack's radius 0.2 and hit flag 0x100, trail; step 2 fall: forward + 0.005·dt down-pull, life out → step 3 hit record at the position, step 4 fade out |
| `0x00AD5A30` | documented | bomb second step (kinds 0x34 / 0x35): ray hit or pending → action 4 while below 3 |
| `0x00AD5A60` | documented | bouncing bomb update (kind 0x36, "kogecko_pinball" rays): step 1 fly 10 frames; step 2 fall: on ground (normal y ≈ 1) → bounce: 0.2 up, life 300, speed × 0.7, yaw from the velocity, effect 3; other contact → step 99; steps 3 / 4 roll: on a wall (normal y ≈ 0) after 15 frames reflect the yaw; life out → 99 hit record, 100 fade out |
| `0x00AD61E0` | documented | start effect 0 with the colour `+0xDB0` on the bullet (kind 0x1B) |
| `0x00AD6230` | documented | bullet kind 0x1B update: target = the target's bone + offset; step 0 setup (effect, 10 frames); step 1 fly with homing 0.05 at 60°·dt (kind 0x26 sinks); step 2 cruise + 0.03·dt, roll 3°·dt, homing 0.3 at 30°·dt, trail; life out → step 3 end |
| `0x00AD6730` | documented | bullet kind 0x1B second step: end on a ray hit |
| `0x00AD67A0` | documented | bullet kind 0x1C update: ballistic (velocity `+0x920` + gravity `+0xB94`, decayed), life `+0xBF0` with a "Bullet" ray (filter 5) each frame, then the effect controller fade and end; kind 0x1E starts effect 0 at setup |
| `0x00AD6A90` | documented | missile setup (kind 0x1A): capsule 2.0 / 0.3, effect-attr volume (2.0, 0.5), effect 0 |
| `0x00AD6BE0` | documented | bullet kind 0x1A update: target = the target's bone + offset; step 1 launch 60 frames (speed decayed + 0.01·dt, homing below 10 frames left at 10°·dt); step 2 cruise + 0.03·dt, roll 3°·dt, homing 0.1 beyond 5; trail; life out → end |
| `0x00AD70E0` | documented | bullet kind 0x1A second step: end on a ray hit |
| `0x00AD76D0` | documented | bullet kinds 0xE / 0xF second step: ray hit or pending → action 3 |
| `0x00AD7700` | documented | bullet kinds 0x11 / 0x29 setup (caller `0x00AE4E70`): `_col.hkx` proxy (filter bits 0x100 / 0x80), effect 0 with the colour; kind 0x11: attack power 8 / 1 (sound 0x51, flags 0x20000 / 0x10000000 / 0x800) or 4 / 0.5; kind 0x29: attack 0x188, power 4.5, 1/12 scale; a 0.7 m phantom (layer 6) at the position |
| `0x00AD79E0` | documented | bullet kind 0x10 setup (caller `0x00AD7B40`): `_col.hkx` proxy, effect 0, `hologram_` meshes shown |
| `0x00AD80D0` | documented | bullet kinds 0x12 / 0x13 setup: effect 0, attack 0x96 power 5 / 2 |
| `0x00AD9760` | documented | bullet kinds 2..5 / 0xA / 0xB / 0x27 second step: kind 0x27 in actions 4 / 5 with a live hit volume only refreshes it; else a ray hit → fade out 180, ended |
| `0x00ADB1F0` | documented | bullet kind 0x1F setup: capsule 0.1 / 0.03, effect-attr volume (0.2, 0.08), effect 0, marker 400 |
| `0x00ADB360` | documented | bullet kind 0x1F update: × 0.5 / × 0.1 while the player is busy; step 1 10 frames straight (+0.01·dt); step 2 random drift ±0.0375 a frame on x / y (decayed), speed + 0.026·dt, roll 3°·dt, homing 3.2°·dt beyond 1, trail; life out → end |
| `0x00ADB940` | documented | bullet kind 0x1F second step: end on a ray hit / pending hit or vfunc +0x308 |
| `0x00ADB990` | documented | bullet kind 0x20 setup: capsule 0.5 / 0.2, effect-attr volume kind 0 (0.5, 0.2, 0.25 forward), effect 1, marker 400 |
| `0x00ADBB10` | documented | bullet kind 0x20 second step: fade out 180 on a hit or vfunc +0x308 |
| `0x00ADBB90` | documented | bullet kind 0x2A setup: effect-attr capsule 3.8 (phase `DAT_018B9174` 0x610: 1.6 forward, 0.6; else 0.4 rotated −90° about z, at (−2, 0, −0.5)); with a carrier: effect 5 (0x14 in 0x610) on it, its yaw (+90° in 0x610), the default motion |
| `0x00ADBDC0` | documented | bullet kind 0x2A update: ended → the carrier's effect 5 stopped; follow the carrier; step 0 setup (speed 0.2 in 0x610 else 1); step 1 move with a "Bullet" ray; at life out step 2 trail-only move; step 3 end |
| `0x00ADC230` | documented | bullet kind 0x2C setup: capsule 2.0 / 0.3, effect 0, attack 100 power 0.4 / 0.05 |
| `0x00ADC300` | documented | bullet kind 0x2C update: as the missile `0x00AD4AD0` with 5 launch frames and homing 0.01 after 5, spot effect at life out |
| `0x00ADC900` | documented | bullet kind 0x2C second step: hit → effect controller off, fade out 180 |
| `0x00ADC970` | documented | bullet setup (kind dispatch `0x00AE8970`): effect-attr capsule 0.3 / 0.6, a volume (1.0, 0.5), effect 0, marker 400, phantoms 2.3 m (layer 0x1D) and 1.0 m (layer 0xE), one mesh set shown |
| `0x00ADCC30` | documented | bullet kind 0x3B setup: sphere hit 2.5, effect 0, the effect controller's light `+0xE60` at `+0xB50`, attack power 4 / 0.05 |
| `0x00ADCD60` | documented | bullet kind 0x3B update (falling): speed + 0.0000163·dt (max 0.45) straight down until its life ends or it reaches the target's height `+0xB54`; trail and a 1.5 m spot effect; → hit record, both effect controllers off, fade out 120 |
| `0x00ADD050` | documented | bullet kind 0x3B second step: within 5 m of the target height and a ray hit (or pending) → action 3 |
| `0x00ADD0A0` | documented | bullet kind 0x40 setup (caller `0x00ADD200`): capsule kind 5 2.5 / 0.3, effect 0, effect-attr volume (10, 0.4, 9 forward) |
| `0x00ADD200` | documented | bullet kind 0x40 update: step 1 launch 10 frames (+0.01·dt, homing below 15 frames, kind 0x26 sinks); step 2 cruise +0.03·dt with homing 0.1 at 3°·dt until within 5 m horizontally, then aim 1000 m up and turn 0.5 at 15°·dt (climb away); trail; life out → end |
| `0x00ADD6D0` | documented | `Wpc001` / `Wpb004` / `Wpb005` / `BehaviorBalkan` +0x308 touched by an attack: collect the attacks (`0x00AC2080`); unless the player is busy, the first attack not of ids 0 / 1 / 2 / 0x1B0 / 0x147 (with the second argument: not flag 0x40000000 and no `+0x94`) → warp to its point, vfunc +0x198 (hit by), a hit record, vfunc +0x318; returns its id |
| `0x00ADD8D0` | documented | `Wpc001` .. +0x30C: touched by such an attack (optionally warping to it) |
| `0x00ADD9D0` | documented | bullet path from a point list (`NEWTOWER` paths, callers `Em020a` `0x00551D10` / `0x00552BE0`): a cubic Bézier per segment with control points along each end's tangent × the given length, into the curve at `+0x8D8` (`0x00A5E090`) |
| `0x00ADDD40` | documented | arc path between two points (caller `0x00AE2C30`): a two-segment Bézier through a peak above the midpoint (height = ⅓ of the distance clamped to [min, max]; half when the target is more than 5 m below), tangents a sixth of the span |
| `0x00ADE250` | documented | `Wpc001` .. +0x1D0 cut: copy the cut plane into the model work; id 0x31013 → effect 1, action 3, fade out 300, HUD off; else the cut request (0.5) on itself; id 0x30314 → Raiden's effect 0xC5 at the cut point with its plane angles |
| `0x00ADE4B0` | documented | `Wpc001` .. +0x128 kind 0x2A attack volumes: the motion's attack records (`0x00A96130`, mirrored by the seq flag), each on its bone (or mirrored bone) with offset / rotation Z·Y·X, a hit volume per record (vfunc +0x130) with its kind / group, yaw; records of type 3 pass the collisions' owners (the player or this object) and a 5 m / 30° cone with 3 / 1 to them |
| `0x00ADED90` | documented | bullet kind 0x23 setup: capsule 0.8 / 0.3; for a carrier of class 0x20120 an effect-attr volume (0.5, 0.2, 0.25 forward); effect 0; flags `+0x1110`: 0x20 → random offset `+0xBC0` in a range, 0x80 → random ring offset 5 + [0, `+0xBB0`] at a random angle, else none |
| `0x00ADF0A0` | documented | bullet kinds 0x21 / 0x22 setup: capsule 0.8 / 0.3, effect 0, marker 400 |
| `0x00ADF160` | documented | bullet kinds 0x21 / 0x22 update: deleted under `DAT_01BEA060` bit 16; target = the target's bone + offset (+ random offsets by `+0x1110` 0x40 / 0x20 / 0x80, fixed after launch with 0x10); × 0.5 while the player is busy, × 0.1 in `0x00B7E570`; step 1 accelerate 0.02·dt (max 0.3, × 1.5 off-screen), roll 8°·dt for 7 frames; step 2 speed + 0.04·dt decayed, roll, optional scale with distance (`+0x1114`: (d + 1)/7 in [0.2, 2]), homing 1.6°·dt beyond 2 m; trail (or the off-screen ray); in mode 0xE within 0.5 m or below the target → fade out 180, hit record, explosion volume, end |
| `0x00ADFB70` | documented | bullet kind 0x24 setup: capsule 0.8 / 0.3, effect 0, speed `+0xB90` × 1.3 |
| `0x00ADFC30` | documented | bullet kind 0x24 update: × 0.5 / × 0.1 while the player is busy; step 1 speed + 0.015·dt (max 0.4), roll 8°·dt, "Bullet" ray (radius 0.15); step 3 end |
| `0x00ADFEE0` | documented | bullet kind 0x3C setup: capsule 0.8 / 0.3 and an effect-attr volume, effect 0, marker 400, model scale 1.5 turned 90° about z (the world scale kept in `+0x70..+0x78`, `+0x78` inverted) |
| `0x00AE0150` | documented | bullet kind 0x3C update: step 1 fly 10 frames scaled by `+0x78`, speed decayed, roll 30°·dt, at the end the attack radius 0.2; step 2 fly on until its life ends, trail, spot effect 2 m (0.6, 3.0); step 3 hit record; step 4 fade out |
| `0x00AE4860` | replaced | build a jointed body chain for the bone list n (Havok constraint chain into `+0xA0C` slot, bodies per bone with parent links, layer 0xB, filter 0x80) (caller `0x00B00540`) |
| `0x00AE4B80` | documented | bullet kinds 0x2F / 0x30 setup (caller `0x00AE78B0`): effect-attr volume (1.1, 0.5), effects 4 and 6, marker 400, phantoms 1.0 m (layer 0xE) and 1.5 m (layer 0x1D), a keyframed body from the model, one mesh set shown |

### Behaviour utilities (`BehaviorUtility`, signals, slots)

| Address | Status | What it does |
|---|---|---|
| `0x00A82610` | documented | link holder: handle of an object + two words |
| `0x00A82640` | documented | resolve a held object and clear its bone `+0xA4` (~15 callers) |
| `0x00A826C0` | documented | forward to `0x009FE6B0` |
| `0x00A826E0` | documented | look-at controller defaults (~40 callers): yaw / pitch limits ±π/2, rates 0.1, dead zone 30°, epsilon 0.1°, identity matrices |
| `0x00A82790` | documented | bone controller bind: object, bone ids, reset (~50 callers) |
| `0x00A82840` | documented | bone controller: enable flag 4 with five words `+0x10`..`+0x30` (~50 callers) |
| `0x00A82870` | documented | bone controller: enable flag 8 with five words `+0x14`..`+0x34` (~60 callers) |
| `0x00A828A0` | documented | store three words at `+0x20` / `+0x28` / `+0x30` |
| `0x00A828E0` | documented | angle step: when within the limit of the current angle return 1, else step toward the target (`0x00DDE210`) clamped to ±limit |
| `0x00A829B0` | documented | bone controller reset |
| `0x00A82A50` | documented | free a small array |
| `0x00A82AC0` | documented | enemy set-info binding (~18 callers): flags `+0x134` (0x1000000, 0x100000 with a set index `+0x44`, 0x80000000; bit 31 cleared under `0x00D466F0`), the object handle, kind `+0x3C`, `0x00C54F40` |
| `0x00A82D10` | documented | release: `+0x10` object, `0x00905E50(+0x48)`, `0x00C49590` |
| `0x00A82D50` | documented | getter `+0x3C` (~190 callers) |
| `0x00A82DD0` | documented | flag `+0x134` bit 28 on / off |
| `0x00A82E00` | documented | flag `+0x134` bit 29 on / off |
| `0x00A82E30` | documented | flag `+0x134` bit 27 on / off |
| `0x00A82E70` | documented | `+0x3C` == 2 |
| `0x00A831E0` | documented | aim controller defaults: limits ±π/2, rate 0.1, 30° |
| `0x00A83270` | documented | aim controller target: point, current angles 0, yaw / pitch limits ±a / ±b |
| `0x00A832D0` | documented | aim controller target with four explicit limits (callers incl. Zangeki enter `0x00BF1210`) |
| `0x00A83330` | documented | aim controller update (~18 callers): the bone and its parent, base rotation from `+0x20..+0x28` and the bone's rest (`+0x90..+0x98`), the target in the parent frame → pitch (−atan2(y, horizontal)) and yaw (atan2(x, z)) clamped to the limits, each eased toward the target at rate `+0xD0` × the time step (`0x00DDE210`, the object's rate `+0xD4`); half the angles on the child bone when chained; the result matrix `+0x80` → the bone's extra matrix `+0xA4` (`0x00DE2BC0`) |
| `0x00A83990` | documented | aim controller release: angles 0, the bone's extra matrix cleared (~12 callers incl. Blade Mode states) |
| `0x00A83FD0` | documented | store a body's filter (`0x00917CD0`) into `+0x30` and reset it |
| `0x00A84000` | documented | is the bone in front of the camera and inside the centre half of the screen (`0x00D9FA80`, screen size `0x00F98A90` / `0x00F98AA0`) |
| `0x00A84140` | documented | debug draw of a capsule / segment with its end positions (`%s %7.2f %7.2f %7.2f`) |
| `0x00A84420` | documented | debug draw of a ray probe and its hits (distance and height) |
| `0x00A84720` | documented | bone controller release: bone flag 0x40 on (off when the controller has flag 0x40), extra matrix cleared (~60 callers) |
| `0x00A84780` | documented | bone controller update (~60 callers): target angles from the bone (`0x00A96670` / `0x00A96830` / `0x00A96A40` by flags 0x20 / 2), pitch (flag 4) and yaw (flag 8) stepped with `0x00A828E0` at rate × the scale (`+0x28` / `+0x30`, `+0x2C` / `+0x34`), clamped to `+0x10`..`+0x1C` (±π for yaw), deltas `+0x50..+0x5C`, the rotation matrix `+0x60` (Z·Y·X, or about the axis `+0xC0` with flag 0x10) set as the bone's extra matrix; `+0xA0` / `+0xA4` report "reached" |
| `0x00A84D60` | documented | bone chain: collect a bone and its parents up to the root (array of bone pointers), `+8` the model's bone block (caller `0x00C02660`) |
| `0x00A8A710` | documented | ray probe result word (`0x00A8A0A0`) (callers in the camera code `0x00D85250`..) |
| `0x00A8CF30` | documented | lead aim: intercept time of a projectile of speed s toward a target moving with velocity v (quadratic, positive root, max 9000), returns the predicted point × the factor |
| `0x00A8DB10` | documented | angle step (same as `0x00A828E0`) |
| `0x00A980D0` | documented | horizontal step toward a point: arrive within a radius, else move by speed × dir, clamped to a max step and at least the radius |
| `0x00AC7060` | documented | store a point |
| `0x00AC70A0` | documented | stored point |
| `0x00AC70B0` | documented | store a point (second form) |
| `0x00AC7100` | documented | vsprintf into a 0x30-byte buffer |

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
| `0x0092F1C0` | documented | contact callback (caller `0x00919470`): unless either body is flagged 0x100 / 0x10 or the contact is a TOI: the two owning objects (`0x008F7780`, skipped when the same id) and their materials go to the collision sound / effect table (`0x009CC2E0`); when the owner hits a static body and `0x00416910(0x19)` is clear, a once-per-body (`+0x88`) material effect (`0x008FE990` lookup by the owner's id) is played at the contact point (`0x00E01020`) |
| `0x0092F750` | replaced | Havok world lock (vfunc +4 of `0x008FD620`) |
| `0x0092F760` | replaced | Havok world unlock and clear the handle |
| `0x0092F970` | documented | look up a key in a 16-byte-entry table (`+8` count, `+0xC` data), output the second word |
| `0x0092FC40` | replaced | Havok class registration (`0x0100F210`) |
| `0x0092FC90` | replaced | reset every entity's collision filter info in the loaded data (Havok `0x0118FE70`) |
| `0x0092FD20` | documented | radial impulse (caller `0x00AD1E00`, a bullet / blast): for every dynamic body (world lists `+0x28` / `+0x34`) within the radius of the point: impulse of the given strength along the point → body direction (normalised; (0,1,0) fallback) at the point (`0x009190D0`) |
| `0x00930150` | documented | same loop as `0x0092FD20` with one given impulse for every body within the radius |
| `0x00930340` | replaced | `cHavok::startupBaseSystem`: memory (2 MiB solver), class registration, the remove / data managers, world (`0x008FE850`, `0x00905D10`, `0x008FD480`) |
| `0x009303D0` | replaced | Havok shutdown |
| `0x00930610` | documented | rigid attribute lookup: for key k copies a 0x30-byte record into the body cinfo (`+0x90` = value × scale, `+0x9C` = 1, `+0xA0`, `+0xA8`, `+0x94`, `+0x98`, `+0xAC`, `+0xB0`) (caller `0x009FDB60`) |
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
| `0x00973570` | documented | world OBB of a mesh box: centre / axes through the bone matrix, axis lengths × the box's half extents (`+0x30..+0x38`), axes normalised ((0,1,0) fallback) |
| `0x00973720` | documented | closest point on a box face (corner + two edges, clamped to the edge lengths) to a point; 0 for a degenerate face |
| `0x00973A70` | documented | cutter reach on a box: the 8 corners (`0x00971CB0`), then for each of the 6 faces (index table `DAT_01887C14`) the face point nearest the cutter's centre (`+0x80`), taken into the cutter's frame (`+0x40`) — inside when within the radius `+0xD0` |
| `0x00973B50` | documented | box vs cutter: the box's OBB against the cut plane (`0x00D91DC0`, `+0xB0`) and the cutter's sphere (centre `+0x80`, radius `+0xD0`, `0x00D91D90`), then the face test `0x00973A70` → 2 (cut), 1 (the plane crosses it but the cutter misses), 0 |
| `0x00973C00` | documented | same tests as `0x00973B50`, returns 1 when cut |
| `0x00973FF0` | documented | free a cut mesh part (vertex / flag / index buffers, bone record, sub-meshes) |
| `0x009740F0` | documented | bind a WMB batch to a cut part: vertex group `+0x20`, vertices from `+0x28`, indices from `+0x30`, counts `+0x2C` / `+0x34`; checks every index is within the batch ("index out of range" `DAT_01651BEC`); skinned → buffers (`0x009712C0`) |
| `0x009745B0` | documented | free a cut result (vertex / index buffers, the two pieces' work) |
| `0x00974720` | documented | cut box record clear (bone 0xFFF, id −1) |
| `0x009748A0` | documented | box test (`0x00973C00`) against the box's bone (`+0x38`, −1 = the model) |
| `0x00974900` | documented | box cut state (caller `0x00A1C430`): no cutter → state 3; else `0x00973B50` into `+0x20` / `+0x24` with the box's bone; true when state 2 |
| `0x009749C0` | documented | box test when the cutter is set (caller `0x00A1A480`) |
| `0x009749E0` | documented | free a box record's work |
| `0x00974A40` | documented | reset a cut box (record freed) |
| `0x00974AA0` | documented | init a cut box from the `CutInfo` box (index, vertex / index ranges by `+0x3C`, bone) |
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
| `0x00A1A1F0` | documented | `ModelCutCtrl` boxes: one cut box per `CutInfo` cluster member (`0x00974AA0`: 0x60-byte boxes, the cluster's bone) |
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
| `0x00A1C2F0` | documented | prepare the cut: skeleton (`0x00A1C110`), bind each box's part (`0x00971ED0`), the batch parts (0x80 each, `0x009740F0`) ("prepare failed" warnings) |
| `0x00A1C430` | documented | `ModelCutCtrl` cut request (caller `0x00D8C550`): unless already cutting, the plane / cutter test on the model (`0x00A1B020`); groups → state 3; each box's cut state (`0x00974900`); any box cut → queue the cut job (`0x00D8CBF0`) and prepare it, signal 0x12; else clear, and for an enemy (class 0x2xxxx except 0x20180) with the "count" flag a miss is reported (`0x00C1B9A0` vfunc +0x34), owner vfunc +0x1C8 |
| `0x00A1C5B0` | documented | `ModelCutCtrl_callCutFaceEffect`: for each cut face of a piece (`+0xC0`, 0x70-byte faces): its bone (−1 → the cut root) and bone id, the face point and normal (face `+0` / `+0x10`), two words from face `+0x60` / `+0x64`, flag 0x100 → the effect call `0x009F26B0` ("normal vec is zero" warning) |
| `0x00A1C790` | documented | after a cut: per piece pair: the new piece's model matched to its source (`0x009F8A10`), cut-face effects (`0x00A1C5B0`), then the pieces' vfunc +0x1BC (one) or +0x1C0 (two, with the other) |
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
| `0x0093E4F0` | documented | slot setup for an owner id: language variants of the id's last digit; Gekko 0x20080 / 0x20081 → 0x20030 under `0x00D466F0`; 0x30370..2 → 0x20220; 0xD6036 → 0xD0226 under `0x00D467A0`; then that id's `DebrisExplodeParameter` (`DAT_01B36A50`): `+0x24` waitFrame, `+0x28` addFrame, `+0x2C` / `+0x30` slowZangeki / waitZangeki, `+0x60` searchRange, `+0x34` selfExplode, `+0x38` weightThreshold, `+0x3C` / `+0x40` selfExplodeInterval / AddInterval |
| `0x0093E740` | documented | slot flush: each handle not yet done: non cut-model → mark `+0x1C`; cut models → deleted when not debris (`0x01B35300`) or `+0x928`, else deleted now (`+0x78` = 0) or given a 5 s life |
| `0x0093F1B0` | documented | every cut-model debris of the slot gets the life (`0x005D84F0`, or `0x005D8530` when the flag is set) |
| `0x0093F7A0` | documented | every debris of the slot: set transform (`0x005D85C0`) |
| `0x009403A0` | documented | all 12 slots: delete debris whose model flag `+0x470` is set (callers `0x0089B510`, `0x008CD170`, Zangeki enter `0x00BF1210`) |
| `0x00940450` | documented | flush the owner's slot (`+0xA4` = 1, `0x0093E740`); ~70 callers (every class's death / cut) |
| `0x00940590` | documented | all slots: cut-model debris get the life (`0x005D84F0` / `0x005D8530`) (callers: Zangeki execute `0x00BD2570`, `0x004858F0`) |
| `0x009406A0` | documented | all slots: cut-model debris vfunc +0xC8(arg) (activate) (caller `0x00BD2570`) |
| `0x009408B0` | documented | Blade Mode end (caller `0x00BD2570`): every debris of every slot: without `selfExplode` or the Zangeki flag → explode now; else by mass: ≤ `weightThreshold` → life 5 s and queued (`+0x14`), heavier → queued to explode (`+0x18`); each gets an order number and a delay rand × `selfExplodeAddInterval` + `selfExplodeInterval` |
| `0x00940A60` | documented | all slots: `+0xA0` and each debris `+0x928` = arg |
| `0x00940B10` | documented | all slots: explode every debris (`0x005D9490`) of slots not held (`+0x24` held → clear the handle's done flag) (callers: Zangeki execute `0x00BD2570`, `0x00535800`, ..) |
| `0x00940C10` | documented | Blade Mode exit: every slot: debris transforms from the player's `+0x20` frame (`0x0093F7A0`) and a 2 s life (`0x0093F1B0`) |
| `0x00941450` | documented | the owner's slot: set every debris's transform (`0x005D85C0`) (callers in `0x00870F80`..) |
| `0x00941570` | documented | the owner's slot: each object of class `0x01BE9C78` gets `+0xBFC` = arg (callers: the gut `0x00C5F540`, `0x00AE11F0`) |
| `0x00941600` | documented | the owner's slot: each object of class `0x01BE9C78` gets `+0xC00` = arg (caller `0x00C5ABE0`) |
| `0x00941A90` | documented | `DebrisHandleList::addHandle`: the first handle sets the slot up from the object (`+0x83C` owner id, class `+0x4BC`, `0x0093E4F0` parameters, timers, the room, the centre (`0x005D9B40` for debris, else `+0x40`)); later ones add `addFrame` to the wait up to `waitFrame`, and a new class resets it; the handle (with its room and the cut-request flag) is appended (vfunc +8, "no blank, failure" when full); then `+0x80` = 30 frames and every debris's age `+0x884` reset unless faded / overridden; `+8` = 300 under `0x00D466F0` |
| `0x00942E00` | documented | add a debris handle to the manager (~14 callers, the cut code `0x00ACEB90`, `0x00A964F0`, ..): its owner id `+0x83C` picks the slot with that id not closed (`+0xA4`), else the first empty slot; marks the slot's id in the 12-entry list |
| `0x009432A0` | documented | collect the handles of the owner's slot into an array (caller `0x00AE11F0`) |
| `0x00ACEB90` | documented | `BehaviorEmBase` +0x334: room, the owner id `+0x51C` → `+0x83C`, the debris handle registered (`0x00942E00`), the parent enemy's `+0xBFC` / `+0xC00` / `+0xC04` (debris kinds); `+0xC04` → `0x0093E3F0` |

### DRInfo damage levels (`DamageRigidList`: `Lv0`..`Lv4`, `ColList`, `MeshList`, `Command`)

| Address | Status | What it does |
|---|---|---|
| `0x009287C0` | documented | DRInfo level hit points: default 500, then `Lv<n>` / `DAT_0164D470` (the hp node) read as a float into the entry `+0` |
| `0x00928830` | documented | DRInfo `Lv<n>` / `EffKt`: the level's effect value (float, 0 when absent) |
| `0x009288B0` | documented | DRInfo `Lv<n>` / `Command` string into a buffer; 1 when found |
| `0x00928930` | documented | upper-case a string in place |
| `0x00928A20` | documented | allocate the level entries: count × 0xA0 bytes, 32-aligned (warns when out of memory); `+8` capacity, `+0x10` = 1 |
| `0x00928DE0` | documented | sum of the entries' hit points (`+0`, stride 0xA0) over `+0x20` entries |
| `0x00928FF0` | documented | switch an entry to level n (< 5): every level's collisions removed (`0x00912DD0`) and meshes hidden (flag bit 0 off); level n's collisions added (`0x009182D0`) and meshes shown |
| `0x00929100` | documented | all levels' collisions removed and meshes hidden |
| `0x009291C0` | documented | DRInfo `Lv<n>` / `DAT_0164D4A4` (the sound node): plays the named SE at the object when non-empty |
| `0x00929290` | documented | DRInfo command word (upper-cased): `DAT_0164D4C8` + 2 hex digits → fade rate 1 / n with the level byte; `RECONST` → collisions rebuilt (`0x008F2630`) when the owner has the world flag `+0x48`; `HITDYNA` → each body dynamic (motion 1 / 2, quality 0xB), velocity kept, shadow flag bit 1 off; `DAT_0164D4B0` → as HITDYNA with the object's layer in the high word; `DAT_0164D4AC` + 2 hex digits → each body's `+0x1FE` short = n × 0.5 (as a float's high half) |
| `0x009295C0` | documented | fade step: every current-level mesh's alpha `+0x2C` decreases by the rate `+0x18`; 1 when one reached 0 |
| `0x00929840` | documented | entry init: level −1, all lists empty, the BXM node `+0x1C`, its index byte `+6`, reads `DAT_0164A424` (a u16) into `+4` |
| `0x009298F0` | documented | copy the transforms of level n's new bodies from the old bodies with the same layer (Havok `0x011A0140`, set linear / angular velocity), under the world lock |
| `0x00929A50` | documented | clear `+0xC` bit 27; level n's `Command` split on spaces and upper-cased (parsing only) |
| `0x00929D00` | documented | for `Lv0`..`Lv4`: each `ColList` entry's name (`DAT_0164D4CC`) looked up in the collision set (vfunc +0x2C) and appended to the level's body list |
| `0x00929E60` | documented | for `Lv0`..`Lv4`: each `MeshList` name matched against the model's mesh names and appended to the level's mesh list |
| `0x0092A0A0` | documented | level effect: `Lv<n>` effect string (`DAT_016416FA` = none): with `DAT_0164D4E8` in it, the number after it is an EST played on the object attached to its effect controller at the hit point with flag 4; else its first 3 digits are an EST played at the object, then moved to the point |
| `0x0092A530` | documented | entry clear (all lists empty, level −1, `+7` = 0xFF) |
| `0x0092A5D0` | documented | entry free: the five levels' body / mesh lists and the two command lists freed |
| `0x0092A6D0` | documented | level effect with the direction from the object (`+0x40`) to the hit point (normalised; (0,1,0) fallback), then `0x0092A0A0` |
| `0x0092A7D0` | documented | `CommandList`: for the entry whose index byte (`DAT_0164A424`) matches: `ColList` bodies rebuilt (`0x008F2630` when `+0x48`), `MeshList` meshes collected, `Command` words run through `0x00929290` |
| `0x0092AC10` | documented | `CommandList` fade: meshes of the matching entry lose alpha by the rate `+0x18` (min 0) |
| `0x0092AE50` | documented | free every entry (`0x0092A5D0`), count 0 |
| `0x0092AEB0` | documented | DRInfo command word for the whole object: `RECONST` (rebuild the level's bodies), `DAT_0164D564` (4 chars → all levels off; 6 → hex seconds × 60 into `+0x10`, flag bit 30), `DELAL` + hex seconds → fade over that time (rate 1 / frames, flag bit 30, shadows off), `DAT_0164D530` + 2 hex → `+4` frames, all bodies motion 4, bit 31; `DAT_0164D52C` + n → `CommandList` n; `RTIME` + hex → `+0x14` = rand(0, n), bit 28; `DAT_0164D51C` + hex → `+0x14` = n × 60, bit 28; `CUTOFF` → the owner's shadow off; `BULLET` → bit 25; `DAT_0164D508` → bit 23; `DAT_0164D504` → bit 24 |
| `0x0092B2C0` | documented | resize the entry array (init new 0xA0 entries, free removed ones; warns past the capacity) |
| `0x0092B350` | documented | run level n's `Command` words (`0x0092AEB0`) when the owner has the world flag `+0x48` |
| `0x0092B420` | documented | DRInfo work constructor (BXM reader `+0x24`, handle, counters) |
| `0x0092B460` | documented | DRInfo work destructor (entries freed, the `cXmlBinary` reader released) |
| `0x0092B4E0` | documented | DRInfo load (callers `0x00AA94C0`, `0x0040F570`, `0x00412AE0`): reads `DamageRigidList` (at most 0x1400 / 0xA0 = 32 entries, "ScrDamageList ListNumOver!!"), per entry its index, hit points, `ColList`, `MeshList`, level 0's commands; every entry starts at level 0; `+0x4C` = 1 when any |
| `0x0092B680` | documented | DRInfo damage (callers `0x00AA14B0`, `0x00412320`, `0x0040EBA0`): for each live entry not locked (`+0xC` bits 31 / 28, the object's bit 30): reads each current-level body's hit (`0x00915860`: attack id, flags, damage); a hit opens a 20-frame lock (bit 29, counts down by the world rate); damage 99999 when the entry has flag 8 and the hit flag 0x400000, or flag 2; id 0x146 without those does nothing; flag 1 ignores all but ids 0x56 / 0x57; flag 4 only id 0x18E; damage carries over levels: each level's hit points absorb it, at 0 the owner's vfunc +0x2F4(level), the level effect / sound, `EffKt` max into `+8`, the next level's commands and body transforms, then the next level (if it has bodies or meshes) or the entry ends (level 0xFF); returns 1 when hit |
| `0x0092BCD0` | documented | DRInfo update (callers `0x00AA14B0`, `0x0040EBA0`, `0x00412320`): effect timer `+8` counts down by the world rate; with bit 31 the `+4` timer hides the object at 0 and deletes it once both ran out; per entry: bit 30 timer `+0x10` → all levels off; bit 28 timer `+0x14` → the next level as a hit would (effect, sound, commands, bodies, level or end); object bit 30 → the `+0x10` fade (`0x009295C0`) then delete; `CommandList` fades (`0x0092AC10`) until done |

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
| `0x00AC6A70` | documented | gut glow colours by kind: `blue_dai` / `blue_tyu` / `light_mesh` meshes, a 30-frame rainbow cycle (caller `0x00AE8B50`) |
| `0x00ACDF10` | documented | `BehaviorDatsu` +0x40 gut init: base init, constraint list, timers (30, −1), effect works, kind `+0x870` by id (0x40520 → 1 / 3, 0x40521 → 2), a random variant 0..5, life 120, random tilt 0..30° on x / y, three 100 values, 20 / 20, ids −1 |
| `0x00ACE260` | documented | `BehaviorDatsu` +0x44 cleanup: its phantom, effects by kind (`0x00AC6FC0`), attached objects, base cleanup |
| `0x00ACE2A0` | documented | gut rise sequence by kind `+0x870` (`0x00AC66E0` .. `0x00AC6980`) |
| `0x00ACE440` | documented | gut lifetime: count frames `+0x904`, deleted after 5940 (99 s) when `+0x910` |
| `0x00ACE4A0` | documented | release the held gut (`+0x988`): detach from Raiden, his hand motion slot cleared, hide, end effect 2 on him and his weapon, HUD vfuncs +0x3C (100) / +0x48, stop its effects (~15 callers incl. the player `0x00B8C2B0`) |
| `0x00AD2EA0` | documented | gut of a destroyed machine: once create a "mechanicalDatsu" (0x40520) at the object with its ids / colour words (`+0x96C`..`+0x978`, `+0x8F0`), hide, play the default motion; when `+0x874` reaches 3 delete itself (caller `0x00AE4E30`) |
| `0x00AD3010` | documented | `BehaviorDatsu` delete by kind `+0x870` (`0x00ACE300`..`0x00ACE3F0`), else delete once |
| `0x00AE4000` | documented | `BehaviorDatsu` follow (kind `+0x870`): kinds 0 / 3 ride the cut half (`0x00AE11F0`) while not held; kind 2 rides it and, when not held, moves its parent to its root bone's position and angles (vfunc +0x7C) |
| `0x00AE4390` | documented | `BehaviorDatsu` kind 1 update: once show and play the default motion (blend 0.2); show once more and set up (`0x00AE2430`); when `+0x874` reaches 3 delete itself |
| `0x00AE45B0` | documented | gut taken by Raiden (caller `0x00B88B90`): motion slot rate 1, attach to his bone 0x700 with the gut's attach id `+0x97C` (`0x00A8C5F0`), rise timer 214, frame, show, set up, cloth on, held `+0x988` = 1; kind 0 → step 1 |
| `0x00AE4660` | documented | gut taken (second form, ~6 callers incl. `0x00BF0530`): attach to the holder's bone 0x700 (0x730 in phases 0xCxx), through a kind-2 machine gut's carrier; kinds 1..3 turn the attach record 90° about x; rise timer 214, show; kind 0 loads its `_0_0_clp.bxm` cloth (0.5); cloth on; held; kinds 0 / 1 → step 1 |
| `0x00AE4E30` | documented | `BehaviorDatsu` update by kind `+0x870`: 0 `0x00AE4160`, 1 `0x00AE4390`, 2 `0x00AD2EA0` (machine gut), 3 `0x00AE4460` |

### Game control flags (`DAT_01BEA090` / `DAT_01BEA094`) and their request work

| Address | Status | What it does |
|---|---|---|
| `0x009360C0` | documented | append to a fixed array, returns the new slot (or the first when full) (caller `0x00A81540`) |
| `0x00936750` | documented | `+0x40` = arg and the global `DAT_0188DD78` (or `DAT_0188DD7C` for the second instance `+0x14`) |
| `0x009367E0` | documented | `+0x3BC` = 1 (caller `0x00C29A50`, the game over) |
| `0x00936BC0` | documented | is (object, a, b, c) already in the 16-entry request list (`+0x100` count) |
| `0x00937370` | documented | find a 0x24-byte record by its `+0x10` id over the six tables, returns the table index |
| `0x009373D0` | documented | address of a record in one of six tables (table found by pointer when `+0x48` = 0) |
| `0x00937530` | documented | work reset (fields, timers, SE `+0x3C` stopped, `DAT_0188DD78` / `7C` cleared; `0x00CAE000` / `0x00CAE0A0`, `0x009846C0` / `0x00984A00`) |
| `0x00937770` | documented | add (object, a, b, c) to the request list (max 16, no duplicates) |
| `0x009378B0` | documented | control lock set A: on → `DAT_01BEA094` bit 30, `DAT_01BEA090` or 0x4080C400; off clears them |
| `0x00937920` | documented | control lock set B: `DAT_01BEA090` 0x4180C400 |
| `0x00937980` | documented | control lock set C: `DAT_01BEA094` bit 30, `DAT_01BEA090` 0x40804400 |
| `0x009379E0` | documented | control lock set D: `DAT_01BEA090` 0x0180C400 |
| `0x00937A30` | documented | control lock set E: `DAT_01BEA094` bit 30, `DAT_01BEA090` 0x0080C400 |
| `0x00937A90` | documented | `DAT_01BEA094` bit 20 off for 0; on unless a record of kind 5 is listed |
| `0x00938050` | documented | is the id in the list, else ask vfunc +8 |
| `0x009398E0` | documented | end of the current request (callers: the game over `0x00C29A50`, `0x00593860`, `0x009AF8A0`, `0x009B4730`): by its kind clears the lock set it took (10 / 0x32 / 0x14 / 0x3C → A, 11 / 0x33 / 0x15 / 0x3D → B, 12 / 0x34 / 0x16 / 0x3E → C, 0x17 / 0x3F → D, 0x18 → A + D bits, 2 / 0x1E..0x22 / 0x46..0x48 → bit 20 plus A..D, 5 → E; kinds other than 4 / 5 also clear `DAT_01BEA060` bit 18); stores the request id / kind, then resets the work and the 16 requests |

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
| `0x00A13390` | documented | model radius: the largest axis length of its matrix (min `DAT_01651B14`) × the WMB radius `+0x30`; −1 without a WMB (callers incl. the debris score `0x005D8650`) |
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
| `0x00A85150` | documented | lock-on part list: set the enable word of the entry with the given bone (callers: RAY `0x0054F6A0`, `0x00AF9EB0`, `0x00B016A0`) |
| `0x00A852E0` | documented | lock-on part list: give an entry a priority bonus (flag 1, `+0x2A` bonus, `+0x2C` radius) |
| `0x00A85390` | documented | the caution owner's object (`0x00A7C8A0` of the handle), when alive and not `+0x4E4` (else level 0) |
| `0x00A866A0` | documented | lock-on target pick (callers: Raiden `0x008892A0`, `0x00BD7640`, ..): marks the enabled parts on screen within ±(w, h) of the centre (flag 1) and those whose height range contains the player's (flag 2); then the on-screen part with the highest priority (+ bonus when within its radius), ties by distance, optionally within an angle of a direction; outputs the owner, the part's position and offset |
| `0x00A86B20` | documented | lock-on target pick without the angle filter (callers `0x00A97030`, `0x00A97190`) |
| `0x00A87500` | documented | caution level exit callback (owner vfunc +0x29C) unless the owner is dead (`+0x4E4`) |
| `0x00A87680` | documented | level entry callback (vfunc +0x2A4); unless `+0x134` bit 27 the owner's wait `+0x824` = 0, `+0x828` = 120 |
| `0x00A87700` | documented | level entry callback (vfunc +0x2A8) |
| `0x00A87760` | documented | level exit callback (vfunc +0x2AC) |
| `0x00A87940` | documented | level 1 callback (vfunc +0x2C4) |
| `0x00A87990` | documented | level 2 callback (vfunc +0x2C8) |
| `0x00A879E0` | documented | level 3 callback (vfunc +0x2CC) |
| `0x00A87A30` | documented | level 4 callback (vfunc +0x2D0) |
| `0x00A87A80` | documented | can the caution manager react: active (`+0x134` bit 31), a level, not in a cutscene / event (`DAT_01BEA060` bits 30 / 27), enabled `+0x118`, not locked (bit 24); option 6 vs the owner's class test; owner vfunc +0x2D4 |
| `0x00A87B80` | documented | clear the sub-state array and the timer `+0x108` = −1 |
| `0x00A881B0` | documented | drop to level 3 (`0x00A85340(3)`) with the level's callback, then exit callbacks (`0x00A87500` below 3, else `0x00A87760`) |
| `0x00A88250` | documented | notice at a point (~27 callers): when able, battle (`0x00A88080(1)`) and the point `+0x120` (or the given object's position) |
| `0x00A884F0` | documented | battle unless locked |
| `0x00A885D0` | documented | to level 2 (`0x00A87EA0(2)`) unless locked or already at 1 / 2 |
| `0x00A88880` | documented | `cLockonPartsList` destructor |
| `0x00A889E0` | documented | add a lock-on part (bone, owner, offset, priority, flags) unless listed |
| `0x00A88BE0` | documented | caution message: at level 1 → `0x00A881B0`, at 3 / 4 → `0x00A885D0` |
| `0x00A891A0` | documented | sub-state array release |
| `0x00A89210` | documented | sub-state array allocate (n × 8) |
| `0x00A89480` | documented | caution manager init (~29 callers): 8 sub-states, the owner, the kind `+0x44`, timer 30 frames `+0x138`; with a table: `0x00A82B40`, active bit 31, `0x00C54F40` |
| `0x00A89F40` | documented | sub-state array destructor (`cEnemySubState`) |
| `0x00AC87B0` | documented | `BehaviorEmBase` +0x348 off-screen timer: true in debug / event flags of `DAT_01BEA060`; false while the player is busy; locator `0` within the middle of the screen and in front → timer `+0xBD0` = 0; else it adds the frame time, true at the limit |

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
| `0x009484D0` | documented | use the first item with flag 0x1000 (caller `0x00B7C5B0`, ..): its object's vfunc +0x324, body flag 1 off (`0x005E2DD0`), clears objects within 3 m of the player (`0x00948180`), its owner vfunc +0x114 |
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
| `0x0094A8E0` | documented | kind 8 → 11, 9 → 0, else 20 |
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
| `0x00953D50` | documented | rebuild the possessions from the saved counts |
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
| `0x00ACCB40` | documented | `Wpb004` / `Wpb005` / `BehaviorBalkan` / `Pl1500Knife` +0x30: base, model scale `+0xB90`, the drop items (`0x00AC5D00`) unless phase 0xF14 / 0xF10, HUD vfunc +0x3C |

### Other functions in these ranges

| Address | Status | What it does |
|---|---|---|
| `0x009312F0` | documented | `EspCtrlCustom` +8: returns 0 |
| `0x00931300` | documented | `EspCtrlCustom` +0xC: empty |
| `0x00931310` | documented | `EspCtrlCustom` +0x10: empty |
| `0x00931320` | documented | `EspCtrlCustom` +0x14: empty |
| `0x00931330` | documented | `EspCtrlCustom` +0x18: empty |
| `0x00931340` | documented | `Animation::EspCtrlCustom` destructor |
| `0x009313F0` | documented | the time group's `+0x7C` / 60 (callers in the motion code `0x00E2E390`..) |
| `0x00931400` | documented | motion event effect: the object's vfunc +0x248 then the effect start `0x00E01020` |
| `0x00931460` | documented | returns 0 (stub) |
| `0x009315F0` | documented | forwards to `0x00DDA360(0, ..)` |
| `0x009316E0` | documented | thunk: `0x00A06520` when the object has `+0xF8` |
| `0x009317C0` | documented | forwards to `0x00DA4FE0` (camera shake request) |
| `0x00932660` | documented | on `DAT` files: register the file's HKX data (data manager vfunc +0xC) |
| `0x009326B0` | documented | on `DAT` files: release the file's HKX data (vfunc +0x10), then `0x00A27FE0` |
| `0x00932710` | documented | returns 0 (stub) |
| `0x00932720` | documented | returns 0 (stub, ~100 callers) |
| `0x00932730` | documented | returns 0 (stub) |
| `0x009327A0` | documented | forwards to `0x00A308F0`, returns 1 |
| `0x009327D0` | documented | lookup `0x009F9D60` with a flag (1 when the mode is 1) |
| `0x00932810` | documented | empty |
| `0x00932820` | documented | empty |
| `0x00932860` | documented | returns 0 (stub) |
| `0x00932870` | documented | empty |
| `0x00932C20` | documented | returns 0 (stub) |
| `0x00932CC0` | documented | call the singleton `0x00C209F0`'s first vfunc with the arg |
| `0x00932E50` | documented | `EspCtrlCustomImpl` constructor (8 effect slots) |
| `0x00932EC0` | documented | `EspCtrlCustomImpl` +4: slot pointer `+0x10` for an index above 8, else 0 |
| `0x00932EE0` | documented | `EspCtrlCustomImpl` destructor |
| `0x00932F40` | documented | motion `SeTrack` sound: the object resolves the event (vfunc +0xBC); flag 0x80 → stop; else post at the bone with the surface switch `RigidAttrTypes` from the foot's ground contact (vfunc +0xF4) |
| `0x009330F0` | documented | camera shake request with a default length `DAT_01BEA264` when negative |
| `0x009335E0` | documented | effect attach work constructor (bone 0xFFF, id 0xFFFF, identity matrix) |
| `0x0095C6A0` | documented | `vsprintf_s` into an 8-byte buffer |
| `0x0095CAC0` | documented | the player's `0x00BDA140` value (0 without a player) |
| `0x0095CC20` | documented | the player's `0x00BDA140` value (0 without a player) (caller `0x0095FC60`) |
| `0x0095DF90` | documented | erase a 12-byte (handle, timer, flag) entry from the list at `+0x1B4`, returns the next |
| `0x0095E0D0` | documented | erase a 12-byte entry from the list at `+0x1C0` |
| `0x0095E1B0` | documented | append a 0x40-byte record (two keys, two vectors) to a fixed array |
| `0x0095E440` | documented | add an object handle to the watch list `+0x1B4` (timer −1) unless listed |
| `0x0095E530` | documented | watch list `+0x1B4` step: drops dead handles, counts each live one up by the world rate; 0 once one reached 1500 frames |
| `0x0095E690` | documented | add an object handle to the watch list `+0x1C0` |
| `0x0095E780` | documented | watch list `+0x1C0` step (as `0x0095E530`) |
| `0x0095E950` | documented | store (a, b, vector, vector) in the 0x40-byte table `+0x864`, replacing the same (a, b) |
| `0x0095EA40` | documented | for each of three listeners of kind 0x13: store the record (`0x0095E950`) |
| `0x0095F000` | documented | forward a record to the listeners when the manager `DAT_01B37560` is active (caller `0x00A5C570`) |
| `0x0095F140` | documented | watch every gut object (ids 0x40501, 0x40520) in list `+0x1B4`; 1 when any |
| `0x0095F260` | documented | watch every gut object in list `+0x1C0` |
| `0x0095F380` | documented | count the objects of ids 0x2C300, 0x2C330, 0x21010, 0x2C310 (from the 128-entity query `0x00C50000`) into `+0x34` |
| `0x00A1D280` | documented | pad button held (`0x00DD93A0`, or the virtual bits `DAT_01B7B798`) by the 23-entry map `DAT_01B77E60` |
| `0x00A1D2D0` | documented | pad button pressed (`0x00DD9400`, or `DAT_01B7B79C`) |
| `0x00A1D370` | documented | window shutdown (`0x00DF8CE0(1)`, `0x00DDB230`) |
| `0x00A1D390` | documented | lock init |
| `0x00A1D3A0` | documented | lock release |
| `0x00A1D3F0` | documented | empty |
| `0x00A1D400` | documented | free the boot heaps (13 × `0x00DD3A90`, 26 × `0x00DD4B60`) |
| `0x00A1D5C0` | documented | the current thread's heap context (`DAT_01B7BEA8` + thread × 0x58) (~50 callers) |
| `0x00A1D670` | documented | window creation: resolution by `DAT_01B6EFB0` (800×600, 1024×768, 1280×720, 1366×768, 1680×1050, 1920×1080), fullscreen `DAT_01B6EFC8`, title "METAL GEAR RISING: REVENGEANCE" |
| `0x00A1D720` | documented | window message pump step (frame counter `DAT_01DD4F28`) |
| `0x00A1D730` | documented | window cleanup (`[HW::OsWindow] Warning cleanup.`, `DestroyWindow`, `UnregisterClassA`, `timeEndPeriod(1)`) |
| `0x00A1D740` | documented | returns 0 (stub) |
| `0x00A1D790` | documented | clear the 10 × 16-byte table `DAT_01B7B6F0` |
| `0x00A1D7B0` | documented | warn for every entry of `DAT_01B7B6F0` still in use, then clear it |
| `0x00A1D830` | documented | the global heap root (`DAT_01B83AF0`, constructed once) |
| `0x00A1D860` | documented | input init: pad dead zones / repeat (1000 / 200 / 600 ms for pads 0, 1; 1000 / 50 / 100 for 2, 3), clear the 14 pad states, the keyboard and mouse states |
| `0x00A1D9E0` | documented | keyboard / mouse → pad mapping per frame: menus or cutscenes (`DAT_01BEA060` bits 12 / 7, `0x00E6B910`) release the cursor; camera from the mouse (×100, or ×2 accumulated with a 200-unit clamp while aiming, key `DAT_01B77E80`; aim held by key 9 or the player's vfunc +0x32C); movement keys → stick ±1000 (±500 walking, `DAT_01B77E70`); buttons 5..22 through the player's map (`0x00B79F30`); stick values keep the larger of pad and keys; cursor clipped to the window |
| `0x00A1E1E0` | documented | memory heaps at boot: `CORE_V`, `PL_SKIN_V`, `PL_WEP1..3_V`, `PL_BULLET_V`, `ENEMY_BG_V` (0x5500000), `EFFECT_V`, `UI_CODEC_V`, `UI_MESSAGE_V`, `GLOBAL`, `HAVOK` (0x1400000), `HAVOKUD`, `HAVOKSMALL`, `SOUND`, `SIGNAL`, `MODELRESOURCE`, 5 × `THREADWORK`, the file heaps (`CORE FILE`, `PL FILE`, .., `SHADER FILE`), `CUT DATA` (0x1E00000), `SAVE DATA` |
| `0x00A1E8A0` | documented | pad update (main loop): the four pads read (`0x00DDAAC0`) or cleared, copies for the logic / menu, merged state, keyboard / mouse (`0x00A1D9E0`) |
| `0x00A1EBC0` | documented | fog / DOF parameter block defaults (magic 0x464F44 "DOF", near 0.1 / far 20 / 100 for three sets) |
| `0x00A1EF10` | documented | light-buffer entry slot: the light record (`DAT_01BB1E00` + i × 0xB0) or the default `DAT_01BDDE00` |
| `0x00A1EF40` | documented | light-buffer entry scale (1 without a light) |
| `0x00A1FCC0` | documented | light table pass: 256 × 4 lights: lights out of their room (`+0x5A19C` the current room) get flag 0x20 (and lose flag 1 when flag 4), others clear it; the 0xF000+ ids are global |
| `0x00A1FFE0` | documented | address of the current entry (`+0xBF0` × 12 + 0x1E90) |

<!-- ray-dc end -->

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
| `0x008D7570` | documented | animation map load (empty body in this build; callers `0x00AA91C0`, `0x00A9D130`) |
| `0x008D7D10` | documented | animation map: entry by id (0x3C-byte entries, `+0` id) or 0 |
| `0x008D7D70` | documented | animation map: entry's motion slot block (`+8`) by id (~27 callers) |
| `0x008D7DB0` | documented | animation map: entry flags `+0x10` |
| `0x008D7DF0` | documented | animation map: entry blend `+0x14` in seconds (frames / 60, −1 kept) |
| `0x008D7E50` | documented | animation map: entry start `+0x18` in seconds (−1 kept) |
| `0x008D7EB0` | documented | animation map: entry window start `+0x1C` in seconds |
| `0x008D7F00` | documented | animation map: entry window length `+0x20` in seconds |
| `0x008D7F50` | documented | animation map: entry word `+0x24` |
| `0x008D7F90` | documented | animation map: entry word `+0x28` |
| `0x008D7FD0` | documented | animation map: entry word `+0x2C` |
| `0x008D8010` | documented | animation map: entry word `+0x30` |
| `0x008D8050` | documented | animation map: entry word `+0x34` |
| `0x00DE21A0` | documented | Euler triple interpolation for motion blending: handles the gimbal case near ±90° pitch (within 0.5°), picks the shorter of the two equivalent triples, slerps in order 5, back to the triple nearest the source |
| `0x00DE2760` | documented | additive Euler blend: a × b in quaternions, slerped by t, back to a triple near a |
| `0x00DE2850` | documented | subtractive Euler blend: a × b⁻¹ slerped by t |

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
| `0x00DFFAD0` | documented | effect request record: `+0x84` = value |
| `0x00DFFB20` | documented | effect request record: colour / tint `+0x94` (~160 callers) |
| `0x00DFFB30` | documented | effect request record: `+0x94` (second copy; ~70 callers) |
| `0x00DFFBA0` | documented | effect request record: `+0xA4` |
| `0x00DFFBC0` | documented | effect request record: bone id `+0xF0` |
| `0x00DFFBD0` | documented | effect request record: offset `+0xE0` |
| `0x00DFFCD0` | documented | effect-attr call by id on an object (`0x009CF0E0`) and its sound side (`0x00F430B0`) |
| `0x00DFFD60` | documented | effect-attr call with an attribute (as `0x00DFFCD0`) |

### Sound helpers (SE posting, sound work)

| Address | Status | What it does |
|---|---|---|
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
| `0x008E29C0` | documented | set a stored vector `+0x70` on the proxy's data |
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
| `0x008EAC10` | documented | "CharacterControl::checkClosestPoints" / "checkSafeSpace": a temporary phantom of the proxy shape at a position (optionally lowered by the keep distance); every closest point pushes the position out along its normal by its distance; the pushed position out; 1 when any contact |
| `0x008EAF70` | documented | "CharacterControl::checkLinearCast": cast the proxy shape from its position to a target (`0x009062F0`); the first hit's fraction gives the reachable object position (`0x008E4020`); 0 and the full target when clear (~26 callers) |
| `0x008EB9C0` | documented | `CharacterControl`: create its point collectors (two `CharacterControlPointCollector`, one `ContactPointCollector`) |
| `0x008EBAF0` | replaced | `CharacterControlPointCollector` destructor |
| `0x008EBCD0` | documented | `CharacterControl` create: layer `+0x110` / group `+0x100`, phantom proxy (`0x008E8420`) or rigid-body form (`0x008E90C0`, flag 4 of `+0x16C`); owner `+0xF0`; gravity `+0xF4` = world gravity y × 5; velocity pointer `+0xD0` → `+0xC0`; up (0, 1, 0) `+0x140`; position `+0xA0` and proxy position `+0x90`; collectors; optional registration in the controller list `DAT_01B35D9C` (flag 2) |
| `0x008EC660` | documented | create an object's `CharacterControl` at its position with its room (`0x008EBEC0`; ~60 callers) |
| `0x008ED304` | documented | any collidable in a list (vfunc +0xC / +0x14) that is a phantom (`0x00916340`) → out flag |
| `0x008ED474` | documented | bodies of a collection whose name matches: enable / disable each (`0x00916370` / `0x0091A8B0`), optionally the first only; returns the count |
| `0x008ED654` | documented | bodies whose name matches: all active (`0x009163A0`), or the first |
| `0x008F01E0` | documented | `RigidBodyCollision`: set every body to collision layer 0x1F (`0x00915C00`) |
| `0x008F03A0` | documented | `RigidBodyCollision`: set / clear attribute word 10 bits on every body (~25 callers) |
| `0x008F0450` | documented | `RigidBodyCollision`: set / clear attribute word 10 bits on the bodies with a name |
| `0x008F0EA0` | documented | world step helper (`0x00904650` on the physics world `DAT_01885D20`) |
| `0x008F0F00` | documented | world: optional `0x00904680`, then `0x00904370` |
| `0x008F0FA0` | documented | `RigidBodyCollision`: the `_param.bxm` filter bits onto each body (`0x0091D410`) |
| `0x008F1040` | documented | `RigidBodyCollision`: `0x00917F30` on each body |
| `0x008F12D0` | documented | `RigidBodyCollision`: `0x0091D480` on each body |
| `0x008F1600` | documented | `RigidBodyCollision`: OR collision attribute bits on each body (`0x00917BD0`; ~75 callers) |
| `0x008F18C0` | documented | `RigidBodyCollision`: clear collision attribute bits on each body (`0x00917CF0`; ~38 callers) |
| `0x008F1F80` | documented | `RigidBodyCollision`: remove its physics system from the world (`HkRemovePhysicsSystem` command), `+0x14` = 0 (~67 callers) |
| `0x008F2390` | documented | set a body's motion: 0 dynamic (motion type 1; its bone flag 4), 1 keyframed (4; bone flag cleared), 2 type 3, else 5 (fixed); the bone from the body's word `+0x40` (−1 = the object) |
| `0x008F2440` | documented | motion type on the bodies with an id (optionally the first only) |
| `0x008F2520` | documented | motion type on the bodies with a name (not `DAT_016416FA`) |
| `0x008F2630` | documented | `RigidBodyCollision`: flag every body's bone 0x100 and remove the constraints of one body |
| `0x008F2A60` | documented | make a body dynamic (bone flag 4) |
| `0x008F2B00` | documented | bodies with an id → dynamic |
| `0x008F2B20` | documented | bodies with a name → dynamic |
| `0x008F2CD0` | documented | `RigidBodyCollision`: every body quality type 4 (attribute word 0xE = 4); with the flag: friction 1, restitution 1, max linear 200, max angular 160 (~76 callers) |
| `0x008F2EA0` | documented | `RigidBodyCollision`: every body quality type 5 |
| `0x008F3030` | documented | make a body keyframed (bone flag 4 cleared) |
| `0x008F30E0` | documented | bodies with an id → keyframed |
| `0x008F32A0` | documented | body collision layer by its material: 1, or 0xB for some shapes; the material's layer (`0x008FD4D0`); `buran_wall` bodies → layer 0x1F and attribute bit 31; the layer group from the object |
| `0x008F33D0` | documented | "applyTransformFromObject": a body's transform from its bone (or the object; Euler order 5) (`0x00918520`) |
| `0x008F3840` | documented | "setAllTransform" for bodies driving bones: the bone's matrix from the body (`+0x120` rotation), bone flags 4 / 2; the object's root scaled by `+0x70` |
| `0x008F3970` | documented | `RigidBodyCollision`: motion type on every body |
| `0x008F3C70` | documented | `RigidBodyCollision`: all bodies dynamic |
| `0x008F3C80` | documented | `RigidBodyCollision`: all bodies keyframed |
| `0x008F3CB0` | documented | `RigidBodyCollision`: all bodies placed from their bones (~90 callers) |
| `0x008F40F0` | documented | `RigidBodyCollision`: sync bodies and bones both ways by each body's flag `+0xE8` (~31 callers) |
| `0x008F4670` | documented | `RigidBodyCollision` constructor (~81 callers) |
| `0x008F46D0` | documented | `RigidBodyCollision` destructor body |
| `0x008F4760` | documented | `RigidBodyCollision` add an object's body (caller `0x008F6410`): attribute words (4 = 1, 0xE = quality `+0xE8`, three shape values `+0x8C..+0x94`, bit 0x200000 of 0xC), its material / layer (`0x008F92A0`, `0x008F8C50`, `0x008F32A0`), scaled by the object's scale `+0x70` (`0x00927840`), its bone id (vfunc +0x20) in word 0x10, word 0x20 a material id; placed at the bone (rotation as a quaternion, the offset scaled about the object's position); added with 1.5 (`0x01271CB0`) |
| `0x008F4FE0` | documented | `RigidBodyCollision` add a body without a bone (word 0x10 = −1): same attributes, placed at the object's position / rotation (Z·Y·X) |
| `0x008F5990` | documented | `RigidBodyCollision` keyframed step (~14 callers): for each body the target transform from its bone (or the object; bones 0xFFF skipped) over the frame time (dt × 1/60, `0x008FA810`), then applies the computed linear / angular velocities (vfuncs +0x40 / +0x44) |
| `0x008F5CD0` | documented | place one body at its bone (or the object), as a quaternion (`0x00918520`) |
| `0x008F6410` | documented | `RigidBodyCollision` create from an `_col.hkx` resource (~81 callers): load the physics data (vfunc +0x18), the owner `+0x34`; each body: its attribute block (`0x008F8AC0`, every word reset), a body record; bone-driven (`+0x30` = 0, `0x008F4760`) or object-bound (1 / −1 for bone 0xFFF, `0x008F4FE0`, warning for unknown ids); place from the bones; vfunc +0x88 unless the object id is in `0x009F9320`; world refresh |
| `0x008F71E0` | documented | "mappingHk2Parts": bones follow their bodies (the object root from bodies with id −1; bones 0xFFF skipped; warning when a bone is missing); bodies flagged in word 2 bit 0 are placed from the bone instead |
| `0x008F7700` | documented | `RigidBodyCollision` bodies → bones by mode `+0x30`: 0 all (`0x008F71E0`), 1 the first body only ("mappingHk2PartsNullOnly") (~15 callers) |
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

### Game system (game work, phase / room flow, managers, process table)

| Address | Status | What it does |
|---|---|---|
| `0x0085BF90` | documented | the process behind a handle (`0x00A81330` → `0x00A7C8A0`), else 0 |
| `0x0085C1B0` | documented | resolve a handle (result unused) |
| `0x00860A80` | documented | RTTI cast to class `0x01BE9C3C` |
| `0x00860B50` | documented | RTTI cast to class `0x01B35260` |
| `0x00860B80` | documented | RTTI cast to `BehaviorDatsu` (`0x01BE9CA8`) |
| `0x008A0770` | documented | the process of a handle when its `+0x34` is set |
| `0x00DD8DA0` | documented | fiber scheduler pass (the object update loop's fibers, `0x00DD8DA0` from the main loop): each fiber started on first use, resumed for its count, finished ones moved to the free list |

### Items and possessions

| Address | Status | What it does |
|---|---|---|
| `0x008A23D0` | documented | sub-weapon item id by kind: 1 `0x4B20F7AE`, 2 `0x20CEB102`, 3 `0x126FFCBB`, 4 `0x70DCE4D0`, 7 `0x2250063D`, 10 `0x154B4AAB`, else `0x65544DEF` |
| `0x008A6450` | documented | sub-weapon available: its possession exists and is usable (vfunc +0x44 = 0) or has a count (vfunc +0x3C) |

### Loaders and resources (DAT / BXM readers, file lookup)

| Address | Status | What it does |
|---|---|---|
| `0x008D93A0` | documented | interned string pool: find by hash key or add (a copy of the text, refcount `+0x18`), under a critical section (~17 callers) |
| `0x00DE3550` | documented | pair: second word |
| `0x00DE3570` | documented | DAT archive table: set slot n |
| `0x00DE3580` | documented | DAT archive table: slot n |
| `0x00DE3590` | documented | DAT: file count of the first archive |
| `0x00DE3670` | documented | DAT: member size by index (archive in the top 4 bits, `+0x14` sizes) |
| `0x00DE36A0` | documented | DAT: index of the n-th member with an extension (`+0xC` 4-byte extensions) in archive k |
| `0x00DE3730` | documented | DAT: index of a member by name (case-insensitive, `+0x10` name table) in archive k |
| `0x00DE37A0` | documented | DAT: index of a member by hash (`+0x18` hash table: shift, bucket table, sorted hashes, indices) in archive k |
| `0x00DE3850` | documented | DAT: index of the n-th member whose name matches a pattern (`0x00FDBBD0`) in archive k |
| `0x00DE38D0` | documented | DAT: member name by index |
| `0x00DE3C20` | documented | DAT: extension of member n |
| `0x00DE3CF0` | documented | DAT: member data by index (`+8` offsets) (~40 callers) |
| `0x00DE3D30` | documented | DAT: data of the n-th member with an extension in archive k |
| `0x00DE3D80` | documented | DAT: data of a member by name in archive k (empty name → the archive) |
| `0x00DE3DD0` | documented | DAT: data of the n-th pattern match in archive k |
| `0x00DE3E90` | documented | DAT: data of a member by hash in archive k (~23 callers) |
| `0x00DE3EE0` | documented | DAT: member size by index |
| `0x00DE3F20` | documented | DAT: n-th member with an extension over the two archives (dat, dtt) |
| `0x00DE3FD0` | documented | DAT: member by name over both archives |
| `0x00DE4130` | documented | DAT: n-th pattern match over both archives |
| `0x00DE4420` | documented | file registry: add an entry (two words and a 32-char name) |
| `0x00DE44B0` | documented | DAT: data of the n-th member with an extension (~22 callers) |
| `0x00DE4500` | documented | DAT: data of a member by name (~90 callers) |
| `0x00DE4550` | documented | DAT: data of the n-th member matching a pattern (e.g. `_col.hkx`) (~160 callers) |
| `0x00DE46D0` | documented | DAT: size of the n-th pattern match |
| `0x00DE47A0` | documented | file registry entry: match a path prefix (either slash), then the member under it |
| `0x00DE4820` | documented | file registry clear |
| `0x00DE4850` | documented | file registry: find a loaded file by path (`dir/member`) |
| `0x00DE48A0` | documented | file registry: remove an entry |
| `0x00DE4C10` | documented | file registry: free every entry |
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
| `0x00DE28E0` | documented | rotation-and-translation matrix rebuilt from a matrix with scale (Z·Y·X angles extracted) |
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

### Other functions in these ranges

| Address | Status | What it does |
|---|---|---|
| `0x00808850` | documented | `DebrisLeaveSignalContext` +0: class info `DAT_01B35310` |
| `0x00808870` | documented | `DebrisLeaveSignalContext` destructor (base `SignalContext`) |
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
| `0x00DD93A0` | documented | bit test in a big-endian bitset (bit 31 first) (~8 callers) |
| `0x00DD9400` | documented | bit test in the bitset at `+0x18` |
| `0x00DD9670` | replaced | DirectInput keyboard poll (256-byte state; reacquire when lost or minimized) |
| `0x00DD9710` | replaced | DirectInput mouse poll: relative state, the cursor position before / now (`DAT_018CDDF4..`) |
| `0x00DD9800` | documented | mouse buttons → held / pressed / released / repeat words (left 1, right 2, middle 4), wheel, cursor; repeat after `DAT_018CDDEC` frames every `DAT_018CDDF0` |
| `0x00DD99F0` | documented | stick dead zone / range per pad (5 = all four) |
| `0x00DD9A70` | documented | pad button repeat delay / interval (`DAT_01DD05BC` / `DAT_01DD05B8`) |
| `0x00DD9BF0` | documented | XInput state → the engine pad record: sticks (y negated), triggers, D-pad as 8 / 4 / 1 / 2 + bits 0x8000000.., face / shoulder / start / back / stick-click bits (A 0x1000, B 0x2000, X 0x4000, Y 0x8000 → 0x10 / 0x20 / 0x40 / 0x80 ..) |
| `0x00DDA0E0` | replaced | DirectInput mouse axis range set-up (−32767..32767) when needed |
| `0x00DDA210` | documented | button word → held / pressed / released / repeat (repeat after `DAT_01DD05BC`, every `DAT_01DD05B8`) |
| `0x00DDA270` | documented | stick dead zone set (thunk) |
| `0x00DDA2F0` | documented | vibration enable for the four pads (`+0x24` of each 0x38-byte pad record) |
| `0x00DDA340` | documented | pad connected word of a pad |
| `0x00DDA360` | documented | pad vibration: left / right motor targets and blend frames (~78 callers) |
| `0x00DDA410` | documented | vibration only while the window is active (`DAT_01DD0810`) |
| `0x00DDA450` | documented | mouse state update (thunk of `0x00DD9800`) |
| `0x00DDA460` | documented | set the cursor position; optionally forget the previous position |
| `0x00DDA500` | documented | keyboard bitset (6 words) → pressed / released / repeat words (repeat `DAT_018CD830` / `DAT_018CD834`) |
| `0x00DDA660` | replaced | DirectInput keyboard device create (non-exclusive, foreground) |
| `0x00DDA710` | documented | keyboard state → the engine's key bitset through the scan-code table `DAT_018CD838` (0x5B pairs), then edges |
| `0x00DDA850` | replaced | DirectInput mouse device create |
| `0x00DDA900` | documented | XInput vibration step: blend the motor values over `+0x2C` / `+0x30` frames, clamp 0..1, send when changed (scale `DAT_016C4EA8`) |
| `0x00DDAAC0` | documented | XInput pad → engine pad (`0x00DDAFE0` from the pad update): sticks scaled by the range (default 1000; ÷32767 / ×1/32768), dead zone 400 (circular, per stick), direction bits beyond 600 (left 0x10000..0x80000, right 0x100000..0x800000), triggers ×1000/255 with dead zone 400 and button bits 0x800 (LT) / 0x4000 (RT) beyond 600; held / pressed / released / repeat words (repeat after 10 frames, every 3) |
| `0x00DDAF70` | replaced | DirectInput joysticks release |
| `0x00DDAFC0` | documented | clear a pad record (0x30 bytes) |
| `0x00DDAFE0` | documented | pad update (thunk of `0x00DDAAC0`) |
| `0x00DDAFF0` | documented | clear a keyboard record (0x7C bytes) |
| `0x00DDB010` | documented | keyboard update (thunk of `0x00DDA710`) |
| `0x00DDB020` | documented | clear a mouse record (cursor −1) |
| `0x00DDB140` | replaced | DirectInput joystick enumeration and set-up (up to 4) |
| `0x00DDB230` | replaced | input devices release |
| `0x00DDB2A0` | documented | input defaults: stick range 1000, dead zone 400, digital threshold 600 (sticks and triggers), button repeat after 10 frames every 3, vibration on for all pads |
| `0x00DDB350` | documented | XInput poll of the four pads: connected flags, vibration step, vibration timer countdown (motors off at 0) |
| `0x00DDB3C0` | replaced | DirectInput8 create + input defaults + keyboard / mouse devices |
| `0x00DDB430` | documented | input poll: pads, keyboard, mouse |
| `0x00DDB500` | replaced | empty |
| `0x00DDF520` | documented | clear `DAT_01DD0814` |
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
| `0x00DFD140` | documented | pad index remap (a forced pad `DAT_018CEA10` becomes pad 0) |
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
