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
| `0x00BD5F40` | Blade Mode aim stick → `+0x378` / `+0x374` | not started | stick × sensitivity (`0x00DA7500` / `0x00DA7570`) × `0x0164970C`, limits from the caller (degrees); the port's pitch stays 0 |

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
| `0x00AAFF30` | `Ba0012` ctor | not started | `TOWER`: nothing of it moves in R-00 (constant motions, one mesh) |
| `0x00AB8D90` | `Ba0012` destructor | not started | — |
| `0x00AAFF90` | `Ba0012` type | not started | — |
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
| `0x005EFA10` | `Pl001c` hit callback | not started | signals 0x13 / 0x14 (first hit, datsu target) |
| `0x00A1CD90` | `ModelCutCtrl` job stages | partial | the staged pipeline; `mgrr-cut` slices at once |
| `0x00A1A540` | `ModelCutCtrl_execute` | replaced | `mgrr_cut::slice` |
| `0x00978340` | `MeshCut_cutModel` | replaced | `mgrr_cut::slice` |
| `0x00977DD0` | `MeshCut_createCutMeshData` | replaced | `mgrr_cut` |
| `0x00A1C910` | `ModelCutCtrl_createCutObjects` | partial | `blade::apply_cuts` spawns the halves; signals, the `0xD024F` phase event not |
| `0x00A1BAF0` | `CutModel` / `CutParts` creation | partial | object `0x42000` per piece (`pieces::spawn_piece`) |
| `0x00A1C790` | cut faces → effects / parents | not started | per piece `0x00A1C5B0`, parent links |
| `0x00A1C5B0` | `ModelCutCtrl_callCutFaceEffect` | not started | an `EffectAttr` call per cut face; call id per face not traced |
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
| `0x00A45A50` | shadow fit: pool (spot / point) path | not started | |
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
| `0x00B856E0` | lock-on target upkeep (from `0x00B85D20`) | lock-on `+0xE0C`, target `+0x129C`; flags `+0xCFC & 0x100000 / 0x200000` switch targets (`0x00C57F00`, 15 m); the lock drops past target radius + 20 m; held lock `+0xE10` takes `+0x12A8` or `+0x1290`; feeds the lock-on manager `0x00C26530` (`+0x2C` target, `+0x24` / `+0x1C` soft targets within 5 m, auto search `+0x58(pos, yaw, 30°, 5 m)`) |
| `0x00B85AE0` | input `0x4A`: pick a target | cone 46° (0.8029) / 10 m around the stick yaw (pushed) or the facing; mode 1: 6 m / 40°, 8 m / 180° when `vtable +0x1D8`; else 10 m / 180° with `+0x1D8`; `0x00C58490` |
| `0x00B85BE0` | the same search, no result | mode 1 5 m, mode 2 10 m, 46°; 180° with `+0x1D8` |
| `0x00B86010` | attack target `+0x1290` (from the attacks) | lock target `+0x129C` first, then the forced `+0x12A8`, else the current one unless > 60° off a pushed stick → re-search 10 m / 46° (180° with `+0x1D8`) and keep it 30 frames (`+0x1294`) |

### `0x00B865A0`–`0x00B88E20`: skill gates, Pl0000 virtuals, hit points, bone offsets

`0x00C13920` returns the global at `0x01BEA100` (the player manager; `vtable +0xAC(bit)` = a skill / item owned, `+0x68` / `+0x6C` / `+0x58` return mode / costume / type indices used below).

| Address | What | Notes |
|---|---|---|
| `0x00B865A0` | target off to the side | `0x00B85BE0` search (mode 1 when the arg is 0); the target counts only when ≥ 60.8° off the facing (angle² ≥ 0.7615) |
| `0x00B866C0`, `0x00B866E0` | `Pl0000` slots 8 / 7 (shared with the DLC bodies) | `0x00A92550` / `0x00A92520`, then with `+0x7C4` the entry list's `vtable +0x20` / `+0x1C` (`0x00B849E0` / `0x00B84980`) |
| `0x00B868A0`, `0x00B868E0`, `0x00B86920`, `0x00B86980`, `0x00B86A20` | skill gates of the attack chooser `0x00C070A0` | not in mode 5 with `+0x1400`; skill bits 1 / 2; 4 (0x40 in mode 2) / 8 (0x80 in mode 2) / 0x20 (0x100 in mode 2) |
| `0x00B86A90` | skill 0x2000 gate (free run `0x00C07A90`, `0x00B86B00`) | only in modes 0 and 5 (+`0x1400`) |
| `0x00B87070` | `Pl0000` slot 138 | false with `vtable +0x1FC` / `+0x230`, or `+0x7CC` with `0x00D82980(0x20)`; else not in action `0x13` |
| `0x00B870C0` | `Pl0000` slot 139 | false in actions `0xC9`..`0xCB`, `0xD5`, `0xD6`, `0x13`, with `vtable +0x230` or `0x00B7E4C0` |
| `0x00B87120` | `Pl0000` slot 133: model colour / material set | (a, b, frames): frames > 0 stores a pending set (`+0x730` / `+0x734` / `+0x738`); else applies `0x00E04A00(b, a)` to the model and the three attached models |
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
| `0x00B88E20` | the attached body's pad-driven motions (`0x00AA24B0`, `0x00BF2CC0`; purpose not identified) | phase `+0xB9C`: plays motion `+0xBA0` = the first held of buttons `0x30..0x37` (1..8) on the attached body (`0x00A9F3C0`, blend 1/30), follows changes, 10 s idle `+0xBA8`; a second machine `+0xBAC` waits 60..120 s (random; 3 s on a 1-in-4) then plays 9 unless button `0xB`; the attached body's `vtable +0x64` while active |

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
| `0x00B8AF00` | free-run stick yaw | when the stick (`+0xD08`, `+0xD0C`) is past the dead zone: the camera rotation (`0x00DA0640` into `+0xD40`) turns it into a world yaw `+0x41B4` (`0x00A8EC30`) |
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
| `0x00B8C400` | nearby-enemy notice (`+0xBFC`) | for three class ids: the nearest within 5 m whose direction · Raiden's forward ≥ 0.3 → `0x00C209F0()->vtable +0x14(0xB)` |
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
| `0x00B90310` | turn the root toward a point | rotation about (up × to-point) limited by (a, b) (× `vtable +0x24` rate with the flag) applied to the root matrix (`0x00DE2BC0`, `0x00DE28E0`) |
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
| `0x00B93330` | VR wall check (`0x00BF2CC0`, `0x00AA24B0`) | "vrWallCheck": a 0.5 m sphere cast 10 m along the facing from bone 5 (not with `DAT_01BEA090` bit 31); a hit on body types 0x1A..0x1C gives the wall's yaw and `+0x26C0` = horizontal distance; the VR controller (class `DAT_01B352C0`) is told |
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
| `0x00B99D60` | aerial attack `0x5E` | phase 0: face the target (`vtable +0x308`), unit `0x3BD` (blend 1/6), the attack target, `+0x894` = 0.2, `0x00B94FC0`, air-attack count `+0x2620` += 1, `+0x1024` 0, `+0x2654 \|= 1`; phase 1: velocity × 0.97 / 0.994 (−0.005 a frame with button `0x12`), after frame 18 pitched toward the target (−angle, default 30°); phase 2: `0x3BE`, 30-frame timer; phase 3: no velocity, `+0x1024` −= 0.03 dt, moved by (0, 0, 0.7) in its frame, the timer runs (×3 while rising); at 0 → `vtable +0x324` (phase 4 / 8); yaw and pitch eased to the target (`0x00A8DB10`, 0.1, 0.1°..3°) when ≥ 2 m; phase 4 `0x3BF` → at the end `vtable +0x388`; phase 6 `0x3C0` / phase 8 `0x3C1` (`+0x894` = 0.15) → at the end action `0xB` |
| `0x00B9D610` | custom-weapon attack (from `0x00C070A0`) | not with `DAT_01BEA090 & 0x40000`: weapon 8 / 9 (`0x00B876D0`) → `0x8A`; with `0x00B8F1B0`: weapons 1..4, 7 → `0x80`, 5 / 6 → `0x86` |
| `0x00B9F3C0`, `0x00B9F5B0`, `0x00B9F710` | actions `0x8F`, `0x90`, `0x91` | `+0xB80` = 1, `vtable +0x314`; phase 0: the attached model's motion `0xB` / `0xF` / `0xC` (blend 1/15; weapon 8 adds `0x1C` / `0x20` / `0x1D`), `0x00B94FC0`, `+0x1408` = `0x701`; then `+0x26DC` = 3, `0x00B94790`; `0x8F` → `0x91` at the motion end and turns 2°/frame up to 90°; `0x90` → `0x8B` at the end |
| `0x00B9F850` | actions `0x92` / `0x93` | cooldown `+0x2798` (`+0x2794` / `+0x2790` set at 0); motion `0xD` / `0xE` (+0x11 for weapon 8, blend 1/30); turns 0.5°/frame toward the stick within ±60° of the front / back |
| `0x00BA1840` | input `0x9D` | `vtable +0x1D4(1)`; parry; forced event → velocities 0, action `0xB`; strong held time `+0xFDC`; the target's `+0x980` in phases 1..3 → phase 4; else Blade Mode (`0x00B80720`); button 1 with a strong press → `0xA2`; with a light press → `0x5B` (or `0xB1` in mode 5); else the jump input (`0x00B94500`) |
| `0x00BA1AF0` | inputs `0x9F` / `0xA3` | step done → `0xA0` / `0xA4`; parry, Blade Mode, light → `0x5B` / `0xB1`, else the jump input |
| `0x00BA5D30` | input `0x40` | pick object (`0x00B8FE40`, 180°); in sub 2 (or sub 1 past `+0x924`) a jump press or `+0x40CC` with the stick → message `0x80003` to it; `0x41` when it is not the list's last, else `0x43` |

### `0x00BA5E90`–`0x00BAD050`: carried objects, QTE exit, parkour state enters / exits

Parkour states keep the free-run turn parameters in `+0x417C` (max angle, rad) / `+0x4180` (rate) / `+0x4184`, saving them to `+0x4188..+0x4190` on enter and restoring them on exit; `+0x4170` = 1 marks a parkour move in progress; `proxy +0x104` = 1 turns the proxy's collision off (cleared on exit). Units: `0x2C` `60C7`, `0x30` `60B0`, `0x52` `6800`, `0xA8` `6060`, `0xA9` `6110`, `0xAB` `6062`, `0xAD` / `0xAF` / `0xB1` `60A0` / `60A2` / `60A5`, `0xB3` `6080`, `0xCA` / `0xCB` / `0xCC` `6025` / `6020` / `6021`, `0xD6` `6611`.

| Address | What | Notes |
|---|---|---|
| `0x00BA5E90` | carried object swing (`0x00BEC5A0`) | 300-frame timer `+0xDCC`; target (0, 0.3, 2.3) in the carrier's frame, root turned toward it (`0x00B90310`, 0.1 / 4°), moved at `+0xDC4` × 0.3 per unit time; when farther than 0.3 + step: the object placed at the carry matrix `+0xB90` (`vtable +0x18C`), yaw from it; else released; timer out → action 1 sub 4 |
| `0x00BA65D0` | `cPl0000SaiWeapon` slot 105: grab hit | with `+0x988`: stores the hit record (`+0xD30..+0xD4C`), `+0xBD0` = 1; flag 0x8000 → action 1 sub 4 when in action 1 / 2; flag 1 → the hit enemy attached: carry matrix from the hit point, the root turned to face it, `0x00B80760` |
| `0x00BA6810` | QTE exit (enemy code) | proxy re-enabled (flag), `vtable +0x388(0)`, `DAT_01BEA060 &= ~0x2000000`, `0x00B90990`, velocities 0; unless `0x00D467A0` with `+0x53F0` bit 19: the QTE safety casts `0x00B89A20` / `0x00B89850`; SE "core_se_btl_qte_out" |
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
| `0x00BAF730` | OvercomeBridge execute | velocities 0; yaw toward the bridge point (`+0xCC` record `+0x50`); phase 0: direction to `+0x40`, object `0xF0033` told (`vtable +200(0)`), collision back when `0x00A54A60(time)`, path follow `0x00A581B0(…, 0.3, time)` moved through `vtable +0x6C` |
| `0x00BAF9C0` | Overcome container / missile jump set-up (`0x00BAFC00`, `0x00BCC000`) | `+0x34` = 0; unit `0xB7` when the target is not ahead (dot ≤ ε) else `0xB8`; speed 0.5 on layer 0; jump height `+0x30` = 2 × (target y − y), at least 4; `0x00A937E0` |
| `0x00BAFC00`, `0x00BAFCD0` | OvercomeContainer enter / exit | collision off, turn params saved, proxy off (`0x008E6C60(0)`), `0x00BAF9C0`; exit restores, proxy on, `0x00A93820` unless the request was 0x1E |
| `0x00BAFDA0` | OvercomeEnemy (kind `0x20010`) set-up | `+0x40` = 1, `+0x44` = 1.6 / `kBaseHeightOfMiddleObstacle`, `0xA8` then `0xAB`, collision off |
| `0x00BAFE60` | its slot 6 | with `+0x4C` and a request: ground within 0.36 / grounded → Landing 100 |
| `0x00BAFF00` | OvercomeEnemy (kind `0x20030`) set-up | collision off, proxy off, turn params saved; the enemy's bone 7 height above Raiden → `+0x58`; unit `0xB5` at speed 0.25 |
| `0x00BB0030` | its update (`0x00BCC1F0`) | yaw toward bone 7; after `0xB5` (`+0x5C` = 1): proxy on, `0x56`, the enemy accepting message 0x24 is told and Raiden attached (`0x00B7B380`); Raiden follows bone 7 (`vtable +0x6C` / `+0x88`); pad bit 0x40 steps `0x56` → `0x57` → `0x58` → `0x59`; `0x59` ends → Idle 100 |
| `0x00BB0220`, `0x00BB0340`, `0x00BB03A0` | OvercomeEnemy enter / slot 6 / exit | `+0x5088` = 1, `+0x4170` = 1, turn params saved, the enemy from record `+0xC30`; kind `0x20010` → `0x00BAFDA0`, `0x20030` → `0x00BAFF00`; exit restores, proxy on |
| `0x00BB0460` | OvercomeMissile enter | collision off, turn params saved, the missile from record `+0xB50`; target = its position + 0.5 m; `0xB7` / `0xB8` by side; launch `0x00D83250(6 m, radius + 3 m, |g|)` |

### `0x00BB0730`–`0x00BB4850`: Overcome exits, slips, TwoStageJump, Uneven, wall grabs, Zangeki exits, event-QTE set-ups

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
| `0x00BB2BC0` | ZangekiCut exit | the time scales back (`0x00E35DE0`, 0.05) from `+0x34` / `+0x38`; parked hit stop restored (`+0x7C`); work `+0x2F8` / `+0x3E4` = 0; the four slot listeners (`+0x1F4` / `+0x1F8` / `+0x1FC` / `+0x200`, events 0x13 / 0x14 / 0x1D / 0x12) unregistered (`0x00D8A1D0`) and freed; the cut-plane globals `DAT_01D61850..DAT_01D6192C` reset (`_DAT_01D61928` = 10) |
| `0x00BB2E30` | ZangekiDatsuJump exit | `+0x3C` = −1, `DAT_01DC08BC` / `DAT_01DC08D4` = 0, work `+0x2F4` = 0, `DAT_01BEA060 &= ~0x2000400`, `0x00DA8810(0)`, shake off; the held enemy re-parented (`0x0093BDD0`) and its effect `0x6F` off; `0x00DA0D70` |
| `0x00BB3420` | ZangekiDatsuShort exit | time scale back (10), as above, `DAT_01BEA060 &= ~0x400`, proxy layer 6, proxy on, collision back, work `+0x188` = 0, proxy teleported to Raiden, `vtable +0x314`, velocities (0, 0, 0, 1), work `+0x3EC` = 0 |
| `0x00BB35C0`, `0x00BB3640`, `0x00BB37C0`, `0x00BB38D0`, `0x00BB3B50`, `0x00BB3CA0`, `0x00BB3E30`, `0x00BB3F80`, `0x00BB40F0`, `0x00BB4240`, `0x00BB4470`, `0x00BB4700`, `0x00BB4850`, `0x00BB3700`, `0x00BB39D0`, `0x00BB3A90`, `0x00BB43B0`, `0x00BB5240`, `0x00BB55E0`, `0x00BB4560`, `0x00BB4630`, `0x00BB49C0`, `0x00BB4BA0` | per-event set-ups of the event QTE (all called from `0x00BE2090`) | each takes the event's target handle into `+0x30`, velocities 0, proxy layer `0x1F` (or 4), then places Raiden through the target's `vtable +0x7C` (log `DAT_016A2428` / `2470` / `24B8` / `2500` / `2548` when missing) and plays Raiden's event unit (`0x00AA4520`): `0x348`, `0x338` (target kind `0x20170` → `0x005CA330(1.5)`), `0x194`, `0x126`, `0x128`, `0x85`, `0x7C`; camera pitch `0x00B8BB40` (0 or −20°), shakes 10 / 30; work `+0x5D4` = 1; `0x00BB3640` keeps `+0x91C`, bone `0x720`, `_DAT_01BEA9A0` = 1; `0x00BB37C0` stores Raiden's position in work `+0x360`; `0x00BB38D0` the target's id `+0x1DC`; the `0x00BB3700` group only turns the effect off, keeps the handle, zeroes the velocity, proxy layer `0x1F`; the `0x00BB4560` group also keeps the yaw in `+0x1B4` |

### `0x00BB4C70`–`0x00BBB050`: event-QTE set-ups (cont.), Zangeki exits, parkour helpers, the Blade Mode slash blend

The class `DAT_01B35260` is the Blade Mode camera (`0x005CA1A0` / `0x005CA1F0` / `0x005CA220` / `0x005CA2A0` / `0x005CA330` set its mode, up, angles, look and a time value).

| Address | What | Notes |
|---|---|---|
| `0x00BB4C70`, `0x00BB4D80`, `0x00BB4F80`, `0x00BB50E0`, `0x00BB5300`, `0x00BB53D0`, `0x00BB5510` | more event-QTE set-ups (`0x00BE2090`) | the target handle, velocities 0, proxy layer `0x1F`; Blade Mode camera value 2 / 20 (with up (0, 1, 0), pitch −5°, also kept in work `+0x3A0..+0x3BC`; Raiden drawn `+0xB74` = 1 and the target attached on bone `0x700`) / 7 (time scale and shake off, `0x00DC1270(0,0)`); facing the target through its `vtable +0x7C`; `+0x64` = 20°, or 10° with `+0x60` = −17° |
| `0x00BB56A0` | ZangekiDatsu… release (`0x00C05F10`) | sound off (`0x00E22F10(0)`); without the target or with its `+0x87C`: hit stop off, proxy layer 6 and on, radius 0.35, heights 1.5 / 1.8, teleported, Fall (0xB, 100) requested, work `+0x324` = `+0x328`, `+0x32C` = 1 |
| `0x00BB5830` | Blade Mode camera follow (the cut states) | from the root matrix's angles: a camera position 1.5 m along the view on work `+0x374` (halved for state 0x1D), rotated by the cut angle; the target camera's `vtable +0x6C` / `+0x88` get the position / angles |
| `0x00BB5E40` | ZangekiHold exit | restores the slowed groups (`0x00E35DE0`): `+0x3C` (10, or `0x00808650` in state 0xC with `+0x40C8` = 8), `+0x40` (0), `+0x44` (10); all −1 |
| `0x00BB60C3`, `0x00BB6273`, `0x00BB6433`, `0x00BB65F3`, `0x00BB67B3` | button-cut direction cases (switch at `0x00BB60B0`..) | the cutter object (`0x20600`) plays `0xF2` / `0xF4` / `0xF6` / `0xF3` / `0xF5` (speed from the class `DAT_01B351A0` when present, `0x0059FA90`); work `+0x3F8` (cut angle) = 0 / 315 / 270 / 45 / 90 degrees, `+0x2F8` = 1 |
| `0x00BB6A70` | ZangekiIdle exit | with `+0x40C8` = 8 the slowed group `+0x34` restored (10) |
| `0x00BB6B30` | ZangekiIntercept exit | `+0x40C8` = 0, hit stop 0, work `+0x2FC` = 0, Blade Mode camera value 1; with `+0x38` `0x005EDC60(3.0)` on work `+0x38C` / `+0x390` |
| `0x00BB8640`, `0x00BB88D0` | ZangekiTate / ZangekiYoko exit | time groups back (0.05), work `+0x3C0` = 0, `+0x314` (Tate) / `+0x30C` (Yoko) = 1, `+0x2F8` = 0, parked hit stop restored, `+0x3E4` = 0, the four slot listeners freed, action 0 for the two targets |
| `0x00BB91F0` | parkour early end | collision back; no ground within 0.36 and not grounded → FreeFall (0xE, 100) with the node's velocity copied from `+0x560`; else Landing (0x13, 100) |
| `0x00BB92F0` | WallPop pre-move (from `0x00BD3620`) | collision off, velocity 0, moved (0, 0, wall distance − 0.75 (0.5 with `+0x41E0`)) along the facing (`0x00A8BDD0`, `vtable +0x70`), layer-0 root flag 0x80 |
| `0x00BB93E0` | WallEdgeGrabFromOver pre-move | moved (0, wall height − `kAbosrbHeightOfWallEdgeGrabFromOver`, distance − `kAbsorbDistance…FromOver`) |
| `0x00BB94D0` | WallEdgeGrabFromBelow pre-move | the same with the `…FromBelow` constants |
| `0x00BB9840`, `0x00BB98C0` | 16-byte ring list: drop the oldest / push with drop when full | (`+0x178` list; `vtable +8` push) |
| `0x00BB9B10` | Blade Mode slash blend (`0x00BD3AF0`) | "AirSlash" (air) or "GroundSlash" blend set (`0x00A9F560`, 0.05) of ten units at the cut angles 1°, 0°, 45°, 90°, 135°, 180°, −179°, −135°, −90°, −45°: air `0x124`, `0x11C`, `0x121`, `0x11E`, `0x11F`, `0x123`, `0x11B`, `0x122`, `0x11D`, `0x120`; ground `0xFA`, `0xF2`, `0xF7`, `0xF4`, `0xF5`, `0xF9`, `0xF1`, `0xF8`, `0xF3`, `0xF6`; the blend input = (cut angle + 90°) in degrees, wrapped, nudged off 0 to 1, and to ±180 near the seam (±160°..±180°) |
| `0x00BBB050` | Blade Mode camera on the target (Chance) | from the root's angles: look offset (0, height × 1.35 above Raiden) at yaw (cut angle + 90°) and distance work `+0x374` (or the event's `_DAT_01D618B4` / `_DAT_01D618B8` with `+0x568`); `0x005CA2A0`; camera `+0x8D0` = 1, `+0x8D4` = 10; mode 1 unless work `+0x528` |

### `0x00BBBEF0`–`0x00BBE290`: Blade Mode slow, cut plane, model set-up, Pl0000 post-update, attack collisions

| Address | What | Notes |
|---|---|---|
| `0x00BBBEF0` | Blade Mode time slow (from the cut states) | parks the hit stop (`0x00B8BCD0`), then `0x00B85350(60 frames, 0.01, b, 0, 1, 0.3)` (50 / 0.025 with the flag); b = work `+0x5D0` on the ground outside state 0x13, else the same 0.01; `+0x3428` / `+0x342C` = 0; work `+0x5CC` = the time |
| `0x00BBC000` | wake cuttable props (`0x00BF89B0`, `0x00BF1190`) | objects of kind `0xF0086` / `0xF0087` / `0xF0089` within work `+0x574` of Raiden → `0x00C5BC40(obj, 1)` |
| `0x00BBC390` | the cut plane matrix | Raiden's root (pitch from `0x00DDBAA0`), rotated about X by work `+0x3B0` + `+0x374` and about Z, centred 1.35 + `+0x3A4` up along it; stored in `DAT_01D61860..` (16 floats) and sent to `0x005EE3D0`; the slashed target's `+0x8D8` from work `+0x38C` / `+0x390` |
| `0x00BBC5F0`, `0x00BBC680` | special-cut tests | 1 / 2 when `+0x40C8` is 8 or 0x12 or the work state `+0x330` is 3..5 |
| `0x00BBC710`, `0x00BBC780` | `+0x40C8` is 8 or 0x12 | |
| `0x00BBC7F0` | Zangeki state enter hook | `DAT_01DC08BC` = 0 unless the request is 0x32 / 0x33 (Datsu) |
| `0x00BBC8F0` | with `+0x40C8` = 8 the work's `+0xE8`, else 1 | |
| `0x00BBC960` | level Raiden | rotation = (0, yaw, 0) |
| `0x00BBCC50` | call `vtable +8` up to n times while it succeeds | |
| `0x00BBCD20` | erase from a 0x20-byte array | |
| `0x00BBCE40` | typed read (`0x00BC9930`) | a per-type id registered once (`DAT_01884314` counter), `vtable +0x10` / `0x00D83770` / `+0x14` |
| `0x00BBCEE0` | `Pl0000` slot 17: tear-down | Blade Mode work flag `+0x5DC`, `0x00B8A040(1)`; frees the casts `+0x26A8`, the listeners `+0x41A0` / `+0x41A4` (events 0xE / 0x11), `+0x5090`, the constants `+0x40D4`, the arrays (`+0x1058`, `+0x67C`, `+0x2BE0`, `+0x2C4C`, `+0x1044`, `+0x3820`, `+0x2850`, `+0x297C`, `+0xF68`), `+0x7B0`, `+0x5070`; globals `DAT_01BE8E54` / `58` cleared; light scales 1 (`0x00E03A70`); `DAT_01BEA090 &= ~0x40` |
| `0x00BBD320` | model set-up (`0x00C02660`) | from the costume table `DAT_01BEA01C` (`[0]` body, `[1]` hair, `[2]` helmet, `[3]` sheath, `[4]` face) and `DAT_01BE9FF4` (blade): "Pl0010_Hair" (slots 0 / 1, bones 4 / 5), "_dam1" / "_dam2" meshes hidden for body `0x10100` / hair `0x10101`, "Pl0010_Helmet" (slot 2, bone 5; `0x10104` mode 5, `0x110A4` bones 5 + 4 and `0x00A0B9D0(−0.1)`), "Pl0010_Sheath" (slot 3, bone `0x710`, `0x711` for `DAT_01BEA024` = 0xE, "connect" hidden), "Pl0010_Blade" on the sheath bone `0x700`, sub-weapon 2 (`0x00B949B0`), "Pl0100_FACE" (slots 8..10 bones 3..5, and 0xB..0xD for `0x10106`; hides the body's face mesh and "eye_blow"); saya_arm hidden under `DAT_01BEA090` bit 31 |
| `0x00BBDC50` | instant-death hits (`0x00C04430`) | any hit record (0x150 each) with `+0x8C` bit 2 and no `+0x4E4`: death action `0xDA` (or, with `+0x3EE0`, life −1 and action `0x3C`); life `+0x870` = 0 |
| `0x00BBDEC0` | `Pl0000` slot 21: post-update | with `+0x3BB8` (not locked on, not action `0x47`): a proxy sweep (`0x008EAF70`) from the last position; blocked → velocity y −0.3, teleport, a 2 m down sweep snaps y; the tunnelling guard `0x00B84BF0`; the held enemy follows Raiden (button `0x2F`) or keeps the grab points (`+0x3E24..`, `+0x3E50..`); `0x00A9D3E0`; frame displacement `+0x560` = pos − `+0x540`; Blade Mode work update (`0x00D82A20`); the free-run analyzer `0x00B95B30` unless `vtable +0x32C`; `vtable +0x5C` when buttons `0x25` / `0x1A` (debug, `0x00F96440`) |
| `0x00BBE290` | `Pl0000` slot 74: attack collisions | for each attack entry of the current motions (`0x00A96130` / `0x00A9D9A0`): bone matrix (mirrored when `0x00E3A1E0`), the entry's offset / rotation (X, Y, Z) / length (`+0x14`), shape by type (`+3`: 7..0xC capsules / boxes); creates the collision through `vtable +0x130`, ids `+0x80` / `+0x82`, yaw; type 3 entries feed the existing slash records (`+0x378`: matrix `+0xA0`, `+0xE0`..`+0xF0`, `+0x94` = 1) unless weapon 4 / 8 rules |

### `0x00BBED70`–`0x00BC8DE0`: idle-ish inputs, Blade Mode energy, effect zones, multipliers, paths

Blade Mode energy: cells at `+0x3820` (0x18 bytes: `+0` / `+4` energy, `+8` / `+0xC` capacity, `+0x10` / `+0x14` locked), count `+0x3828`; with `DAT_01BEA090` bit 31 a single gauge `+0x3830` (capacity `+0x3834`).

| Address | What | Notes |
|---|---|---|
| `0x00BBED70` | input of action 1 | forced event → `0x21`; Blade Mode; a light press (or its buffer) → `0x78`; else the jump input, then the stick: run (`3`) past 900 unless `0x00416D50(7 / 0x1B)`, else walk (`2`) |
| `0x00BC0180` | input of action 10 | `vtable +0x3F0`; Blade Mode; parry; `0x00B86B00(1,1,1,1)`; the wall action `0x00B95E80` = 5 with `+0x4194` ≤ 0 → free run |
| `0x00BC15F0` | input `0xC5` | after phase 0: button 0 → jump input, else parry |
| `0x00BC1D10` | input `0xDC` | no held handle → `vtable +0x388(0)`; button 0 → jump input |
| `0x00BC2BD0` | energy HUD (`0x00AA2060`, `0x00BF2740`, `0x00D426F0`) | with `+0x3B98`: each cell to the HUD (`0x00CB7A60`), count `0x00CB7A40`, `_DAT_01DC088C` = `+0x33E0`; the single-gauge mode sends life / energy (`0x00CB8BF0`) |
| `0x00BC2E10` | refill energy | every cell's energy = its capacity (with the flag also unlocked); life `+0x870` = base `+0x874` + manager `vtable +0x98` × `+0x1E40` (max-life upgrades); `+0x3830` = `+0x3834` |
| `0x00BC2F00` | total capacity | (or only unlocked cells) |
| `0x00BC3000` | drain energy by x | not with `DAT_01BEA090 & 2`, `+0x13E4` bit 2 or `DAT_01BEA010 % 4` = 2; `+0x383C` = `+0x3398`; from the last unlocked non-empty cell backwards; regen delay `+0x3838` = 600 |
| `0x00BC3100` | set energy to x | fills the unlocked cells in order |
| `0x00BC31D0` | drain unless `DAT_01BEA090 & 2` or `+0x3854` > 0 | |
| `0x00BC3230` | energy full | sum ≥ capacity |
| `0x00BC32B0` | at most one cell in use and cell 0 partly filled | false in the single-gauge mode |
| `0x00BC3370` | `Pl0000` slot 209: special allowed | none of `DAT_01BEA060` `0x2000000` / `0x40000000` / `0x8000000` / `0x20000000`, `DAT_01BEA070 & 0x200000`; not mode 2 in Blade Mode; energy full |
| `0x00BC33F0`, `0x00BC3470` | `Pl0000` slots 247 / 248: effect at Raiden | effect id (`0x004039A0`), the model registered for it (`0x00E03080`), kind `0x10010` (`0x00A8C8B0`); 248 with a colour (`0x00DFFB20`) |
| `0x00BC34F0` | effect `0x82` at Raiden | |
| `0x00BC3690` | effect zones and mash-out (`0x00AA2060`, `0x00BF2740`) | zones (`+0x297C`, 0x20 each: centre, radius `+0x10`, timer `+0x14` −= dt (−1 with `DAT_01BEA060` `0x40000000` / `0x8000000`), kind `+0x1C`): inside a kind-0 zone → effect `0x55` (`+0x2990`), leaving it fades (90); kind 1 → effect `0x58` (`+0x2A40`), leaving stops "wp1040_se_grenade_kirakira_stop"; with `+0x2BA8`: timer `+0x2BAC` −= dt; `+0x2BB0` −= dt + 5 per button pressed (`+0xCFC`, `+0x2600`); at 0 with no `+0x4E4` → `vtable +0x30C(1,0)` (6 more), life ≤ 0 → `vtable +0x38C` |
| `0x00BC39F0`, `0x00BC3B00` | add an effect zone of kind 0 / 1 (enemy / weapon code) | under the `+0xBC0` lock; capacity `+0x2980` |
| `0x00BC3C20` | point inside the zones (radius + margin) → kind 0 / kind 1 flags | |
| `0x00BC3DC0` | glow effect machine (`0x00AA2060`, `0x00BF2740`) | phase byte `+0x39E8`: start, effect 7 with its colour `+0x39F0`, value `+0x39EC` += 3.2 × time to 300 (or to 100 while in Blade Mode), hold 30, fade by `0x00E049B0`; writes `+0x3A4C` / `+0x3A50`, flag `+0x3A58 \|= 0x10` |
| `0x00BC3FA0` | input `0x46` | with work `+0x32C`: cleared, `0x00B95140` |
| `0x00BC44D0` | `Pl0000` slot 245: deflect window | hit list `+0x2BE0` (0x150 records); while `+0x2C04` > 0 (counted down, layer 3 on at start / off at the end): every record not of kind 0, 1, 2, 0x1B0, 0x147 is deflected via `vtable +0x198(attacker, record, 0x2000)`; not with `DAT_01BEA060 & 0x2000000` |
| `0x00BC4610` | handle in the list `+0x1044` | |
| `0x00BC4C20` | `Pl0000` slot 236: attack multiplier | weapon upgrade byte 2 (table `+0x1438`, weapon 8 `+0x17F8`), × `+0x3410` unless energy cell 0 is full, × the difficulty / mode tables `+0x1CA8` / `+0x1DFC` |
| `0x00BC6E00` | arc path between two points (jumps onto targets) | 7 points: start, ⅙ steps, apex at the middle lifted by min(distance / 3, 2) m (halved when the end is > 5 m lower), end; `0x00A5E090` |
| `0x00BC89D0` | effect helper | id at the handle, colour, kind `+0x4B0` |
| `0x00BC8A30` | blade contact (`0x00BDC0F0`) | the cast `+0xDD4`'s first hit body (`+0xDD8` = 1): material `0x00915990(9)`; in action 1 before phase 4 sparks `0x14B` (`0x14C` on materials 8 / 0x10); then a 0.05 m cast "`DAT_016A2684`" (mask `0x3FF001B`) from Raiden to the model root |
| `0x00BC8C50` | pick-up prompt / effect by kind (`0x00C05D50`) | when free (`0x00B80840`) and `0x00C15520`: kind 1 → HUD `0x4000000`, 2 / 6 / 7 → 2, 3 → `0x102`, 4 / 5 with `+0xF54` → hit stop (`+0x33B8` or 90 frames, scales `+0x33B0` / `+0x33B4`), 8 (energy full, unless `0x00416D50(0x20)`) / 9 → 10, else `0x2800000` (`0x00CBC8F0`) |
| `0x00BC8DE0` | `Pl0000` slot 228: nearby marked enemy | when free: the nearest (`0x00C4E230`, 10 m) whose `+0x814` < 4 gets effect `0xF2` (`+0x12C0`) and is kept 30 frames (`+0x12B4` / `+0x12B8`); `+0xBB4` = 3 while one is kept; else cleared, `0x00EAA6E0(10)` |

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
| `0x00BCB5B0` | OvercomeBridge post | `0xDA` ends → collision back; on the path's end (`0x00A54A60`) landed flag; `0xD8` ends: three `0x20190` objects told (`0x004FEDE0` 2 / 4 / 6), object `0xF0035`'s "_hide" meshes hidden and "_appear" shown, flags `0x11B` / `0x114`, `DAT_01BEA090 &= ~0x20000`; `+0x38` > 3 → `0xDB`, else `0xDC` with `0x00C420C0(80)`; `0xDB` frame 30 rumble (2, 2, 15); near its end: "BridgeRun" blend set, camera / object set-up (−278..−262), effect `DAT_01641BDC`, flag `0x11C`, `+0x53E0` = 1, `+0xB74` = 1, then Dash (stick pushed in free run) or Idle at 100; once landed (not in `0xD8` / `0xDB` / `0xDC`): path follow, layers 8 / 9 off, screen `0x00E01D00(10)`, flags `0x100` / `0x11C`, `0xD8` with collision off, rotation (0, 90°, 0), object `0xF0034`, `0x40001` plays `0xA102`, nearby `0xE0084..0xE0086` objects (x ≤ 280) removed; in `0xD8` from frame 90 rumble (0.6, 0.6, 90), and a pad-bit 0x80 counter `+0x38` += 60 × `0x00A93060`, `DAT_01BEA090 \|= 0x20000` |
| `0x00BCC000` | OvercomeContainer post | after `0xB7` / `0xB8` / `0xB5` started: the next container from `0x00C1BD10 → +4(…, 30 m)` (`+0xC4..+0xCC`); found → `0x00BAF9C0` again, none → `0x00BB91F0` |
| `0x00BCC150`, `0x00BCC1F0` | OvercomeEnemy post (kind `0x20010` / `0x20030` → `0x00BB0030`) | the unit `+0x30` ends with `+0x48` → `+0x4C` = 1, `0x00BB90C0` or velocity |
| `0x00BCC260` | OvercomeMissile post | `0xB7` / `0xB8` → `+0x74` = 1; may-land: ground near → Landing 100 (and the missile state 0x20 at 150 when the kind is 0x16); with `+0x74` the end check |
| `0x00BCC3A0`, `0x00BCC490` | QuickDash execute / post | velocities 0, turn 0.3 / 30°, stick yaw; FreeFall when no ground; parkour 100; post: stick pushed with the free-run button and `0x39` at frame 20 or ended → dash (100); `0x39` ended otherwise → `+0x5080` = 1 |
| `0x00BCC900` | Sliding post | `0x2C` ends → `0x2D` (`+0x34` = 1); `0x2F` / `0x2E` ends → dash / idle (25) or FreeFall; with the ledge record: layer `0x2F` (or `0x2E` when `0x00B7E4F0`), and the parkour kind's state (0x11 → 0xC) at 100 |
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
| `0x00BCF3E0`, `0x00BD1D40` | Blade Mode camera by the right stick (cut states; `0x00BFFF20`) | angles `+0x60` / `+0x64` (or `+0xF4` / `+0xF8`) −= stick (`0x00DA7570` / `0x00DA7500`) × 2e-5 (x inverted in state 0xF), clamped to ± limits (degrees; 30 → the context's `+0x108` / `+0x104`), 0 when the axis is off (then 0.0001); the camera 1.5 m back along the view, rotated by the angles; camera `vtable +0x6C` / `+0x88` |
| `0x00BCFB70` | ZangekiIntercept init | `+0x40C8` = 0x14; SP BGM; slow `0x00BBC0E0(0.1, 180, 1, 0.1)`, `0x00BBC2A0`; child `0x43`; context `+0x2FC` = 0; `+0x34` = 0, timer `+0x30` = 300, `+0x38` = 0 |
| `0x00BCFC90` | ZangekiIntercept enter | object `0x201A0` present → `+0x38` = 1, blade effects length 5; object `0x20020` → blade length 0.9 × its distance (3 m ahead when missing); the context's `+0x190` reset; effect 1 at Raiden, models registered |
| `0x00BCFF40` | ZangekiOnParts enter | from the target's part bone (`+0x408`) frame: the part points (`+0x410..` / `+0x450..`) in world (`+0x70`, `+0xB0`), the part's facing `+0xA4` / `+0x84`, Raiden's position / angles kept, part length `+0xDC`; target `0x20200` → BGM state 2, `0x2020A` → 3 (RAY parts SP BGMs); effect 1, `+0x160` = 35 |
| `0x00BD0590` | ZangekiOnParts exit | `+0x40C8` = 0, hit stop off, `DAT_01DC08BC` / `D4` = 0, context `+0x2FC` / `+0x300` = 0, `DAT_01BEA060 &= ~0x2000400`, cut globals `_DAT_01D61A90..` reset, proxy on (layer 6), the target's part link cleared (`0x009FDDE0`), `DAT_01D61A88` = 0, context `+0x4A0` = 0 |
| `0x00BD3340` | `StateMachineContextPl0010` destructor | frees its lists (`+0x348`, `+0x594`, `+0x5A8`, `+0x5BC`, `+0x4AC`), the attached objects, back to `StateMachineContext` |

### `0x00BD3620`–`0x00BD7640`: wall requests, parkour foot effects, Blade Mode targets / units / huge cuts / aim

| Address | What | Notes |
|---|---|---|
| `0x00BD3620` | wall state request (Low / MiddleOverJump executes, the high jumps at `0xB5` frame 8, the grabs, …) | with the free-run button held: `0x00B8B920` → WallEdgeGrabFromOver `0x2E`, else `0x00B8B9C0` → FromBelow `0x2D`, else `0x00B8B840` → WallPop `0x2F`, at the given priority; then, if the node's request (`+0x24`) is one of them, its pre-move (`0x00BB92F0` / `0x00BB93E0` / `0x00BB94D0`) |
| `0x00BD3730`, `0x00BD3910` | parkour foot effects while the run button is held | foot contact flags `+0x59C` / `+0x5A0` (and `+0x594` / `+0x598`): the given effects attached to the motion (`0x004039A0`, `0x00A963E0`) |
| `0x00BD37F0`, `0x00BD39D0` | the same placed at the contact points | `+0x5D0` / `+0x5E0` (and `+0x5B0` / `+0x5C0`) |
| `0x00BD5D10` | Blade Mode cut-target gather (`0x00BE6620`, `0x00BF0530`, `0x00BEF4C0`) | over the enemy list (`0x00C1C880`): alive, not flagged (`+0x28` bit 1), not the excluded one, of the cuttable class `DAT_01BE9CA8`, with `+0x910`, within 3 m in height (unless the flag; or above Raiden), its cut point (`vtable +0x204`) within the radius of the root and within ±limit of the yaw → added to the context list `+0x344` (`0x00878130`); `+0x350` reset first |
| `0x00BD6530` | Blade Mode idle unit (`0x00BE4C10`) | `0xED`, or `0x141` in the air (`0x00BBC850`, unless context `+0xE4`); blend 0.1 (0 with `+0x40C8` = 8, 0.1 again in sub-states 3 / 4 / 0x13); motion speed 0 unless `0x00BBB570`; shadow scale 0 |
| `0x00BD6680` | Blade Mode ready units (`0x00BE2410`) | `0xEB`, or `0x13E` in the air; with `+0x40C8` = 8 only in sub-states 3..5 (state 1 stops a sound); the layer unit `0x143`; shadow scale 0 |
| `0x00BD6F70` | huge-cut direction (`0x00BE32A0`..`0x00BE3E30`) | with the cut button (`+0xE50`) and context `+0x500` = 0: the face buttons (`+0xCFC & 0xC0`) give a vertical / horizontal stroke rotated by the cut angle `+0x3F8`, else the stick swipe (`0x00BBB5E0` / `0x00BBBC20`, points from the list `+0x178`); the stroke's angle (degrees, +90°): within 15° of ±180 → HugeCutDown `0x37`; 90° ±30 or 45° ±30 → LeftToRight `0x39`; −135° ±30 → RightKesa `0x3A`; 135° ±30 → LeftKesa `0x38`; −90° / −45° ±30 → RightToLeft `0x3B` (priority 100) |
| `0x00BD7600` | target camera unless context `+0x2F4` | `0x00BBB050` |
| `0x00BD7640` | Blade Mode aim (`0x00BE5120`) | unless context `+0xEC`: target point `+0x550` cleared; the cut lists by reach (`+0x574` × 1.2, 45°; × 30 for the third): `0x00C4D770` → `+0x590`, `0x00C58B60` → `+0x5A4`, `0x00C58E90` → `+0x5B8`; camera pitch from `_DAT_01BEA3B0` (−40°..35°), yaw `_DAT_01BEA3B4` + π − 10°; outside `DAT_01BEA094 & 0x200000`: the target point from (in order) the held lock-on target within reach (its bone `+0x6C4` offset, the chest 1.35 m ahead, or a ray on its body `0x00A866A0`), the three lists, the nearest cuttable (`0x00C25110`, 60°); kind `0x20120` uses Raiden's root; within 4 m on the ground Raiden steps to reach × 0.8 (casts "zangekiReadyPosCheck1" / "2", layer `0xFFFF0006`) through `vtable +0x6C`; context `+0x378` = yaw to the point; camera pitch `0x00B8BB40` (− angle, +10° …); the RAY part targets `0x20200` / `0x2020A` keep the camera yaw; `0x2070A` with `0x00A8CBE0(0x20016)` lowers the pitch 20° |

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
| `0x00BDA1B0` | add energy | not in Blade Mode; × `+0x3388`, × `+0x3414` unless cell 0 is full; `0x00BDA060` under the `+0xBC0` lock |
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
| `0x00BDF960` | MiddleWallPop execute | velocities 0, foot effects |
| `0x00BDFA10` | OvercomeBridge exit | collision back, `vtable +0xD0` / `+0xD4` / `+200` (1), turn params restored, `+0x416C` = 0, path freed (`0x00A5DCC0(0)`), `DAT_01BEA070 &= ~0x80000`, `DAT_01BEA090 &= ~0x20000`, `DAT_01BEA060 &= ~0x8000000` |
| `0x00BDFB70` | OvercomeContainer execute | velocities 0; faces the container point (`+0xC4 → +0x50`); vertical speed `vtable +0x74`(cos(motion t / length) × jump height `+0x30` × 0.1), steps toward it (`vtable +0x70`) |
| `0x00BDFDF0`, `0x00BE0090`, `0x00BE02E0` | OvercomeEnemy execute (kinds `0x20010` / `0x20030`) | `0x20010`: `0xA8` ends → `0xAA` scaled (1, `+0x44`, 1); `0xAA` ends → `+0x48` = 1, unit `+0x30` (`0x4C` with `+0x34`), the enemy accepting 0x24 is told and Raiden attached, slow 25 frames at 0.2 (`+0xBB4` = 25); in `0xAB`: turn params `+0x170` / `+0x174`, stick yaw, with `+0x34` → `0x4C` (blend `+0x3C`, slow 25 − 60 × it); `0xAB` frame 20 wall request; `+0x54` (pad bit 0x80 in `0xAB`) at frame 15 → `+0x508C` = 1; `0x20030`: faces bone 7, vertical speed from cos(motion t) × `+0x58` × 0.1, steps toward it |
| `0x00BE03C0` | OvercomeMissile execute | faces the target (`+0x60`); velocities 0; the missile's action ≥ 3 or gone → may land; moves toward its position + 0.5 m spread over the motion's remaining frames (`vtable +0x70`); descending → may land |
| `0x00BE0670` | OvercomeTrainToTrain execute | as the container one toward the train point |
| `0x00BE0D50` | TwoStageJump execute | velocities 0, turn params `+0x170` / `+0x174`, stick yaw, foot effects |
| `0x00BE0E30` | UnevenCliffOverJump execute | `0x9E` ends → `0x9F` (speed `+0x50`, scale (1, `+0x44`, `+0x48`), collision off); `0x9F` ends → `+0x34` (`0xA2` with `+0x38`); the last unit ends → end check; in `0xA0` from frame 20 ground ≤ 0.36 / 0.25 or grounded → Landing 50; in `0xA0` frames 0..5 with `+0x4C` > 0.35 and a parkour kind (not 0xC) → `+0x38` / `+0x3C` = 1, its rate kept; in `0xA0` / `0xA1`: turn params, stick yaw, `+0x38` → `0xA2` at that rate; `+0x38` = stick released or `+0x3C`; wall request (100) outside `0x9E` / `0x9F` or at their first 5 frames |
| `0x00BE11B0`, `0x00BE1300` | WallEdgeGrab From Below / Over execute | velocities 0; `+0x3C` = 1 when a gap-jump record (`+0x94` / `+0x24` of the analyzer) is in range; during `0xC5` / `0xC4` and `0xC6` frames 0..21: `+0x34` = stick released ∨ `+0x3C`; when `0xC6` / `0xC7` ends → wall request (100); foot effects |
| `0x00BE1450` | WallPop execute | velocities 0, stick yaw, foot effects |
| `0x00BE5120` | Zangeki (Blade Mode root) enter | first entry: the aim `0x00BD7640`; context `+0x504` = 1 (also when the right stick `+0x3BD4` / `+0x3BD8` × 0.001 is past 0.1), `+0x508` = 30, `+0x48` = 30, `+0x3F4` = 1, `+0x564` / `+0x570` = 0; Raiden's velocity `+0x890..` cleared; with `+0x528` the camera mode 0 |
| `0x00BE6600` | `StateMachineContextPl0010` scalar destructor | |
| `0x00BE6CC0`, `0x00BE6D80` | shared buffer release / allocate n × 0x70 (`0x00BF25D0`, `0x00BF1BA0`) | ref-counted allocator |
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
| `0x00BEC070` | RAY missile run: next missile (`0x00BF6B80`, `0x00BF6DA0`, `0x00BF6FB0`, the dispatcher) | lock-on parts of `+0x3EFC` within 60° / 12 m (`0x00C58840`), at least 3 m away horizontally and less than 15 m up, alive (`0x00C15090`), not the current one, with a clear 0.3 m cast "Ray Missile Run" (layer 0x1D): an arc path to it (`0x00BC6E00`) and its handle kept; with the flag and none found, 88° / 45 m (≥ 2 m, < 30 m up) without the cast |

### `0x00BEC5A0`–`0x00BF2CC0`: the thrown weapon's update, QTE start / push-apart, the Blade Mode context set-up, Pl0000 pre / post updates

| Address | What | Notes |
|---|---|---|
| `0x00BEC5A0` | `cPl0000SaiWeapon` slot 19: update | time scale `+0xB74`, `0x00AA9D00`, `vtable +0x64`, `+0x988` = 0; by its action: 0 idle `0x00BDC120`, 1 flight `0x00BDC370`, 2 carried `0x00B90050`, 3 swing `0x00BA5E90` |
| `0x00BEE830` | QTE start (enemy / event code) | `+0x90` = 0, neutral (`0x00BE8AA0`), hit stop off, `DAT_01BEA060 \|= 0x2000000`, QTE-safety start `+0x3E60` = position, pending move 0, SE "core_se_btl_qte_in", velocities `+0x890` / `+0x1020` cleared |
| `0x00BEE8D0` | QTE pair push-apart (`0x00ABB300`, `0x00C064C0`) | with the pair data `+0x111C` and button `0x1E` (or a request `+0x1184`): a capsule between Raiden and the partner (or the stored offset `+0x1120..+0x1130`), its radius kept as the smallest seen; every overlapping body (not type 0xB) pushes Raiden (and the partner) out along the contact normal × depth (y only with `+0x1134`, limited by 1.1 m); Blade Mode context told (`0x00B89800`) |
| `0x00BF0C10` | Zangeki cut execute (from `0x00C05F10`) | `+0x1E0` reset of the context's `+0x190`; target gone or `+0x87C` → camera reset, collision back, Fall (0xB, 100), context `+0x32C` = 1, camera values 1 / up 0; else: sound stop, right-stick camera (`0x00BCF3E0`, 20° / 20°), follow camera `0x00BB5830`, `+0xCC` += 1, `vtable +0x220(2)`, the cut handler `0x00BE6620(100)`, `0x00BD5F40(5, −5)`, target camera unless `+0x2F4`, the right stick → the cut angle `+0x3F8` (atan2, kept when the stick is inside 100), held within 90°..270° |
| `0x00BF1BA0` | `StateMachineContextPl0010` constructor (`0x00C02660`, …) | the free-run info array (30 entries of 0x70), lists (`+0x348` 8 × 0x20, `+0x594` / `+0x5A8` 0xE00, `+0x5BC` 0x380), two cutters "Pl001c" (`0x1001C`) into `+0x38C` / `+0x390`, "zangekiEffectDiskDummy" (`0x40006`) and "zangekiCameraDummy" (`0x4000D`, action 1); defaults `+0x18C` = 4, `+0x184` = 180, `+0x32C` = 1, `+0x33C` = 36, `+0x340` = 185, `+0x560` = 1.6, `+0x470` / `+0x474` = 30°, `+0x5CC` = −1, `+0x5D0` = 0.3 |
| `0x00BF24F0` | Blade Mode energy drain (the cut states) | not in the single-gauge mode, Ripper Mode (`+0x3184` = 1) or `DAT_01BEA090 & 2`: drain `vtable +0x3B0` × `+0x338C` (`0x00BC3000`) |
| `0x00BF25D0` | `AllocatedArray<FreeRunActivity::Info>` destructor | |
| `0x00BF2680` | typed read (`0x00BF88F0`) | like `0x00BBCE40` with `0x00BC9930` |
| `0x00BF26F0` | `Pl0000` slot 190: instant death | not with `DAT_01BEA060 & 0x4A000400` or `+0x4E4`: neutral, action `0xDA`, `0x00B7C9C0(0)`, `vtable +0x220(10)` |
| `0x00BF2740` | `Pl0000` slot 18: pre-update | queued events `0x00B94B00`, effect zones `0x00BC3690`; (not `DAT_01BEA094 & 0x20000`) previous velocity `+0x41B0..`, stick², GroundTest `0x00B95720`, glow `0x00BC3DC0`, `+0x27C0` / `+0x27D4` = 0, energy HUD; (not `DAT_01BEA070 & 0x40000000`) area flag, `0x00B7A090`; proxy height restore (`+0x3BA0..`) toward the proxy's `+0xF8` within 0.05; `0x00AA0C90`; frame dt `+0x910` (`0x00E049B0`), `vtable +0x3D0` / `+0x3D4`; timers −= dt (`+0x2BF0`, `+0x2BF4`, `+0x3418`, `+0x10D4`, `+0x10D8`, `+0x2C3C`, `+0x31A8`, `+0x39E4`, `+0x3854`, `+0x2C10`, `+0x31A0`, `+0x31A4`, `+0x27E4`), `+0xB90` −1; accessories `0x00B8F340`; `+0x3858` cleared without `+0xE48`; regen of 1 life every 2 s (`+0x31AC`) with `0x00416D50` once `+0x31A8` runs out; button 0 → `0x00A8D280`, `+0x392C` = 0 (3 with `0x00B7A600`); quick items `0x00BE7F50`; `vtable +0x3CC` (or `0x005912B0`); `0x00B7F530`; debug screen 0x25: the D-pad edits "ninjaRunSpeedRate" `+0x53E0` / "wallRunSpeedRate" `+0x53E4` (0.01, 0.1 with button 0x2000) |
| `0x00BF2CC0` | `Pl0000` slot 20: post-motion update | `0x00B88E20`; with `+0x10E4`: the body capsule at bone 5 / yaw (`0x00901900`); with `+0x10F4` (no `DAT_01BEA060 & 0x4A000000`, proxy `+0x114`): every overlapping character body (flag 0x100 / 0x8000 rules) pushes Raiden out by 0.7 × normal × depth in the horizontal plane; `+0xBF0` → a 0.5 m down sweep snaps y; `0x00B93330`, `0x00B7AC20`, `0x00AA0CB0`; with `DAT_01BEA060 & 0x48000000` button `0x38` marks a target, pick-up `0x00B954D0`, fades `0x00BE9130`; bone positions 0x12 / 0x16 / 9 / 0xD stored with their previous values (`+0x40E0..+0x415C`); `vtable +0x128`, `0x008F3CB0` |

### `0x00BF4E00`–`0x00BF8BD0`: light-attack openers, forced actions, the event / grab message table, missile-run inputs, constants

| Address | What | Notes |
|---|---|---|
| `0x00BF4E00` | light-attack opener choice (from `0x00C059E0`) | `+0x2640` target: stick released → the nearest within 10 m (`0x00C4DF80`, attached `0x00B7B380`); pushed → 46° / 5 m, then 10 m (180° locked on), kept 30 frames (`+0x12A8`); the attack target (`0x00B86010(1)`); a 0.1 m cast "Xcombo Low Check" (layer 6) toward it: blocked by something else while the target is between radius + 2 and + 6 m → `0x66` (facing it); else: more than 3 lock-on parts within 2.5 m → `0x70`; 1-in-2 within 45° at 2.5..3.5 m → `0x6F`; behind (≥ 135°) → `0x61` (`+0xBF8` = 0, turn π); right / left 45°..135° → `0x61` sides 2 / 1 (turn ∓90°); between radius + 3 and + 6 m → `0x6F`; farther and in front → `0x62` |
| `0x00BF54E0` | forced action (enemy code) | without the flag just the action; `0xC9` / `0xCA`: random `+0x940`, yaw = `+0x27EC` + π, neutral (`0xCA` shadow 0.7); `0xCB`: `vtable +0x220(10)`, neutral; action, phase 2 |
| `0x00BF5600` | forced Blade Mode on a target (`0x00BF75D0`) | target kind `0x2020A` (RAY's part) uses the offset (310.78, 20.41, 96.59), else 0; `0x00BE8F50` |
| `0x00BF5690` | `Pl0000` slot 84: event / grab message → action | clears the QTE-safety moves; with a sender: hit stop off, leave free run, pitch 0, layers 3..8 faded, the sender held; its lock-on part (`0x00C4E710`, or its `vtable +0x210` body) becomes the forced target for 480 frames; message 0 → `0x54` (event camera set from the relative angle: 4 presets of `0x00DB84E0` / `0x00DB8520`, 40-frame `+0x3418`), 2 → `0x54` sub 4 (60), 3 → `0x56`, 4 → `0x57`, 5 → `0x58`, 6 → `0x59`, 7 → `0x5A` (60), 0xB → `0xDC`, 0xE → `0xF8`, 0xF → `0xFC`, 0x10 → `0xDF`, 0x11 → `0xFB`, 0x1A → `0xEC`, 0x1B → `0xED`, 0x1C → `0xEE`, 0x1D → `0xF2`, 0x1E / 0x1F → `0xF0` / `0xF1`, 0x20..0x23 → `0xF4`..`0xF7`, 0x25..0x27 → `0xFD`..`0xFF`, 0x28 → `0x10B`, 0x29 → `0x10B` sub 6, 0x2A → `0x10C`, 0x2D → `0xE2`, 0x31 / 0x32 → `0xE3` / `0xE4`, 0x34..0x36 → `0x10D`..`0x10F`, 0x37..0x3F → `0x110`..`0x118`, 0x40 → `0x119`, 0x41 → `0x11A`, 0x42 → `0x11B`, 0x44..0x46 → `0x102`..`0x104`, 0x49 → `0x105`, 0x4A / 0x4B / 0x4C → `0xE6` / `0xE5` / `0xE7`, 0x51 / 0x52 → `0x100` / `0x101`, 0x57 → `0x11C`, 0x58..0x5A → `0x11D`..`0x11F`, 0x5C → `0x123`, 0x5D → `0x12A`, 0x5E → `0x125`, 0x5F → `0x12C`, 0x60 → `0x12E`, 0x61 → `0x12D`, 0x62 → `0x12F`, 0x63 → placed at (−198.5, −7.11, 494.66) facing 90°, `0x130`, 0x64 → `0x131`, 0x65 → `0x137`, 0x66..0x68 → `0x139`..`0x13B`, 0x69 → `0x13C`, 0x6A → `0x13E`, 0x6B → `0x13F` (sender told 0x6B), 0x70..0x74 → `0x106`..`0x10A`, 0x75 → `0x140`, 0x76 → `0x13D`; most of them start the QTE (`0x00BEE830`); several attach Raiden to the sender |
| `0x00BF6B80` | input `0x3D` (on a RAY missile) | the next missile (`0x00BEC070(1)`); in phase 3 after 2 frames a jump press (or `+0x40CC` with the stick) → `0x3E` toward it; the current missile gone: jump held and a next one → `0x3E`, else `0x3F` (in phase `0xA15`) or the air fall `0xD5` |
| `0x00BF6DA0` | input `0x3E` (jumping between missiles) | the next missile; the current one gone but a next alive → `0x3E` again; the cast "Ray Missile Run" to the current one blocked more than 4 frames (`+0x948`) → retarget `0x3E` |
| `0x00BF88F0` | `Pl0010Constant` constructor (`0x00AC2180`, `0x00C02660`) | defaults before reading the DAT's "constant": `+0x14C` stick dead zone 300 (300² = 90000, the "pushed" threshold), `+0x150` 300, `+0x154` / `+0x158` 7, `+0x15C` 0.12, `+0x160` 0.5 (`kNeedHeightFreeFall`), `+0x164` 0.8, `+0x168` 0.1, `+0x16C` 15, `+0x170` 0.05, `+0x174` 10 |
| `0x00BF8BD0` | Zangeki cut execute (from `0x00C05F10`) | target alive: sound stop, right-stick camera 30° / 30°, camera pitch 0, cut handler (100), energy drain × 1, target camera, `0x00C5BBB0(2)`; else time scale and shake off, end → Fall (0xB, 100), `+0x32C` = 1 |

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
| 0xA | `0x00BB3A90` | `0x00BFA7C0` |
| 0xB | `0x00BB3B50` | `0x00BFAAC0` |
| 0xC | `0x00BB3CA0` | `0x00BFAE40` |
| 0xD | `0x00BB3E30` | `0x00BFB220` |
| 0xE | `0x00BB3F80` | `0x00BFB5A0` |
| 0xF | `0x00BCF2B0` | `0x00BFB920` |
| 0x10 | `0x00BB40F0` | `0x00BFBD60` |
| 0x11 | `0x00BB4240` | `0x00BFC0C0` |
| 0x12 | `0x00BB43B0` | `0x00BFC480` |
| 0x13 | `0x00BB4470` | `0x00BFC7B0` |
| 0x14 | `0x00BB4560` | `0x00BFCA80` |
| 0x15 | `0x00BB4630` | `0x00BFCE20` |
| 0x16 | `0x00BB5300` | `0x00BFF080` |
| 0x17 | `0x00BB4700` | `0x00BFD0E0` |
| 0x18 | `0x00BB4850` | `0x00BFD4B0` |
| 0x19 | `0x00BB49C0` | `0x00BFD870` |
| 0x1A | `0x00BB4BA0` | `0x00BFDF60` |
| 0x1B / 0x1C | `0x00BB4C70` | `0x00BFE2D0` |
| 0x1D | `0x00BB4D80` | `0x00BF0C10` |
| 0x1E | `0x00BB4F80` | `0x00BFE5E0` |
| 0x1F | `0x00BB50E0` | `0x00BFE970` |
| 0x20 | `0x00BB5240` | `0x00BFED00` |
| 0x21 | `0x00BB53D0` | `0x00BFF3B0` |
| 0x22 | `0x00BB5510` | (default) |
| 0x23 | `0x00BB3700` | (default) |
| 0x24 | `0x00BB4A90` | `0x00BFDBD0` |
| other | `0x00BB55E0` | `0x00BFF6B0` |

Which types R-00 uses is set by the enemies (RAY's part events use the part kinds `0x20200` / `0x2020A`); not traced here.

### `0x00BF8E60`–`0x00BFB5A0`: event-QTE executes (types 4..0xE)

Every execute: target held in `+0x30` (alive unless its `+0x87C`), `_DAT_01BEA9A0` = 1, `0x00BBC310`; while the target holds: sound stopped, the right-stick camera `0x00BCF3E0` (axes / limits per type, 30° / 30° mostly), pitch `0x00B8BB40`, Raiden `+0x378` = 0, energy drain `0x00BF24F0(1)`, the target camera unless context `+0x2F4`, a HUD prompt `0x00C5BBB0(flags)`; when it ends: `+0x500` = 0, camera / time scale reset, hit stop off, proxy on (layer 6), Fall (0xB, 100), context `+0x32C` = 1, `0x00B7AA80`.

| Address | Type | Specifics |
|---|---|---|
| `0x00BF8E60` | 4 | stick camera 30° / 30°, energy drain, target camera |
| `0x00BF90C0` | 5 | the target's bone `+0x3C` frame drives its position / angles (`vtable +0x7C`); a cut flag `0x00E3A1A0(0, 0x1000, 1)`; ends when no cut flag (context `+0x2F4..+0x304`, `+0x5D8`) is set; prompt 0x10; blade effects length 5 |
| `0x00BF9460` | 6 | sound off; follow camera `0x00BB5830`, `+0xCC` += 1, `vtable +0x220(2)`, the cut handler `0x00BE6620(100)`, target list `0x00BD5F40(35, −40)`; prompt 0x2000; ends facing `+0x1B4` |
| `0x00BF9730` | 7 | as 6 without the follow camera; a cut (`0x00BE6620`) makes the target `0x00A8CB60(4)`; on the end: shake / time scale off, proxy on; with `+0x1180` Raiden is placed at (0.4339, 0, −4.524) in the pair frame `+0x1140` unless the cast "`Pl0000::em0080Qte2SafeCheck`" hits (then −1.5 m); context `+0x360` reset |
| `0x00BF9C40` | 8 | proxy teleported each frame; for a live target (not kind `0x20110`) whose screen box contains the view centre, Raiden drifts toward it by 1 % of the offset (1.5 m view distance − 0.005 × frames); `vtable +0x220(10)`; no cut → pitch 30°, target camera, prompt 0x2000, blade length 5, the target's position kept `+0x1F0`; a cut → Raiden placed at bone 5 height, facing `+0x1C0`, radius 1.9, proxy teleported, layer 6 faded, `vtable +0x314`; the end puts Raiden 0.1 m above `+0x1F0`, proxy layer 0x20, Fall, `0x00A8CA50(0xE, 1)`, `0x00DA0D70`; `+0x200` = 1, `DAT_01BEA060 &= ~8` |
| `0x00BFA4F0` | 9 | as 4 with sound off and `0x00DA0D70` at the end |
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
| `0x00C063C0` | `Pl0000` slot 65 | `0x00A93130`, the attached body's `vtable +0x104`, face meshes ("`DAT_0163EF94`", "eye_blow") hidden, QTE areas |
| `0x00C064C0` | `Pl0000` slot 19: main update | `vtable +0x3C0`, `0x00A8B7F0`; under `DAT_01BEA090` bit 31 the "cut-L-arm" mesh shown / hidden with `DAT_01BEA090 & 0x10` (and `vtable +0x3E0(0x1BD)`); ChanceSlow timers; `+0x405C` cleared on the ground; proxy contacts: a wall behind (> 135°, not a character) sets `+0x2694` and its yaw `+0x2698` (used by the knock-down get-ups), character contacts `+0x269C` / `+0x26A0` (within 45°), contact material bits 0x30000000 → `+0x3B64`; debug buttons set hit stops (2 frames at 0.01 / 0.05 / 0.1); QTE areas; `vtable +0x354` → HUD prompt 0x4000; `vtable +0x134`; previous position `+0x900`, dt; timers `+0x2C5C`, `+0xBB4` (sets `DAT_01DC1300` / `DAT_01DC12FC`), `+0xBB8` prompt `+0xBBC`; bones `0x00B87F20`; resets `0x00B93700`; `vtable +0x3C4` / `+0x3C8`; with `+0x3B64` / `+0x3B68` a proxy sweep from the last position (blocked → teleport and a 0.2 m drop snap); parry targets `0x00BE9E40`; slow update `0x00BC27A0`; extra velocity `+0x1020` added and decayed (`0x00FDC1F0`), knock-back push `+0x10B0` in the windows 11..13, 7..9 and 0..5 of `+0x10C0`; pick-ups, fades, the deflect machine `0x00B7D1B0`, timed effect `0x00B88B90`; previous velocity `+0x1030`; `vtable +0x31C`; QTE push-apart `0x00BEE8D0`, bone pins `0x00B87FF0`; `+0x2328` = life; `0x00B798A0`; debug overlay "m_ChanceSlowTime" / "m_EmChanceSlowRate" / "m_PlChanceSlowRate" / "m_interEmChanceSlowRate" / "m_interPlChanceSlowRate" = `+0x341C..+0x342C` |
| `0x00C07980` | idle-type input helper (`0x00B2B5F0`) | button 0 (or the flag): the chooser, free run; pushed: run past 900 (not `DAT_01BEA090` bit 24 / 0x10), else walk |
| `0x00C07A90` | input `0x47` (free run) | `+0x2660` = 1; not with "breakdown_1" / "breakdown_2"; a QTE area (`0x00C4FD00`) → leave free run, `0x00B7A710`, action 6; Zandatsu grab `0x00B90920`; jump input (not `+0x4170`) → leave free run, `+0x4198` = 0.25, action 5 from 4; a strong press with `+0x40CC` → `0x7A` (not mode 5); a light press (no `+0x41E0`, `+0x5088`, `+0x2688`) → `0x5B` (`0xB1` in mode 5), leave free run; `0x00B7E410` with skill 0x2000 → `0x5E`; `+0x508C` → `0x5D`; run button released: the chooser leaves free run; run held and not `0x00D82980(8)` → free run again; outside unit `0xAB` Blade Mode; in `0xAB` with button 0x17, `+0xE50` held, energy (not one cell, not `0x00BDA140`), `0x00416DB0`, not `0x00416D50(0)` → `0x00B7DF20(0x52A, DAT_01643514)` and the Zangeki jump `0x00B89C20(0, 0, 9, model, 0, 30, 30)`; an enemy of kind `0x20140` accepting 0x24 with button 0x20 → Chance slow (`+0x33D0`, 0.01); not in a parkour state or `+0x5080` → leave free run, `vtable +0x388(0)` |
| `0x00C07EE0` | input `0x33` | `+0x654` = 6; the chooser / jump input / free run / walk-run each end the QTE (`0x00B96B30`) |
| `0x00C08080` | input `0x4A` | with `+0x10D4` running: a strong press → `0x5A`; stick ≥ 60° away from the target with another target (`0x00B85AE0(1)`) → the chooser or jump; a strong press → `0x51` then `0x71` (`+0x2630` = −1); a light press → `0x4E` (the target accepting message 2 is told); else the jump input |
| `0x00C082C0` | input `0x4D` | parry, chooser, jump, free run, walk / run |
| `0x00C08430` | inputs `0xB7`..`0xBC` (parry stance / parried) | in phase 1 before frame 8 with the pair buffer `+0xE70` and skill 0x800 → `0x63` (a counter skill); Blade Mode (screen effect off unless `+0x27D0` bit 0); the chooser; else jump, free run, walk / run (resetting the screen effect) |
| `0x00C08750` | inputs `0xC1`..`0xC3` | `+0x27E8` → attack reset `0x00B94FC0`; Blade Mode; phase 1 parry; jump; chooser; walk / run (not `0x00416D50(7 / 0x1B)` for run) |
| `0x00C09270` | input `0x53` (hold attack) | parry → `vtable +0x39C`; Blade Mode; before sub 4: without button 0x16 and the light button released → jump / chooser / free run / walk-run; with 0x16 released light → phase 4 (8 with button 0xB); then jump, chooser, free run, walk / run |
| `0x00C096E0` | input `0x5E` (aerial `0x5E`) | `vtable +0x1D4(1)`; parry; phase 3: a forced event → velocities 0, action `0xB`; `+0x27D0` bit 0 → phase 6; step done → next; Blade Mode from the air; phase 5: chooser, jump, walk / run; phase 7: `0x00B86B00(1,1,1,1)` |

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
| `0x00C0B9F0` | input `0x7A` (free-run strong) | after phase 0: parry; forced event; with `+0x27D0` bit 0, button `0xB` and an attack press → `0x79`; Blade Mode wanted: without button `0xB` → Blade Mode, with it (energy, not `0x00BDA140`, not `0x00416D50(0)`) → `0x00B7DF20(0x2AA, motion name)` and the Zangeki jump `0x00B89C20(0x79, 0, 8, model, 0, 30, 30)`; usual cancels |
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
