# Wwise SoundBank (`.bnk`)

Parser: `crates/mgrr-formats/src/bnk.rs`. Test: `crates/mgrr-formats/tests/sound.rs`
(`all_banks_and_wems_parse`, `pl0010_bank_structure`).

MGR:R links Audiokinetic **Wwise 2012.x**. Banks are **version 72** (`0x48`); a
few object banks (`ba0011`, `ba0013`, ...) are version 70 with the same layout.
Locations:

* members of object DATs: `pl/pl0010.dat` → `pl0010.bnk`, `core.dat` → `core.bnk`,
  `em/*.dat`, `ba/bh/bm/*.dat`, `wp/*.dat`, room DATs, `ph*/*.dat` (BGM), `_us`
  DATs hold the English voice banks (`pl/ple010_us.dat` → `ple010.bnk` =
  Raiden's voice), 444 in total;
* loose: `GameData/sound/Init.bnk`, `InitDLC3.bnk` (buses, states, game
  parameters), `sound/bgm/BGM*.bnk` (music, next subsystem).

Coverage: **449/449 banks parse, 0 HIRC objects not consumed byte-exactly**
(18,270 sounds, 17,293 actions, 13,334 events, 3,310 random/sequence, 268
switch, 633 actor-mixer, 102 layer containers, 3,966 attenuations; buses,
states, music objects and effects are kept raw).

## Chunks

All little-endian: `tag[4]`, `u32 size`, body.

| Chunk | Body |
|---|---|
| `BKHD` | `u32 version (72)`, `u32 bank id` (FNV-1 of the bank name), `u32 language id`, `u32 feedback` |
| `DIDX` | `n × { u32 wem id, u32 offset (in DATA), u32 size }` |
| `DATA` | concatenated `.wem` files (16-byte aligned) |
| `HIRC` | `u32 count`, then `count × { u8 type, u32 size, body }`; body starts with `u32 id` |
| `STID` | `u32 type, u32 count, count × { u32 bank id, u8 len, char name[len] }` |

## HIRC object types (v72)

1 State · 2 Sound · 3 Action · 4 Event · 5 Random/Sequence container · 6 Switch
container · 7 Actor-mixer · 8 Bus · 9 Layer container · 10–13 music segment /
track / switch / random-sequence · 14 Attenuation · 15 Dialogue event · 18/19
FX share-set / custom · 20 Aux bus.

### NodeBaseParams (sounds, containers, actor-mixers)

| Field | Type |
|---|---|
| bIsOverrideParentFX, uNumFx | u8, u8; if n: u8 bypass bits + n × {u8 index, u32 fx id, u8 share-set, u8 rendered} |
| OverrideBusId, DirectParentID | u32, u32 |
| bPriorityOverrideParent, bPriorityApplyDistFactor | u8, u8 |
| props | `u8 n, u8 id[n], u32 value[n]` (`AkPropBundle`) |
| ranged props | `u8 n, u8 id[n], {f32 min, f32 max}[n]` (randomisation) |
| positioning | `u8 bits` (bit 0 = override parent); if set: `u8 is3D`; 2D: `u8 panner`; 3D: `u32 type (2 user-defined, 3 game-defined)`, `u32 attenuation id`, `u8 spatialized`; type 3: `u8 dynamic`; type 2: path automation (`u32 mode, u8 loop, s32 transition, u8 follow, u32 nv, 16·nv, u32 np, 8·np, 8·np`) |
| aux | `u8 overrideGame, u8 useGame, u8 overrideUser, u8 hasAux` (+ 4 × u32 when set) |
| adv settings (9 bytes) | `u8 virtual queue, u8 kill newest, u8 use virtual, u16 max instances, u8 global limit, u8 below threshold, u8 max-inst override, u8 virtual override` |
| state chunk | `u32 n × { u32 group, u8 sync, u16 m × {u32 state, u32 instance} }` |
| RTPCs | `u16 n × { u32 rtpc id, u32 param id, u32 curve id, u8 scaling, u16 m, m × {f32 x, f32 y, u32 interp} }` |

Property ids (`AkPropID`, v ≤ 88): 0 Volume (dB), 1 LFE, 2 Pitch (cents), 3 LPF
(0–100), 5 Priority, 7 Loop (int; 0 = infinite), 0x0E DelayTime (ms, int),
0x0F TransitionTime (ms), 0x10 Probability, 0x16 GameAuxSendVolume, ...
Volume/pitch/LPF values are floats; delay/transition/loop/priority integers.

### Sound (type 2)

`u32 plugin` (codec: `0x00040001` Vorbis, `0x00010001` PCM, `0x00020001` ADPCM;
type nibble 2 = source plug-in such as Silence, then `u32 size + params`),
`u32 stream type` (0 in-bank, 1 streamed, 2 prefetch), `u32 source id` (= wem
id), `u32 file id` (bank id or stream file), and **only if stream type ≠ 1**
`u32 offset, u32 in-memory size`; `u8 source bits` (bit 0 language-specific);
then NodeBaseParams.

Streamed media are `sound/stream*.cpk` entries named `<source id>.wem`;
language-specific ones (voices) are in `stream*English(US).cpk`. Prefetch
sounds keep the first part of the wem in the bank's DATA (`data` chunk shorter
than its header says).

### Random/sequence container (type 5)

NodeBaseParams, `u16 loop count`, `f32 transition time, min, max`, `u16 avoid
repeat count`, `u8 transition mode`, `u8 random mode` (0 normal, 1 shuffle),
`u8 mode`, `u8 × 5` (using weight, reset playlist, restart backward, continuous,
global), children (`u32 n, u32 ids`), playlist (`u16 n × {u32 id, s32 weight}`).

`mode`: **0 = random, 1 = sequence** — inferred from the data (all but one of
MGR:R's containers are mode 0 with avoid-repeat 1, i.e. variation pools; the
only continuous playlist is mode 1 without reset). wwiser's enum order was not
confirmed against the exe.

### Switch container (type 6)

NodeBaseParams, `u32 group type` (0 switch, 1 state), `u32 group`, `u32
default switch`, `u8 continuous validation`, children, `u32 n × {u32 switch,
u32 m, u32 nodes[m]}`, `u32 n × {u32 node, u8 first only, u8 continue, u32
on-switch mode, s32 fade out, s32 fade in}`. Footsteps switch on
`RigidAttrTypes` (surface: `conc`, `mtpl`, `sand`, ...).

### Actor-mixer (7), layer container (9)

NodeBaseParams + children. Layers then list `u32 n` layers with crossfade
RTPCs and associated children (kept raw).

### Action (type 3)

`u16 type`, `u32 target`, `u8 is bus`, props, ranged props, then type-specific
parameters. Types seen: `0x0403` Play (`u8 fade curve, u32 bank id`), `0x0102`
/ `0x0103` Stop (event / game object), `0x0104/5` Stop all, `0x1901` SetSwitch
(`u32 group, u32 value`), `0x1204` SetState, pause/resume, volume/pitch/LPF
setters, SetGameParameter, Seek. Delays: prop 0x0E (ms) + its random range.

### Event (type 4)

`u32 n, u32 action ids[n]`. Event id = FNV-1 32 of the lowercase event name.

### Attenuation (type 14)

`u8 cone enabled` (+ `f32 inside°, outside°, outside volume, low-pass`),
`s8 curve to use[4]` (dry volume, wet volume, LPF, spread; −1 = none), `u8 n`
curves `{u8 scaling, u16 m, m × {f32 distance, f32 value, u32 interp}}`, RTPCs.
Volume curves with scaling 2 (`dB_96_3`) store **linear gain − 1**: −0.99998 =
−96.3 dB (silence). Example (pl0010): dry volume 0 → 2.05 m constant, S-curve
to silence at 30 m; LPF 0 → 39 between 2.5 and 30 m.

Interpolations (`AkCurveInterpolation`): 0 Log3, 1 Sine, 2 Log1, 3 InvSCurve,
4 Linear, 5 SCurve, 6 Exp1, 7 SineRecip, 8 Exp3, 9 Constant.

## How it was confirmed

Field layouts are the v72 branches of bnnm's wwiser description; every bank in
the install parses with each object's body consumed exactly (the adv-settings
block is 9 bytes, curve-to-use has 4 entries, game-defined 3D positioning has
one extra byte — all verified this way). Event ids match `Debug/sound/*.txt`
names via FNV-1.

## Open questions

* Bus hierarchy (`Init.bnk` type 8) and its volumes/ducking are not parsed.
* Layer container layer definitions and music objects (types 10–13) are raw.
* The Wwise runtime inside the exe (Ghidra) has not been mapped yet.
