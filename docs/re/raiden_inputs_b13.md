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
strong test reads `+0x256C` / `+0x40CC` from the pad work. Wire-up 2 (`b13-raiden-wire-2`):
`controller/exe_inputs.rs` maps `Pl0000` action ids to `Act` (`act_of_exe` /
`exe_of_act`) and answers `InputsEngine` from the controller; `0x00C0A340` (`0x69`..`0x6C`),
`0x00C0A9A0` (`0x6E`), `0x00B8D240` / `0x00B8D2F0` (`0x5B` / `0x5C`) run live (on a copy of
`work`; `+0xB78` / `+0x894` copied back; first request wins). The controller's light /
strong buffers, the parry buffer `+0x2570` / `+0x1070`, the light hold `+0xE84` and the AR
press `+0x53E8` / `+0x53EC` are now the pad update's (`work.pad`). Still typed only:
`0x00C07A90` (free run: needs `0x00C4FD00` / `0x00B90920` / `0x00B80980`, the event QTE
path), `0x00C0AD40` / `0x00B9BFD0` (duel: the chooser window under bit 0x10 not settled),
`0x00B8D3B0` (action `0x60` has no `Act`).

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
The constructor `0x00AC0310` sets every word of the four tables (`+0x142C` 72 entries,
`+0x19CC` 36, `+0x1C9C` 17, `+0x1DF0` 4, 0x14 bytes each) to 1.0, so skipped entries read
1.0. The table object is `BattleParameterImplement` (vtable `0x016C0DAC`): `+0x34` / `+0x3C`
/ `+0x44` / `+0x4C` = `0x00D756E0` / `0x00D75760` / `0x00D757E0` / `0x00D75860` return
float f0..f3 of the record with that id, else of the first record (pl0010 has no ids 0 / 1:
groups 10 / 11 and the `+0x1CA4` entries 15 / 16 read record 0x64's values). Live since
batch 14 (raiden 2): `player/mod.rs` loads `Controller::work.inputs.tables` at start-up
(`raiden_action_work::BattleParamTable`); on Normal every value read by the energy code is 1.0.

- Key config `0x00B79E20` (called by `0x00AC2180` and `0x009C6770`) fills every mask
  word: layout 0 `+0xE08` RB, `+0xE14` / `+0xE2C` / `+0xE40` / `+0xE48` / `+0xE4C` RT,
  `+0xE18` A, `+0xE1C` 0, `+0xE20` X, `+0xE24` Y, `+0xE28` X, `+0xE30` / `+0xE34` /
  `+0xE38` / `+0xE44` / `+0xE5C` B, `+0xE3C` LB, `+0xE50` / `+0xE54` LT, `+0xE58` d-pad
  down, `+0xE60` Y, `+0xE64` A, `+0xE68` X; `DAT_01B77E30` 2 / 3 swap LB/LT with RB/RT
  (`PadMasks::layout`). `0x00B79F30` reads them by input kind.
- `+0x2BD8` (the light-press drop of `0x00B93790`, fall-through `MOV [+0x2568],0` at
  `0x00B93F8C` when `+0x2BB8` != 0 or `+0x2BD8` >= 0): its only writer is the deflect
  `0x00BC4200` (`vtable +0x3D0`, every frame from `0x00BF2740` after `+0x910` is set):
  -1.0 (`DAT_0163B73C`) under `DAT_01BEA060 & 0x2000000`, else `-= +0x910` while >= 0.
  No constructor store was found (inferred zeroed object), so it is >= 0 only on the
  first frame. `+0x2BB8` is written by `0x00BDA8A0`. The parry test `0x00B8CD60` reads
  the buffer `+0x2570` (not the light press) and has no grounded test.

## Free-run input live (`b13-raiden-states`)

`0x00C07A90` runs from `Act::NinjaRun` (`ExeInput::FreeRun`) in place of the
controller's jump buffer / free strong / strong branches; the Dash body state's
10-frame release timer still leaves the run. Answers: `0x00B8A4C0` (`vtable +0x3EC`,
`raiden_action_work::free_run_allowed`; in the run `+0x5080` = 0), `0x00B7E410`
(`vitals::jump_pressed`; `+0x41E0` = 1 on the ground, inferred from the port's grounded
run), `0x00B86A90` (modes 0 / 5: the listing's `JZ` at `0x00B86AB6` passes mode 5
without `+0x1400`), `0x00B80980` (mode 5 with `+0x1400`), `0x00D82980(8)` (body root 8,
active in the Dash and the free-run Idle), `0x00A9F760(0xAB)` (the vault). Not live: the phase-area list of
`0x00C4FD00` (no loader caller), the kept mark `+0x12B4` of `0x00B90920`, actions 6 /
`0x60` / `0xB1` (no `Act`), the player manager (mode 0 taken), `+0x3860`. `Act::NinjaStop`
runs it too, with the Idle's `+0x5080` (functions.md "Free-run Idle → walk / run"). The `0x00C4FD00` hit also calls `0x00B8A620` (was missing).

## Open

- `0x00B7C5B0`: the `vtable +0x7C` argument layout (pos / rot) is lost in the decompile.
