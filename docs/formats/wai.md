# `WwiseInfo*.wai` and the `sfs` sound tables

## `GameData/sound/WwiseInfo.wai`, `WwiseInfoDLC.wai`

Parser: `crates/mgrr-formats/src/wai.rs`.

```text
0x00 u32 version   0x20120925
0x04 u32 count     (9,866 base; 10,655 DLC)
0x08 count × { u32 event id, f32 max radius (m) }   sorted by id
```

Despite the task description's "stream index" guess, the WAI does **not**
index `stream*.cpk` (those CPKs have normal TOCs naming each file
`sound/stream/<wem id>.wem`). It is a per-event table of maximum audible
distances: ids match `Debug/sound/*.txt` event names (800547 =
`et0020_se_mov_hovering_up`, 80 m), voices and UI events have radius 0, 3D
SFX the max distance of their attenuation (25–145 m). `SoundEngine` uses it
the way the game does: a 3D event whose emitter is farther than its radius is
not posted.

The stream archives (`stream.cpk`, `streamEnglish(US).cpk`, `stream_dlc*`) are
mounted separately (`Vfs::open_loose_cpk`); `Cpk` also reads ID-only (`ITOC`)
archives now, although the sound CPKs turned out to have TOCs.

## `SeFootstep*.bin`, `SeCollision*.bin` (`sfs\0`)

Parser: `crates/mgrr-formats/src/sfs.rs`.

```text
0x00 "sfs\0"  0x04 u32 0x14  0x08 u32 group count  0x0C u32 records start
0x10 group count × 16 { u32 n, u16 0, u16 category, u16 0, u16 0xFFFF, u32 offset }
records start: fixed-size records
```

The first group's `n` is the total record count; record size = remaining
bytes / total: **24 bytes in SeFootstep, 32 in SeCollision** (all six files).
Records start with a key `u16 object number, u16 category` (category 1 pl,
2 em, 3 wp?, 4 et?, 0xD ba, 0xE bh, 0xF bm — guessed from object numbers,
e.g. `0x00020190` ↔ `em0190`), and end with a Wwise id:

* SeFootstep: `[-1, part index, 0, 0, switch id]`; the switch is a
  `RigidAttrTypes` surface material (`0xDDC5A09E` = `conc`, `0x9142C7A3` =
  `mtfc`) — which footstep variant a collision part's surface selects.
* SeCollision: `[-1, -1, ?, ?, kind (1/3), id, f32 factor 0.3–1.1]`.

Open: the meaning of the group `offset` field (it does not point at record
boundaries) and the middle words; how the game maps collision parts to
these keys (needs the HKX/collision subsystem).
