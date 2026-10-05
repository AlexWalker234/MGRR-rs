# Function map

`address | name | subsystem | status | notes` — status: **translated** (the
Rust re-implements it 1:1), **partial** (some cases / inferred parts),
**not started** (located, not re-implemented). Other subsystems' maps live in
their docs (`docs/player.md`, `docs/enemies.md`, `docs/bosses.md`,
`docs/ui.md`, `docs/radio.md`, …); this file collects the decompile-first
work from subsystem 16 on.

## Movies and events (16) — coverage 33 / 50 rows translated (66 %), 12 partial, 5 not started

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
| `0x00994520`, `0x00994370` | `cEventPauseMenu` | not started | skip without the menu |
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
| `0x00E80660` | camera apply per event | translated | `CutsceneCamera` |
| `0x00E7FE20` | event camera update | translated | `event_camera::view_at` |
| `0x00E849B0` | active camera key | translated | `event_camera::active` |
| `0x00E84670` / `0x00E846D0` | next / previous key of the object | translated | `next_of` / `prev_of` |
| `0x00E7E590` | key view by `Type` | translated | `cutscene::eval_key` (types 3 / 4 approximate) |
| `0x00E7BD30` | fixed key view (`Fovy` with `Flag` bit 0, default 50°) | translated | |
| `0x00E78740`, `0x00E787E0` | target / position parent types | translated | parts-number bones not applied |
| `0x00E7BF90` | motion camera key | translated | bones `0x7000` / `0x7001`, track 15 FOV, parent with `Flag` bit 0 |
| `0x00E7F510` | `InterType` 1 linear | translated | |
| `0x00E7F5B0`, `0x00E74A70`, `0x00E71B30`, `0x00E6B810` | `InterType` 2 spline | translated | tension `+0x2C` assumed 0.5 |
| `0x00E7F6C0`, `0x00E7F890`, `0x00E74C40`, `0x00E74E40` | `InterType` 3 / 4 arcs | partial | linear stand-in |
| `0x00E6F970`, `0x00E6FBE0` | arc rotation helpers | not started | |
| `0x00E697D0` | view lerp | translated | `CamView::lerp` |
| `0x00E7BE60` | blend weight | translated | `event_camera::weight` |
| `0x00E7A060`, `0x00E7A000` | key time / time to next key | translated | |
| `0x00E71A60` | acceleration curve | translated | `accelerate` |
| `0x00E6B6A0`, `0x00E6B710`, `0x00E6B780` | ease in / out / in-out | translated | |
| `0x00E701F0`, `0x00E699D0`, `0x00E81F40` | hand / roll jiggle noise | not started | tables `0x018D02A0`.. |
| `0x00E70CD0`, `0x00E6A8C0` | event time rate | partial | rate 1 |
| `0x00E864A0` | view copy (jiggle cleared) | translated | |
| `0x00E7E640` | game-camera key | not started | |
| `0x00E6F8E0` | motion name `"%s_%04x"` | translated | `cutscene::motion_of` |
| `0x00E6D070` | `ObjList` reader | translated | `evn::EventObject` |
| `0x00E6EC80` | launch header reader | translated | `evn::Seq` |
| `0x00E72A90`, `0x00E6D7C0`, `0x00E6D9E0` | camera record readers | translated | |
| `0x00E73540` | move record reader | translated (fields) | executor not traced: *partial* behaviour |
| `0x00E73020`, `0x00E73B80`, `0x00E6DE90`, `0x00E6DDA0`, `0x00E6E4A0`, `0x00E6EE60` | effect / se / control / slow / graphic / state readers | translated (fields) | behaviour partial (`docs/cutscenes.md`) |
| `0x00E88650` | bgm record reader | translated | |
| `0x00E892C0` | camera holder link (records → cuts) | translated | absolute frames |

Counted per row (a row with several addresses counts once; the move and
effect / se / control readers count as partial because their executors are
not traced): 33 translated, 12 partial, 5 not started.
