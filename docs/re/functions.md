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
| `0x00994520`, `0x00994370`, `0x009A5930` | `cEventPauseMenu` (+ `cPauseMenuBg`): create (BGM `bgm_Paused_Movie_Enter`, SE), update (cursor 0 / 1, decide / cancel) | partial | `cutscene::PauseMenu` (in-engine events; the movie player skips on Confirm); the UI layout (parts 0xB / 0xC / 1 / 0x15 / 0x16 / 0x32 / 0x34, `CORE_MANUAL_11/12`) is not drawn, the game is not paused |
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
