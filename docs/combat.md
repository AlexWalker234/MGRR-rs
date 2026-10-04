# Combat: Raiden against the enemies

Code: `crates/mgrr-game/src/combat.rs` (`CombatPlugin`, `resolve`), Raiden's side in
`player/controller.rs` (`Act::Guard / Parry / Damage / Zandatsu`, `on_enemy_hit`,
`CombatIn`), the soldiers' side in `enemy/em0010.rs` (`take_hit`, `parried`), cutting
in `enemy/cut.rs`. The soldiers are described in `docs/enemies.md`.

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

## Target and lock-on

The auto-target is the nearest living enemy within `SearchRange` 15 m
(`CameraFactorGeneral.bxm <Battle>`), weighted by how far it lies from the stick's
direction. Holding lock-on (LB / C) keeps the target. Attacks started with the stick
neutral or within 60° of the target turn Raiden to it when it is within 6 m. Entering
Blade Mode turns Raiden to a target within 4 m, so the aim camera looks at it *(inferred)*.
A lock-on camera is not done yet.

## Blade Mode through enemies

A Blade Mode cut (`blade::CutQueue`, the same plane / reach as objects) that reaches a
living soldier's box (±0.7 m, 1.9 m tall):

* goes **through** it when the soldier is stunned (perfect parry) or down to 40 % of its
  hit points *(inferred rule; the exe's cut permission was not traced)*. The body is
  skinned on the CPU at its current pose (`CutSource::bake`: the WMB's batches with their
  bone sets, `skin = bone_world × translate(-bind)`), sliced by `mgrr-cut`, and the halves
  become Rapier pieces drawn with the soldier's own translated materials and its `css00`
  cut-surface material. The soldier is gone (`em0010_se_dmg_spark_death`), and so is its
  machete;
* otherwise it is a heavy hit of 20 *(inferred)*.

When the plane passes within 0.35 m of the chest bone (`0x003`), the **spine** is exposed
*(inferred test)*: the `et0501` model at the chest, plus `core_se_btl_datsu_target`. It can
be grabbed for 600 frames (counted at the world rate, at least 0.05 per tick).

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
The motion's SeTrack plays the blood / crush sounds.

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

## Deviations

| Area | Exe | Here | Why |
|---|---|---|---|
| Hit tests | Havok shape casts of the attack shapes against the hit bodies | capsule / box vs the hulls' bone-space boxes, sampled segment–box distance | shapes' consumer not traced |
| Perfect parry | timing test not traced | first 10 frames of the stance; counter = heavy hit + 120-frame stun | inferred |
| Cut permission | not traced (enemies flash when cuttable) | stunned or ≤ 40 % hit points; else 20-damage heavy hit | inferred |
| Spine | `DatsuTargetCreateSlot` in the Zangeki states, the cut must cross the target box | plane within 0.35 m of the chest bone; `et0501` in its bind pose, ×0.5 | box and motions not traced |
| Zandatsu QTE | the button prompt over the spine, the Zandatsu camera, blood / electrolyte effects | none (only the motion, slow, sounds, refill) | UI / effect ids not traced (§7 13b) |
| Lock-on | lock-on camera state, target marker | target kept while held; no camera change or marker | follow-up |
| Raiden reactions | the exe's choice of `4000..4018` and knock-downs | by direction, light / medium by hit level ≥ 14 | inferred |
| Hit effects | sparks / blood (`em0010.eff`, `core`) | sounds only | effect ids per hit not traced |
