# MOT — MGR:R motion format (`.mot`)

Parser: `crates/mgrr-formats/src/mot.rs` (`Mot::parse`). Tool:
`mgrr-tool mot <dat>` (list) / `mgrr-tool mot <dat> <name>` (dump records).
Sampling / playback: `crates/mgrr-anim` (`docs/anim.md`).

**Sources.** Starting point: the public description of the Bayonetta 2 / MGR:R
format ("MOT2File") in Kerilk's `bayonetta_tools` (`lib/bayonetta/mot.rb`).
Everything below was checked against the retail files: **13,914 / 13,914**
`.mot` members of every DAT in the install parse (`cargo test -p mgrr-formats
--test motions -- --include-ignored`), every Hermite curve has ascending key
frames inside `0..frame_count`, and Raiden's idle (`pl0010_0000`) played on the
pl0100 skeleton keeps both ankles within 5 mm of their start position over the
loop (`cargo test -p mgrr-anim -- --include-ignored`). No Ghidra function has
been matched to the loader yet.

All values little-endian.

## Header

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | char[4] | magic | `mot\0` |
| 0x04 | u32 | version | `0x20120405` (11,667 files), `0x20111109` (2,157), `0x20110412` (90) |
| 0x08 | u16 | flags | 0 (12,323 files) or 2 (1,591); meaning unknown (loop?); meaning unknown (loop?) |
| 0x0A | u16 | frame count | 60 frames per second |
| 0x0C | u32 | record offset | 0x2C, or 0x14 for version `0x20110412` |
| 0x10 | u32 | record count | excluding the terminator |
| 0x14 | u32 | unknown | 0x3C00 (11,177), 0 (2,486), 0x3C01 (202), 1 (40), 0x3C02 (7), 2 (2) — absent in `0x20110412` |
| 0x18 | char[16] | name | e.g. `pl0010_0000` — absent in `0x20110412` |

The oldest version simply stops the header at 0x14; the records are identical in
all three versions.

## Record (0x0C bytes), followed by a terminator record

| Off | Type | Name | Notes |
|---|---|---|---|
| 0x00 | i16 | bone id | global bone id (see "Bone ids"); `-1` = root motion; `0x7FFF` = terminator |
| 0x02 | u8 | track | 0–2 translate x/y/z, 3–5 rotate x/y/z (radians), 7–9 scale x/y/z, 14/15 unknown |
| 0x03 | i8 | encoding | −1 none, 0 constant, 1–8 see below |
| 0x04 | u16 | key count | per-frame value count or key frame count |
| 0x06 | i16 | unknown | always 0 |
| 0x08 | u32 | value / offset | encoding 0: the f32 value itself; else data offset **relative to this record's start** |

Track counts over the install: translation ≈245 k each axis, rotation ≈749 k,
scale ≈98.5 k, track 14/15 ≈5 k each (not used by the player yet).

## Curve encodings

`pghalf` = PlatinumGames 16-bit float: 1 sign bit, 6 exponent bits (bias 47),
9 mantissa bits. Quantised values decode as `base + code * step`.

| Enc | Records in install | Data | Meaning |
|---|---|---|---|
| 0 | 2,026,728 | — | constant (value in the record) |
| 1 | 942 | `n` × f32 | one value per frame from frame 0 |
| 2 | 34,608 | f32 base, f32 step, `n` × u16 | per-frame, quantised |
| 3 | 225,908 | pghalf base, pghalf step, `n` × u8 | per-frame, quantised |
| 4 | 408 | `n` × {u16 frame, u16 pad, f32 value, f32 in, f32 out} | Hermite keys, plain floats |
| 5 | 79,883 | 6 × f32 (value/in/out base+step), `n` × {u16 frame, u16 ×3 codes} | Hermite, u16 codes |
| 6 | 797,776 | 6 × pghalf, `n` × {u8 frame, u8 ×3 codes} | Hermite, u8 codes, absolute frames |
| 7 | 116,235 | 6 × pghalf, `n` × {u8 delta, u8 ×3 codes} | as 6, frame = running sum of deltas |
| 8 | 7,106 | 6 × pghalf, `n` × {u16 **big-endian** frame, u8 ×3 codes} | as 6 with 16-bit frames; 5-byte keys, block padded to 4 bytes |

The 5-byte key size of encoding 8 was confirmed from the gap to the next data
block (`(12 + 5n + 3) & !3` in every case checked).

**Hermite evaluation** between keys `k0` and `k1`, `t = (f - k0.frame) /
(k1.frame - k0.frame)`:
`(2t³−3t²+1)·p0 + (t³−2t²+t)·m0 + (−2t³+3t²)·p1 + (t³−t²)·m1`, with `p0 =
k0.value`, `m0 = k0.out`, `p1 = k1.value`, `m1 = k1.in`. Tangents are used as
stored (already per segment). Before the first key / after the last key the
end value holds. Per-frame curves hold their last value after the end; we
interpolate linearly between whole frames for fractional times.

## Bone ids

Records address bones by the **global bone id** stored in WMB4 bones (+0x00), not
by local index. Resolve with the WMB's three-level translate table
(`Wmb::bone_by_id`; `docs/formats/wmb4.md`). All 234 bone records of
`pl0010_0000` resolve on pl0100. Raiden's motions animate:

* `0x000`–`0x016` body chain (hips, spine, neck, head, arms, legs), `0x100`–`0x112`
  / `0x200`–`0x212` right / left fingers;
* `0x700`–`0x703`, `0x710`, `0x720`, `0x730` — helper/attachment bones (hands,
  feet, back) with keyed translations; not skinned;
* `0x900`, `0xF00`, `0xFFE` — root-level helper bones;
* **not** the `0x5xx` bones (twist/helper bones on arms, legs, shoulders): they keep
  their bind offset and inherit the parent's rotation. The game presumably drives
  them in code (pl0100.exp only touches bone 0xFFF).

Bone `-1` carries the motion's root movement (e.g. `pl0010_0021`, run loop:
translate z 0 → 3.83 m over 39 frames). Translation tracks give the bone's full
local offset (hips `0x000`: y = 1.043 vs bind 1.065), replacing the bind offset.

## Data anomalies

* `em/em0205.dat/em0205_907f.mot`, bone 0x908 track 0: encoding 5 with value
  base `-inf` — samples are non-finite. `Motion::sample` substitutes 0.

## Open questions

* Header flags (2 on 637 files) and +0x14 (`0x3C00` ≈ pghalf/half 1.0?).
* Tracks 14 and 15.
* What drives the `0x5xx` helper bones (twist distribution) in the original.
* Whether the game interpolates per-frame curves or snaps to frames.
