# TRG — phase triggers (`.trg`, `.tgs`)

Parser: `crates/mgrr-formats/src/trg.rs` (`Trg`, `Trigger`, `Cond`, `Action`).
Runner: `crates/mgrr-game/src/radio/trigger.rs` (`docs/radio.md` "Triggers").

Where: `pha/<phase>.dat` → `<phase>.trg` (and `<phase>.tgs`, same format, a
second list loaded with it). The game's scripting of a phase: sub-phase
changes, enemy waves, radio calls, flags, tutorials, objective markers,
camera hints. Loaded by `0x00C9C2B0` into 0x3C-byte runtime triggers; the
condition factory `0x00C980D0` (ids 0..0x85) and the action factory
`0x00C99A70` (ids 0..0x200) build `Trigger::cCond*` / `Trigger::cAct*`
objects (class names from RTTI, tables in `trg.rs`). Every `.trg` / `.tgs`
of the game parses (`cargo test -p mgrr-formats --test radio --
--include-ignored`).

## Layout

```text
0x00 "TRG\0"
0x04 u32 version (17; 16 and 15 in a few test / VR phases)
0x08 u32 trigger count
0x0C triggers
```

| Trigger header (version 17: 32 bytes) | |
|---|---|
| +0x00 u32 | id |
| +0x04 u32 | repeat: −1 re-arms after firing (*inferred*) |
| +0x08 u32, +0x0C u32 | from: flag (1 = special name), sub-phase hash |
| +0x10 u32, +0x14 u32 | to: flag, sub-phase hash |
| +0x18 f32 | delay in seconds (× 60 → frames) |
| +0x1C u32 | 0 (absent in version 16: 28 bytes) |

Version 15 (76 bytes): id, repeat, `char from[32]`, `char to[32]`, f32 delay;
the names are hashed at load (`0x00C9C080`; a leading `@` / `&` marks a
special name).

Sub-phase hashes are `crc32(lowercase name) & 0x7FFFFFFF`; `@all`
(`0x7E092FEE`) arms the trigger in every sub-phase. The window is inclusive,
in the order of the phase's `<phase>_sub.bxm` (`0x00C90C40`).

Then one condition block and one action block:

```text
u32 size (including these 8 bytes), u32 type, parameters
```

* Composite conditions — Sequence 0, And 1, Or 2, DisorderedSequence 7 —
  hold `u32 count` × (block, `u32 not`).
* The action Array (0x8A) holds `u32 count` × block.
* Names (sub-phases, codec sequences) are NUL-terminated strings in the
  parameter words (`CodecStart "pa10_009"`).

Conditions the radio uses: Time 3 (frames), Area 4 (prim id of
`<phase>_psca.bxm` / `_sca.bxm`), Once 0xB, True 0xC,
EnemyFinishByNumber 0x15, EnemyCountByNumber 0x17 (corps, op, count),
EnemyFinishHP0ByNumber 0x1B, Flag 0x1F / NotFlag 0x26 (phase flags
`0x018ABF30`), EnemyNotSetByNumber 0x24, RoomEventEnd 0x3A, CodecSeqEnd 0x3B,
IsNowBattle 0x57, IsAnyCodec 0x6C, IsDifficulty 0x6E, GenericFlag 0x73.

Actions: Subphase 0xB, EnemyByNumber 0xE, FlagOn 0x2D, FlagOff 0x2E,
TutorialStart 0x4A, RoomEvent 0x5A, CodecStart 0x70, SetNextCodec 0x7D,
CodecEnd 0x8F, CodecEndAll 0xA2, CodecStartForSkip 0xAA, GenericFlag 0xAD,
NoCodecMenu 0xB7, ScrCollisionOn 0x8 / ScrCollisionOff 0x9 (`[room, name × 16
bytes]`: the room's collision bodies whose name holds the name, through the
`RigidBodyCollision` vtable `+0xE0` = `0x008ED540`; on = the body's own layer, off =
layer 0x1F; pa15 #1 / #2 drop `ra04`'s invisible walls `musen_10` / `musen_20` from
`start` to `btl_ray01_end`, #32 / #33 put one back in `btl_ray_ev` by flag 0x56), …
