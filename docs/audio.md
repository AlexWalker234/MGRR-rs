# Audio (`crates/mgrr-audio`)

Formats: `docs/formats/bnk.md`, `wem.md`, `wai.md`. Music: see "Music" below.

```
Vfs ── SoundEngine::from_install ──► codebooks (from the exe), Names (Debug/sound cue lists
   │                                  + Wwise_IDs.h), WwiseInfo.wai, stream*.cpk index, Init.bnk
   └─ load_dat_banks("pl/pl0010.dat") / load_bank(name, bytes)   (objects merged by id)
game tick (60 Hz): set_position / set_switch / set_state / post_event(_delayed)
mixer: render(&mut [f32])  48 kHz stereo, 800 frames per tick
   ├─ offline: render_ticks (recordings, mgrr-tool sound-wav)
   └─ device::AudioOutput (cpal / WASAPI) pulls render() in its callback
```

## Ids and names

Wwise ids are FNV-1 32 (`h = h * 0x01000193 ^ byte`, seed `0x811C9DC5`) of the
lowercase name (`names::fnv1_32`; `pl0010_se_footstep_run` = 557954248). The
cue lists `Debug/sound/**/*.txt` (data002.cpk; tab separated, Shift-JIS
notes) list events, switch groups/switches, states, in-memory and streamed
media with names and Wwise object paths; `Debug/sound/Wwise_IDs.h` adds every
event/state/switch/bus/game-parameter constant. `Names::load` reads both.

## Event → sound

1. `post_event`: unknown event → `stats.events_missing`. If the event has a
   `WwiseInfo.wai` radius and its game object is farther from the listener, it
   is dropped (the game's culling).
2. Each action: delay = prop 0x0E (ms) + random range. Play → pending start at
   `frame + delay`; Stop (`_E` / `_E_O` / all) → fade and remove matching
   voices; SetSwitch → per game object; SetState → global.
3. Resolving a node (`pick`): Sound → itself; random container (mode 0) →
   weighted pick (`using_weight`; weight 50000 = 50 %) avoiding the last
   `avoid_repeat_count` picks, or shuffle (random mode 1); sequence (mode 1) →
   next item per trigger (reset when the playlist ends); continuous containers
   schedule the whole playlist back to back; switch containers → the nodes of
   the game object's switch (else the default switch); layers → all children.
   Container state (history, shuffle pool, sequence index) is per container
   and game object (or global with the `global` flag).
4. Parameters (`params`): walk sound → parents summing Volume (dB), Pitch
   (cents), LPF and a fresh uniform random offset from every ranged property;
   Loop from the sound (0 = infinite); positioning from the first node that
   overrides its parent (3D game-defined → attenuation id, spatialized);
   max instances from the nearest node that limits them (new voices beyond it
   are dropped).
5. Media: in-bank by source id (`DIDX`), streamed by `<source id>.wem` in the
   stream archives; streamed/prefetch sounds prefer the stream copy. Decoded
   PCM is cached per source id. Source plug-ins (Silence) play nothing.

## Mixer

* Linear-interpolation resampling with `step = rate / 48000 · 2^(cents/1200)`.
* Gain = 10^(dB/20) × distance gain × master. Distance gain = attenuation
  curve slot 0 at the emitter–listener distance (dB_96_3 curves store
  `gain − 1`); slot 2 adds to the LPF; slot 3 (spread) narrows the pan.
* LPF 0–100 → one-pole low-pass, cutoff `20 kHz · 0.01^(1.5·lpf/100)`.
* Panning: equal-power stereo from the emitter direction projected on the
  listener's right vector; 2D stereo sources pass through, 2D mono is centred
  (−3 dB); 3D stereo sources are downmixed then panned.
* Soft limiter above 0.75 full scale.

## Buses and ducking (`bus.rs`)

`Init.bnk` holds the bus tree (HIRC type 8 bus, 20 aux bus; parsed by
`bnk::Bus`): parent, properties (`BusVolume` = prop 4), voice limits,
`recovery_ms`, `max_duck_db` and a **duck list** (target bus, volume dB, fade
out / in ms, curve, target property). A sound or music clip plays into the
first `OverrideBusId` of its parent chain (else `MASTER_AUDIO_BUS`); its gain
is multiplied by the (volume + current duck) of every bus up to the master.

While any voice plays in a bus (or a child bus) its ducks ramp their target
down to `volume_db` over `fade_out_ms`; after it went silent they hold for
`recovery_ms` and come back over `fade_in_ms`. Ducks on one target add up,
floored at the target's own `max_duck_db`. The ones that matter:

| Ducking bus | Target | dB | Out / in ms | Target floor |
|---|---|---|---|---|
| `VOICE_RADIO` (radio voices via `RADIO_MAIN`) | `BGM` | −6 | 1000 / 1000 | −3 → music −3 dB |
| `VOICE_RADIO` | `SE` | −6 | 500 / 1000 | none → effects −6 dB |

(`cargo test -p mgrr-formats --test radio -- --include-ignored`
`radio_bus_ducks_bgm` checks these values in `Init.bnk`;
`cargo test -p mgrr-audio --test radio -- --include-ignored` renders a radio
line over the R-00 music.) The duck state is evaluated per 800-frame block and
ramped across it.

**Playing ids**: `SoundEngine::post_event_playing(event, object, delay)`
returns an id for everything one post started (`is_playing(id)`,
`stop_playing(id, fade_ms)`); the radio uses it to hold a line until its
voice ends (`docs/radio.md`).

## Game hookup (viewer)

* Animation: `<motion>_0_seq.bxm` `SeTrack` entries (`StartTime`,
  `EventName`, `Flag`) are posted on Raiden's game object when the motion
  passes them; looping motions repeat them every loop. Footsteps
  (`pl0010_se_footstep_run/walk`) are switch containers on `RigidAttrTypes`
  (the viewer sets `conc`); swings (`pl0010_se_blade_swish_*`) layer a generic
  whoosh (pl0010.bnk) with a blade-specific one whose media are in the
  weapon's bank (`pl/pl0102.dat`); voices (`pl0010_vo_*`) are in
  `pl/ple010_us.dat`.
* Effects: each `--fx` effect posts `--fx-sound` (default
  `wp1010_se_grenade_explosion`, core.bnk) at its position when it fires.
  DEVIATION: the game ties sounds to effects through game code, not the
  effect files; that link is not reverse-engineered yet.
* Listener = camera (eye, forward); Raiden's emitter = his chest.
* `--record` renders the mixer offline in lockstep with the frames (cues
  inside a tick start at their exact sample) into `audio.wav`, muxed as AAC.

```
mgrr-viewer --sound pl0010_se_footstep_run --sound-set RigidAttrTypes=conc   # play on the device
mgrr-viewer --sound wp1010_se_grenade_explosion --sound-wav re/wav/x.wav     # offline
mgrr-viewer --stage pa10 --anim ... --fx "core:333@3,0,8@6@4@0.6" --record out.mp4   # with sound
mgrr-tool bnk pl/pl0010.dat [id|name]      # bank summary / one object
mgrr-tool bnk-find explosion               # which DAT banks define matching events
mgrr-tool sound-wav pl/pl0010.dat,core.dat pl0010_se_footstep_run re/wav/f.wav --set RigidAttrTypes=conc
MGRR_SOUND_VERBOSE=1                        # viewer prints every event / voice
```

## Music (`music.rs`, `bgm.rs`)

MGR:R's soundtrack is Wwise **interactive music**. Banks: `sound/bgm/BGM.bnk`
(+ `_DLC2/3`, cutscene/system music: `bgm_ev*`, `bgm_Zangeki_*`, `bgm_init`,
`bgm_pstart`), and one `BGM_<room>.bnk` per stage in the stage's common room
DAT (`sta/ra00.dat` → `BGM_ra00.bnk`, `st1/r100.dat`, ...; copies of all of
them in `ui/ui_movie_bnk/ui_movie_bnk.dat`). Phase DATs carry a
`BGM_<phase>.bnk` that is empty on R-00. Music objects are all in the banks
(820 segments, 1,105 tracks, 103 switches, 299 playlists, 702 custom states);
media are in-bank or streamed / prefetched from `sound/stream*.cpk` (142
streamed music files; a prefetch source's `file_id` names the stream entry).
`mgrr-tool music <dat|bnk> [event|object]` prints a hierarchy as a tree.

### Hierarchy → playback

```
Play(music object) ─► MusicInstance { nav, segments[], state ramps }
  nav: Switch(value, child) → Playlist(stack of playlist frames) → Segment
  every mixer block:
    1. a switch in nav whose value changed → transition rule (most specific
       src/dst match; src = what plays below the switch) → sync point in the
       playing segment → cut / fade the source, entry cue of the destination
       on the sync point (pre-entry optional), optional transition segment
    2. 3 s before the current segment's exit cue: next playlist segment,
       entry cue on that exit cue (rule of the shared playlist; post-exit
       plays only if the rule says so)
    3. state changes → per-group volume ramps (STMG transition time) starting
       at the state group's sync point
  mix: each clip of each track maps segment time to source time
       (play_at, begin/end trim; loops when longer than the source)
```

* Segment: duration, markers (first = entry cue, last = exit cue), meter
  (tempo, time signature, grid) — inherited from the nearest ancestor that
  overrides it (`meter_override`): R-00's Main segments store 120 bpm but
  play at the switch's 115 bpm (4 bars = the 8,348 ms entry→exit span).
* Sync types (`AkSyncType`): 0 immediate, 1 next grid, 2 next bar, 3 next
  beat, 4 next cue, 5 next custom cue, 6 entry cue, 7 exit cue — bars and
  beats count from the entry cue; anything past the exit cue clamps to it.
* A Play action on a music object is resolved when the event is posted (not
  at the next block), so the event's following SetSwitch/SetState actions
  become transitions — `bgm_pstart_pa10_start` = SetSwitch Intro, Play,
  SetSwitch Main: Intro plays, then moves to Main at Intro's exit cue
  (rule `Intro → Main`: exit cue, jump to the playlist start).
* Layers are **custom states**: tracks list (state group, state → `HIRC`
  type 1 object with property offsets); MGR:R uses Volume −96 dB to mute a
  layer. Transition times are `Init.bnk` `STMG` per state group and pair,
  e.g. `bgm_High_Low` Low → High 1 s, High → Low 5 s, `bgm_Zangeki` 0 / 2 s.
  The ramp interpolates linear gain (a dB ramp leaves a hole mid-crossfade).
* Stop actions stop music whose root matches; a bus target (`bgm_pend`,
  `bgm_All_Stop` → bus `bgm`) stops all music. SetGameParameter /
  ResetGameParameter actions (0x13xx / 0x14xx) set global game parameters
  (params: `u8 curve, u8 meaning (2 = offset), f32 value, ...`).

### R-00 (pa10) stage BGM

`bgm_pstart_pa10_start` → music switch `514752768` on switch group
`bgm_Stage_Prologue` (Intro / Main / Break, 115 bpm):

| Node | Content |
|---|---|
| Intro `20587583` | 6.4 s, cues 0.13 / 2.217 s |
| Main `715346925` playlist | seg `1057745232` once (16.8 s, cues 0.13 / 8.478 s) then seg `329672866` looped forever (156.5 s, cues 0 / 148.2 s) |
| Main tracks | `Stage_Prologue_Low` (muted when `bgm_High_Low=High`), `Stage_Prologue_High` (muted when `Low` or `bgm_Zangeki=on`), `Stage_Prologue_PercLoop` (muted when `Low` or `bgm_Zangeki=off`) |
| Break `839389111` | 4.3 s; rule `* → Break`: next bar, 200 ms fade-out |

So: stage/stealth → Low layer; battle → High layer (1 s crossfade); Blade
Mode (`bgm_Zangeki_Enter`) in battle → percussion loop instead of High.

### States the game sets (from the banks and the exe)

| Event (who posts it) | Sets |
|---|---|
| `bgm_init` (boot, `0x009CB6E0`, after loading `sound/bgm/BGM*.bnk`) | `bgm_statusSB_mode=nothing`, `bgm_Zangeki/Filter/Vocal/Vocal_BN/VolumeDown/VolumeDown_Codec=off`, `bgm_High_Low=Low`; game params `bgm_SB_Distance3=25`, `Distance4=50`, `EscapeResetTime=30`, `NoEnemyDelayTime=3` |
| `bgm_pstart` (phase start, `0x00D5E1A0`) | the same reset + `bgm_Battle_Slow=off`, `bgm_boost*` params |
| `bgm_pstart_p%03x_%s` (phase start: phase number hex, `_`, sub-phase name) / `bgm_psub_p%03x_%s` (checkpoint restart) | plays the stage music, sets its switch, `bgm_statusSB_mode=auto3` (pa10) |
| `bgm_p%03x_statusSB_stage/stealth/battle` (SB director, every frame) | `bgm_High_Low=Low/Low/High` (pa10) |
| `bgm_Zangeki_Enter/Exit`, `_SP_` variants (Blade Mode) | `bgm_Zangeki=on/off`, `bgm_Filter=on/off` (bus filter), `bgm_boost_Zangeki` |
| `bgm_Datsu_Enter/Exit`, `bgm_Ripper_*`, `bgm_Codec_*`, `bgm_Menu_*`, `bgm_Paused_*`, `bgm_Redout_*` | Zangeki/Filter, ripper mode, codec/menu volume-down states |
| boss events (`bgm_Mystral_Scene1to2`, `bgm_Sundowner_QTE*`, `bgm_Armstrong3_*`, `bgm_MG_Ray_*`, ...) posted from boss code | boss switches (`bgm_Boss_*`: Intro/Verse/Chorus/QTE/Outro, Inst/Vo) and `bgm_Vocal*` states (vocals on/off) |

Other state groups (Init.txt): `bgm_Vocal`, `bgm_Vocal_BN` (battle vocals),
`bgm_Vocal_Armstrong3`, `bgm_Vocal_DLC2`, `bgm_Khamsin` (High/Low),
`bgm_Battle_Slow`, `bgm_VolumeDown(_Codec)`, `bgm_Filter` (bus states).

**SB director** (`BgmDirector`): `0x009CA910` maps the Wwise state
`bgm_statusSB_mode` to a mode each frame (auto2 1, auto3 2, always_stage 3,
always_stealth 4, always_battle 5, stop 0, nothing 6, game 7; leaving
`nothing` for auto runs `0x009C9950`, the initial status). `0x009C9570`
then, in auto modes: with no enemy for `NoEnemyDelayTime` × 60 frames →
stage (auto3) or stealth (auto2); from stage, nearest enemy ≤ `Distance3` →
battle if an enemy within that range is in combat (`0x00C3CB10`: AI state 4
+ flag 0x2000000) else stealth; from stealth, < `Distance4` and in combat →
battle, ≥ `Distance4` → stage; from battle, ≥ `Distance4` → stage (auto2:
stealth), no enemy in combat within `Distance4` → stealth. Nearest enemy:
`0x00C27930`. Each change posts `bgm_p<phase>_statusSB_<status>`.

### Viewer

```
mgrr-viewer --music bgm_pstart_pa10_start --music-banks sta/ra00.dat          # device
mgrr-viewer --music bgm_pstart_pa10_start --music-banks sta/ra00.dat --sound-wav re/wav/m.wav --seconds 20 \
    --enemy-at 8:12:combat --music-state-at 14.5:bgm_Zangeki_Enter --music-state-at 17.5:bgm_Zangeki_Exit
mgrr-viewer --stage pa10 ...      # boots the director, posts bgm_pstart_pa10_<sub-phase>, ticks it at 60 Hz
  --music-state group=value,...   initial states / switches
  --music-state-at T:group=value  timed state (+ global switch); T:event posts an event
  --enemy-at T:dist[:combat]      enemy for the SB director (T:none = gone); --no-music
mgrr-tool sound-wav sound/bgm/BGM.bnk,sta/ra00.dat bgm_pstart_pa10_start out.wav --pre bgm_init,bgm_pstart --at 12:bgm_High_Low=High
```

The stage loads `sound/bgm/BGM*.bnk`, the common room DAT and the phase DAT,
preloads (decodes) every medium reachable from the start event, then posts
`bgm_init`, `bgm_pstart`, `se_pstart`, `bgm_pstart_pa10`, `se_pstart_pa10`
(both absent on R-00) and `bgm_pstart_pa10_start`.

## Deviations / gaps

* Buses: volumes and auto-ducking are applied (above); bus effects (reverb
  sends, aux buses), HDR, bus voice limits and channel configurations are
  not. Wwise ducks per frame of its own audio thread; we update per 800-frame
  block. The `bgm_Filter` and `bgm_VolumeDown*` states act on bus properties
  through state groups and are therefore still inaudible.
* Game parameters are stored but no RTPC curves are applied (`bgm_boost*`);
  state offsets apply to music tracks only (not to SFX nodes or buses); no
  dialogue events, no virtual voices/priority stealing.
* Music: stingers (triggers `Battle_Intro_sync`, `Datsu`), "same time" and
  random-cue entries, cue filters, music RTPCs and track switch sub-tracks are
  not implemented; fade offsets are read as the fade start relative to the
  sync point; clip automation is read as `gain − 1` with x in seconds;
  transitions to a switch whose new child is the same node are value-only.
  Wwise uses a per-node look-ahead; we schedule the next playlist segment 3 s
  before the exit cue (a switch change in that window drops it again).
* Curve shapes are approximations of Wwise's (log/exp/s-curve families).
* Cone attenuation, 3D path automation and listener-relative routing ignored.
* Output is stereo only; the device is pulled by cpal (Wwise drives its own
  audio thread with a fixed 1024-sample frame).
* The Wwise runtime in the exe has not been mapped in Ghidra; behaviour is
  from the bank data and Wwise semantics. The game's own BGM logic (above)
  is mapped.
