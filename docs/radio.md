# Radio dialogue (`crates/mgrr-game/src/radio`)

Boris (and Kevin, Courtney, Doktor, Sunny, Wolf … from R-01 on) talk to Raiden
over the radio during play: a voice line, its subtitle at the bottom of the
screen and, for some calls, the speaker's 3D face in a small window. The
game drives all of it from data: the phase's **trigger list** decides *when*,
a **codec sequence** decides *what*, the **radio bus** of the sound engine
ducks the music under it.

```text
pha/<phase>.dat  <phase>.trg (+ .tgs)        ckmsg/ckmsg_<phase>_us.dat
                 <phase>_psca / _sca.bxm         Codec_<phase>.rad   ckmsg_<phase>.mcd
        │                                              │                   │
        ▼                                              ▼                   │
  trigger runner ── CodecStart "pa10_009" ──► codec manager (0x01B36100)   │
  (sub-phase window, conditions:              ├─ window step → hud0016 face window
   areas, corps, flags, codec ends, time)     │                 + face model ui0201 (render layer 1)
        ▲                                     ├─ talk step ──► voice event "S0003000_121010"
        │ phase flags 0x14, 0x15, 0x2C…       │                 (pl/plffff_us.dat, bus RADIO_MAIN
   RAY (Em0200 actions)                       │                  → VOICE_RADIO ducks BGM / SE)
                                              └─ subtitle ──► cCkMsgDisp core0006 ◄──┘ event = crc32(line)
```

Run: the radio is on in play mode (`mgrr --stage pa10`); `--no-radio` turns
it off; `--codec-at seconds:name` starts a sequence by hand (`--codec-at
2:pa10_009`). `RUST_LOG=info` logs every start / end and sub-phase change.

## The data

| File | What |
|---|---|
| `ckmsg/ckmsg_<phase>_us.dat` → `Codec_<phase>.rad` | the phase's radio sequences (`docs/formats/rad.md`) |
| same DAT → `ckmsg_<phase>.mcd` | subtitles; a line's message is the MCD **event** `crc32(lowercase line id) & 0x7FFFFFFF` |
| same DAT → `ckmsg_<phase>_lineid_list.dat` | line ids with another hash (version-0 `.rad` files name lines by it) |
| `ckmsg/waveinfo_<phase>.bxm` | line id → voice length (Jp / En seconds); the codec call menu's timing (`0x00CE2450`), unused by the real-time radio |
| `pl/plffff_us.dat` → `plffff.bnk` | every radio voice of the game: event = the line id (`R00h1000_101010`), streamed media in `streamEnglish(US).cpk`; `Debug/sound/pl/plffff.txt` names the speaker ("Boris RealTime 1014") |
| `pha/<phase>.dat` → `<phase>.trg`, `<phase>.tgs` | trigger lists (`docs/formats/trg.md`) |
| `pha/<phase>.dat` → `<phase>_psca.bxm`, `<phase>_sca.bxm` | trigger areas (`cCondArea` ids = the prims' `eId`) |
| `core.dat` → `RadioModelParam.bxm` | per character: face camera / target, key light, ambient, point light (`0x00CDAC10`) |
| `ui/ui0201.dat` … `ui0206.dat` | the codec face models (WMB + `<model>_0100..0402.mot` expressions); `ui/ui_hud_us.dat` `hud0016.uid` the window |

## Exe map

| Address | What |
|---|---|
| `0x00CCA3F0` | phase load: `ckmsg_p%03x.mcd` / `.wtb`, `pageno_list_p%03x.bxm`, `Codec_p%03x.rad` |
| `0x00CE2450` | codec call menu load: `ckmsg_codec_%dst`, `waveinfo_%dst.bxm`, `Codec_%dst.rad` |
| `0x01B36100` | the codec manager (6 loaded `.rad` slots `+0x18`, records `+0x30`) |
| `0x0093B4A0` → `0x00938DB0` | start a sequence by name hash (`0x00E03EA0` = crc32 of the lowercase name); queue `0x00937770` (16, `0x00936BC0` refuses duplicates), dequeue `0x00936B90` / `0x00936C50` |
| `0x00937370` / `0x009373D0` | find a record by hash / its entries |
| `0x0093A590` | window step: `0x00985D60` open (character, placement), `0x00984680` close, wait `0x00984770` / `0x009847C0` |
| `0x0093A7A0` | talk step: clear the subtitle `0x00CAE000`, post the voice `0x00E5E050(line, 1)`, subtitle `0x00CE3040` → `0x00CE2DB0` (`cCkMsgDisp` slot 0), face expression `0x00984810`; min 1000 ms (`0x0163D158`); stop `0x00E5CA30` |
| `0x0093A6C0` | wait step: `(a >> 16) + (a & 0xFFFF) · 0.001` s (version 1) or `a` s (version 0); an override table `0x01B368A4` (24 × (hash, entry, ?, ms)) is filled at run time |
| `0x0093A230` | next entry / end: ended list (`0x00938050`, read by `cCondCodecSeqEnd` `0x00937E00`), reset `0x00937530` (stop voice, clear subtitle, close windows after a forced end) |
| `0x00939EF0` | `cActCodecEnd`: stop the named sequence |
| `0x009381F0` | codec kinds → game flags (`0x01BEA090` / `0x01BEA094`: input locks of the forced kinds) |
| `0x00985920` | `cRadioInfoManager`: kind 1 → real-time display `0x00D2B270`, kinds 0x14–0x16 / 0x3C–0x3E / 0x1E–0x20 / 0x46–0x48 → `bgm_Codec_enter` / `_exit` around a forced display |
| `0x00D2B2D0` | `cCodecRealTimeDispParts` update (window states, `core_se_sys_radio_face_on/off`, names `HUD_CHARA_NAME_S_00xx`, random face motions) |
| `0x00D212D0` | its layout: `hud0016` (package 2) |
| `0x00D29A10` | `cCkMsgDisp`: `core0006` |
| `0x0188DC30` | codec model table (character → `ui020x`, name) |
| `0x00C9C2B0` | `.trg` loader (0x3C-byte triggers; condition factory `0x00C980D0`, action factory `0x00C99A70`) |
| `0x00C90C40` / `0x00C90F80` / `0x00C95D40` | arm / disarm triggers by sub-phase window; sub-phase change |
| `0x00C80200` / `0x00C805F0` / `0x00C80BB0` | `cActCodecStart` / `cActSetNextCodec` / `cActCodecEnd` execute |
| `0x018ABF30` | phase flags (`0x00C81B30` set, `0x00C81E90` clear, `0x00C81C60` test; `cCondFlag` `0x00C856A0`) |

## Sequences (`codec.rs`)

A `.rad` record is a list of steps (`docs/formats/rad.md`):

* **window** (command 0): open (`a` = 1) or close the face window of
  character `b`; the step waits until the window is open / closed.
  Characters 0, 0xD, 0xE, 99, 0x62 have no window.
* **talk** (command 1): clear the subtitle, post the voice event named by the
  line id on a 2D object, show the subtitle (MCD event = hash of the line),
  set the face motion; the line lasts while the voice plays and at least
  1000 ms. With `d` = 1 the voice is stopped and the face set to its idle
  expression when the step ends; with `d` = 0 the next step starts at once.
* **wait** (command 2): `(a >> 16) + (a & 0xFFFF) / 1000` seconds.
* At the end the sequence's hash joins the "ended" list (`CodecSeqEnd`
  conditions), the voice stops and the subtitle clears; the subtitle stays up
  through waits until then.

**Queueing**: one sequence plays at a time; starting another while one plays
queues it (FIFO of 16, duplicates refused); starting the playing one again
does nothing. Nothing interrupts a playing sequence except `cActCodecEnd` /
`cActCodecEndAll`. Within the sound engine the radio actor-mixer and the
`RADIO_MAIN` bus allow one voice.

**Face motion** (`0x00984810`): expression → motion `0x101` (row 1 talking;
2 → `0x201`, 1 → `0x301`, 4 → `0x401`, `0x1x` → the `…2` talk variant), 100
→ the row's idle (`0x100`…). The talk step passes `e` (99 = the default
talk) unless game flag 0x30 is set (then `c`, 2 for most lines); a new game
does not set it.

## Display

* **Subtitles** (`cCkMsgDisp`, `core0006`, `docs/ui.md`): the line's MCD
  message centred at (640, 592), font 3, faded in over 0.1 s. Lines carry no
  speaker name; the speaker is the face window's name plate when it shows.
* **Face window** (`hud0016`, `mgrr_ui::radio::RadioWindow`): at (163, 414),
  a 160² box (`ext 500` model node over a subtracted dark panel with the
  scanline grid), the name plate under it (`messcore`
  `HUD_CHARA_NAME_S_0029` = "BORIS"; index → label table on the stack of
  `0x00D2B2D0`: Raiden, Boris, Kevin, Courtney, Doktor, Wolf, George, Khamsin,
  Mistral, Monsoon, Sundowner, Dolzaev, Sunny, Sam, …), the orange corner
  marker. Opening: the face blinks in (12 + 12 frames, shown while
  `(frame & 3) < 2`), layout state 0 opens the box with
  `core_se_sys_radio_face_on`, the name shows, 30 frames, a 12-frame blink,
  then state 2 holds it. Closing: `core_se_sys_radio_face_off`, state 1.
  Only sequences with a window step open it (`pa10_009`, `pa70_000/001`);
  the short barks are voice + subtitle only.
* **Face model** (`face.rs`): `ui0201` for Boris (`0x0188DC30`: 2 Kevin
  `ui0202`, 3 Courtney `ui0203`, 4 Doktor `ui0204`, 5 Wolf `ui0205`, 12 Sunny
  `ui0206`, the rest `ui0201`), posed by `<model>_<motion>.mot` looped, lit by
  `RadioModelParam` (`Borris`: key light (0.41, 0.26, 0.88) colour (3, 3.5,
  3.8), no ambient), seen from `CameraPos` (0, 1.68, 1) toward `TargetPos`
  (0, 1.68, 0); rendered by a second camera on render layer 1 into a 256²
  texture the `ext 500` node draws.

## Sound

* The voices live in `plffff.bnk` (loaded with the stage, `radio::VOICE_BANK`);
  their actor-mixer `Radio_Realtime` routes to the bus `RADIO_MAIN` (max one
  voice) → `VOICE_RADIO` (+2.5 dB).
* `VOICE_RADIO` **ducks** `BGM` by −6 dB and `SE` by −6 dB (fade out 1 s /
  0.5 s, back in over 1 s after a 1 s recovery); `BGM`'s own max duck is −3 dB,
  so the music drops 3 dB under a radio line and the sound effects 6 dB
  (`docs/audio.md` "Buses and ducking").
* Forced codec windows (not in R-00) also post `bgm_Codec_enter` / `_exit`
  (state `bgm_VolumeDown_Codec`).

## Triggers (`trigger.rs`)

The phase's `.trg` (and `.tgs`) triggers run every frame in the order of the
file:

* **Window**: a trigger is armed while the current sub-phase lies between its
  `from` and `to` sub-phases (order of `<phase>_sub.bxm`); `@all` = always.
  Arming starts its condition; leaving the window disarms it.
* **Fire**: when the condition holds, the action runs `delay` × 60 frames
  later; a trigger fires once per arming, `repeat` ones re-arm (*inferred*).
* **Conditions**: Sequence (in order, each started when it becomes current),
  And, Or, DisorderedSequence (each latches), per-child NOT; Once (true on the
  first frame), Time (frames), Area (player in an area prim), enemy corps
  finished / finished at 0 hit points (+ delay) / counted (`op`: 1 <, 2 ≤,
  3 =, 4 >, 5 ≥) / not set, Flag / NotFlag (phase flags), GenericFlag,
  CodecSeqEnd, IsAnyCodec, IsDifficulty (0 Easy … 4 Revengeance), IsNowBattle.
  Others never hold (logged once): room events, cameras, results, items, …
* **Actions** run here: CodecStart (+ForSkip), CodecEnd, CodecEndAll, FlagOn
  / FlagOff, GenericFlag, Subphase, Array. The rest (enemy requests, battle
  areas, tutorials, objective markers, cameras, collisions, movies) belong to
  the mission flow (subsystem 15) and are logged once.
* **Areas** (`area.rs`): `PrimAtHexahedronHigh` (local quad through the
  inverse world matrix, ± `HeightHalf`), `PrimAtHexahedron` (world quad,
  `Bottom`..`Top`), `PrimAtBgCube` (box at `Trans` turned by `Rot`).
* **Corps**: members of running waves; a member that disappeared (cut to
  pieces) counts as finished.

### RAY's hint flags (`enemy/ray.rs` `flag`)

RAY's action code sets phase flags that `pa15.trg` turns into Boris's hints:

| Flag | Set by (exe) | pa15 trigger → line |
|---|---|---|
| 0x2C | `Em0200_preUpdate` after 1800 frames of fight | And(0x2C, not 0x14) → `pa15_011` "The legs, Raiden -- go for the legs!" |
| 0x2D | charge / stomps / tail / jump (`actCharge` …) | `pa15_012` "Use Blade Mode to damage its armor!" |
| 0x2E | `cRayBattery` rounds (not implemented) | Sequence(520 frames, 0x2E) → `pa15_013` "Use your Ninja Run to deflect those shots!" |
| 0x2F | the marked barrage | Sequence(520 frames, 0x2F) → `pa15_014` "Cut that missile before it blows!" |
| 0x30 / 0x31 | first / later laser (`actLaser`, `actLaser2`) | `pa15_015` "…a plasma cannon!", `pa15_016` (+0.5 s) "Use the Ninja Run to dodge that plasma!" (both: not while weak) |
| 0x3B | arm missiles | `pa15_021` "Raiden, use Blade Mode to take down those HEMP missiles!" |
| 0x15 | the blade slam | `pa15_022` "Stop that blade!" |
| 0x14 | weak (`onPlayerHit` / `thinkAction`) | +4 s → `pa15_009` "Now, Raiden! Bring it down!" |
| 0x32 | the QTE's run up the arm (`placePartner` step 0xE, `RUNSLASH`) | `pa15_017` "Yes! Yes! Split it wide open!" |

The boss flow's stubbed cutscene after the arm cut is the sub-phase
`btl_ray_ev` (`pa15_018` "Horosho! Very good! But do not rest easy just
yet!"), the roof `btl_ray02_1`.

## R-00's conversations

All lines are Boris's except `pa50_000/001` (Sam).

| Sequence | Lines | Trigger (data) | In the port |
|---|---|---|---|
| `pa10_000` | "Take out those hostiles!" | btl_01, Once, +1 s | ✅ 1.0 s into the stage |
| `pa10_HINT_ATK` | "…choose between light and heavy strikes…" | btl_01, `pa10_000` ended, +8 s | ✅ |
| `pa10_HINT_ITEM` | "Take self-repair units from your foes…" | btl_01, corps 0 below 3 alive and `HINT_ATK` ended, +1 s | ✅ |
| `pa10_WALL` | "Where are you going? / Stay on your targets!" | btl_01, area 0 | ✅ |
| `pa10_009` (face window) | "Raiden, the limo is in trouble!" … "I'll add the limo to your soliton radar!" | road_start, Once (after corps 0 is down: btl_01_end → road_start) | ✅ |
| `pa10_WALL2` | "Not that way!" "I've marked the location…" | road_start..road_end, area 4 or 5 | ✅ |
| `pa10_HINT_BAR` | "…it's on the other side of that barricade." | 30 s, then area 6 | ✅ |
| `pa10_HINT_GO_1` / `_GO_2` | "What are you doing, Raiden?! Get to that limo!" / "The limo's position…" | 120 s, then alternating every 120 s (flags 0x35 / 0x36) | ✅ |
| `pa10_HINT_BAR_2` | "If you can't cut through the barricade, try the fence, huh?" | corps 1 + 5–7 (or 1, 11–13) finished, +2 s | ⏳ those corps are requested by triggers (subsystem 15) |
| `pa10_ENM_1` | "Above you!" | no trigger (started by code, not found) | ⏳ |
| `pa10_001`… `_003`, `_013`… `_015` | tutorial pages `PG0003`… | tutorial system | — not radio |
| `pa15_000` | "What?! They have a Metal Gear? Here?!" "Raiden! Take out that UMG and get after him!" | btl_ray01, Once | ✅ |
| `pa15_009` … `_017`, `_021`, `_022` | RAY hints (table above) | RAY's flags | ✅ (`_013`: RAY's battery not implemented; roof `_021`: flag 0x33 from roof cycle entries not implemented) |
| `pa15_018` | "Horosho! Very good!…" | btl_ray_ev | ✅ (the stubbed cutscene) |
| `pa15_003`, `_005`, `_007`, `_010`, `_019`, `_020` | the chase through the city and the waterway | city / waterway sub-phases (areas, time) | ⏳ those rooms and the flow are subsystem 15 |
| `pa15_004` | "Finish that bastard off!" | btl_ray02_2, Once | ⏳ the roof's sub-phase flow |
| `pa15_008` | "That damn UG! It still works?!" | no trigger (code) | ⏳ |
| `pa50_002` | "Raiden! Are you all right?!" … | btl_sam_3, Once | ⏳ Sam (subsystem 14c) |
| `pa50_000/001` | Sam: "Self-taught… and not half-bad." … | Sam's code | ⏳ Sam |
| `pa70_001` / `_000` (face window) | "He is headed for the front of the train!" / "…an unidentified tiltrotor…" | train, Once +1 s / area 1 +2 s | ✅ when the phase is played |

## Deviations / gaps

* **Codec call menu** (calling contacts with the radio button, `cCodecMenu`,
  `ckmsg_codec_<n>st`, `Codec_<n>st.rad`, the forced codec windows with both
  faces `codec0004/0005`): stubbed — not loaded.
* **Face**: the exe draws the head with `uicustomobjmodelradioshader` inside
  the UI; we render it with the model's own translated shaders in a second
  camera. The 24° field of view is *inferred*; the point light, the random
  blink / glance motions and the per-frame face noise (`0x00D2B2D0` timers)
  are not done; no lip-sync (the exe has none either for the radio face —
  it loops talk motions).
* **Window step done**: the box counts as open once its open state ended
  (*inferred* reading of `0x00984770`).
* **Triggers**: delay / repeat semantics and the `@all` window from the data
  (the per-frame trigger update was not found); conditions on room events,
  cameras, results, items, the battle area and VR missions never hold;
  enemy-request actions do not spawn corps (the enemy system places the
  sub-phase's `EnemyRequest`).
* **Subtitle pages** (`0x00CE2DB0` splits a multi-page message over the
  line's length) and the `0x01B368A4` wait overrides are not used.
* `pa10_ENM_1`, `pa15_008`, Sam's taunts: their starters (enemy code) were not
  traced.
