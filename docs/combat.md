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
                   4. Blade Mode cuts through soldiers -> pieces, the gut (spine)
                   5. weak points: Zandatsu-able enemies' datsu targets (Blade Mode only)
                   6. Zandatsu: spine in reach; the crush removes it
                   -> CombatIn for the next tick
GameSet::Ui        update_hud: the weak-point markers (ui/weakpoint.rs, hud0025)
GameSet::Motion    spine_pose (the gut's motions, riding its cut half, dropping;
                   in Raiden's left hand during the Zandatsu)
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

### Raiden's attack frames *(exe, `0x00BBE290`, 2026-10-12)*

`Pl0000` slot 74 builds Raiden's attack collisions each frame
(`player::attack_collision`, used by `combat::resolve`). The runtime entry is the
`0x00E42550` record from `No` on (`+0` `No`, `+2` `Shape`, `+3` `Dir`, `+4` `Power`,
`+6` `PartsNo`, `+0xC` `Offset`, `+0x18` `Rot`, `+0x24` `Size`).

* Frame: `bone · T(Offset) · Rz · Ry · Rx` (each rotation only when non-zero; X turns
  first), `PartsNo` −1 = Raiden's own frame, a bone the lookup `0x00A12210` misses keeps
  Raiden's frame. A mirrored motion (the layer-0 motion node's flag word `+0x64` bit 0x40,
  `0x00E3A1E0` → `0x00E36640`; it is the animation map's `mirror`: the entry's `mirror`
  (parsed by `0x008DA100` into `+0x34`) becomes play flag 0x40 in the map-id plays
  `0x00AA3F60` / `0x00AA41C0` / `0x00AA42D0` / `0x00AA43E0` (`0x008D8050`), and the node
  keeps its play flags at `+0x64` (`0x00E339B0`); plays with explicit flags such as
  `0x00AA4080` do not add it) uses the partner bone from the model's pair list
  (`0x00A96170`: Raiden's list is `MIRROR_PAIRS`, set by `0x00A95E20`; ids off the list
  keep their own bone — the port used the geometric `Skeleton::mirror_map` before
  2026-10-12) and negates `Offset.x` and `Rot.y`.
* The hit's direction (record `+0x20`) by `Dir` (jump table `0x00BBEB58`): 0 +Z, 1 −Z,
  2 +X, 3 −X (2 / 3 swapped when mirrored), 4 +Y, 5 −Y, 6 none, all in Raiden's frame;
  7 +X, 8 +Y, 9 +Z, 10 −X, 11 −Y, 12 −Z in the entry's frame; others +Z. Its yaw
  `atan2(x, z)` is the record's `+0x30`, the attack direction the victim reacts to.
* **The collision** (`0x00A9F960`, every character's builder; slot 74 runs it first):
  the record from `vtable +0x130` (Raiden `0x00BE6E90`), then by `No`: 0 the "attack
  coming" area (`0x00C63390`, no collision; see "Attack-coming areas" below), 1 record type `0x147` / damage 999999 (no
  Raiden entry), 2 / 3 nothing; `Shape` 3 nothing. Shapes: 0 `CollisionSphere` radius
  `Size.x`; 1 `CollisionCapsule` radius `Size.x`, length 2 · `Size.y` (× owner `+0x784`)
  centred on `Offset` along the rotated local Y (`ShapeCapsule` `0x00A6B450`); 2
  `CollisionBox` 2 · `Size` (halved by `0x00D787D0`: half extents `Size`); 4
  `CollisionCylinder` radius `Size.x`, height 2 · `Size.y`. A collision whose record has
  the same `+0x80` / `+0x82` is refreshed instead. Port: `combat::volume`,
  `attack_collision::makes_collision`; Raiden's blade capsules now reach 0.9 / 1.5 / 2.9 m
  (before: 0.5 / 0.8 / 1.5 m, *inferred*), his `No` 80 sweeps are 4 m spheres, RAY's
  `No` 18 a cylinder. The owner's `+0x784` scale (shape 1 only, when ≠ 1): length and the
  entry's offset (the vector to `0x00D77C90`, collision `+0x400`) × scale, radius not
  (`combat::volume_scaled`); it is 1.0 from `0x00A91E90` and its setter `0x00A8E720` is
  called only by `0x005EDC60` / `0x005EDCB0`, so 1 for Raiden. The frame-to-frame sweep
  (`detectionForPenetration`, when collision `+0x38C` is 1): capsule `0x00D78380` adds a
  capsule from `+0x560` to the first end now `+0x540` (only if they differ and the place
  moved, `+0x3C0`). The shape sits at collision `+0x440`: the `ShapeCapsule` update
  `0x00A6B450` (unless `+0x598`) first copies the second end `+0x550` to `+0x560`, then
  places the ends ±0.5 × length (`+0x594`) along the local Y turned by `+0x580` and moved
  by `+0x570`: `+0x540` the +Y end, `+0x550` the −Y end. So the sweep runs from the −Y
  end's last place to the +Y end now. Sphere `0x00D786C0` centre `+0x3D0` → `+0x3E0`
  (kept by `0x00D7D970`) at its radius; box `0x00D787D0` the same at 0.1; cylinder
  `0x00D788E0` (`ShapeCylinder` `0x00A6B260`: `+0x530` the +Y end, `+0x540` the −Y end,
  ±0.5 × height `+0x574`, radius `+0x570`): when the place moved, a cylinder from the last
  place `+0x3D0` moved by the height toward the +Y end, to the −Y end now
  (`Volume::sweep`; the port's volumes carry the shape's offset in their frame, a
  DEVIATION for the cylinder's start). `+0x38C` is zeroed by every collision's init `0x00D7C050` and set
  only by projectile hit volumes (`0x00ACB020` and the bullet kinds' setups, `0x00A99280`):
  `0x00A9F960` never sets it, so `AttackTrack` volumes (Raiden's, the enemies') do not
  sweep.
* **Slash-record feed** (`Shape` 3, `0x00BBE290`): outside Blade Mode (`vtable +0x32C`),
  and with the manager mode `+0x58` 4 / 8 only for record type 1 or `+0x3B9C`, every open
  attack record gets `+0x94` = 1, the entry's world frame `+0xA0`, `Size.x` / `Size.y`
  `+0xE0` / `+0xE4`, the cut mode `+0x392C` `+0xE8`, `+0xF0` = `+0x760` + min(`No`, 4)
  (`attack_collision::slash_feed`). Readers in R-00: RAY's roof hit handler `0x0054F6A0`
  (`+0x2260`, the head-down cameras: `Ray::slash_record_hit`); the soldiers' and the
  Gekko's cut entries only cut such a record in Blade Mode or with the sever flags, so a
  normal slash stays a blow. `+0x392C` / `+0x760` not ported.
* **Defence capsules** (`DefenseCol`, Raiden's init `0x00C02660`, on bone 0, no offset,
  axis bone 0's Y): set 1 "SignsAnd…" 1.1 m / r 0.7 (off; `+0x2C0C`), set 3 "MISSILE_…"
  1.9 m / r 0.9 (off; the slash deflect window's, `+0x2C08`), set 0 "Body…" 1.3 m / r 0.3
  (on). Groups (`0x00D7DEA0` first argument) `0x10` / 3 / 1. `attack_collision::DEFENSE`;
  the rifle rounds test set 3 while the window is open. Set 1 is the free-run deflect's:
  `0x00BC4200` switches it on while `vtable +0x330` holds (`0x00A93910` / `0x00A938C0`,
  also `0x00B7E310`) and reads its records with `0x00ABAEC0(.., 1)`. **The body (set 0) is
  Raiden's hurtbox**: the damage handler `0x00C04430` collects the set-0 records
  (`0x00AC2080(0)` → `0x00A936D0` over the `DefenseCol` list `+0x7A8`);
  `attack_collision::body_hurtbox` (on bone 0; the character capsule only before he has a
  pose), used for enemy attack volumes (`combat`), shots (`enemy::gun`), the rocket's blast
  (`enemy::impact_wave`), the Gekko's wire grab (its `AttackTrack` window is an attack
  collision of `0x00A9F960`, `enemy::gekko_wire`) and RAY's laser shot (the kind-0 bullet's
  hit capsule, `0x00AD3C90` → `0x00ACB020`, r 0.1, group `0xB`; its length, 1.5 × the
  description's `+0x160`, not traced). The "attack coming" areas use their own receiver
  (below).
* **Collision groups** (the first argument of the shape makers `0x00D7DEA0` /
  `0x00D7DFE0` / `0x00D7E080`; `0x00D791E0` registers the attack → defence pairs): 1 → 2, 9, 4; 2 → 1, 9, 4; 5 → 1, 2, 9, 4; 6 → 1; 7 → 2, 8, 9, 4;
  8 → 1, 7, 9, 4; 11 → 1, 2, 16, 9, 4; 12 → 1, 2, 9, 4, 3; 14 → 1, 2, 9, 4; 9 → 9, 10;
  10 → 9; 15 → 15, 16; 16 → 16. Raiden's body is 1, set 3 3, set 1 16; the soldiers' hit
  volumes 2 (`0x00A93B70(.., 2)`). Bullets: kind 0 (`0x00AD3C90`) 11 (2 / 12 by `+0x9CC`),
  the rocket and the pods 12, RAY's carried laser (`0x00ACB780`) 14, the impact wave 5.
* **Collision manager** (`0x00D7DC80`, vtable `0x016C1354`): attack collisions sit in list
  `+8` (added by `vtable +8`: `0x00A9F960`, `0x00A8C370` into the owner's `+0x7A4`), defence
  collisions in list `+0x10` (`vtable +0xC`, `0x00A93A00` "DefenseCol" into `+0x7A8`). Per
  pair: the attack's query (`vtable +0x10`, `detectionForPenetration`, plus the sweep) and the
  `+0x384` gate (`attack_collision::pair_gate`), then the player-side owner test, the group
  mask (`DAT_01DC52E0`), different owners (`+0x370`), the shape test (`vtable +0xC`
  `0x00D7AD60`): the defence collision gets a record of the attack (`0x00D79F30`: its
  `+0x354` / `+0x358` kind words, key `+0x374`, owner `+0x3F0`, the contact) and the attack
  one of the defence (`0x00D79B40`), and the owner pair goes on the attack's list `+0x438`
  (`0x00D79900`). `+0x384` bit 0 (either side; `0x00A9F960` sets it for records with `+0x90`
  `0x4000000`): no "already hit this owner" stop, record word `+0xC` 0. The record
  (0x160 bytes, `0x00D79810` / `0x00D79790`): `+0` / `+4` the attack's `+0x354` /
  `+0x358`, `+8` its key `+0x374`, `+0xC` that word, `+0x10` 0, `+0x14` its owner
  `+0x3F0`, `+0x20..` the contact, `+0x50` the time, `+0x54` / `+0x58..` the attack's
  `CollisionAttackData` copy. A reader of `+0xC` was not found: in the collision code it
  is only written and copied (`0x00D790A0`); `0x00D77FD0` / `0x00D77EC0` / `0x00D77EF0` /
  `0x00D77F50` test `+0x10`, and the only outside reader, `0x00ABAEC0` (the `DefenseCol`
  set collector of `0x00AC2080`, through `0x00D77EC0`), takes `+0x14`, `+0x20..+0x50`
  and the copy; bit 1 (defence side): stops only when this collision already holds the attack, and
  the owner list does not stop it. Sets 1 / 3 have both: they see an attack every frame even
  after it struck the body.
* **Shots touched by an attack** (`0x00ADD6D0`, vtable `+0x308` of the `BehaviorBulletBase`
  family, the 7 vtables that also have `+0x1A4` = `0x00AD1CE0`): clears and refills its list
  from its set-0 `DefenseCol`s (`0x00AC2080(0)`); nothing while `+0xF24` is 0 or the player is
  in a Blade Mode slow mode (`0x00B8C050`); else the first record of a kind other than
  0 / 1 / 2 / `0x1B0` / `0x147` (second argument: also without `+0x8C` `0x40000000` and with
  `+0x94` 0) → (first argument) warp to the record's `+0x100`, its `+0x198(attacker, record,
  1)` (the word to its `+0x19C` and the attacker's `+0x1A4`), `0x00C76F00`, `vtable +0x318`.
  The rocket (`0x00AD7100`) asks with (1, 0) every frame and ends on a hit (`0x00ACC0A0`).
  `attack_collision::touched_by_attack`. Not wired: the rocket's setup `0x00ACB5C0` makes only
  its hit capsule (`0x00ACB020`: length 0.3, r 0.05, sweeping, an attack collision) and no
  `DefenseCol`, and the pool rounds are no objects, so no soldier shot is touched this way
  (`0x00ADFEE0`'s kind has a 0.8 / 0.3 set-0 one). RAY's pods do have one: `0x00ACBE80`
  adds a set-0 capsule (group 2, length 2.0, r 0.5, along −Z); not ported.
* **The rocket's blast** (`enemy::impact_wave`): `0x00ACB5C0` calls `0x00ACB220(damage,
  2.0, 0.5)` for kind `0xF` (the first argument is the damage, the rocket's record `+0x944`
  or `+0x1080`): the blast block `+0xF40` with a record at `+0xF50` (type from `+0x940`,
  level 10, `+0x8C` |= `0x10100000` (and `0x10` for kind `0xF`), `+0x90` |= `0x2000000`,
  attack id `+0x760`), the maximum radius 2.0 (above 1: start and growth 1.0) and the life
  0.5 s. At the explosion (`0x00AD7100` state 3, or the sweep's hit point in `0x00AD1E00`)
  `0x00A94010` makes the "impactWave" object (`0x00602CB0`, `BehaviorImpactWave`) with a
  `CollisionImpactWave` sphere (`0x00D7DFE0`, group 5, type `0x187`): the radius grows by
  1.0 a frame from 1.0 to 2.0 (`0x00D7A5C0`, before the queries, so 2 m at the first one)
  and the collision is freed when the 0.5 s run out (`0x00602D50`). Group 5 meets Raiden's
  body and the soldiers' hit volumes; each owner once. The rocket's direct hit is its hit
  capsule (above); RAY's pods (`0x00ACBE80`: hit capsule size 2.0 → length 3.0, r 0.3)
  fill no blast block and make no wave. Before 2026-10-13 the port used a guessed 3 m blast
  (half damage to Raiden, a quarter to soldiers) for both.
* **Attack-coming areas** (`player::warning`): `0x00C63390` queues the `No` 0 entry
  (`0x00C1DD20`) on `DAT_01D61B88`; Raiden registers his receiver each frame
  (`0x00C064C0` → `0x00C60300`; shape `+0x644` from `0x00C02660`: a capsule on bone 0, r
  0.3, ends ±(0.3 + 0.65) m); `0x00C64890` → `0x00C63470` tests them (`0x00C46FF0` world
  shapes, `0x00C30FD0`): sphere `Size.x`; capsule r `Size.x`, ends ±(`Size.x` + `Size.y`);
  cylinder (4) as a capsule with ends ±`Size.y`; box by its ends or its segment; others
  none. Before 2026-10-13 the port tested the character capsule and the entry's attack
  volume.
* `0x00BBDC50` (from the damage handler `0x00C04430` while invincible or in a `Flag0`
  bit-6 motion, `DAT_01BEA094` bit 0x20 clear): a hit record with `+0x8C` bit 2 kills
  Raiden anyway (life 0, death `0xDA`; with the tower's `+0x3EE0`, action `0x3C`, not
  identified, not ported). `Controller::instant_death`; no R-00 attack known to the
  port sets the bit.

Each window hits a target once. Raiden's windows are keyed by motion and start time, and
are forgotten when the motion changes. A soldier's windows are cleared with each new motion.

**Hit bodies**: a soldier's `em0142_col.hkx` has one convex hull per bone
(`em0142_COL._<bone>`). We keep its bounds in the bone's frame and test it posed by the
skeleton. Raiden is his body `DefenseCol` (set 0, 1.3 m / r 0.3 on bone 0).

## Damage *(exe data)*

`<obj>_battleParameter.bin` record `No`: `ints[0]` is the damage on Normal
(`AtkPower`; the columns are named by `0x00D75D00`: `AtkPower`,
`AtkHavokMulScalar`, `AtkHavokPow`, `HitStopTime`, `Int0..5`, `Float0..3`, `No`,
`EASY` / `HARD` / `VERYHARD` / `GOD`). The **hit level** is the hit record's byte
`+0x11`. For the enemies' attacks *(exe)* each class's attack builder (vtable
+0x130, called by the attack collision `0x00A9F960` with the `AttackTrack` `Seq`)
makes the record (`CollisionAttackData`, `0x004105D0`: level 5, flag words 0) and
sets the level and the flag words `+0x8C` / `+0x90` by the attack's `No`: soldier
`0x00B36ED0`, Gekko `0x00B63500`, RAY `0x00AEBA00`, Sam `0x0041EE70`
(`enemy/hits.rs`). Most enemy blows are level 5 (the flinch `0xC5`) or 7 (`0xC6`);
`+0x90` bit 25 makes at least a knock-back. The `AttackTrack` `Power` goes to the
record's `+0x82`, not to the level (Raiden's attacks on enemies still use it as the
level, *inferred*). Before the 2026-10-06 playtests the port used `Power` both ways,
so the enemies' Power-0 blows (all of Sam's) never made Raiden react.

* Raiden → soldier: `pl0010` parameters, e.g. 8 for a light slash. Soldiers have
  55–65 hit points, so a light chain kills in 7–8 hits. Hit levels above 4 wear down the
  soldier's stagger gauge (`+0x174C`, 30 at startup), which gives a heavy reaction when it
  runs out. Strong-chain hits and the perfect-parry counter are heavy *(inferred)*.
* Soldier → Raiden: `Em0010` parameters, e.g. 40 for a single slash (`No` 8) and 90 per
  hit of the combo (`No` 14). Raiden has **500** hit points (`Pl0000_setMaxHealth` in
  `0x00C02660`; no upgrades in the prologue). The white HUD life gauge follows
  `hp / 500`, with its lost-life segment.
* Raiden after a hit: the damage handler `0x00C04430` (`docs/player.md` "Damage",
  `player/damage.rs`): levels 0–3 make no reaction (ten of them make a flinch), 4–5
  the flinch `0xC5`, 6–7 `0xC6`, 8–10 a knock-back / knock-down with its get-up,
  the stagger at 8 weight points within 300 frames, air knock-downs, by the side the
  attack came from. Projectiles
  (bullets, rockets, RAY's beams and missiles) use levels 4 / 6 *(inferred: the bullet
  objects are not traced)*. A reaction ends Blade Mode. Sound: `core_se_dmg_slash`, plus
  `em0010_se_machete_hit` at the soldier.

## Parry *(exe)*

`Pl0000_tryParry` (`0x00B8CD60`, input from `Pl0000_updatePadInput` `0x00A9A4C0`): the
light attack pressed while the left stick has been pushed for 1–14 frames, with the
target within 60° (`0x00B87DF0(π/3)`) of that stick direction (`docs/player.md`
"Parry"). No attack has to be coming. Raiden then takes the stance (map `0x3DF`) with a
90-frame counter (`+0xB90`); the attack handlers call it too, so he parries out of his
own attacks.

* A hit inside the stance's `Flag0` bit-11 window (0–70 frames) is **parried**
  (`Pl0000_enemyHitCheck` `0x00BE9590`): `0x3DA` / `0x3DB` alternate,
  `core_se_grd_sword`, a 15-frame 0.1 hit stop, and the soldier is knocked back
  (`0xA0002`, `5010`).
* Inside the stance's `Flag1` bit 12 / 13 / 14 window (Easy 0.62 s, Normal 0.45 s, Hard
  and above 0.30 s) it is a **perfect parry** *(exe)*, unless the attack's hit record
  carries `0x1000`: the counter `0x3E0` whose bit-11 window starts
  `Pl0000_startSlow(45, 1, 0.1)` (the world at 0.1 for 45 frames), and the attacker is
  told 4 instead of 2 (`vtable +0x198`). The soldier goes into the stun reaction
  `0xA0005` (*inferred* mapping: the
  exe enters it on the hit flag `0x800000`, whose producer was not traced): down
  (`0x1A7`, `Em0010_5143`) and lying (`0x1A8` loop) for parameter `0x47` = 10 s; a hit
  plays `0x1E3` / `0x1E4` (`0xA0006`) then lies again (`0xA0008`). In these reactions
  the soldier is **Zandatsu-able** (the flag `+0x68C`, vtable `+0x1D4` / `+0x1D8`, set
  only by `0xA0005` / 6 / 7 / 8 / `0x12` / `0x14`) and does not die at 0 hit points
  (`Em0010_onHit`).

## Hit effects and hit-stop

Raiden's blade on a soldier: `core_se_slash_body`, sparks and fluid (core EST 52 + 93);
on the Gekko `core_se_hit_metal_solid`, core 50 + 52. An enemy's hit on Raiden: core 93
and the attack's SE (`em0010_se_machete_hit`, `em0030_se_kick`). Clashing blades in a
parry: core 52, a perfect one core 53. A cut section: the object's `EffectAttr.bxm` call-0 effect, one on each
piece's face as the exe's cut-face request (`0x00A1C5B0`: soldiers core 15, Gekko core 19; the
earlier core 93 + 52 / 50 + 55 were guesses, removed 2026-10-12), with
`core_se_hit_cyborg` / `core_se_section_blood` (soldiers) and
`core_se_section_spark` / `em0030_se_dmg_blood` (Gekko); debris bursts after its
`debrisExplodeParameter` wait with core 55 *(effect ids inferred: the exe's per-hit
choice was not traced)*. **Hit stop** *(exe)*: none on Raiden's landed blows. The exe's
hit stops are the parry's (`0x00B7AB80(15, 0.1)`: every time group at 0.1) and the
motions' `Flag0` bit 14 / 15 / 16 windows (`0x00ABB5E8`: 0.01 / 0.05 / 0.1); the earlier
inferred 2 / 4-frame stop was removed.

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
**Reticle** (`ui/enemy_target.rs`, `docs/ui.md` "Enemy target reticle"): `cEnemyTarget`, layout
`hud0021` (`hud_white0021` in the prologue), on the lock part's point; Raiden's upkeep
`0x00B85D20` flags the lock (`+0x50`), forced (`+0x54`) and attack (`+0x58`) target parts and
`cGameUIManager` (`0x00CF68C0` → `0x00CD3050` → `0x00D3BDB0`) shows reticle states 2 / 3 / 1.
**`hud0523` is not the lock-on marker**: `cLockOnMarkerDisp` (init `0x00D252E0`, part update
`0x00CEF720`) sits at Raiden's bone 1 (`cGameUIManager` slot `+0x64`) and is requested only by
`0x00CD53E0`, whose callers are no R-00 class: it is an "enemy locking onto Raiden" warning.

## Battle HUD

The display parts load `hud%04x.uid` from the `hud` package (`0x00CC9000(2, id)`):
**斬** `hud0001` (`cEffectZanDisp`) and **奪** `hud0060` (`cEffectDatsuDisp`, in the
Zandatsu) play state 0 + 1 (zoom in), state 2 (fly off). 斬 shows while `DAT_01DC08D4` is set
(`EffectZanDisp_update` `0x00D2DF10`), which only a **chance slow** sets
(`Pl0000_startSlow` with its 斬 argument → `Pl0000_slowZanDispOn` `0x00B7AA00`, with
`core_se_btl_char_zan`: hint kinds 4 / 5 of `0x00BC8C50`, enemy / event requests through
`0x00B89DB0`); Blade Mode's own slow passes 0 (`Zangeki_startBladeModeSlow`
`0x00BBC0E0`), and the slow's end or Blade Mode's exit clears it *(exe)*. Our enemies
request no chance slow yet, so 斬 does not show (`Slow::start_chance` is the hook).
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

* **Soldiers** (`enemy::cutinfo`, `combat::soldier_cut`): any Blade Mode cut whose cutter
  reach (`CutCommand::in_cutter`: the request's sphere on the capsule bounds, `mgrr_cut::cutter`; the `Pl001c` hit that reaches the cut entry `0x00B35B80`)
  reaches the soldier and parts its meshes cuts it, healthy or not *(exe: the cut
  permission `0x00A9F890` / `0x00A1B020` checks the cut controller, one cut per slash, no
  hit points)*. The body's meshes are skinned at the pose (`CutSource::bake_with_bind`)
  and split by the plane; each vertex belongs to the `CutInfo.bxm` boxes its bind-pose
  position lies in, and each half gets the box states of `0x00976700` (0 whole, 1
  crossed, 2 not in the half; crossed boxes stay crossed). `Em0010_cutEvaluate`
  (`0x00B392C0`) judges each half: debris (`0x42000`: one core box, or no chest), armour
  (`0x42004`) or a body piece with a cut kind (waist `0x13`..`0x1A`, chest of the R-00
  bodies 1 / 2 / `0xA`..`0xD`, legs 4 / 5 / 8 / 9, arms 6 / 7, feet `0x11` / `0x12`, belt
  `0x1B`, a graze `0x1E`; `0x10` over them while Zandatsu-able). The body piece with the
  most present boxes goes on as the soldier (`0x00ACF1D0`); none: it dies whole
  (`0x00B39E70`). The kind's reaction (`0x00B4C530`): the death kinds (and the Zandatsu
  kind with the plane through the datsu target: the spine) slice the whole body into two
  debris pieces (`cut_whole`); the others keep the soldier, its lost limb segments
  (`cutinfo::SEGMENTS`: `R_arm_` / `R_arm_B` / `R_leg_` / `R_leg_B` / `R_leg_C` / `head`,
  with their `_DEC` caps) hidden and flown off in the far half (`spawn_soldier_debris`),
  and play `0xA001A` legs (`0x364`, kinds 8 / 9 `0x48F`), `0xA001B` / `0xA001C` arms
  (`0x379`, mirrored), `0xA001D` (`0x4E9`), `0xA001E` feet (`0x4EC` / `0x4EB`), `0xA001F`
  belt (`0x4EE`), then `SetWait` (legless / armless); `0x1E` is the light hit. The weapon
  arm drops the weapon. Pieces get the debris push (`pieces::cut_push`, `0x005E1870`).
* **Gekko**: lower legs (knee `0x052` / `0x032`, foot `0x056` / `0x036`) on the far side
  of the plane from the body are cut off (with the upper leg when the knee is too):
  hit points −20 %, the leg-cut state and the fall. Through the body (within 0.8 m of
  the root) it goes through when the Gekko is Zandatsu-able: stuck after its jump slam
  (`0x10003`, `0x00B6A370` sets the flag every frame) *(exe)*, legless or stunned
  *(inferred)*; else a 20-damage hit.

### Combat log (`hud0039`) *(exe)*

`cChainCombo` (`0x00D2B040`, `mgrr_ui::chain`) shows "COMBAT LOG" at (1000, 280) while
the game work's chain runs (`crate::gamework`: a cut piece `+0x38`, a slash's hit on an
enemy `+0x34`, a kill `+0x44` restart a 6 s timer; kills are summed into the chain while
it runs). Its parts (`0x00D2A6E0` / `0x00D2AC60`) fade the panel in, then count each
number up one a frame: PARTS from the first part, KILLS from the first kill (moved up
into PARTS' row while there are none). The HITS row exists but its locator (id 1) is
hidden at setup and nothing shows it. When the chain ends the panel plays state 1 and
goes. DEVIATION: the intro effect sprites, the labels' type-on and the number-change
glitch burst are not drawn.

### Weak points *(exe + inferred registration)*

In Blade Mode the Zandatsu targets show as **red open squares** (`ui/weakpoint.rs`):

* `cWeakPointDisp` (`0x00CC1850`, update `0x00D36380`) keeps up to 30
  `cWeakPointDispParts` (`0x00D36300`); a slot registers each frame (`0x00CDA6C0`) only
  while Raiden is in Blade Mode (his `+0x4C0` bit 0, *inferred* meaning).
* The part is `hud0025` (factory `0x54` → `cWeakPointDispBase`, `UiLayout_loadUid(2,
  0x25)`): a red 9-grid square (node 55), four corner brackets (51..54), four arrows
  (11..14). Update `0x00CF3100`: it appears (state 0) within 10 m of the camera
  (`DAT_0163B618`) or when forced; while shown, a change of "lit" plays state 2 (the
  arrows close, `core_se_btl_zangeki_mark`) or 3; beyond 11 m (`DAT_01641014`) or
  unrequested it goes; once cut it plays states 1 + 3. Size: nodes 1 and 55 scale by
  `(size + 14) / 34`, the corners sit at `±(size − 20) / 2`.
* Where: the enemy's **datsu target** (below). Lit: the current aim plane passes within
  the target's size (the gut test). Which entries the exe's marker list reads (the
  enemy info manager `0x1D616D0`, `+0x134`) was not traced to the soldiers: our
  registration (Zandatsu-able enemies' targets; RAY's body, forced, while its free cut is
  armed) is *inferred*.

### The spine (the "gut" object) *(exe)*

* **Datsu targets** (`_ZanTargetWork`, 0x90 bytes, `0x00405140` + `0x00C5ABE0`, through
  `0x0093C1F0`): a soldier registers type 2 ("gut") on bone **2 or 3 at random**, no
  offset, size 10 (`0x00B34E20`, at startup and on hits); the Gekko type 4
  ("mechanical") on bone 7 (`0x00B67A90`). The size is in centimetres. `0x0093C1F0`
  rolls the kind from `core.dat` `datsuSetTable.bxm` (row = the soldier's `+0xBAB`:
  blue / red / yellow / white / rainbow / none percentages; the row's source was not
  traced, R-00's soldiers are drawn blue).
* **The cut** (`0x005EFA10` → `0x00C5F540`): for a Zandatsu-able enemy the target test
  `0x00C51ED0` passes when the cut plane runs within `size × 0.01` m (**0.1 m**) of the
  target bone; only then is the gut created (`"gut"` `0x40501` = `et0501`, or
  `"mechanical"` `0x40520` = `et0520`) and signal `0x14` fires the Zangeki states'
  `DatsuTargetCreateSlot` (Raiden's `+0x3E4` = 1). A cut that misses it still parts the
  enemy, without a spine. Sound `core_se_btl_datsu_target`.
* **Pose**: the gut object (`BehaviorDatsu`, init `0x00ACDF10`) starts at the target
  bone's **world position and rotation**, at its own scale 1 (the creator passes no
  scale). `et0501` is a 41-bone, 1 m chain (meshes `naizou_dai` / `naizou_tyu` /
  `blue_dai` / `blue_tyu` / `blue_dai2`). It plays `0001` at 2× (`0x00AE4160`), then
  `0002` with its cloth (`_1_0_clp.bxm`); `et0520` plays `0001` then `0000`
  (`0x00AE4460`). The glow meshes take the kind's colour (`0x00AC6A70`: blue
  `0xFF00FFFF`, red, yellow, white, rainbow).
* **Riding** (`0x00AE11F0`): while the gut waits (state 0: 120 frames at the world rate;
  state 1: while Raiden stays in a Zandatsu-able state) it follows the cut piece that
  holds its bone. Then (`0x00AE1C40` state 2) it drops as a rigid body and, at rest,
  becomes the pickup `naizou_syo` (`0x70500`; not done here, it is removed after 1 s).
* **Captures**: before the cut there is nothing to see but the marker; after it the
  spine rides the upper half; the Zandatsu holds it in Raiden's left hand.

### Blade Mode slow in R-00

From the exe (subsystem 12, `0x0085C0E0`): the prologue's Blade Mode has **no** slow and
no energy drain (`--blade-rules auto` = prologue). Real-time Blade Mode in R-00 is therefore
kept. The slows that do exist in R-00 combat are the perfect parry's (0.1 for 45 frames)
and the Zandatsu's (0.01 for 180 frames). Footage was not available to this session to
compare.

## Zandatsu *(exe + data)*

The request (`0x00BE6620`): a spine (Raiden's target list `+0x348`) within **10 m**
(distance² ≤ 100) asks for the B prompt each frame (`+0xBB8` = 2, hint kind 2) until
interact (B / F) is pressed. Then: on the ground with the spine at most **1.8 m** above
his feet the **short** Zandatsu (state `0x33`, `0x00BB2F50`: the `Datsu_Blend` node of
`8573` / `8572` / `8571` (`0x509` / `0x508` / `0x507`) by the spine's height — 0 below
0.6 m, height × 1.25 up to 1.6 m, else 2 — or, above 1.6 m in three of five, `8585`
`0x525`; the crush at the unit's `Flag0` bit 11; the node is played as the motion
player's 1-D blend around `0x508` with `0x509` / `0x507` at ∓60, parameter (p − 1) ×
60); otherwise the **jump** Zandatsu (state `0x32`,
`0x00BCD390` / `0x00BEF020`), which the port plays in place: the Blade Mode slow ends,
Raiden turns to the spine, plays `pl0010_8550` (map `0x115`, 308 frames) with
`Pl0000_startSlow(180, 1, 0.01)`,
and posts `core_se_btl_char_datsu_in` and `bgm_Datsu_Enter`. The gut is taken from his
target (`+0x338`; the state's `+0x54`). It hangs from his left hand (bone `0x00D`, its
centre in the palm, rotated with the hand: *inferred*, the hand attach was not traced).
At 3.0 s, the motion's own `core_se_btl_datsu_crush` SE time, comes the
**crush**: hit points back to 500, Blade Mode energy refilled, `core_se_btl_char_zandatsu`,
and the spine removed. At the end: `core_se_btl_char_datsu_out`, `bgm_Datsu_Exit`, idle.
The motion's SeTrack plays the blood / crush sounds; its `EffectTrack` starts EST 155 of
Raiden's pack (`EffDataId 0x10010` = `pl000f`, `player/fx.rs`) at the grab, the blue
fluid; nothing in the data marks the crush itself with an effect. The **camera** eases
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
(Since 14f only a Zandatsu-able enemy is cut whole: re-time this script before reuse.)

Feedback pass 14f (`progress/2026-10-05_14f_fixes.mp4`, 27 s; commands in CLAUDE.md §8):
`pa10_14f_fight.input` parries soldier #2 into the stun (lying), steps back, enters Blade
Mode (the red square on his datsu target bone), flicks a free-angle cut through it (the
log prints `cut 0.00 m from its datsu target`), and the spine rides up out of the cut;
the Zandatsu takes it into Raiden's left hand and crushes it (10.6 s). The same script
plays in the Custom Body (`--costume 0 --blade-rules cells --hud-style black`).

## Deviations

| Area | Exe | Here | Why |
|---|---|---|---|
| Hit tests | Havok shape casts of the attack shapes against the hit bodies | capsule / box vs the hulls' bone-space boxes, sampled segment–box distance | shapes' consumer not traced |
| Perfect parry | the stance's Flag1 window by difficulty (exe, as here); the attacker told 4; the stun `0xA0005` follows hit flag `0x800000` | the perfect parry puts the soldier in `0xA0005`; hit records never carry `0x100` / `0x1000` | the soldier-side mapping and the record flags' producer not traced |
| Cut permission | the cut controller (`0x00A1B020`: ready, one cut per slash per model, `0x00AC8E10` block); `Em0010` vt `+0x32C` player flags without the immediate-cut record bits | every Blade Mode cut that reaches the soldier (one per command); the player-flag part *inferred* to pass in Blade Mode | not traced in full |
| Weak-point markers | `cWeakPointDisp` fed by the enemy info manager's Zan target list | Zandatsu-able enemies' datsu targets (RAY's body during the free cut, forced); lit = the aim plane within the target's size | the list's feeding for these enemies not traced |
| Spine | gut object `BehaviorDatsu`: the target test, the bone's pose, motions + cloth, riding the piece, dropped → `naizou_syo` pickup | the test, pose, motions and riding as the exe; no cloth simulation (the `0002` pose stays rigid); in the hand: centre in the palm, the hand's rotation; glow colour through `prefogcolor_enhance`; dropped spines fall and go after 1 s | hand attach, cloth and pickups not done |
| Zandatsu prompt | `cQTEButton` requested by game code | B (`0x2`) while a spine is within 10 m (`0x00BE6620`: hint kind 2), pad glyphs also for the keyboard | the hint switch `0x00BC8C50` ? `cQTEButton` path not followed |
| Zandatsu camera | the Zangeki / Datsu camera states | eased close-up of Raiden's left side, 40° | not traced |
| Lock-on | `Camera::StateLockOn` update | `CameraFactorEnemy` window / elevation / distance eased at 0.08 a frame; `LockOnHeightBase`, predictive rate and the look-up / look-down limits unused | update not traced |
| Lock-on reticle | `cEnemyTarget` (`0x00D3BDB0`, `0x00CFF320`) | traced (`ui/enemy_target.rs`) | UI tilt drawn orthographic; gauge arc not drawn |
| Raiden reactions | `0x00C04430`: level from the hit's level byte (`<4` flinch, 4–5 `0xC5`, 6–7 `0xC6`, 8–10 `0xC9` / `0xCB`), 10 flinches → `0xC5`, 6 `0xC5` → `0xC6` | by direction, light / medium by hit level ≥ 14 | located, not translated |
| Hit effects | per-hit effect choice (`em0010.eff`, `em0030.eff`, `core`) | core 50 / 52 / 53 / 55 / 93 as above | effect ids per hit not traced |
| Hit-stop | parry 15 f at 0.1; `Flag0` bits 14–16 windows | the same (exe) | — |
| Soldier cut regions | `CutInfo` clusters name each vertex's boxes; the main piece stays a skinned cut model | vertices belong to the boxes their bind position lies in; the soldier hides whole limb segments and the far half (with those segments whole) flies off; a graze (`0x1E`) separates nothing; the motion-flag kinds (`FlagsTrack` bits 5 / 6), `+0xE94`, armour (`+0xDD4` `0x200000`) and the `0xA0020` / `0x60007` reactions not used | the cut model's skinned drawing is not ported |
| Gekko leg cuts | `0x00B688A0` cut kinds | joints on the far side of the plane | not traced |
| UI masks | `cUIDrawMask` stencil | mask children not drawn, nothing clipped | stencil pass not done |

### PC QTE controls (2026-10-11)
The combat prompt now defaults to keyboard/mouse binding text. RAY uses left mouse
or right mouse for repeated attacks, Shift held for Blade Mode, and X for the
blade-slam execution entry (F + right mouse still works). Zandatsu uses F.
The X execution input was gathered but previously never consumed by RAY's area
entry. Controller input retains the original HUD artwork; an idle connected pad
alone does not select controller prompts. This text presentation is a deliberate
temporary replacement while the native huda530 node mapping remains unported.
The --boss-start slam fixture leaves the real slam/area entry active; qte still
starts directly after the parry for cinematic sequence testing.
