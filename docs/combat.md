# Combat: Raiden against the enemies

Code: `crates/mgrr-game/src/combat.rs` (`CombatPlugin`, `resolve`), Raiden's side in
`player/controller.rs` (`Act::Guard / Parry / Damage / Zandatsu`, `on_enemy_hit`,
`CombatIn`, `hit_stop`), the enemies' side in `enemy/brain.rs` (`take_hit`, `parried`,
`cut_ready`), cutting in `enemy/cut.rs`, bullets in `enemy/gun.rs`, the lock-on and
Zandatsu cameras in `follow_cam.rs`, the battle HUD in `ui/combat.rs`. The enemies are
described in `docs/enemies.md`.

*(exe)* marks what was read from the exe or from the data. *(inferred)* marks guesses,
which are listed again under "Deviations".

```text
GameSet::Objects (60 Hz)
  player_tick      Raiden reads last tick's CombatIn (target, lock-on, incoming attacks,
                   spine in reach) -> guard / parry / attacks face the target / Zandatsu
  enemy_tick       soldiers act (docs/enemies.md)
  combat::resolve  1. Raiden's attack windows vs the soldiers' hit bodies -> take_hit
                   2. soldiers' attack windows vs Raiden's capsule -> on_enemy_hit
                      (parried / perfect parry / damage); "attack coming" areas -> incoming
                   3. target: lock-on kept, else nearest within 15 m weighted to the stick
                   4. Blade Mode cuts through soldiers -> pieces, spine
                   5. Zandatsu: spine in reach; the crush removes it
                   -> CombatIn for the next tick
GameSet::Motion    spine_pose (countdown; in Raiden's left hand during the Zandatsu)
```

## Attack volumes *(exe data)*

Every motion's sequence (`<motion>_0_seq.bxm`) has an `AttackTrack`
(`0x00E42550`: `LayerFlag`, start/end, `SeqFlag`, `No`, `Shape`, `Dir`, `Power`,
`PartsNo`, `Offset`, `Rot`, `Size`). `No` is the battle-parameter id of the hit.
`No` 0 is an "attack coming" area: no damage, it is what the target reacts to (parry /
evade). `PartsNo` is the bone the volume follows: 1792 is Raiden's blade helper
`0x700`, 9 is a soldier's right hand (the machete), -1 the character. Shapes are
*inferred* from the retail values:

* shape 1 is a capsule from `Offset + Rot·(0, Size.y, 0)` to `Offset`, radius `Size.x`.
  Raiden's slashes are three of them along the blade (from 0.1 m to 0.5 / 0.8 / 1.5 m,
  radius 0.5);
* shapes 0 / 2 are boxes at `Offset` with half extents `Size`, rotated by `Rot` (ZYX).
  A soldier's `2101` notice box is 0–3 m up and 0–2.6 m ahead.

Each window hits a target once. Raiden's windows are keyed by motion and start time, and
are forgotten when the motion changes. A soldier's windows are cleared with each new motion.

**Hit bodies**: a soldier's `em0142_col.hkx` has one convex hull per bone
(`em0142_COL._<bone>`). We keep its bounds in the bone's frame and test it posed by the
skeleton. Raiden is his character capsule (1.8 / 0.35 m).

## Damage *(exe data)*

`<obj>_battleParameter.bin` record `No`: `ints[0]` is the damage on Normal, `ints[3]`
the hit level.

* Raiden → soldier: `pl0010` parameters, e.g. 8 for a light slash. Soldiers have
  55–65 hit points, so a light chain kills in 7–8 hits. Hit levels above 4 wear down the
  soldier's stagger gauge (`+0x174C`, 30 at startup), which gives a heavy reaction when it
  runs out. Strong-chain hits and the perfect-parry counter are heavy *(inferred)*.
* Soldier → Raiden: `Em0010` parameters, e.g. 40 for a single slash (`No` 8) and 90 per
  hit of the combo (`No` 14). Raiden has **500** hit points (`Pl0000_setMaxHealth` in
  `0x00C02660`; no upgrades in the prologue). The white HUD life gauge follows
  `hp / 500`, with its lost-life segment.
* Raiden after a hit (`Pl0000_enemyHitCheck` `0x00BE9840`): 30 invincible frames
  (`vtable +0x220(30)`). A light or medium reaction plays by the side the hit came from:
  `4000..4008` / `4010..4018`, front first then clockwise in 45° steps *(inferred
  order)*. Hit levels of 14 or more are medium *(inferred)*. A hit also ends Blade Mode.
  Sound: `core_se_dmg_slash`, plus `em0010_se_machete_hit` at the soldier.

## Parry *(exe)*

`Pl0000_tryParry` (`0x00B8CD60`): the light attack with the left stick pointing within
60° (`0x00B87DF0(π/3)`) of an enemy whose attack is coming. "Coming" means Raiden is
inside a soldier's `No 0` area, or the soldier is in an attack action within 4 m and
early in its swing *(inferred)*. Raiden then takes the stance (map `0x3DF`) for a 90-frame
window (`+0xB90`), and can parry out of his own attacks in their cancel windows too.

* A hit inside the window is **parried**: `0x3DA` / `0x3DB` alternate,
  `core_se_grd_sword`, and the soldier is knocked back (`0xA0002`, `5010`).
* A hit in the first 10 frames is a **perfect parry** *(inferred window)*: the counter
  `0x3E0` with the stance's slow `Pl0000_startSlow(45, 1, 0.1)` (the world at 0.1 for
  45 frames). The counter hits the soldier heavily and stuns it for 120 frames, during
  which Blade Mode cuts go through it *(inferred)*.

## Hit effects and hit-stop

Raiden's blade on a soldier: `core_se_slash_body`, sparks and fluid (core EST 52 + 93);
on the Gekko `core_se_hit_metal_solid`, core 50 + 52. An enemy's hit on Raiden: core 93
and the attack's SE (`em0010_se_machete_hit`, `em0030_se_kick`). Clashing blades in a
parry: core 52, a perfect one core 53. A cut section: core 93 + 52 with
`core_se_hit_cyborg` / `core_se_section_blood` (soldiers), core 50 + 55 with
`core_se_section_spark` / `em0030_se_dmg_blood` (Gekko); debris bursts after its
`debrisExplodeParameter` wait with core 55 *(effect ids inferred: the exe's per-hit
choice was not traced)*. **Hit-stop**: Raiden's motion and the world hold 2 frames for a
light blow, 4 for a heavy one *(inferred lengths: the attack edit record's
`HitStopTime`, `0x00D75D00`, has no data in the install)*.

## Target and lock-on

The auto-target is the nearest living enemy within `SearchRange` 15 m
(`CameraFactorGeneral.bxm <Battle>`), weighted by how far it lies from the stick's
direction. Holding lock-on (LB / C) keeps the target (`core_se_btl_lockon`). Attacks
started with the stick neutral or within 60° of the target turn Raiden to it when it is
within 6 m. Entering Blade Mode turns Raiden to a target within 4 m, so the aim camera
looks at it *(inferred)*.

**Lock-on camera** (`Camera::StateLockOn`; values from `CameraFactorEnemy.bxm`, read by
`0x00DAF390`, per enemy object range: `Em0030` 3.5–4.5 m, elevation 6°, view-to-enemy
angle 15°–65°; the unnamed defaults 3.5–4.5 m, 10°, 20°–60°): without camera input the
view turns until the Raiden → enemy line is inside the `LockOnDirY` window, tilts to
`LockOnAngXBase` and pulls back between `LockOnDistMin..Max` with the distance
*(the state's update was not traced: rates and the distance curve are inferred)*.
**Marker**: `hud0523` (`cLockOnMarkerDisp`, init `0x00D252E0`) on the enemy's middle,
state 5 (reset) + 2 (blink-in, three closing triangles), held, state 1 (fade) on release.

## Battle HUD

The display parts load `hud%04x.uid` from the `hud` package (`0x00CC9000(2, id)`):
**斬** `hud0001` (`cEffectZanDisp`) while in Blade Mode and **奪** `hud0060`
(`cEffectDatsuDisp`) in the Zandatsu: state 0 + 1 (zoom in), state 2 (fly off).
The **button prompt** `hud0530` (`cQTEButton`; `huda530` is the keyboard one): game code
requests a button mask each frame (`0x00CBC8F0`); the part plays state 0 (appear),
5 (loop) while requested, 1 (gone) or 2 (pressed) four frames after the requests stop
(`0x00D151F0`); `0x00D01B60` maps the mask to nodes (face diamond `0x1` A / `0x2` B /
`0x4` X / `0x8` Y, shoulders `0x400000` LB / `0x800000` LT / `0x1000000` RB /
`0x2000000` RT, the ring on the lit button). Blade Mode's slow asks for `0x4000000` →
"LT HOLD" (`Pl0000_updateSlow`, under conditions not traced); we show **B** while a spine
is in Zandatsu reach (*inferred*: B is the hint switch `0x00BC8C50`'s case 2 / 6 / 7).
Stencil masks (`cUIDrawMask`) are skipped, not applied.

## Blade Mode through enemies

A Blade Mode cut (`blade::CutQueue`, the same plane / reach as objects) that reaches a
living enemy's box (its capsule, at least ±0.7 m):

* **Soldiers**: the plane is *through the torso* when it parts the pelvis (bone 0) from
  the chest (`0x003`) or runs within 0.15 m of either *(inferred)*. Through the torso it
  goes **through** the soldier when it is stunned (perfect parry) or down to 40 % of its
  hit points *(inferred rule; the exe's cut permission `0x00B392C0` works on `CutInfo`
  regions not traced to their producer)*: the body is skinned on the CPU at its current
  pose (`CutSource::bake`: the WMB's batches with their bone sets,
  `skin = bone_world × translate(-bind)`), sliced by `mgrr-cut`, and the halves become
  Rapier pieces drawn with the soldier's own translated materials and its `css00`
  cut-surface material. The soldier is gone (`em0010_se_dmg_spark_death`), and so are
  its weapons. A healthy torso takes a heavy hit of 20 instead *(inferred)*. Otherwise
  every **limb** whose joints all lie on the far side (arms `0x007` → `0x008`, `0x009`;
  legs `0x00F` / `0x013` → knees, feet; head `0x004` → `0x005`) is cut off
  (`docs/enemies.md`).
* **Gekko**: lower legs (knee `0x052` / `0x032`, foot `0x056` / `0x036`) on the far side
  of the plane from the body are cut off (with the upper leg when the knee is too):
  hit points −20 %, the leg-cut state and the fall. Through the body (within 0.8 m of
  the root) it goes through when the Gekko is legless, stunned or down to 40 %, else a
  20-damage hit.

When the plane passes within 0.35 m of the chest bone (0.9 m of the Gekko's core), the
**spine** is exposed *(inferred test)*: the `et0501` model at the chest, plus
`core_se_btl_datsu_target`. It can be grabbed for 600 frames (counted at the world rate,
at least 0.05 per tick).

### Blade Mode slow in R-00

From the exe (subsystem 12, `0x0085C0E0`): the prologue's Blade Mode has **no** slow and
no energy drain (`--blade-rules auto` = prologue). Real-time Blade Mode in R-00 is therefore
kept. The slows that do exist in R-00 combat are the perfect parry's (0.1 for 45 frames)
and the Zandatsu's (0.01 for 180 frames). Footage was not available to this session to
compare.

## Zandatsu *(exe + data)*

Interact (B / F) in Blade Mode with a spine within 3 m *(inferred reach)* enters
`ZangekiDatsuPl0010_enter` (`0x00BCD390`): the Blade Mode slow ends, Raiden turns to the
spine, plays `pl0010_8550` (map `0x115`, 308 frames) with `Pl0000_startSlow(180, 1, 0.01)`,
and posts `core_se_btl_char_datsu_in` and `bgm_Datsu_Enter`. The spine hangs from his left
hand (bone `0x00D`). At 3.0 s, the motion's own `core_se_btl_datsu_crush` SE time, comes the
**crush**: hit points back to 500, Blade Mode energy refilled, `core_se_btl_char_zandatsu`,
and the spine removed. At the end: `core_se_btl_char_datsu_out`, `bgm_Datsu_Exit`, idle.
The motion's SeTrack plays the blood / crush sounds, its `EffectTrack` EST 155 of
Raiden's pack (`EffDataId 0x10010`, *inferred* to be `pl000f`). The **camera** eases
over 12 frames into a close-up in front of Raiden's left side, 40° field of view
*(inferred: the exe's Zandatsu camera was not traced)*, and back at the end.

## Capture

```powershell
$in="crates\mgrr-game\examples\pa10_enemies.input"
.\target\release\mgrr.exe --stage pa10 --input-script $in --record progress\2026-10-04_13_enemies.mp4 --seconds 25
```

What happens in the 25 s: the three soldiers notice (0.5 s) and find Raiden (battle BGM
at 1.2 s). He perfect-parries the first combo (4.8 s), enters Blade Mode (5.9 s) and cuts
the stunned soldier in two (6.3 s, spine exposed). The Zandatsu runs 7.0–12.1 s (crush at
10.0 s). Then light chains on the other two, one hit taken (17.0 s, 40 damage), soldier #1
killed (20.5 s), a second perfect parry (21.6 s), and the last one killed (23.0 s).

Part 2 (`progress/2026-10-05_13b_enemies.mp4`, 30 s, white HUD, BGM / SFX):

```powershell
.\target\release\mgrr.exe --stage pa10 --enemies none --spawn "em0030@0,7@180" `
  --spawn "em0142:1@-6,30@180" --spawn "em0142:2@6,32@180" --hud-style white `
  --input-script crates\mgrr-game\examples\pa10_13b.input `
  --record progress\2026-10-05_13b_enemies.mp4 --seconds 30
```

The Gekko walks in and swings its combo; Blade Mode (斬) through both lower legs
(1.7 s): it falls and lies; a step in, Blade Mode through the body (4.3 s): the core's
spine, the B prompt; the Zandatsu (4.9 s, close-up, 奪, crush 7.9 s). Ninja run at the
rifle soldier (10.4 s; two rounds deflected at 12.8 s), lock-on (marker), a light chain
with sparks, the RPG soldier's rocket explodes on Raiden (13.9 s), Blade Mode through
the weakened rifle soldier (15.6 s, spine). Ninja run at the RPG soldier, a second rocket,
Blade Mode takes his left leg (20.1 s): he lies; the last cuts go through a car.

## Deviations

| Area | Exe | Here | Why |
|---|---|---|---|
| Hit tests | Havok shape casts of the attack shapes against the hit bodies | capsule / box vs the hulls' bone-space boxes, sampled segment–box distance | shapes' consumer not traced |
| Perfect parry | timing test not traced | first 10 frames of the stance; counter = heavy hit + 120-frame stun | inferred |
| Cut permission | not traced (enemies flash when cuttable) | stunned or ≤ 40 % hit points; else 20-damage heavy hit | inferred |
| Spine | `DatsuTargetCreateSlot` in the Zangeki states, the cut must cross the target box | plane within 0.35 m of the chest bone; `et0501` in its bind pose, ×0.5 | box and motions not traced |
| Zandatsu prompt | `cQTEButton` requested by game code | B (`0x2`) while a spine is in reach, pad glyphs also for the keyboard | the Zandatsu's request not found |
| Zandatsu camera | the Zangeki / Datsu camera states | eased close-up of Raiden's left side, 40° | not traced |
| Lock-on | `Camera::StateLockOn` update | `CameraFactorEnemy` window / elevation / distance eased at 0.08 a frame; `LockOnHeightBase`, predictive rate and the look-up / look-down limits unused | update not traced |
| Lock-on marker | `cLockOnMarkerDisp` update | states 5 + 2, hold, 1; node 11 at 1× (file 3×) | update not traced |
| Raiden reactions | the exe's choice of `4000..4018` and knock-downs | by direction, light / medium by hit level ≥ 14 | inferred |
| Hit effects | per-hit effect choice (`em0010.eff`, `em0030.eff`, `core`) | core 50 / 52 / 53 / 55 / 93 as above | effect ids per hit not traced |
| Hit-stop | `HitStopTime` per attack | 2 / 4 frames | data not in the install |
| Limb / leg cuts | `CutInfo.bxm` regions, `0x00B392C0` / `0x00B688A0` cut kinds | joints on the far side of the plane | regions' producer not traced |
| UI masks | `cUIDrawMask` stencil | mask children not drawn, nothing clipped | stencil pass not done |
