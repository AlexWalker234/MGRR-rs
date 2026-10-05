# EST / SST — effect emitter tables

Parser: `crates/mgrr-formats/src/est.rs` (`Est::parse`, typed views `Part`, `Move`,
`Emitter`, `TexInfo`, `FreeWork`). Simulation: `crates/mgrr-fx` (`docs/fx.md`).

**Sources.** The block names and sizes come from the engine's own table at
`0x018D7AB8` (16-byte rows: tag, size, offset in the runtime record, struct name).
Field meanings were read off the particle code (addresses below) and checked
statistically over all 65,404 records (`re/scripts/estfield.py`, not in git).
Field names from F-SERVO (NieR:Automata, same engine family) were only a starting
point; several differ.

## File layout (little-endian)

| Off | Type | Meaning |
|---|---|---|
| 0x00 | char[4] | `EFF\0` |
| 0x04 | u32 | record count |
| 0x08 | u32 | offset of record offsets (u32 each, absolute) |
| 0x0C | u32 | offset of the block table |
| 0x10 | u32 | end of the block table |
| 0x14 | u32 | block-table entry size (16) |
| 0x18 | u32 | type count (23 in every file) |

Block table: `record count × 23` entries `{u32 0, char[4] tag, u32 size, u32 offset}`;
the offset is relative to the record's start, size 0 = block absent. Every record has
`PART`, `MOVE`, `EMIF`, `TEX `.

| Slot | Tag | Size | Engine struct | Records |
|---|---|---|---|---|
| 0 | PART | 0x40 | sEffectParticleGenerationData | 65,404 |
| 1 | MOVE | 0x180 | sEffectMoveData | 65,404 |
| 2 | EMIF | 0x30 | sEffectEmitterData | 65,404 |
| 3 | TEX  | 0xB0 | sEffectTextureInfoData | 65,404 |
| 4 | SZSA | 0x60 | sEffectSizeSinAnimation | 582 |
| 5 | PSSA | 0x60 | sEffectPosSinAnimation | 1,407 |
| 6 | RTSA | 0x60 | sEffectRotSinAnimation | 246 |
| 7 | FVWK | 0x50 | sEffectFreeVecWork | 12,844 |
| 8 | FWK  | 0x20 | sEffectFreeWork | 34,744 |
| 9 | EMMV | 0x1B0 | EffectEmitterMoveData | 15,110 |
| 10–14 | EMSA EMPA EMRA EMFV EMFW | | Emitter_* variants | 26 – 1,974 |
| 15–22 | MJSG MJCM MJNM MJMM MJDT MJFN MJCM MJVA | | ModelShader* (model particles) | 4 – 3,951 |

## PART (0x40)

| Off | Type | Meaning |
|---|---|---|
| 0x00 | i16 | object class `esp<NN>` (factories `0x00ECB5E0` for 0..0x35, `0x009F7260` for 60 and 100..170); the table of types is in `docs/fx.md`. Counts (`mgrr-tool eff-kinds all`, 60,362 records of the effect packs): 0: 23,829, 104: 7,685, 1: 5,605, 2: 4,508, 12: 2,076, 41: 1,884, 45: 1,720, 60: 1,702, 20: 1,523, 18: 1,425, 9: 1,376 ... |
| 0x02 | u16 | object lifetime in frames, 0 = until faded (`0x00EDB1A0`) |
| 0x04 | u32 | flags → object `+0x38`: `0x08000000` mask texture `TEX+0x06`; `0x20000000` record disabled; `0x00020000` / `0x00010000` random U / V flip; `0x04000000` mask animates with the colour flipbook; `0x80` frame blending |
| 0x08 | u32 | flags → object `+0x3C`: `0x00200000` soft particle (range `TEX+0x54`); `0x10000000` alpha-multiplied mask (`espshaderalmask`) and no colour animation (`0x00F0AEF0`); `0x800` pitch fade (`0x00F416F0`) |
| 0x0C | u16 | sub-id: an effect started with a sub-id other than 0xFF only starts the records with this value (`0x00F12490`) |
| 0x0E | i16 | bone to follow: ≥ 0 bone id, -1 root, -2 none (world), -3 screen space, -4..-13 camera-relative layers (*inferred*) |
| 0x14 | u8 | group: 0xFF = started with the effect; other values are started by spawner records (`esp01` FWK[2], `esp02` byte 0x14) |
| 0x15 | u8 | random seed (0 = caller's) |
| 0x16 | i8 | draw layer |
| 0x20 | u32 | variant flags (Raiden's trail: `0x02000000` blue, `0x04000000` red layers) |

## EMIF (0x30) — `0x00F1E9A0`

| Off | Type | Meaning |
|---|---|---|
| 0x00 | u16 | particles per spawn event |
| 0x02 | u16 | frames between events (event every `n + 1` frames) |
| 0x04 | u16 | emitter class: `espEmt<n>` = factory `0x8000 + n` (`0x00F43B00`) |
| 0x06 | u16 | interval multiplier (0 = 1) |
| 0x08 | u16 | start delay in frames: the record starts once the effect's age crosses it (`0x00F12490` / `0x00F39810`) |
| 0x0A | u16 | emission time in frames; 0 = forever, 1 = single burst |
| 0x0C | i8 | count growth over time |
| 0x0D | i8 | random extra count |
| 0x0E | i8 | interval change over time |
| 0x0F | u8 | random extra interval |
| 0x10 | u8 | sub-steps per event (interpolates the emitter path); non-zero frees the objects from their bone (`0x00EFCBB0`: world space) |
| 0x11 | i8 | quality/LOD group |
| 0x12 | i8 | distance cull (index into a camera distance table) |

## MOVE (0x180) — init `0x00EDCEA0`, update `0x00F0B160`

Word `wN` = byte offset `4N`.

| Words | Meaning |
|---|---|
| w0 | flags: `0x40000000` colour anim, `0x20000000` acceleration, `0x10000000` spin, `0x08000000` size anim, `0x00020000` polar velocity, `0x00040000` extra force |
| w1–3 | spawn offset |
| w4–6 | spawn half-extents; shape byte at `+0x151` (0 box, 1–6 sphere/disc variants) |
| w7–9, w10–12 | velocity ± random (m/frame). Polar mode: speed w7 ± w10 along +X, rotated by ±w11/±w12 and base w8/w9, angles in units of 1000° |
| w13 | velocity multiplier per frame (drag) |
| w14–16 | acceleration (m/frame²), from frame w31 on |
| w17–19, w20–22 | rotation ± random (degrees) |
| w23–25, w26–28, w29 | spin ± random (deg/frame), spin drag |
| `+0x78` / `+0x79` | size mode / colour mode |
| w33 / w32, w35 / w34 | size x (metres) / height factor, ± random |
| w36, w37 ± w45, w46 × w42; w38, w39 | size mode 0: size velocity per frame and its damping |
| w36–40 / w41–45, `+0xB8` | size mode 1: key times (fractions) / values, duration |
| w50–53, w54–57 | RGBA ± random (HDR, alpha may be > 1) |
| `+0xE8` / `+0xEA` | hold frames / fade-in frames |
| w59–61, `+0x17C` | colour mode 0: RGB multiplier per frame after a delay |
| w62, w63 | colour mode 0: alpha multiplier per frame after hold, − random; particle dies below alpha 0.01 |
| w59–62 / w63–78, `+0x13C` | colour mode 1: key times / 4 RGBA keys, duration |
| w85–87, w88/89, w90, w92/93, w94 | further vectors (z/w size, acceleration scale; not used yet) |

Random values come from a per-emitter LCG `x·0x19660D + 0x3C6EF35F`, mapped to
`1 − (x >> 8)·2⁻²³`.

## TEX (0xB0) — flipbook `0x00ED4FF0` / `0x00EDFDA0`, blend / shader `0x00F26850` / `0x00F5E080`

| Off | Type | Meaning |
|---|---|---|
| 0x00 | f32 | speed multiplier (not used by the flipbook code) |
| 0x04 | u16 | texture file id (decimal `NNN.wta`, own pack then core); 0xFE / 0xFF = frame buffer (distortion), 0xFC.. = none |
| 0x06 | u16 | mask texture file id |
| 0x08 | f32 | size adjustment (strip core layer: -0.1) |
| 0x0C / 0x10 | f32 | near fade: invisible closer than `near` m, fading in over `len` (`0x00EDBF30`) |
| 0x14 / 0x18 | f32 | pivot (0.5, 0.5) |
| 0x1C | i16 | flipbook speed: frames advanced per game frame = n × 0.01 |
| 0x1E | u8 | first frame (WTA entry) |
| 0x1F | u8 | frame count (0 = to the last WTA entry, 1 = single frame) |
| 0x20 | u32 | bit 31 loop, bit 30 hold the last frame; neither = the object dies at the end |
| 0x24 | u8 | random start-frame range |
| 0x25 | u8 | blend: index into the table at `0x016DFCF0` (0 alpha, 1 additive, 2 subtract, 3 dest-colour multiply, 4 max, 5 screen, 6/13/15 pre-multiplied, 7/8 blend-factor, 9 opaque, 10/14 multiply-add; colour pre-multiplied by alpha for 3/6/10/12/15) |
| 0x26 | u8 | mask frame |
| 0x27 | u8 | frames before the flipbook starts |
| 0x2E | u8 | shader family (selector table `0x016E1C18`) |
| 0x2F | u8 | 1 = shimmer (distortion) shaders |
| 0x51 | u8 | random extra flipbook speed (× 0.01 × rand) |
| 0x54 | f32 | soft-particle range in metres (with PART+8 `0x200000`) |
| 0x60 / 0x64 | f32 | far fade: full up to `start` m, gone past `end` (`0x00EDC040`) |

## FWK (0x20) by object type

| Type | Fields (shorts `[n]`, bytes `+0xNN`) |
|---|---|
| strips (`cEspStrip2p` `0x00F2E1E0`) | [0] extra history samples (4 + n), [1] extra subdivisions (1 + n), [2] smoothing, [4]/[5] width scales (tenths), [6] layer count (≤ 5); `FVWK` w2 widens a layer |
| 1 `esp01` (`0x00F2D7B0`) | [0] mode (0 own group [2], 1 core effect [1], 2 own-pack effect [1]), [5] random id upper bound, +0x13 global-flag condition 1..5 |
| 2 `esp02` (`0x00F2DC30`) | +0x13 start once (≠ 0), [1] mode (0 own group +0x14, 1 core, 2 own pack), [2] effect id, [6] global-flag condition 1..5 |
| 7 `esp07` (`0x00F2F020`) | [0] box centre metres ahead of the camera (+ FVWK w0–2), [1] half size R, [2] height + % of R, [3] edge fade band % of R |
| 18 `esp18` (`0x00F32270`) | [0]/[1]/[2] as `esp01`, +0x12 = 1 sun flare, [5] screen-edge band %, [6] max distance, [7] fade-start distance, [3]/[4] facing limits |
| 25 `esp25` | u32 1 = sound id |
| 32 `esp32` (`0x00F35BC0`) | [0] mode (< 4), [1]/[2] restitution %, [3] bounces, [4] model mode, [6] × const, +0x13 model, [10] model variant |
| 104 `esp104` (`0x009D86D0`) | [0] hit id, [3] mode 0..2, [4] direction source, +0x10 / +0x11 options |
| 105 `esp105` | [0] global effect flag bit |

## EMMV (0x1B0)

The emitter's own `MOVE` block (+0x30 bytes); stage effects store their world position
in w1–3 (`ra00.eff` 000.est: (299.6, 18.3, 105.7)).
