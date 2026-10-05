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

## Gameplay logic 1:1 pass (11b / 13c) — coverage summary

Counted per row below (a row with several addresses counts once).

| Subsystem | Before this pass | After |
|---|---|---|
| Game camera (`cCameraGame`, `Camera::StateNormal`) | 3 / 31 translated (10 %) | 20 / 31 translated (65 %), 6 partial, 5 not started |
| Raiden's actions, combos, parry, hit stop, jump | 3 / 31 translated (10 %) | 15 / 31 translated (48 %), 14 partial, 2 not started |
| Enemy caution manager (`cEnemyCautionStateManager`) | 0 / 14 (0 %) | 6 / 14 translated (43 %), 4 partial, 4 not started |
| RAY (`Em0200` / `Em020a`, `docs/bosses.md`) | unchanged by this pass | unchanged |

### Game camera — 20 / 31 translated, 6 partial, 5 not started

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
| `0x00DCC900`, `0x00DCA7C0` | wall steering while running | not started | |
| `0x00DBE570`, `0x00DA5CD0` | camera override slots | not started | |
| `0x00DB8AD0`, `0x00DA0060` | state blend | not started | |
| `0x00DBE1B0` | hand-held sway | not started | |
| `0x00DD1CF0`, `0x00DC6F70`, `0x00DB2B80`, `0x00DC6ED0` | `Camera::StateLockOn` (vtable `0x016C3F34`) | not started | inferred overlay kept (`lock_on_overlay`) |

### Raiden — 15 / 31 translated, 14 partial, 2 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00C104B0` | `Pl0000` action dispatcher (input handlers) | partial | the attack / parry handlers below; others in `controller.rs` as before |
| `0x00C05000` (+ table `0x00C054D4`) | action behaviour jump table | partial | mapped for 0x4F..0x53, 0x6B, 0xB7..0xBC |
| `0x00C070A0` | attack chooser | partial | light → `0x00C059E0`, strong → `0x51` (state −1); sub-weapon blade types 1..5, ninja-run / dash attacks (`0x74` / `0x75` / `0x69` / `0x6E`) not |
| `0x00C059E0` | light attack | partial | node graph; the hold `0x53` and the directional `0x61` not |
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
| `0x00A9A4C0` | `Pl0000_updatePadInput` | partial | press buffers, parry buffer (stick 1–14 f); other buffers not |
| `0x00B96BD0` | parry stance `0xB7` | translated | snap, bit-11 window |
| `0x00B96FA0` | parried `0xB8..0xBC` | translated | units `0x3E0` / `0x3DA` / `0x3DB` / `0x3DC`, bit-11 slow |
| `0x00BE9590` | `Pl0000_enemyHitCheck` | partial | parry window, perfect = Flag1 bit 12/13/14 by difficulty; the record flags `0x100` (guard break) / `0x1000` not produced by our enemies |
| `0x00C04430` | Raiden's damage handler | not started | reaction levels from the hit level (`<4` 0, 4–5 `0xC5`, 6–7 `0xC6`, 8–10 `0xC9` / `0xCB`) located |
| `0x00B7AB80` | hit stop (`+0x343C`) | translated | `Slow::hit_stop` |
| `0x00ABB5E8` | `Flag0` bit 14 / 15 / 16 hit stops | translated | 0.01 / 0.05 / 0.1 |
| `0x00BC27A0` | `Pl0000_updateSlow` | partial | hit-stop group scale added; groups as before |
| `0x00B8AE90`, `0x00B8AD30` | `Pl0000_jumpVelocity` | translated | |
| `0x00BAB960`, `0x00BDEE30`, `0x00BABA60`, `0x00BABBC0` | `JumpStatePl0010` | partial | units 0x5B / 0x5C → 0x5E / 0x5F, air velocity, landing; the vertical rise (proxy gravity off) not translated |
| `0x00BDE9A0` | `FreeFallStatePl0010_execute` | partial | air velocity |
| `0x00C0EB60` | idle handler | partial | walk above 300, run above 900 |
| `0x00B79E20` | `Pl0000_initButtonMasks` | translated | (earlier) |
| `0x008EBEC0` | `CharacterControl_createCapsule` | translated | 1.8 / 0.35 (earlier) |
| `0x00BC9930` | `Pl0010Constant_read` | translated | offsets `+0x14C..` (kMaxVelocityOfJump `+0x15C`) |
| `hkpCharacterProxy` setup | slope / step / snap | not started | |

### Enemy caution manager — 6 / 14 translated, 4 partial, 4 not started

| Address | Name | Status | Rust / notes |
|---|---|---|---|
| `0x00A89560` | `cEnemyCautionStateManager` update | partial | `CautionManager::update`; the noise test `0x00C46EF0` and the group sharing `0x00A88C40` not |
| `0x00A82B40` | table install | translated | `CautionRow::install` (yaw limits squared) |
| `DAT_018A7C18` (`DAT_018A7B88` alt) | caution table | translated | `DEFAULT_TABLE` |
| `0x00A88B50`, `0x00A85340` | set level | translated | `set_level` |
| `0x00A87FF0` | level up | translated | `up` |
| `0x00A88080` | battle | translated | `battle` |
| `0x00A87EA0` (+ `0x00A873E0`..`0x00A877B0`) | level change and callbacks | partial | enter 2 / 3 / 4; exits (`vtable +0x2A4` / `+0x2A8`) not |
| `0x00A85AA0` | target height 2.1 m | translated | |
| `0x00A853D0` | line of sight | partial | a ray to the body's middle |
| `0x00B48ED0` | `Em0010_onNotice` | partial | action 4 |
| `0x00B490E0`, `0x00B491F0` | drop-back callbacks (`0x20` / `7`, `0x21`) | not started | |
| `0x00A85670`, `0x00A85780` | group alert | not started | inferred corps alert kept |
| `0x00B3FF10` | target point update | not started | |
| `0x00B403F0` | enemy message handler | not started | messages 1 → notice, 2 → battle, `0x17` RPG fire … |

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
