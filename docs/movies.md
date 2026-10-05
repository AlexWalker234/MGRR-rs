# Movies (scene events) — `crates/mgrr-movie`, `mgrr-game::movie`

Formats: `docs/formats/usm.md` (container, the 11-bit DC quirk),
`docs/formats/adx.md` (audio). In-engine cutscenes (`.evn`): see
"In-engine events" below and `docs/cutscenes.md`.

```text
movie/ev%04x.usm ─ MovieStream (chunk by chunk from disk) ─┬─ @SFV → mpeg1::Decoder → Picture (YCbCr 4:2:0) → RGBA
                                                           ├─ @ALP → mpeg1::Decoder → alpha luma (title logo)
                                                           └─ @SFA ch0 (5.1) + ch1 (voice) → AdxDecoder → mix::mix_stereo
game: AppState::Movie ─ worker thread (6 frames / 1 s of audio ahead) ─ 60 Hz tick: frame ⌊t·29.97⌋ → UI texture,
      audio to the tick's end → SoundEngine PCM stream (MASTER bus), subtitle line of the 60 Hz frame (ev%04x_seq.bxm)
```

## Decoder (`mgrr-movie`)

* `mpeg1.rs` — ISO 11172-2 from the standard: sequence / GOP / picture /
  slice / macroblock layers, I/P/B pictures, half-pel motion compensation
  (chroma vectors = luma / 2 toward zero), MPEG-1 dequantisation with
  oddification and the loaded matrices, a separable f32 IDCT (saturated to
  [−256, 255]), display reordering (anchors held until the next anchor).
  Sofdec's **11-bit intra DC** (TMPGEnc `IDCPREC` user data /
  `mpeg_dcprec`) is supported. VLC tables are bit strings (`vlc.rs`)
  expanded into lookup tables, checked for prefix-freedom and Kraft sums.
* `adx.rs` — CRI ADX type 3 (fixed predictor from the high-pass), streaming.
* `stream.rs` — `MovieStream`: headers, then `next_frame()` pumps chunks,
  decoding video / alpha / audio as they come (the cutscenes are up to
  1.27 GB: nothing is loaded whole).
* `mix.rs` — 5.1 + voice → stereo (below); `alpha.rs` — colour + alpha →
  RGBA, crop.
* BT.601 limited-range YCbCr → RGB with bilinear, centre-sited chroma.

Verification:

| Check | Result |
|---|---|
| `_dummyEvent.usm`, 176 frames vs ffmpeg's decode of the elementary stream (yuv420p) | 80.9 dB PSNR (Y), U/V identical |
| `ev0010.usm`, first 1,400 frames vs ffmpeg | 65.1 dB Y average, 61.5 dB minimum (IDCT rounding; no drift over the GOPs) |
| all 54 USMs (`tests/movies.rs`) | every frame decodes, counts = `total_frames`; audio = `total_samples` per channel; cutscenes 1280x720 at 29.97 fps with two audio channels |
| speed (release, one thread) | 110–150 fps on 24 Mbit/s cutscenes (real time needs 30) |

## Audio

`@SFA` channel 0 = 5.1 music + effects (`L, R, Ls, Rs, C, LFE`), channel 1 =
the English voice (mono, CRI Mana's sub audio). The game plays them through
CRI Atom voices (`CriManaSoundAtomVoice`, `0x012EB5D0`), outside Wwise.

* Stereo fold-down (*inferred*: CRI's stereo output is not traced):
  `L' = L + C/√2 + Ls/√2`, `R' = R + C/√2 + Rs/√2`, LFE dropped, voice at
  −3 dB in both channels.
* DEVIATION: the stereo stream goes into `mgrr-audio` as a PCM stream
  (`SoundEngine::open_stream` / `push_stream`, `stream.rs`) on
  `MASTER_AUDIO_BUS`: the same mixer, bus gains and limiter as the game's
  other sounds (no Wwise bus exists for movies).
* A/V sync: the movie clock is the game's 60 Hz tick; each tick shows frame
  `⌊t · 29.97⌋` and pushes the audio up to the tick's end (800 samples per
  tick — the same clock the offline capture mixer runs on; the device gets
  4 ticks of look-ahead).

## Subtitles

Not in the USMs. `ui/ev%04x_us.dat` (+ `.dtt` fonts; `_jp` / `_fr` / … for
other languages; loader `0x00CE1670`, `0x00CE19B0`) holds `ev%04x.mcd` and
`ev%04x_seq.bxm`:

```xml
<EventDataList>
  <EventData><MessageID>750234560</MessageID><CutNo>0</CutNo><StartFrame>1018</StartFrame>
             <DrawFrame>122</DrawFrame><Auto>0</Auto><Terop>0</Terop></EventData> …
```

`MessageID` = the MCD event id (`crc32(lowercase label) & 0x7FFFFFFF`);
`StartFrame` / `DrawFrame` are **60 Hz frames from the event start** — on
ev0000 the first ten lines start 2–9 frames before the voice track's speech
onsets measured at 60 Hz (17.13 s ↔ 1018, 19.91 s ↔ 1190, 23.91 s ↔ 1434, …),
which rules out the movie's 29.97 frames. `CutNo` / `Terop` are not used for
movies. The line is drawn by the radio subtitle layout `core0006` (font 3 of
the event's MCD; the event subtitle class is not traced: *inferred*).

## Exe map

| Address | What |
|---|---|
| `0x016A3030` | scene event table: 55 ids (`0x0000 … 0xD050`); index = "watched" flag `0x01BE9F4C[i]` |
| `0x00C1D5B0` | request a scene event (id, optional sub-phase index via `0x00D45860`); refuses ids not in the table; starts a 30-frame fade to black (`0x00EC1AB0(0, 0, 0xFF000000, 0x1E, …)`) |
| `0x00C30000` | the scene event task (main loop `0x00A528A0`): 0 wait fade → 1 load (`0x00E80CE0`) → 2 post `bgm_ev%04x_start` / `se_ev%04x_start`, start → 3 drop the fade after 5 frames → 4 play; pause → `cEventPauseMenu` (5: resume / skip) → end: 30-frame fade → 7 sub-phase jump (`0x00D5ECF0`), watched flag, fade in 30 frames → 8 `bgm_ev%04x_end` / `se_ev%04x_end` (`bgm_pend` in the movie viewer phase `0xF0A`) |
| `0x00E77000` | event setup: `movie/ev%04x.usm` exists → movie (flag 8); else `event/ev%04x.evn` (+ `.evt`) → in-engine; else `movie/_dummyEvent.usm` |
| `0x00931A40` | `EventConfig::getMoviePath`: `movie/ev%04x.usm` (DLC events 0xC0xx / 0xD0xx get their content path first) |
| `0x00C7FFF0` | `cActSceneMovie` execute: `0x00A4AC40(phase, sub-phase name, event)` → `0x00A4AAF0` phase change that requests the event first |
| `0x00C7FED0` | `cActMoviePlay` execute: `0x00C1D5B0(event, sub-phase or none)` |
| `0x00C7F450` | `cActRoomEvent` execute: `0x00C1D810(id, action == 0x3E (room) / 0x5A (phase), …)` — in-engine events |
| `0x00994520`, `0x00994370` | `cEventPauseMenu` / its background; sounds `core_se_sys_pause_movie_in` / `_out`, `bgm_Paused_Movie_Enter` / `_Exit` |
| `0x009A3020` | `cMovieViewer` (COLLECTION's movie viewer; phase `0xF0A`) |
| `0x012DF280`.. | CRI Mana 1.57d / Movie 3.25 / Mana Sound 2.08.03 (statically linked, Oct 2012) |
| `0x00CE1670`, `0x00CE19B0` | event subtitles: `ui\ev%04x.dat` / `.dtt` per language, `ev%04x[_jp].mcd` / `.wtb` / `_seq.bxm` |

## R-00: what plays when

| Event | Length | Started by | Then |
|---|---|---|---|
| ev0000 (opening: the limo, the attack) | 9,293 f, 5:10 | NEW GAME (chapter start → `0x00A4AAF0` with the chapter's event, *inferred*: chapter table not traced) | pa10 `start` |
| ev0010 (Metal Gear RAY appears) | 5,235 f, 2:55 | `pa10.trg` #66: sub-phase `end`, `SceneMovie(0xA15, "btl_ray01_movie", 0x10)` | pa15 `btl_ray01_movie` |
| ev0020 | 1,736 f, 0:58 | `pa15.trg` #800: `end`, `SceneMovie(0xA70, "train_start", 0x20)` | pa70 `train_start` |
| ev0030 | 3,884 f, 2:10 | `pa70.trg` #85: `end`, `SceneMovie(0xA50, "btl_sam_movie", 0x30)` | pa50 `btl_sam_movie` |
| ev0040 (Sam's victory) | 2,700 f, 1:30 | `pa50.trg` #110: `btl_sam_2` + flag 14, `MoviePlay(0x40)` | ev0042 (*inferred*) |
| ev0042 | 3,565 f, 1:59 | after ev0040 (*inferred*) | end of R-00 (our port: title) |

The in-engine events of R-00 (`RoomEvent` / phase events in `pha/pa*.dat` →
`pa*.evn`): pa10 `road` → 0x2000; pa15 `btl_ray_ev` → 0xCF01 (after codec
`pa15_018`), `waterway_start` → 0x2000, `btl_ray02_1_start` → 0x100 (the
roof entrance); pa50 `btl_sam` → 0x1000, flag 7 → 0xCF00. RAY's scripted
end (`Em0200_90a4` / `90ac` in `em020a.dat`) is an enemy action with
`Pl0010_90a4` / `Pl0106_90a4`. All covered by `docs/cutscenes.md`.

## The game (`mgrr-game::movie`)

* `AppState::Movie`: the game's systems stop; Title → Movie → Loading for
  NEW GAME (interactive, no `--stage`) or `--movie <hex id>`; InGame → Movie
  → Loading(`pa15:btl_ray01_movie`, …) for `SceneMovie` / `MoviePlay` from
  the phase triggers (`radio::trigger::Out::SceneMovie` → `SceneCalls`).
  `NextStage` names the stage the next `Loading` loads.
* Drawing: the frame is a UI texture (straight RGBA, gamma bytes) drawn as a
  1280x720 quad under all other UI, with an opaque black quad around it:
  the UI pass's uniform, centred scale letterboxes / pillarboxes it like the
  game's 16:9 movie on other aspect ratios.
* Pause / skip: Esc / B pauses (movie and its audio stop,
  `core_se_sys_pause_movie_in`, `bgm_Paused_Movie_Enter`); Enter / A skips
  (the pause menu's skip), Esc again resumes. DEVIATION: the pause menu's
  layout is not drawn. Captures: `--skip-at <movie seconds>` pauses there and
  skips 0.5 s later.
* Fades: 30 frames to black at the end / after a skip; the next stage fades
  in from black (the title's 0.6 s fade-in).
* `bgm_ev%04x_start` / `se_ev%04x_start` at the start, `…_end` at the end
  (the `se_ev*` events are in `core.bnk`).
* `--no-movies` skips them all.

```powershell
.\target\release\mgrr.exe --movie 0                       # ev0000, then pa10 (window)
.\target\release\mgrr.exe --movie 10 --stage pa15:btl_ray01_movie
.\target\release\mgrr.exe --movie 0 --screenshot shot.png --anim-time 18   # movie frame at 18 s
# progress capture (16): title → ev0000 (audio, subtitles) → skip → pa10 play
.\target\release\mgrr.exe --title --movie 0 --stage pa10 --title-seconds 3 --press-at 1.0 --skip-at 21.2 --input-script crates\mgrr-game\examples\pa10_player.input --record progress\2026-10-05_16_movies.mp4 --seconds 30
cargo run --release -p mgrr-movie --example movie_dump -- movie/ev0010.usm --png re\x.png 2400
```

## Gaps

* Chapter table (NEW GAME / CHAPTER → event + phase) not traced; ev0000 at
  NEW GAME and ev0040 → ev0042 are inferred from the game's order.
* The event pause menu (`cEventPauseMenu`) is not drawn; no COLLECTION movie
  viewer (`cMovieViewer`, subsystem 17).
* CRI's own stereo downmix and the movie volume option are not traced.
* Event subtitle layout / class (`core0006` reused), `Terop` captions.
* `VIDEO_SEEKINFO` (seeking) unused: movies play from the start.
