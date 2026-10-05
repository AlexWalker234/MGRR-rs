# Function map

`address | name | subsystem | status | notes`. Status: **translated** (re-implemented
1:1 from the decompilation), **partial** (re-implemented with documented gaps /
inferred parts), **not started** (located, not ported). Agents add their own
sections; keep rows sorted by address inside a section.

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
