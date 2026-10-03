# Audio (`crates/mgrr-audio`)

Formats: `docs/formats/bnk.md`, `wem.md`, `wai.md`.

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

## Deviations / gaps

* No bus hierarchy: bus volumes, ducking, HDR, effects (reverb sends), aux
  buses — `Init.bnk` buses are not parsed. Levels are therefore the actor-mixer
  levels only, with a master gain of 1 and a limiter.
* No RTPCs (game parameters), no state-group property offsets, no dialogue
  events, no music (next subsystem), no virtual voices/priority stealing.
* Curve shapes are approximations of Wwise's (log/exp/s-curve families).
* Cone attenuation, 3D path automation and listener-relative routing ignored.
* Output is stereo only; the device is pulled by cpal (Wwise drives its own
  audio thread with a fixed 1024-sample frame).
* The Wwise runtime in the exe has not been mapped in Ghidra; behaviour is
  from the bank data and Wwise semantics.
