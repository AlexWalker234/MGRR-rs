# Raiden inputs / helpers, batch 13

Ports (typed since the wire-up, the offset-keyed `Words` store is gone):
`player/raiden_pad.rs` (`RaidenWork` / `RaidenPad`: pad block, masks, the 22 press
counters, the jump / damage / sub-weapon helpers), `player/raiden_action_work.rs`
(`InputWork`, action inputs, `MultTables`: the four multiplier tables are one contiguous
129-entry array `+0x1434..+0x1E48`, each entry five words, the 24 "single" words are
the fifth word of entries 6..53), `player/target_mgr.rs`. Engine calls stay behind
traits in exe order.

Live wiring (`controller/pad_work.rs`): `Controller::work` runs the pad update `0x00B93790`
(`vtable +0x3C0`, first call of `0x00C064C0` / `0x00ABB300`) and then `0x00B93700` (called
later, right before `vtable +0x3C4` / `+0x3C8`) at the start of every tick, the
action-input tail calls `0x00B94500` (checked: the raw press `+0xCFC & +0xE18`, no
counter; the free run first, on the held run button `+0xCF8 & +0xE48`; `0x00A9A4C0` is
the base `Pl0000` pad update and keeps no jump counter either; `vtable +0x3EC` answers
true, inferred), the hit path calls `0x00B94640` (rate 1.0), and the free-run
strong test reads `+0x256C` / `+0x40CC` from the pad work. The other functions are
typed but not yet called: the controller has no exe action-id -> `Act` map.

## Facts read from the exe this batch

- `0x00B94500` (jump input) is `RET 0xC`: three stack arguments; the first is the jump
  gate, the second the free-run gate (needs run held, `vtable +0x3EC`, stick len² > 90000);
  the third is never read. The press is the jump mask `+0xE18` on `+0xCFC`, dropped when
  `+0x25B4` / `+0x25B8` are pending or `DAT_01BEA090 & 0x400`. A jump bumps `+0x261C`,
  sets `+0x2C5C` = -1.0 and starts action 4 (unless `0x00D82980(0x1D)` on `+0x7CC`).
- `0x00B93790`: the light press counter `+0x2568` is cleared when `+0x2BB8` != 0 or
  `+0x2BD8 >= 0.0` (FLDZ / FCOMP / `TEST AH,0x41` / JP; NaN keeps it).
- `0x00B94640`: damage = `_ftol(vtable+0x3B4() * dmg)` (`0x00FDBC60` is `_ftol`), min 1;
  the death event 199 is skipped while the phase is `"P720_QTE"` (`DAT_01642C50`).
- `0x00B8D3B0` grab reach: horizontal distance < 2.25 (`DAT_0163DE00`), 6.25
  (`DAT_0163D190`) when the target answers id 0x3E; height `y - target.y <= target
  vtable+0x144 * 1.2` (`DAT_0163B568`).
- `0x00C15090` reads `0x00F98A90()` (no arguments) three times and `0x00F98AA0()` once:
  x window `(0, W)`, y window `H/2 ± W/2`, w > 1.
- Mesh sets of `0x00C11AC0` / `0x00C11BE0` / `0x00C11FD0`: `"_IM"` `DAT_016A2D1C`,
  `"_GM"` `DAT_016A2D18`, `"_BM"` `DAT_016A2D14`. Key `DAT_016A31D8` = `"soId"`.
- `0x00C4DF80` measures the part distance from Raiden's position; only the "Xcombo"
  cast starts 0.8 m higher (fixed in `targeting.rs::nearest_in_radius`).
- `0x00B901D0` stores an uninitialised stack word (`[ESP+0x20]`) at the object's
  `+0x58C` / `+0x57C`.
- `0x00E26E90` is typed `void` by Ghidra; its callers test EAX. Taken (inferred) as
  "object `+0x94` bit 0 set" (the path without the id log).

`0x00B7EF20` (from the listing): every entry of the `+0x1434`, `+0x19D4`, `+0x1CA4` and
`+0x1DF8` tables is four floats from `base - 8` = table `vtable +0x34/+0x3C/+0x44/+0x4C(id)`
times `0x00B7EE70(id)`; the 24 single words (`+0x14B4`..`+0x1860`) are unscaled
`vtable +0x34(id)`. Id lists in `TABLE_*_IDS` (the `+0x1CA4` list loads id 0 twice).

## Open

- `0x00B7C5B0`: the `vtable +0x7C` argument layout (pos / rot) is lost in the decompile.
