# Wwise media (`.wem`)

Parser: `crates/mgrr-formats/src/wem.rs`; decoders: `crates/mgrr-audio/src/decode.rs`,
`codebook.rs`. Tests: `crates/mgrr-formats/tests/sound.rs`,
`crates/mgrr-audio/tests/decode.rs`.

A wem is RIFF/WAVE (little-endian; `RIFX` = console big-endian, not used on PC).
Chunks seen: `fmt `, `data`, `cue `, `LIST`, `smpl` (loops), `JUNK`, `vorb`.

| Where | Count | Codecs |
|---|---|---|
| bank `DATA` (449 banks) | 9,618 | 9,617 Wwise Vorbis, 1 PCM (`ple010` WAVE_FORMAT_EXTENSIBLE) |
| `sound/stream*.cpk` (8 archives) | 7,511 | all Wwise Vorbis |

No Wwise IMA ADPCM files ship with the PC build; the ADPCM decoder is tested
with a synthetic round trip.

## `fmt ` and codec detection

| tag | codec |
|---|---|
| `0x0001`, `0xFFFE` | PCM s16 (`0xFFFE` = extensible, channel mask at +0x14) |
| `0x0002` | Wwise IMA ADPCM |
| `0xFFFF` | Wwise Vorbis |
| `0x0165/0x0166` | XMA (unused) |

## Wwise Vorbis

Every MGR:R Vorbis wem has a **0x42-byte `fmt `** with the `vorb` extension at
`fmt+0x18` (0x2A bytes):

| vorb+ | Field |
|---|---|
| 0x00 | u32 sample count (per channel) |
| 0x04 | u32 mod signal (not 0x4A/0x4B/0x69/0x70 → *modified packets*) |
| 0x10 | u32 setup packet offset (in `data`) |
| 0x14 | u32 first audio packet offset |
| 0x24 | u32 uid |
| 0x28 | u8 blocksize 0 exponent, u8 blocksize 1 exponent |

Packets in `data` have a 2-byte size header (no granule). The Vorbis
identification and comment headers are absent; the setup header is stripped:

* codebooks are 10-bit indices into a fixed library of packed codebooks;
* floor/residue/mapping types, the time-domain section, window and transform
  types are omitted;
* audio packets lack the packet-type bit and the previous/next window flags.

`decode_vorbis` rebuilds standard packets the way ww2ogg does (re-implemented,
no code copied): synthesised identification packet; setup header with each
codebook expanded from the library (dimensions 4→16 bits, entries 14→24,
sync `BCV`, codeword lengths with a 3-bit width → 5 bits, lookup type 1→4 bits,
type-1 values copied), floors written back as type 1, residue types widened
to 16 bits, mapping/mode types re-inserted; audio packets get a 0 type bit and,
for long blocks, the previous window flag (last packet's mode) and next window
flag (peeked from the next packet's mode bits). The packets go straight into
`lewton` (pure Rust, no Ogg container needed); output is trimmed to the
sample count.

### The codebook library

ww2ogg ships the library as `packed_codebooks_aoTuV_603.bin`. Its origin is
the aoTuV/libvorbis static books (BSD-style licence), but the packed file is a
binary blob of unclear provenance, so it is **not** embedded. Instead
`CodebookLibrary::from_install` reads it from the user's own
`METAL GEAR RISING REVENGEANCE.exe`: the Wwise runtime there carries the same
library as a table of **599 pointers (598 books + end)** in `.data` (file
offset `0x0172FD68`, books at file `0x0140DDC8`.. in the Steam build). The
table is found by structure (longest run of 500–1000 increasing pointers with
small strides), and every book is checked to rebuild within its byte range.

## IMA ADPCM (Wwise)

Blocks of `block_align` bytes = one 0x24-byte sub-block per channel (not
nibble-interleaved): `s16 first sample, u8 step index, u8 reserved`, 32 bytes of
nibbles (low nibble first) → 65 samples per channel per block.

## Decode results (whole install)

`cargo test -p mgrr-audio --test decode -- --include-ignored`
(`decode_everything`, ~3 min):

* **17,129 / 17,129 decoded** (9,618 embedded + 7,511 streamed);
* every non-truncated file decodes to exactly its header sample count; the
  509 bank-embedded **prefetch heads** (truncated `data`) decode their
  available part (the engine plays the streamed copy);
* 17,069 have RMS > 1e-4 (the rest are intentionally near-silent), 33 peak above
  1.5 (Vorbis overshoot on loud hits; the mixer limits).

Spot checks (`re/wav/`): spectrograms show decaying envelopes and harmonic
lines, not broadband noise.
