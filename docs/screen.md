# Screen and HUD effects (`crates/mgrr-game/src/screen`, `crates/mgrr-ui`)

Everything the game does to the whole picture or the HUD in reaction to play.
*(exe)* marks behaviour read from the executable, *(inferred)* our reading of
data or footage.

| Effect | Trigger | Where |
|---|---|---|
| Blade Mode screen | Zangeki enter `0x00BD9220`: core EST 000 (with the slow) / 002 (without) *(exe)* | `screen::screen_effects` |
| Slow screen | `Pl0000_updateSlow` `0x00BC27A0`: core EST 000 (timed slow) / 001 (untimed) at a slow's start outside Blade Mode *(exe)* | `screen::screen_effects` |
| Camera shake | every live `esp20` object, every frame *(exe)* | `screen::CameraShake` |
| Zoom blur | every live `esp09` object *(exe shader)* | `screen::blur` |
| Low-life redout | life < 30 % / < 10 % *(exe)* | `mgrr_ui::damage` |
| Boss gauge (prologue) | the boss's pre-update with the prologue flag *(exe)* | `ui::boss`, `mgrr_ui::hud::PlayerHud::boss_prologue` |
| Gauge boot-up | first appearance *(exe timing)* | `mgrr_ui::hud` |
| Battery states | energy changes on the black gauge *(exe)* | `mgrr_ui::hud` |
| Combat manual | phase trigger `TutorialStart` + Blade Mode in R-00 *(exe)* | `mgrr_ui::tutorial` |
| UI channel noise | per node `UidNoise` (the redout's glitch blocks) *(setup exe, stepping inferred)* | `mgrr_ui::layout` |

## Blade Mode and slow screens *(exe)*

`ZangekiStatePl0010_enter` → `0x00BD9220` starts an effect request
(`0x004039A0` + `0x00A8C8B0`, object 0x10010) of **core EST 0** when the
state's `+0x528 && (+0x530 || +0x52C)` hold, else **EST 2** (we read the
condition as "the Blade Mode slow runs": *inferred*). `Pl0000_updateSlow`
starts EST 0 (a timed slow, `+0xD07 > 0`) or EST 1 when a slow begins outside
Blade Mode, with `core_se_btl_slow_in`. All records are screen space (bone
-3):

| Record | EST 0 / 2 | Look |
|---|---|---|
| tex 000 f3, mask 022 f5 | type 0 | blue (0.5, 1, 3, 0.25) starburst at the edges, growing 20 px a frame, fading 0.9 / frame |
| tex 007 f8, shimmer | type 0 | spinning burst (shimmer shader: drawn as the base) |
| tex 022 f4 | type 0 | black vignette (alpha 0.5), endless |
| esp09 (EST 2 only) | type 9 | zoom blur (1.1 wide, alpha 0.6, hold 6, 0.9 / frame) |
| tex 086 f3, mask 022 f5 | type 13 | hexagon frame (0.6, 0.8, 1.0) at the edges, endless |

The endless layers live until Blade Mode / the slow ends (`Effects::release_owner`).
Screen-space records placed on the screen themselves take **width × height**
in 100 px units (12.8 × 7.2 = the screen), unlike a flare's children (width ×
aspect); a size *velocity* counts pixels (*inferred*: 20 a frame); type 13
repeats its texture at one texel per pixel with the mask spanning the quad
(*inferred* from the hexagon size in footage).

No other tone: the `filter00` blue tone the port drew in Blade Mode and slows
was *inferred* (no exe source) and was removed on the owner's report
(2026-10-13). The Blade Mode state's enter (`0x00BF1210`, vtable `0x016A2030`)
calls `0x00BD9220` unconditionally, so the core 000 / 002 records (record 1,
the shimmer burst, included) play on **every** Blade Mode entry in the exe,
not only after a parry; the parry's slow starts the same EST 0 through
`Pl0000_updateSlow`. Its strength is the exe's: `0x00F45E40` sets `g_Rate` =
`TEX+0x28` (1.2) × (−0.1, 0.1) with the −0.5 bias (record `+0x38` 0x100
clear), and `espshadershimmer.pso` offsets the frame lookup by
(map.xy − 0.5) × `g_Rate.xy` with the map's alpha × colour alpha (the burst's
colour alpha runs 4.8 → 6 → 0.4 over 30 frames while it grows 3.6 size units
a frame).

## Camera shake *(exe)*

`esp20` (init `0x00F34640`, update `0x00F17840`) requests a shake from the
camera-shake object (`0x01DC5F60`) every frame it lives:

* falloff from the camera distance: `FVWK` 0 = far, 1 = near (≤ far): 1 inside
  near, linear to 0 at far, nothing beyond;
* amplitude `A` = the object's alpha × falloff × the instance alpha; half
  period `P` = its width × 3.0 × falloff; priority = `FWK` byte 0 (a request
  below the running shake's priority is dropped);
* `FWK` byte 4 = 0: `cCameraShakeOld` (`0x00DB1FC0` request, `0x00DA3B30`
  update, `0x00DA3CA0` offset): a triangle wave of half period `P` frames,
  `0.1 · A` metres sideways and up (camera yaw frame), the direction flipped
  at random each cycle, amplitudes ≥ 0.05; re-requested every frame it
  jitters by `0.1 · A / P`;
* `FWK` byte 4 = 1: the axis shake (`0x00DA39C0`, `0x00DA3F20`): eye and
  target offsets = the object's `PSSA` / `RTSA` sine animations × `A` for one
  frame (core 333's explosion: a 10-frame pitch wobble). The sine blocks are
  three axes of 7 floats from word 2, `[?, period, amplitude, ?, ?, on, ?]`
  (*inferred* layout); the target is taken 4 m ahead (*inferred*).

The scripted shake functions (`0x00DB2140` / `0x00DB2190`) have no callers:
shakes come from effects (explosions, stomps, hits, landings carry `esp20`).

## Zoom blur *(exe shader)*

`esp09` (init `0x00F2F550`, update `0x00F14960`): centre = the projected
object (or its screen position for bone -3), alpha faded by `FVWK` far / near.
Drawn with `espshaderscreenblur.pso` translated at boot: four samples of the
frame at `uv + (uv − centre) · g_Blur.xyzw`, averaged, × colour, alpha-blended
(`0x00F77050`). DEVIATION (*inferred*): `g_Blur` = (0, −1, −2, −3) · 0.02 ·
width (the draw callback is not traced). Pass: after the effects, before the
colour filter.

## Low-life redout *(exe)*

`cDamageDispPrologue` (`hud0005`, `0x00D228B0`) in R-00, `cDamageDisp`
(`hud0018`, `0x00D226C0`) later. Flags from the player (`0x00BC2BD0`):
low = life < 0.3 × max (`0x00B7CC20`), critical = < 0.1 × max (`0x00B7CB80`).
Update `0x00CEB800` / `0x00CEB5D0`: in (state 0, `core_se_btl_redout_in`,
`bgm_Redout_Enter`), deeper (2) / back (3) with the critical flag, out (1,
`_out`, `bgm_Redout_Exit`); state 4 (the edge pulse) loops. The layout:
subtracted cyan edge gradients (a red tint), additive `damage_01` streaks,
red glitch blocks moved by channel noise. `mgrr_ui::damage`.

## Gauges

* **RAY in R-00**: `Em0200_preUpdate` (`0x00AEB0F1`) feeds `cEnemyEnergyGaugePrologue`
  (`hud_white0023`, bottom right) when the prologue flag (`0x01BEA090` bit 31)
  is set, else `cEnemyEnergyGauge` (`hud0022`). The prologue gauge is the white
  gauge's panel with the boss's name ("MG RAY <MOD.>"), percentage and bar
  (hit points / maximum, no 0.009 offset), lost part held 60 frames; it blinks
  in (node 97 on even frames, 5 frames) then plays state 5 (`0x00D2E0D0`).
* **White gauge boot-up** (`0x00D3C7D0`): 25 frames; the mark on Raiden
  (`cBodyLineMark`, `hud0008`, factory part 5) blinks 12 frames; the line
  (`cBodyLine`, `hud0009`, part 4) and the end mark blink 12 frames while the
  line grows by 0.1 a frame from Raiden's projected position (`0x00D9FA80`)
  towards the gauge's node 98 (`0x00CB5540`: rotated to the target, end at
  `start + d · progress`); then 4 frames of panel blink, state 5; 30 frames
  after state 5 the three parts blink out (12 frames). `PlayerHud::body_point`
  takes Raiden's screen point from the game.
* **Black gauge electricity** (`0x00D426F0`): core EST 355 (screen space,
  lightning flipbooks 050 / 051, rotated 90°, at (−433, −255) px from the
  centre: the energy bar) runs while `+0x300` is set — the batteries' colour
  state MID / FULL (`0x00D2CFE0`) — after the boot-up and while the HUD
  shows; it fades out otherwise (EST 356, the additive variant, belongs to a
  mode the port does not have). `ui::menus::gauge_electricity`.
* **Black gauge batteries** (`0x00D2CFE0`): every battery shows value / max
  each frame (no slide: a Zandatsu refill shows at once); colour states 0/1/2
  with `core_se_btl_battery_blue` / `_yellow`, `_lost` when a battery empties;
  all full: the glow (node 93) and the cells' outlines flash (state 3) with
  `core_se_btl_battery_max`, leaving full fades the glow (state 4).

## Combat manual *(exe data, inferred layout)*

`cTutorialDisp` (`hud0004`, `0x00D26E60`), managed by `0x00C50D40`:
`TutorialSet.tsd` (0x48-byte entries: rows, id, 4 button events, 4 alternate
events, 4 action events, 4 flags; the full table is in the DLC UI packs) with
texts from the phase's `ckmsg` bank (`{8003:106}` = X, "Light Attack"). The
set = the phase trigger `TutorialStart`'s parameter (pa10: 0); in R-00's
Blade Mode set 0x10. Button icons (`0x8003 n`, `0x00CF8890`): ids 100..128 →
table `0x018B41C8` (pad column) → `0x018B3CF8` (`core` atlas entry + advance).
DEVIATION: the parts' update `0x00D3F050` is not traced — boxes sized to their
text, the panel at (89, 305) from footage, rows lit by the attack / Blade Mode
inputs.

## Gaps

* The white gauge's cream text came from the text passes (`docs/ui.md`
  "Text passes": the subtracted blue outline + the additive peach fill);
  the render list (`0x00F9AEA0`: key = layer (`0x3E` subtract with sort 0,
  `0x67` / `0x69` / `0x61`) · group · pass, then the draw context's `+0x70`
  sort value) is still drawn in node order. The combat manual's boxes
  (`combo_03` 3-grids) were too transparent because we drew them with the 0501 scanline
  grid; the exe's 3-grid draw (`0x00CFB8E0`) always uses `uibaseshader` and the 0501
  dispatcher (`0x00D29DF0`) only handles images and text, so grids are now drawn plain
  (opaque as in footage). Its dark text reading bolder (the outline pass at 0.6): open.
* The esp09 `g_Blur` values, the sine-animation field meanings, the
  hit-stop / Zandatsu white flashes beyond the effects' own records, the
  `cDepressionScreenDisp` (`core0009`, "ERROR") trigger, the ALERT / radar /
  combat log / battle results HUDs (`docs/ui.md` gaps), extensions 2 / 502 /
  1000 (the frame-sampling backdrop) / 1010, keyboard key names in button
  icons, the black gauge's integer "1" sitting left of its digits.

## Debugging

```
MGRR_FX_LOG=1           camera shake offsets / requests
MGRR_NO_SCREEN_FX=1     leave the Blade Mode / slow screens out
MGRR_FX_SCREEN_LOG=1    screen-space sprites (size, colour, mask) twice a second
MGRR_EFF_MOVE=1 mgrr-tool eff core 2    MOVE and FWK / FVWK / sine blocks of records
mgrr-tool uid <dat> <uid>               now prints layer, channel noise and extension data
```
