# RAD — radio (codec) sequences (`.rad`)

Parser: `crates/mgrr-formats/src/rad.rs` (`Rad`, `Record`, `Command`).
Player: `crates/mgrr-game/src/radio/codec.rs` (`docs/radio.md`).

Where: `ckmsg/ckmsg_<phase>_us.dat` → `Codec_<phase>.rad` (a phase's real-time
radio, loaded with `ckmsg_<phase>.mcd` by `0x00CCA3F0`) and
`ckmsg/ckmsg_codec_<n>st_us.dat` → `Codec_<n>st.rad` (the codec call menu,
`0x00CE2450`). Every `.rad` of the game parses and every version-1 talk line
has its subtitle in the DAT's MCD (`cargo test -p mgrr-formats --test radio
-- --include-ignored`).

## Layout

```text
0x00 "RAD\0"
0x04 u32 record count
0x08 u32 version (1; 0 in a few older phases)
0x0C u32 0
0x10 records × 0x24
     entries   × 0x20 (version 0: 0x18)
     strings
```

All offsets count from 0x10.

| Record (0x24) | |
|---|---|
| +0x00 u32 | number |
| +0x04 u32 | kind: 0 none, 1 real-time radio (`hud0016` window), 2 forced codec window; the display manager `0x00985920` also knows 0x14–0x16, 0x1E–0x20, 0x3C–0x3E, 0x46–0x48 (forced kinds with `bgm_Codec_enter`) |
| +0x08 u32 | entries offset |
| +0x0C u32 | entry count |
| +0x10 u32 | name hash `crc32(lowercase name) & 0x7FFFFFFF` (`0x00E03EA0`; trigger actions and `CodecSeqEnd` name sequences by it) |
| +0x14 char[16] | name (`pa10_009`) |

| Entry (0x20) | |
|---|---|
| +0x00 u32 | 0 |
| +0x04 u32 | command |
| +0x08… u32 a, b, c, d, e, f | per command |

| Command | Fields | Exe |
|---|---|---|
| 0 window | `a` 1 open / 0 close, `b` character, `d` placement | `0x0093A590` → `0x00985D60` / `0x00984680` |
| 1 talk | `a` character, `b` → line id string (version 0: the line id's hash, named by `ckmsg_<phase>_lineid_list.dat`), `c` face expression (with game flag 0x30), `d` 1 = stop voice and face at the end, `e` face expression (default; 99 = talk), `f` −1 | `0x0093A7A0` |
| 2 wait | `a` = `seconds << 16 | milliseconds` (version 1), whole seconds (version 0) | `0x0093A6C0` |

The talk line id (`R00h1000_101010`, `S0003000_121010`) is the Wwise event
of the voice in `pl/plffff_us.dat` and, hashed like the name, the MCD event
of its subtitle. Ids without a voice (`PG0003`…) are tutorial pages.

Characters (`0x0188DC30`, the name plate table of `0x00D2B2D0`): 0 Raiden,
1 Boris, 2 Kevin, 3 Courtney, 4 Doktor, 5 Wolf, 6 George, … 12 Sunny;
0, 0xD, 0xE, 99 and 0x62 open no window.
