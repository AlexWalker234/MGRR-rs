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
| 0x00 | i16 | primitive type; the factory table `0x00ECB5E0` registers a class per type (0 = `espEmt10` billboards, 5/6/21/34 = `cEspStrip2p`, 12/60 = model particles, 104/1/2 = control). Counts: 0: 25,562, 104: 8,196, 1: 6,152, 2: 5,161 ... |
| 0x02 | u16 | particle lifetime in frames, 0 = until faded (`0x00EDB1A0`) |
| 0x04 | u32 | flags OR-ed into the effect (`0x08000000` = use mask texture `TEX+0x06`) |
| 0x08 | u32 | flags (`0x10000000` disables the colour animation, `0x00F0AEF0`) |
| 0x0E | i16 | bone to follow (-2 none, -1 root) |
| 0x15 | u8 | random seed (0 = caller's) |
| 0x16 | i8 | draw layer |
| 0x20 | u32 | variant flags (Raiden's trail: `0x02000000` blue, `0x04000000` red layers) |

## EMIF (0x30) — `0x00F1E9A0`

| Off | Type | Meaning |
|---|---|---|
| 0x00 | u16 | particles per spawn event |
| 0x02 | u16 | frames between events (event every `n + 1` frames) |
| 0x06 | u16 | interval multiplier (0 = 1) |
| 0x0A | u16 | emission time in frames; 0 = forever, 1 = single burst |
| 0x0C | i8 | count growth over time |
| 0x0D | i8 | random extra count |
| 0x0E | i8 | interval change over time |
| 0x0F | u8 | random extra interval |
| 0x10 | u8 | sub-steps per event (interpolates the emitter path; also world vs. local) |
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

## TEX (0xB0)

| Off | Type | Meaning |
|---|---|---|
| 0x00 | f32 | flipbook speed |
| 0x04 | u16 | texture file id (decimal `NNN.wta`) |
| 0x06 | u16 | mask texture file id |
| 0x08 | f32 | size adjustment (strip core layer: -0.1) |
| 0x14 / 0x18 | f32 | pivot (0.5, 0.5) |
| 0x1C | u16 | flipbook rate (100 / 50 / 25 seen; interpreted as % per frame — guess) |
| 0x1E | u8 | first frame (WTA entry) |
| 0x1F | u8 | 1 = single frame |
| 0x26 | u8 | mask frame |

## FWK (0x20) for strips (`cEspStrip2p` init `0x00F2E1E0`)

shorts: [0] extra history samples (4 + n), [1] extra subdivisions (1 + n), [2] smoothing,
[4]/[5] width scales (tenths), [6] layer count (≤ 5). `FVWK` w2 widens a strip layer.

## EMMV (0x1B0)

The emitter's own `MOVE` block (+0x30 bytes); stage effects store their world position
in w1–3 (`ra00.eff` 000.est: (299.6, 18.3, 105.7)).
