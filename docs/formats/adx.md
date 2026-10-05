# ADX — CRI ADX audio (the `@SFA` streams of the USMs)

Decoder: `crates/mgrr-movie/src/adx.rs` (`AdxHeader`, `AdxDecoder`). Every
cutscene carries two ADX streams (`AUDIO_HDRINFO.audio_codec` 2 = ADX; 4
would be HCA, which MGR:R does not use).

## Header (big-endian; the first `@SFA` data chunk of each channel, 0x120 bytes)

| Offset | Type | Field | MGR:R |
|---|---|---|---|
| 0x00 | u16 | `0x8000` | |
| 0x02 | u16 | data offset − 4 (`(c)CRI` ends there) | 0x11C |
| 0x04 | u8 | encoding | 3 = standard 4-bit ADPCM |
| 0x05 | u8 | frame size | 18 |
| 0x06 | u8 | bits per sample | 4 |
| 0x07 | u8 | channels | 6 (main) / 1 (voice) / 2 (`_dummyEvent`) |
| 0x08 | u32 | sample rate | 48000 |
| 0x0C | u32 | total samples (per channel) | = `AUDIO_HDRINFO.total_samples` |
| 0x10 | u16 | high-pass cut-off (Hz) | 500 |
| 0x12 | u8 | version | 4 |
| 0x13 | u8 | flags | 0 — **not encrypted** (8 / 9 would be the keyed ADX schemes; the exe needs no key for its movies) |

## Frames

18 bytes per channel and frame: a big-endian `i16` scale, then 32 signed
4-bit samples (high nibble first). Channels are interleaved frame by frame
(6 × 18 bytes for the 5.1 track). Prediction (standard ADX):

```text
z = cos(2π · highpass / rate);  a = √2 − z;  b = √2 − 1
c = (a − √((a + b)(a − b))) / b
coef1 = trunc(c · 8192);  coef2 = trunc(−c² · 4096)       (500 Hz @ 48 kHz: 7400, −3342)
sample = nibble · (scale + 1) + ((coef1 · h1 + coef2 · h2) >> 12), clamped to i16
```

A frame whose scale has the top bit set (`0x8001`) ends the stream; the
decoder also stops at `total_samples`.

## The two tracks

| `@SFA` channel | CRID name | Content |
|---|---|---|
| 0 | `:evXXXX.L.wav` | 5.1 music + effects, channel order **L, R, Ls, Rs, C, LFE** |
| 1 | `evXXXX_EN.wav` | English voice, mono |

Channel order measured on ev0020 (`re/movies/chan.py`, not in git):
channel 5 has 99 % of its energy below 120 Hz (LFE), channel 4 the most
speech-band energy (centre), 2 / 3 correlate with each other (0.76) and
with 0 / 1 (0.47 / 0.48: surrounds). CRI Mana plays channel 1 as its "sub
audio" (`AttachSubAudioInterface`, `0x012E9B50`).

Checked: all 51 cutscenes + `_dummyEvent` decode to exactly
`total_samples` per channel (`cargo test -p mgrr-movie --release --test
movies -- --include-ignored`).
