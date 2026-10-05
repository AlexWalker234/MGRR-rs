# USM — CRI Sofdec2 movies (`GameData/movie*/*.usm`)

Demux: `crates/mgrr-formats/src/usm.rs` (chunk walk, `video_info`,
`video_stream`). Decoding: `crates/mgrr-movie` (pure Rust: MPEG-1 video,
CRI ADX audio, alpha merge, streaming from disk; `docs/movies.md`). Tool:
`mgrr-tool usm movie_ui/Title_Alpha.usm`; `cargo run --release -p
mgrr-movie --example movie_dump -- movie/ev0000.usm [--png out.png N]
[--wav dir] [--yuv out.yuv N] [--audio-only]`.

Confirmed: **54 / 54** movies walk chunk by chunk to the exact end (654,057
chunks: `CRID` 54, `@SFV` 218,409, `@SFA` 435,312, `@ALP` 282), and every
one decodes completely: frame counts = `total_frames`, audio = `total_samples`.

## Chunks (big-endian)

| Offset | Type | Field |
|---|---|---|
| 0x00 | char[4] | stream: `CRID` (directory), `@SFV` video, `@SFA` audio, `@ALP` alpha |
| 0x04 | u32 | size of everything after 0x08 |
| 0x09 | u8 | payload offset from 0x08 (0x18) |
| 0x0A | u16 | padding at the end |
| 0x0C | u8 | channel (`@SFA` 0 = main mix, 1 = voice) |
| 0x0F | u8 | kind: 0 data, 1 header (`@UTF` table), 2 section end / metadata, 3 seek table |
| 0x10 | u32 | frame time |
| 0x14 | u32 | time base (seconds = time / base; video steps 100 per frame at 2997 / 3000) |

Header payloads are CRI `@UTF` tables (`mgrr_formats::utf`): `CRIUSF_DIR_STREAM`
(file names, sizes, bitrates; the cutscenes list `evXXXX.sfv`,
`:evXXXX.L.wav` (channel 0) and `evXXXX_EN.wav` (channel 1)), `VIDEO_HDRINFO`
(width, height, display size, `mpeg_codec`, `mpeg_dcprec`, `alpha_type`,
`total_frames`, `framerate_n/d`), `AUDIO_HDRINFO` (`audio_codec` 2 = ADX,
`sampling_rate`, `num_channels`, `total_samples`), `VIDEO_SEEKINFO`
(keyframe byte offsets, every 13 frames).

## MGR:R's movies

| Set | Video | Audio |
|---|---|---|
| `movie/ev*.usm` (51 cutscenes, ids = the scene event table, `docs/movies.md`) | 1280x720 MPEG-1, 29.97 fps, 451–11,895 frames | ADX ch 0 5.1 + ch 1 mono voice, 48 kHz (`docs/formats/adx.md`) |
| `movie/_dummyEvent.usm` (the "event in production" placeholder `0x00E77000` plays for an event without data) | 1280x720, 30 fps, 176 frames | ADX stereo |
| `movie_ui/Title_Alpha.usm` (the title logo, `0x009B6670`) | 1280x720, 30 fps, 136 frames, `@SFV` + `@ALP` (`alpha_type` 1) | none |
| `movie_ui/Title_Alpha_s.usm` | 1024x320 version of the logo (unused on PC) | none |

* Every video payload begins with 0x40 zero bytes, then plain MPEG-1
  elementary stream data: **one picture per chunk** (sequence + GOP headers
  every 13 frames). No encryption.
* **11-bit intra DC precision**: `mpeg_dcprec` is 11 on every movie, and each
  sequence header is followed by TMPGEnc user data (`0xB2`: `"TMPGEXS"`,
  `"IDCPREC\0" "00000008" "00000003"`) — an MPEG-2 feature inside an MPEG-1
  stream. The intra DC coefficient is then `dc_pred` × 1 (not × 8), its
  predictor resets to 1024 and DC sizes up to 11 (MPEG-2's Table B-12 /
  B-13 codes) occur. A plain MPEG-1 decoder fails on the first macroblock.
* The alpha stream is a second MPEG-1 picture whose luma is the alpha in
  limited range (16–235).
* No subtitle (`@SBT`) streams: subtitles are separate (`ui/ev%04x_us.dat`,
  `docs/movies.md`).
