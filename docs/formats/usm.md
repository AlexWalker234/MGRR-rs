# USM — CRI Sofdec2 movies (`GameData/movie*/*.usm`)

Parser: `crates/mgrr-formats/src/usm.rs` (chunk walk, `video_info`,
`video_stream`). Tool: `mgrr-tool usm movie_ui/Title_Alpha.usm`. Decoding is
subsystem 9; the title logo is decoded through ffmpeg for now (`mgrr-ui::movie`).

Confirmed: **54 / 54** movies walk chunk by chunk to the exact end (654,057
chunks: `CRID` 54, `@SFV` 218,409, `@SFA` 435,312, `@ALP` 282).

## Chunks (big-endian)

| Offset | Type | Field |
|---|---|---|
| 0x00 | char[4] | stream: `CRID` (directory), `@SFV` video, `@SFA` audio, `@ALP` alpha |
| 0x04 | u32 | size of everything after 0x08 |
| 0x09 | u8 | payload offset from 0x08 (0x18) |
| 0x0A | u16 | padding at the end |
| 0x0C | u8 | channel |
| 0x0F | u8 | kind: 0 data, 1 header (`@UTF` table), 2 section end / metadata, 3 seek table |
| 0x10 | u32 | frame time |
| 0x14 | u32 | time base (seconds = time / base; the movies step 100 per frame at 3000) |

Header payloads are CRI `@UTF` tables (`mgrr_formats::utf`): `CRIUSF_DIR_STREAM`
(file names, sizes, bitrates), `VIDEO_HDRINFO` (width, height, display size,
`mpeg_codec`, `alpha_type`, `total_frames`, `framerate_n/d`), `VIDEO_SEEKINFO`
(keyframe byte offsets).

## MGR:R's movies

* `movie/`: 51 cutscenes (`ev*.usm`, 906–11,895 frames) at 1280x720 MPEG-1
  (`mpeg_codec` 1), 29.97 fps, plus `_dummyEvent.usm` (176 frames at 30 fps).
  Audio is in `@SFA` chunks (not looked at yet; subsystem 9).
* `movie_ui/Title_Alpha.usm`: the title logo, 1280x720, 136 frames at 30 fps,
  played by `0x009B6670` from the title task `0x009A7220`. It has an `@SFV`
  colour stream and an `@ALP` stream (`alpha_type` 1). The alpha is a second
  MPEG-1 picture whose luma is the alpha (limited range 16–235).
  `Title_Alpha_s.usm` is a 1024x320 version.
* Every video payload begins with 0x40 zero bytes, then plain MPEG-1 elementary
  stream data. There is no encryption: from the `00 00 01 B3` sequence header
  on, any MPEG-1 decoder plays it.
