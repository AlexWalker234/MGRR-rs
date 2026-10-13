# AR Mode, Raiden's bound effects, deflect answers

Traced 2026-10-12 (r00-enemies). Port: `player::controller::ar_mode`, `player::glow`,
`mgrr_fx::esp::ar_hides`, `enemy::gun::deflects`.

## The toggle

| Address | What |
|---|---|
| `0x00C2C1B0` | game work AR toggle, from the work's frame `0x00C2C580`. Skipped whole while `DAT_01BEA090` bit 31 (the prologue, R-00): AR Mode cannot turn on in R-00. Otherwise any gate (`DAT_01BEA060 & 0x4A000000`, flag 9 = `DAT_01BEA060` bit `0x400000`, the UI manager `0x01DC1430`'s `+0x98` object `vtable +0x32C` (`0x00CAAD00`), `DAT_01BEA094` bit `0x100000` (flag `0x2B`), the event registry `0x00EB4300(DAT_01BE8E4C)` at `0x01EDC6C0`, `DAT_01DC1364` (`0x00CC0BD0`), phase `0xEF1`, `DAT_01BEA094` bits `0x100` (flag `0x37`) / `0x8000000` (flag `0x24`), `DAT_01DC1368`) clears bit `0x40` and sets `DAT_01DC136C` = 1; else the player's `+0x53E8` flips it. A change of the bit (against the work's `+4`) calls the player's `vtable +0x1E8` (on) / `+0x1EC` (off). |
| `0x00B93790` | `Pl0000` pad update, AR part: `+0x53E8` = 0; unless `DAT_01BEA060 & 0x68000000`, `vtable +0x354`, `vtable +0x1FC` or flag 6 (`DAT_01BEA060` bit `0x2000000`): with `+0x53EC` set and pad bit 8 pressed (`+0xCFC`, D-pad up) it flips `+0x53E8`; with AR on and `+0x53EC` clear it flips it again (AR switches off); `+0x53EC` = 0. |
| `0x00AC0D80` | `Pl0000 vtable +0x3F0`: `+0x53EC` = 1. Called by the action inputs of idle `0x00C0EB60`, walk `0x00C0ED60`, run `0x00C0EEF0`, jump `0x00BBF3B0`, fall `0x00BC02D0`, landing `0x00C0F180`, action 10 `0x00BC0180`, `0xF`/`0x10` `0x00C0F330`, `0x11`/`0x12` `0x00C0F520`, codec walk `0x00B8C600` / `0x00B8C630` / `0x00B8C660` / `0x00B8C730` / `0x00B8C800`. |
| `0x00416910` / `0x00416D50` | flag tests: bit `0x80000000 >> (n & 31)` of word `n >> 5` of `DAT_01BEA060..` / `DAT_01BEA090..` (so `0x00416D50(0x19)` is AR Mode). |

The port models the press, the allowance (idle, walk, run with their stops, jump, fall,
landing) and the toggle; none of the gates exist in the port (taken as clear), and the
prologue skip keeps AR off in R-00.

## What AR Mode changes

* **Raiden's glow sphere** (`player::glow`, `0x00BC3DC0`): the start grows a sphere to
  300 at 3.2 a frame and starts effect 7 (`pl000f`) in the controller `+0x39F0`; the
  stop ends it (fade 30). Phase 6 has no writer; the behaviours' reaction
  `0x00A8E350` has no caller (no call, no table word): objects do not react.
* **Effects** (`0x009D5B00`, the objects' enable test; the group update `0x00EF6600`
  and the manager's `0x00F415D4` skip a failing object's update, the draws
  `0x00F22BB0` take `vtable +0x20` instead of `+0x1C`): `PART+0x20` (`+0x40`) bit
  `0x200000` = shown only in AR Mode, `0x100000` = hidden in AR Mode. Survey of every
  DAT (`mgrr-tool est-survey -- -1000 0 32 u`): `0x200000` in `em0012` / `em8010` /
  `em8012` / `emc012` EST 380 (12 records each) and `r300` EST 7; `0x100000` (alone or
  with `0x800000`) in `ra00` EST 8 / 21 / 22 / 24, RAY's `em0200` / `em020a` EST 44 /
  82 / 84, core 85 / 88 / 294 and many later stages. Port: `ar_hides` only; the test's
  other conditions are not ported.
* **Player update** (`0x00ABB300` / `0x00C064C0`): the Zan-list markers of kind
  `0x4000` (`0x00C5BBB0(0x4000)` → `0x00C5B080(rec, true)`) every frame.
* **HUD**: the weak-point marker position `0x00C52BB0` returns at once; the AR target
  list (`0x00CD35E0` and the `0x00CF68C0` family, `DAT_01DC0908` / `DAT_01DC0988`, 32
  slots) takes enemies of kind `0x2xxxx`; `0x00CB5390` / `0x00D14160` and the other
  `0x00CB..`/`0x00CC..`/`0x00CD..`/`0x00D2..`/`0x00D3..`/`0x00D4..` readers hide or blink
  HUD parts while it is on (UI, not ported); `0x00D485F0` sets phase flag `0x39`.
* No renderer-side reader of the bit was found (`TEST [0x01BEA090],0x40`, `MOV` +
  `SHR 6`, `0x00416D50(0x19)` searched over the code): the screen look is the effects
  above plus the HUD, no post filter.

## Slot 248: effects bound to Raiden's controllers

`0x00BC3470(id, ctl)`: like slot 247 `0x00BC33F0`, but `0x00DFFB20` stores `ctl` in the
request's `+0x94`: a `cEspControler` of Raiden's (`0x00EAA060`-built: `+0xA00`,
`+0xC40`, `+0x3470`, `+0x3730`, `+0x3870`, `+0x3930`, `+0x39F0`, `+0x3AB0`) or 0. It is
not a colour. The callers stop that controller first (`0x00EAA6E0(fade, 0)`), so the
effect is replaced / faded by it. Port: `FxEvent::ctl`, `FxStop::ctl`,
`fx::owner_player_ctl`.

| Caller | Id, controller | R-00 / port |
|---|---|---|
| `0x00B7D1B0` ninja-run deflect machine | `0x2B`, `+0x3730` (state 0 stops it, fade 10) | ported |
| `0x00C064C0` main update, prologue duel arm | `0x1BD`, `+0xC40` (off: stop fade 1) | ported (the `cut-L-arm` mesh switch not drawn) |
| `0x00BC3DC0` glow (direct, not slot 248) | 7, `+0x39F0` | ported |
| `0x00BDA060` energy add | `0xC6`, 0 when `0x00BC3230` turns true | not in the prologue: not R-00 |
| `0x00B7C8A0` | `0xC9`, `+0xA00` (stop fade 10; not with `DAT_01BEA064 & 0x1000`) | from the `+0xAB0` game-state switch of `0x00BE8330` (`0x0085C0E0`): not ported |
| `0x00B7C7B0` / `0x00B94640` | 199 / `0xC7`, 0: auto-use revive item | item not ported |
| `0x00B7CCC0` overheat in | `0xF0`, `+0x3870` | not R-00 |
| `0x00B85190` / `0x00BD9590` Ripper Mode in / out | 100 `+0x3470` / `0x66` 0 (stop `+0x3470` fade 30 or 0.1) | not R-00 |
| `0x00BA5950` missile ride | `0xBF`, 0 in phase `0xA15` between y 126 and 150 | RAY missile ride (not wired here) |
| `0x00AC2180` init | `0xC8` | not traced further |
| `0x00AEDDA0` RAY QTE (4 calls) | args not read | not wired |

## Deflect answers

Raiden's `+0x198` (`0x00A8CDE0`) passes the word to his own `+0x19C` and to the
attacker's `+0x1A4` (and the attacker's owner's). The free-run deflect `0x00BC4200`
answers with 2 (set-1 volumes, window `+0x2BD0` = 3 frames renewed while in action `0x47`
`0x00B7E1F0`; records not of kinds 0 / 1 / 2 / `0x1B0` / `0x147`, record `+0x84` without
`0x4000000`); the slash window `0x00BC44D0` with `0x2000`.

`+0x1A4` of the R-00 classes for `0x2000`: `Em0010` `0x00B45DC0` clears `+0xDD4` bit
`0x8000` (and `0x2000` for ids `0x20150` / `0x20152`), nothing else; `Em0020`
`0x00431AE0` → `0x00422E80` in phases `0xA00..0xAFF`: returns (only bits 2 / 4 / 8 act);
`Em0030` `0x00B6B850`, `Em0200` `0x00AE9670`, `Em020a` `0x00547CB0`: only the low bits;
nothing. The pool round `0x00AD1CE0`: deflected (warp, full cut request). Rounds met by
Raiden's attack volumes are deflected from the round's side (`0x00ADD6D0`,
`attack_collision::touched_by_attack`) only through the shot's own set-0 `DefenseCol`; the
R-00 rocket and pool rounds have none, so it is not wired (`docs/combat.md`).
