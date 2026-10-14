# Bosses

Subsystem 14. This page covers R-00's Metal Gear RAY and Jetstream Sam (R-00's last
boss, from 14c).

*(exe)* marks facts read from `METAL GEAR RISING REVENGEANCE.exe` (Ghidra names from
this work are saved in `re/ghidra`) or from the game's data. *(inferred)* marks
guesses. Each guess is listed again under "Deviations".

## Metal Gear RAY (`em0200` / `em020a`)

Code:

* `crates/mgrr-game/src/enemy/ray.rs`: `Ray`, the brain of both bodies. It holds the
  `Em0200` action machine (the first fight), `Em020a` (the roof), hit points, part
  pools, the weak state, RAY's side of the QTE, and its outputs for a tick (missiles,
  beam, slow, event).
* `boss/mod.rs`: `BossPlugin`, the battle around the brains. It covers the beats
  (fight, QTE, roof, final, the end, outro), the paired events (Raiden on RAY's
  locator, the mash), beams, the leg push, the gauge feed, music events, the event
  camera, the stubbed cutscene fades and RAY's companion objects (`boss/props.rs`:
  the bell tower, the hands `em0201` / `em0205`, the split body `em020b`).
* `boss/missile.rs`: the shoulder, arm and stream missiles, and Raiden's missile run.
* `ui/boss.rs`: the boss gauge `hud0022`. It shows only while the boss feeds it
  each frame *(exe)*: `Em0200` (`0x00AEAFE0`) while hit points `+0x870 > 0` and
  `+0x4A0 != 2`; `Em020a`, the roof body (`0x0054A0A0`), while `+0x870 > 0` and
  `+0x4A0 == 0` — 1 from the run on (`0x00547EB0`), 2 after the arm-cut restore
  (`0x0054AAD0`), back to 0 only by the phase scripts (`0x00547E70` / `0x00547E90`).
  So the defeated RAY (the run, the arm QTE, the tower, the end) has no gauge
  (`boss::BossBattle` gauge block; fixed 2026-10-13, owner report).
* `enemy/assets.rs`: `RayClass` (the DAT, the motion library with partner units, the
  battle parameters) and capsule hit bodies.
* `combat.rs`: RAY's attack volumes against Raiden, Raiden's blows by hit-body part,
  the parry into the QTE and the lock-on target (the nearest leg); its free cut
  (`FreeCut.armed`) is never armed since the end follows the exe.
* `player/controller.rs`: `Act::Event` and `Act::MissileRun` (scripted acts with
  `script_motion` / `script_id` / `end_scripted`), plus `event_rate`.

```text
FixedUpdate 60 Hz, GameSet::Objects
  enemy_tick        Ray::tick (think → action → motion step → ground follow → pose)
  boss_tick         missiles / beams / slows out of the brains, leg push, gauge,
                    the beats (QTE mash, roof, final, the end), the missile run,
                    the event camera
  fly_missiles      missile flight, blasts, the stream's positions for the run
  combat::resolve   attack volumes both ways, parry → QTE, Blade Mode on RAY
```

### Where RAY comes from *(exe)*

* `pa15` `btl_ray01` places `em0200` (SetType 0). The roof body `em020a` is placed by
  the second sub-phase. `boss_corps()` lists the EnemySet corps per sub-phase:
  `btl_ray01` uses (0, 0) and (5, 1); `btl_ray02` uses (5, 0).
* The fight needs the rooms of both sub-phases, because the roof (`ra1a` / `ra1d`)
  only exists in the second. `mgrr-stage` resolves a union id:
  `pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2` gives rooms `ra04 ra1b ra1a ra1d ra1e`,
  and the starts of the sub-phases go in `StageDesc.subphase_starts`. `ra1e` (the
  roof's later sub-phases, `btl_ray02_0` on) holds the clock tower `ba0015` (the
  scripts' `NEWTOWER`, object `0xF0015`) and `ba0018` (`0xF0018`) beside RAY's run
  position; `ra1d` holds `ba0012` (`TOWER`, `0xF0012`, motions `9080` / `9083` for
  the left-arm QTE) and the bell tower `ba0017` (`BELL`, `0xF0017`).
* What RAY loads:
  * `em/em0200.dat` (and `em020a.dat`): model, 145 bones, 32 meshes.
  * Havok capsule hit bodies named by part (`rfoot`, `lfoot`, `*_reg`, body parts).
  * `em0200_animationMap.bxm`.
  * `em0200.bxm` battle parameters, read per difficulty.
  * Effect pack `em0200` (`0x20200`), plus the missile packs and models `wpb002`
    (`0x3B002`, shoulder) and `wpb003` (`0x3B003`, arm).
  * Sound banks `em0200.dat` and `eme020_us.dat` (voice), loaded as `ExtraBanks`
    after the stage.
* Partner motions: animation-map units whose `other` field is `0x20010` are Raiden's
  half of a paired event. They load into Raiden's `MotionLib` as `Pl0010_<name4>`
  (for example, unit `0x10E` is `Pl0010_9060`).

### Classes *(exe)*

| What | Address |
|---|---|
| `Em0200` vtable (update = slot 19 → `0x00B01870`) | `0x0167C03C` |
| `Em0200` startup (hit points, proxy, pools) | `0x00AF6E90` |
| per-action think | `0x00AFFFF0` |
| wait think (thresholds below) | `0x00AF91B0` |
| action dispatcher | `0x00B016A0` |
| pre-update (cooldowns, gauge values) | `0x00AEAFE0` |
| posture blend (`+0x1D10`: near within 40 m, far past 47 m) | `0x00AECFE0` |
| hit-kind table (vtable 76) | `0x00AEBA00` |
| Raiden's blow on a part | `0x00AFC7E0` |
| leap probe (`0x00AED900(-40)`) | `0x00AED900` |
| `Em020a` startup | `0x0054D190` |
| `Em020a` think (attack cycle) | `0x005473C0` |
| `Em020a` dispatcher | `0x00559860` |
| `Em020a` lane at the roof's start (`DAT_01881420`, yaw π) | `0x0054A310` |
| last paired event: RAY / Raiden | `0x0054C9B0` / `0x005495E0` |
| QTE weight (Raiden on the partner locator) | `0x00AEDDA0` |
| Raiden's hit check (hit kind 3 → event 0x10) | `0x00BE9590` |
| QTE buttons (`cQTEButton_showButtons`) | `0x00D01B60` |
| world slow (`FUN_00B7AB80`) | `0x00B7AB80` |

Same engine scheme as the soldiers (`docs/enemies.md`):

* The action lives at `+0x618` and its step at `+0x61C`.
* `FUN_00A8CAF0(action, step, ..)` sets both. When several requests arrive in one
  frame, the last one wins (`Ray::request`).
* A motion has ended (`0x00A94CE0`) when a one-shot reaches its end, or when a loop
  wraps.
* A motion "crossed frame f" (`0x00A952E0`) means f was passed during the last step.

### `Em0200` actions *(exe)*

| Id | Handler | Motions (map ids / names) and behaviour |
|---|---|---|
| 0 wait | inline | `0x05` `0000` (weak: `0xDC`); think `0x00AF91B0` |
| 1 walk | `0x00AF0630` | `0x10` `0010` → loop `0x11` ×5 → `0x12`, turning toward Raiden |
| 2 leap | `0x00AFD4E0` | `0x0A` `0060` → `0x0B` → `0x0C`; to Raiden ± `Lcg(−10, 10)` m on his line (a route point > 40 m away ±80° would win, `0x00AFB020`, but RAY's set has no route); weak: to an end of the arena, then laser 2 |
| 3 charge | `0x00AEBF20` | `0x16` `2100` → run `0x17` `2101` (≤ 480 f) → `0x18` `2102` |
| 4 missiles | `0x00AF0AC0` | `0x1D` `0080`; from frame 15, one missile every 5 f, 2 salvos × 6 from tubes `0x800`..`0x805` (param `0x14`) |
| 5 / 6 hop / hop back | inline / `0x00AF1390` | `0x1E` `0082` |
| 7..10 turns | inline | `0051` R90, `0053` R180, `0059` L90, `005B` L180 |
| 0xB head laser | `0x00AF95F0` | `2020` → `2021` (30 f) → `2022`; beams at frames 60–207 and 268–450 (param `0x15`) |
| 0xC roar | `0x00AF1FF0` | `0x07` `0008` (the entrance) |
| 0x12 / 0x13 stomp | `0x00AFDCF0` / `0x00AFE400` | right `2230`.. / left `2240`..; 1–2 times; the motion layer depends on the foot's distance to Raiden |
| 0x14 barrage | `0x00AFEB10` | `2000` → `2001` ×2 → `2002`: marks 6 points 5–8 m around Raiden, missiles dive on them (param `0x14`) |
| 0x16 arm slam | `0x00AF2480` | `2400` → `2401` (×2 speed) → `2402` (×1.4); homes on Raiden |
| 0x17 blade slam | `0x00AF2B30` | `2440` → `2442`: flag 10 starts a world slow (60 f at 0.01); flag 0 homes 0.1 m a frame; parried while weak → the QTE |
| 0x18 laser 2 | `0x00AF3100` | `2026` charge → `2027` aim (15 f) / `2028` / `2029` ×2 → `202A`; an aim point sweeps toward Raiden (param `0x16`) |
| 0x19 / 0x1A arm missiles | `0x00AF4190` / `0x00AF4780` | `2060` → `2061` (540 f, one every 20 f from pods `0x806`..`0x815`, param `0x13`) → `2062`; 0x1A (`2064`) is played as 0x19 |
| 0x1B / 0x1C tail | `0x00AF4CD0` | `2040` + `2050` (or the other order) |
| 0x1D jump | `0x00AF52A0` | `2302` / `2300` crouch → `2303` / `2301`; the body press `2307`..`230A` |
| 0x26 tail hit | `0x00AF6180` | `4010` |
| 0x27 stagger | `0x00AF6240` | `4020` (also on turning weak) |
| 0x28 / 0x29 legs | `0x00AF63A0` | `4430` / `4440` |
| 0x2A arm stuck | `0x00AF6520` | `4420` (the arm slam stuck in the ground) |
| 0x2F QTE | `0x00B00770` | `9060`..`90C8` with Raiden (below) |
| 0x36 armless | inline | after the QTE: the right arm gone |

The wait's think (`0x00AF91B0`):

* Weak: leap. Otherwise only from step 1 onward.
* Hits on the body above a limit (2 / 3 / 5 / 8 by difficulty): missiles, or a leap
  when the 40 m probe behind RAY is blocked. Then one or two jumps.
* Hits on a leg above a limit (3 / 5 / 8): a stomp with that foot.
* Wait timer out (90 / 30 / 10 frames by difficulty):
  * Raiden within 10 m: hop back. Within 15 m: hop. Either becomes a leap when the
    space behind is blocked.
  * 15–26 m ahead (±60°): `pattern_near` (`0x00AF6BF0`). The table is
    `[0x13, 0x1D, 0x12, 0x13, 0x1D, 0x13, 0x13, 0x1D]`. A stomp uses the foot within
    7 m of Raiden; otherwise RAY waits or hops back.
  * Beyond 100 m: charge.
  * 25–35 m (±60°, cooldown over): `pattern_mid` (`0x00AE9920`).
    * Normal table: `[0x14, 3, 3, 0x14, 3, 0x14, 0x14, 3]`.
    * Angry table (half its hit points gone, or a leg at half, or SetType 1):
      `[0x16, 0x16, 3, 0x16, 0x16, 3, 0x16, 0x16]`.
  * 35–60 m: `pattern_far` (`0x00AE9A30`). The table is
    `[0x14, 0xB, 0x1B, 0x1A, 0x1A, 0x14, 0xB, 0x1B]`.
* Otherwise: walk (beyond 50 m) and turns past ±45° / ±125°.

Per-action thinks (`0x00AFFFF0`, rewritten 2026-10-07 from the decompile):

* walk (`0x00AEBD10`): the walk mode `+0x21DC` alternates 1 (900 frames) /
  2 (1200 frames, `0x00AEAFE0`). Mode 1: the walk loop stops within 30 m,
  a charge after 300 frames walked with Raiden beyond 50 m; mode 2: a leap
  within 50 m. Raiden beyond ±80° stops the loop.
* charge: the run stops when the "Ray" probe (8 m behind the head bone 6 to
  15 m ahead of it) was blocked for more than 3 frames, or Raiden is behind.
* stomps (Hard and above, `0x00AEC5E0` / `0x00AEC6D0`): unless the stomp hit
  Raiden (`+0x1D20`), within 5–35 m ±150° the jump / missiles in turn
  (`+0x202C`), within 20–35 m the mid pattern (the last request wins).
* barrage (Hard+, `0x00AEC7C0`) and the short volley 0x1A (Hard+,
  `0x00AECA00`): the tail at 40–75 m.
* weak laser 2 with Raiden within 40 m → blade slam (`0x00AEC860`).
* arm missiles (`0x00AEC8D0`): blade slam (20–45 m, ±90°), then the tail
  (40–75 m, ±150°) — the last wins.
* tail (Hard+, `0x00AECA80`): a charge at 50–200 m ±90°, one in three the
  tail pattern `0x00AE9AB0` (`[0x18, 3, 0x18, 0x14, 0xB, 0x14, 0x18, 3]`,
  laser 2 → head laser once used).
* jump (below Hard, `0x00AF5240`): after a jump that hit Raiden, the hop
  back (a leap when blocked behind).

The parry flag `+0x1F98` (`0x00AE9670`, set when Raiden parries hit kinds
`0xAF`..`0xB5`) drives the attacks' reactions: a parried charge or jump
→ the stagger and the head's part-QTE window (kind `0xC`), a parried stomp
→ the leg reaction and that leg's window (`0x12` → `0x28` + kind `0x10`,
`0x13` → `0x29` + `0xE`), a parried tail → the tail hit, a half turn and the
tail's window (`0xD`), a parried arm slam → stuck. These windows have 10
frames of delay and no slow. The part-QTE area (`0x00AEDAA0`) is only up
while RAY is in a reaction (`0x26`..`0x29`).

### Hit points, parts, the weak state *(exe)*

| Battle parameter | Value (Normal) | Use |
|---|---|---|
| `0x22` | 3000 | `em0200` hit points (SetType 0; `0x23` otherwise) |
| `0x24` | 1500 | `em020a` hit points (*inferred* record) |
| `0x28` | 250 | body pool → stagger `0x27` when it runs out (refills) |
| `0x26` / `0x27` | 170 / 170 (120 / 230 / 400 / 400 on the other difficulties) | left / right leg pools: below half → leg reaction `0x28` / `0x29` plus the foot blast `em0200_se_dmg_exp_foot`; empty → again (refills) |
| `0x13` | — | arm missile |
| `0x14` | — | shoulder missiles / barrage |
| `0x15` / `0x16` | — | head laser / laser 2 |
| `0x19` / `0x1A` / `0x1C` | — | roof missiles / roof laser / stream missiles |

* Raiden's blow (`0x00AFC7E0`, `Ray::take_hit`) takes hit points and the hit body's
  part pool, and sets the hit-during-attack flag `+0x1F98`. Counts per part are
  `+0x1D24` / `+0x1D28` / `+0x1D2C`.
* At 0 hit points RAY turns weak (`+0x2F90`):
  * hint `0x14`, the stagger, the weak layer;
  * from then on it takes no damage, leaps to an end of the arena, sweeps laser 2,
    and blade-slams when Raiden comes near;
  * only that blade slam can be parried into the QTE.
* Attack hit kinds (vtable 76, `0x00AEBA00`), from the `AttackTrack` `No`:
  * `No` 4 → `0xAF`, 6 → `0xB0`, 8 → `0xB1`, 10 → `0xB2`, `0xC` / `0x16` → `0xB3`,
    `0xE` → `0xB4`, `0x10` → `0xB5`, `0x12` → `0xB7`, `0x14` → `0xB8`,
    `0x18` → `0x147`.
  * `No` 0 is a warning area. `No` 3 shape-4 areas are skipped.
  * All of RAY's blows are heavy. Without a damage record they do 80 (*inferred*).
* The blade slam's `No` `0x10` parried is hit kind 3 on Raiden's side
  (`0x00BE9590`: RAY's vtable `+0x184` `0x00AE9080` returns 3 for kind
  `0xB5`, and `0x00AE8ED0` accepts event 0x10 in any action), which sends
  event 0x10 to both: RAY starts action `0x2F`, Raiden starts `0xDF` — at any
  hit points. The other way in: in the slam's `Flag0` bit-0x19 window RAY
  carries a QTE area of kind `0x14`, type 9 (bone `0xF00` + (0, 0, 8.7),
  radius 14, height 2.5): Raiden pressing B + Y within 15 frames of each
  other in it (`+0xE74`, `0x00B90770` case 9) starts the QTE too.

### The eyes *(exe)*

`Em0200` startup (`0x00AF6E90`) starts its own effect 2 on controller `+0x16F0`
(`0x00E02D50(this, 2, ..)`) and hides the meshes named `eye`: EST 2 is 12 pairs of a
billboard and a trail-strip particle on bone 6, the red eye glow that streaks when RAY
moves. Ported for the first body; the roof body's startup (`0x0054D190`) does not call
it (its eyes not traced).

### Armour and severed parts *(exe, traced 2026-10-06; ported 2026-10-06)*

The full pass over RAY's code (`re/ray_all.txt`, `0x00AE9000`–`0x00B02000`, 148
functions) found the armour mechanic Alex reported:

* **Leg pools** (take-hit `0x00AFC7E0`, vtable slot `0x32C`): the first time a leg's
  pool empties, the leg's hit bodies (`_lreg` / `_rreg`, part ids 3 / 2 via
  `0x00AA3A10`) get collision layer 1 (`0x00AA3CE0` → `Collision +0x390`; RAY's bodies
  are created with layer 9, `0x00915990(9)`), RAY's effect `0x35` / `0x34` plays
  (vtable `+0x358` = `0x00AFAF20`), the foot blast `em0200_se_dmg_exp_foot` and
  effect `0x36` at bone `0x20` / `0x2B`, the leg reaction `0x28` / `0x29`, and the
  pool refills. The radio's "Use Blade Mode to damage its armor!" (flag `0x2D`).
* **Cut callback** (vtable slot `0x150`, `0x00AE8F30(region, cut)`): a Blade Mode cut
  through a cut region: `0xE` → action `0x30`, `0x10` (right arm) → the QTE `0x2F`,
  `0x12`–`0x14` → `0x32`, `0x15` → `0x33`, `0x16` / `0x17` → `0x34`, `0x18` / `0x19` →
  `0x35`; the region is kept in `+0xDC0`.
* **Severing** (`0x32`–`0x35`, `0x00AFB7A0`): reaction unit `0xC2`–`0xC5`, and by region
  the armour debris object (`RayArmorDebris`, init `0x00AEF8F0`): head `0x20209`
  (`em0209`, hides `head_top`, shows `in_head_top`), tail `0x20202` (`em0202`,
  `back_tail` / `front_tail`), left foot `0x20207` (`em0207`, `L_reg` → `in_L_reg`),
  right foot `0x20206` (`em0206`, `R_reg` → `in_R_reg`); effects `0x110`–`0x113`
  for the other regions; then back to the wait. The think `0x00AFFFF0` keeps the cut
  parts in `+0xDC4` and the global `0x01B77CD4`.
* **The part QTEs.** Emptying a pool opens a window: body `0x00AE9BD0` (`+0x204C` =
  `0xC`), right leg `0x00AE9CA0` (`0x10`), left leg `0x00AE9D70` (`0xE`); 10 frames of
  delay (`+0x2054`, 0 when the pool broke now) then 60 frames (`+0x2050`), a glow
  effect (`+0x1B10`), a world slow (`0x00B7AB80(60, ..)`) and a phase flag; counted
  down by `0x00AE9EA0`. While it is open RAY registers a QTE area on itself
  (`0x00AEDAA0`, `0x00C593A0(owner, −1, offset 0, radius DAT_0163CF90, height 100,
  kind, 4)`): kind `0xC` / `0x13` / `0x12` for the head (`+0xDC4` bits 1 / 4 / 2 =
  parts already cut), `0x10` / `0x11` right leg (`0x40` / `0x80`), `0xE` / `0xF` left
  leg (`0x10` / `0x20`), `0xD` the tail (`8`).
* **Raiden's side** (`0x00BF75D0`, the QTE-area mapper): Blade Mode in such an area
  starts the free-cut event `0x00BF5600` → `0x00BE8AA0` / `0x00BE8F50` on a camera bone
  of RAY (kind `0xC` → bone 6 / `0x114`, `0x12` → `0x110`, `0x13` → `0x111`, `0xD` →
  `0x3A` / `0x41`, `0xE` → `0x20` / `0x1E`, `0xF` → `0x112`, `0x10` → `0x2B` / `0x29`,
  `0x11` → `0x26`, `0x17` → `0xE`) and signals RAY (vtable `+0x150`): kinds `0xC`,
  `0x13`, `0x12`, `0xD`, `0xE`, `0xF`, `0x10`, `0x11` → events `0x12`, `0x13`, `0x14`,
  `0x15`, `0x16`, `0x17`, `0x18`, `0x19`; kind `0x14` → `0x10` (the arm QTE).
* **The free-cut event** (`ZangekiOnParts`, vtable `0x016A1FD0`, enter `0x00BB75F0`,
  execute `0x00BFFF20`): phase 0 places the part camera `Et000d` (unit `0x24` + part
  type = `90E0`..) on the target's root; 1 the jump `0x52E` (`90F8`) turning toward
  the target; 4 the landing `0x52C` (`90F3`); 6 Blade Mode on the part
  (`0x00BD1D40`) until the target's `+0x87C` is set; 9 the kick `0x530` (`90FC`,
  `core_se_hit_kick_mg`, EST `0x45`); 10 the fall `0x531` (`90FD`); 8 the landing
  `0x52D` (`90F4`); `0xC` back to the player. In phases 1 and 4 Raiden is set every
  frame to the target's root position and rotation (`[EDI + 0x1D4]` = −1 →
  `0x00A12210(−1)`, Raiden's vtable `+0x7C` = `0x00B7A1F0` → `0x00A92820`).
* **The debris object** copies RAY's matrix and, bone by bone, RAY's bones of the same
  id (`0x00ACF8B0` → `0x00ACA990`, parent bone `+0xA50` = −1 from `0x00AEA930`). Its
  meshes are in one bone's space: `em0207` `0x1E`, `em0206` `0x29`, `em0209` `6`,
  `em0202` `0x36` (the init's part names `_01e_1` …, `0x00AEF8F0`).
* **Port** (`boss::Stage::PartQte`, `enemy::ray`): the window, the area (radius 200,
  height 100), LT pressed in it (`0x00BF75D0`; the `+0xF5C` ≤ 14 condition is not
  ported), RAY's cut event and severing, the units above, the debris baked from its
  WMB at RAY's bone and spawned as a fixed piece that rides the bone until the kick
  and that Blade Mode cuts, the outcome (`part_done`: scar mesh, effect `0x36`, cut
  bits) and the armour put back when nothing was cut. `--boss-start part` /
  `part-head` / `part-r` (dev) open a window at once.
  *Blade Mode entry* (exe, 2026-10-12): phase 4's landing motion starts the slow itself at its
  flag `0x20` (`Flag1` bit 0): 250 frames, strong rates (`+0x4068` / `+0x406C`), ease 0.1,
  held by `0x00BBC2A0` / `0x00BBC310`; phase 6 requests `ZangekiIdle` (0x3D) at once (no
  ready motion, no ready slow ramp: that was the dead pause) and the music is
  `bgm_Zangeki_SP_Ray1_Enter` (`0x00BCFF40`, kind `+0x4C4` = 2; target `0x2020A` = 3, `_Ray2_`);
  every Blade Mode exit posts the kind's event (`0x00B92D70`: `_SP_Ray1_Exit`).
  Port: `Controller::start_part_slow`, `start_part_blade`, `bgm_kind`.
  DEVIATIONS (*inferred*): Raiden stands 3.5 m out from the part's bone, facing it,
  and jumps / falls on a 3 m arc (the target root the exe uses was not resolved for
  RAY's debris); the free cut ends when Blade Mode is released (the debris's `+0x87C`
  was not traced) and counts as a cut when any cut went through the debris; the
  pieces left on the leg drop at the kick; the camera frames Raiden from behind,
  away from RAY's chest (`Et000d`'s part motions not placed); the kick's EST `0x45`
  is not spawned. Whether layer 9 keeps normal attacks off the legs is not traced.
* The legs' meshes fade to 0.4 while Raiden stands under a foot (`0x00AEAFE0`, the
  "RayFoot" ray): mesh `+0x1C`. That is camera occlusion, not armour.

### The QTE (`0x2F`, `0x00B00770`) *(exe)*

**Pairing.**

* RAY's steps follow Raiden's step (`FUN_00A8CAC0` of the partner).
* Raiden plays `Pl0010_<name>` on RAY's locator bone `0xF00`, blended in over 40
  frames (`0x00AEDDA0`). His own root motion is unused; his hips carry the height (on
  `9067` the hips rise 32 → 53 m).

**Mash.**

* `QTEButton_request(0x1000)` is X, `0x2000` is Y.
* Each press adds 2 to the push weight. The weight decays 0.1 a frame, down to −0.6
  at least.
* The weight drives RAY's motion speed (`9061`, and `9064` via
  `FUN_00A95EE0(0, partner)`) and Raiden's.

**Steps.**

| RAY | Raiden | Input |
|---|---|---|
| `9060` grab | `Pl0010_9060` | — |
| `9061` struggle | `9061` | mash X |
| `9063` throw | `9063` | — |
| `9064` lift | `9064` | mash Y |
| `90C0` (teleported to (64, 11, 0), facing +X) | follows RAY's motion name (`em0200_90c0` → `Pl0010_90c0`) | — |
| `90C1` / `90C2` | `90c1` / `90c2` | — |
| `9067` run up the arm | `9067` (`RUNSLASH`, 8 X windows) | X: a slash each |
| `90C3`..`90C5` | same | the arm comes off on `90C5` flag 10 |
| `90C6` the cut | same | slow motion: `TimeManager_setGroupScale(0, 0.0421)` for 11 frames |
| `90C7` (teleported to (98.04, 10.2, −25.3)) | landing | — |
| `90C8` → `0x36` armless | — | — |

**The `90C6` slow** is a script's time-group scale, not the player's slow: the player's
slow (`Pl0000_startSlow`, `Pl0000_updateSlow` `0x00BC27A0`) is what starts the slow screen,
the blue tone and the slow sounds, and none of those run here (`Slow::start_scripted`).
Before 2026-10-12 the final slice drew Blade Mode's blue tone and starburst (owner: remove).

**Raiden on the arm while he slashes (fixed 2026-10-12; owner: "he doesn't actually slice").**
Before the fix, when a press window opened the `RUNSLASH` weight went to 1 and Raiden's hips
dropped from 45-60 m (9067's height) to the ground while the event camera stayed on the arm.
`Pl0010_9069` has rotation records on bone 0 but no translation; the rewrite's blend took the
missing translation from the bind pose. The exe (`0x00AEDDA0` step 0xE) plays both children
with flags `0x8080000`, and the per-bone sampler `0x00E3C4C0` honours node flag 0x80000: a
child gives a bone's translation / rotation / scale only when it has that channel's first
component (0 / 3 / 7), the weights renormalised over the children that give it; a channel
no child gives is not written. Without the flag a child gives all three when it has any record
on the bone (RAY's stomp node: flags `0x8000000`; Raiden's leans `0x00BA9ED0`: 0). So the hips
follow `9067` through the windows. Port: `motion::blend_children`, `Lean::per_channel`
(`docs/re/functions.md`, `0x00E3C4C0`).

**After the cut.**

* The meshes `right_arm`, `kata_R`, `sword_R` and `wp_ar` are hidden. The stump cap
  `qterh` is shown.
* The `in_*` meshes (insides) are never drawn.

**Music.**

* `bgm_MG_Ray_QTE_enter` turns on the vocal state. The log shows "state bgm_Vocal
  off -> on".
* Then `_QTE_succeeded`, then `bgm_psub_pa15_btl_ray01_end`.

### The roof (`Em020a`) *(exe + inferred)*

**Arrival.** RAY02 waits on its lane (310, 10.31, 116.5) facing π. Raiden starts at
`btl_ray02_1_start` (309.5, 20.69, 97). `bgm_MG_Ray_Appeared_02` plays.

**Attack cycle.** The wait's timer `+0xE84` runs the cycle `[5, 6, 8, 7, 9, 1, 4, 6,
1, 7, 9, 1, 4]` (`0x005473C0`):

* 5 is the laser (`0x005552E0`): `6200` → `6201` (240 f) → `6202`, with beams at
  frames 40–200 and 260–450.
* 4 and 8 are the missiles (`0x005509C0`): `6401` → `6402` (300 f, a missile at
  Raiden every 30 f) → `6403`.
* 1 is the move (`0x0054FF60`): `6080` to x 310, z 132.5.
* 6 and 7 are the side steps (`0x00555980`): `6220` ? `6221` (240 f, 60 above Hard) ?
  `6222` (7: `6228..622A`); in the units' `Flag0` bit-0 window RAY slides along x toward
  Raiden's x + 3 m within 300.5..318.5 (7: the middle lane 310) at most 0.5 m a frame,
  z to its lane 116.5 (`0x01881418`); the wait by difficulty after.
* 8 (`0x00556010`, `Ray::salvo`): `0x14` easing to x 318, `0x15` for up to 720 frames —
  after 90 frames a pod bullet from `0x806 + n` every 6 / 12 frames alternately (4 / 8
  above Hard), 60 after sixteen, two rounds — then `0x15` 120 frames, `0x16`, the wait;
  the gun bone `0x12` pitches toward Raiden (0.2^dt of the difference a frame).
* 9 (`0x00557130`, `Ray::arm_shots`): one side by `Lcg(0, 1)` (`0x19..0x1E` /
  `0x20..0x25`), lane x toward Raiden, aborted when he is on the other side, eight
  bullets every 15 frames (8 above Hard) from that side's pods, then 90 frames and the
  end.
* Both set phase flag 0x33 and fire pod bullets (`0x00AD3BE0`, BulletId `0x41`,
  behaviour kinds `0xB` / `0xA` = `0x00ADAA00`): 0.3 m a frame, 15 frames of launch
  (× 0.85^dt, falling 0.03 m a frame), then the burn (+ 0.004 a frame) homing on Raiden
  (rate 0.06, ≤ 3° a frame), range 200, sweep 0.5 m, damage param `0x18`
  (`enemy::gun`, `ShotKind::Pod`).
* The cycle is `Em020a_think` `0x005473C0`, the actions `Em020a_dispatchAction`
  `0x00559860`.

**The run** *(exe)*: the hit handler (`0x0054F6A0`) starts it when RAY's hit
points fall below 11:

* They stay at 10 and RAY takes no more hits (`+0x4E4`). It stands at
  (310, 17.45, 212.5), and phase event 2 (`FUN_00C81E40(2)`) moves the phase to
  `btl_ray02_2_start`: `bgm_pstart_pa15_btl_ray02_2_start` turns the vocal on.
* Action 0xE (`0x0054B430`) plays `4f28` (unit `0x52`). In its `Flag0` bit-10
  windows the left-arm pods (`0x806`..`0x815` in turn) fire a missile every frame,
  every 10 frames in the bit-25 windows. They aim at the lane points
  (304.5..313.5, 18..28, 97.5) (`ray::run_point`).
* When `4f28` ends, action 0xF (`0x0054BC30`) loops `2068` (unit `0x3A`) with a
  missile every 14 frames (20, skipping a pod, when Raiden is within 25 m), 5 m
  higher.
* The missiles are `0x3B003` at 0.33 m a frame, range 200, damage 50, bullet kind 4
  (`0x00AD97E0`): 10 frames along the pod, then homing on Raiden until within 15 m.
* The old stream (`0x00551D10` / `0x00552BE0`, shoulder missiles along the
  `NEWTOWER` paths) belongs to the tower after the left-arm QTE (not ported).

### The missile run *(exe + inferred)*

**Hops.** Raiden's `Pl0000` actions `0x3E` / `0x3D` / `0x3F` handle the run.

* With the ninja run held, the target is the stream missile nearest the goal that is
  within 12 m, in front (±60°, `0x00BEC070` / `FUN_00C58840`), at least 3 m away, and
  less than 15 m above.
* The hop follows a curve raised `min(d / 3, 2)` m in the middle (`0x00BC6E00`).
* Progress is `+2 / (25 / speed)` a frame, with speed `clamp(1 − (d − 5)·k, 0.7,
  1.1)` (`0x00BF6FB0`).
* The first four hops slow the world.

**Riding and landing.**

* On a missile, Raiden rides it 0.2 m up (`0x00BA5950`). A missile landed on stops
  (kind 4 states 4 / 5): its velocity is zeroed, it sinks at (v − 0.003) × 0.94 a
  frame, and it ends 190 frames later.
* Jumping, or holding the ninja run, hops on to the next missile.

**The left-arm QTE** *(exe)*: `pa15`'s `btl_ray02_2_start` script
(`0x00D59630`) watches Raiden. Riding past z 182.5 sends message 0xE to RAY and
Raiden (`0x00B8FBA0`):

* RAY (action 0x16, `0x00558D60`) plays `9050`, `9051`, `9052`, `9053`, `9054`,
  `907f`, `9080`..`9083`. Raiden (action `0xF8`, `0x00548800`) plays the
  partner units on RAY's locator `0xF00`.
* On `9054` frame 8 the left arm is off (`left_arm`, `kata_L`, `missilepod_L`,
  `wp_al` hidden; the cap `qtelh` shown).
* **Raiden's Blade Mode window** (`0x00548800` step 1, `boss::arm_window`): on
  `Pl0010_9050`'s flag 0x20 (`Flag1` bit 0, frames 68..71) a slow of 140 frames to
  0.01 for player and world starts with the 斬 display (`0x00B89DB0`), and the count
  `+0x40A4` = 100 (battle parameter `0x104`: f0 0.01, f1 100, f2 10, f3 99). The
  count drops a frame while the slow's player target is at most 0.01; the slow's
  timer is held at 5 while it is above 0, then 0 (`0x00B7AB30`). LT held while the
  count is in (1, 90) — frames 11..99 — starts the event: `Et000d` action 0x1E
  (`0x00B7DBE0(0x24)`), the slow reset (timer 5, rates 1), and
  `0x00B89C20(0xF8, 4, 0x24, RAY, …)` → Raiden's action 0x46 → kind `+0x40C8` = 8 →
  Blade Mode with the event child `ZangekiEventQte` (0x34; enter `0x00BCDBC0`, event
  `0x24`: the Blade Mode slow with ease 0.3, the stance `ZangekiIdle`). LT no longer
  ends that Blade Mode: `Et000d` does (`0x005CEA30`) — it waits for its motion `9051`
  (13 frames) while LT is held, goes on at once when LT is let go, counts 15 frames,
  then action 0x37 sets its `+0x87C`, which the event's execute (`0x00BFDBD0`) takes
  as the end (slow off, `Zangeki` left). `0x00B95140` puts Raiden back in `0xF8`
  step 4 and sets RAY's step 4 (`9052`). Without a press, `9050`'s end does the same.
* After `9083` phase event 3 starts the tower in the exe (Raiden falls,
  `pl0010_908a`). Here the end follows at once.

**The tower** *(exe, read; not ported yet)*: what happens between the left-arm QTE
and the end. Walkthroughs describe it as Raiden running down the falling clock
tower (ninja run, right side, then left after the pillar).

* RAY's QTE ends on `9083` with phase event 3 (`FUN_00C81E40(3)`). Raiden's side
  (`0xF8` step 0x13) is placed on the `TOWER` object's bone `0xF00`; `ba0012` plays
  `9080` / `9083` with the QTE.
* `btl_ray02_2_start`'s script then puts Raiden at (270.53, 191.64, 259.23), yaw
  135°, playing `pl0010_908a` (in `pha/pa15.dat`: the hard landing, 6.7 s).
* `btl_ray02_2_end` (`0x00D60590`): `TOWER` vtable `+0x20`, `NEWTOWER` `+0x1C`,
  waits for the third RAY body `em020b` (`0x2020B`), swaps `NEWTOWER`'s `_before` /
  `_after` meshes, and after 120 frames moves on to `btl_ray02_3_start`.
* `btl_ray02_3_start` (`0x00D59E90`, also the checkpoint start): Raiden at
  (270.53, 191.64, 259.23) yaw 135°. `FUN_00B7FC20` sends him into action `0xF9`
  (`0x00549250`: partner `9084` + face, `NEWTOWER` to `_after`, then his normal
  action `0x3A`). `FUN_00B893E0` sets his up vector (`+0xB0` frame) from the tower
  face found by `0x0090B130`, so he runs on the face. RAY is put at `NEWTOWER`'s
  matrix × (0, 0, 20.22), yaw −45°, and `0x0054AAD0` (the arm-off restore) starts
  action 0x10 then 0x13.
* While he descends, RAY's think `0x0054A690` reads his height: at ≤ 178 m the
  tower `0xF0018` (`ba0018`) starts to tilt (`0x00548420` scrubs its motion by the
  height), ≤ 151 action 0x12 (`0x005511C0`: units `0x41` / `0x43` / `0x44` /
  `0x45`, a laser, then the stream mode 2 `0x00552BE0`: shoulder missiles kind 9,
  BulletId `0x57`, along `NEWTOWER` paths), ≤ 90 action 0x14 (`0x005515F0`) with
  the stream off.
* Below 55 m (`DAT_0163DEC8`) the script sends message 0x11 (`0x00B8FCE0`):
  RAY's action 0x17, the last paired event below.
* Read 2026-10-06 (`examples/tower_probe.rs`): `ba0015` (`NEWTOWER`, `ra1e`, at
  (283.70, 17.5, 246.57) yaw 135°) has one collision plane through its axis (normal
  (−0.707, 0, 0.707), local −Z) from the base to above 200 m; its only motion
  `ba0015_0000` holds bone 0 at x −15° (a leaning tower) with bone 1 12 m along z.
  Raiden's start (270.53, 191.64, 259.23) is 18.26 m off the upright plane, and
  `0x00D59E90` waits frame by frame until `0x0090B130` finds the face under him: the
  tower's collision follows its bones (the lean), which our static `_col` placement
  does not. `ba0018` (the tilting tower) has `0000` / `0001` (the tilt, 4392 bytes,
  scrubbed by Raiden's height) / `0002`.
* **Position order.** Both scripts store the start as x 259.23, y 191.64,
  z 270.53 (the lowest stack slot holds 259.23 in `0x00D59E90` / `0x00D59630`);
  the (270.53, …, 259.23) above is the earlier reading, kept until the tower
  geometry settles which is right (*to check* against the face).
* **Raiden's side** *(exe, ported in `player::controller`)*: the fall plays
  `pl0010_908a` (with `_0_seq.bxm`) directly (`0x00BC2600`, "Direct") after the
  script's vertical ray (`0x0090B130`, 1 m above to 5 m below, mask "Player")
  stored the face normal (`+0x3EC0` / `+0x3ED0`) and set it as his up vector
  (`0x00B893E0`: frame `+0xB0` = the rotation from +Y to it, the proxy's up
  `0x008E29C0`). The run is action `0x3A` (`0x00BA5250`, table `0x00C054D4`):
  the proxy's gravity off; `0x4B2` then `0x4B4` (the ninja-run loop); each frame
  the up vector follows the face (`0x00B8F840(0.05)`: a ray along it from 1 m
  above to 0.3 m below, the normal — else the start face — pulls it by
  5 % of the angle, at most 1° a frame); the move `0x00B7CF60`: up frame × yaw ×
  (0, 0, d): forward 0.1575 m a frame (stick y past ±200 slows / speeds it),
  sideways by the stick's x, and in the loop a lean (roll `+0x98`) easing toward
  −0.436 × the stick's x. Inputs of the run (`0x00B7FD70`): the jump button starts `0x39`, the stick's
  y (`+0xD0C`, pulled back) past 400 starts `0x38` at sub-state 4. **`0x38`**
  (`0x00BA48C0`, `Act::TowerBrake`; input `0x00B7FCB0`): stop unit `0x4B1`
  (sub-state 4, step 5) then the loop (step 3: `0x4AE` with the lean blend
  `0x4AF` / `0x4B0` by the stick's x, forward 0.1575 slowed by the stick back,
  sideways 0.13 x the stick); from step 3 the jump button gives `0x39`, the
  stick under 300 with more than 8 loop frames `0x3A`. **`0x39`**
  (`0x00BA4EC0`, `Act::TowerJump`; input `0x00B7FD30`): `0x4B6` then `0x4B7`,
  15 invincible frames, up snapped to the start face, vertical speed 0.26
  (0.29 below y 65) along the up vector with the fall 0.008 rising / 0.005
  falling, the forward speed x 0.94 kept, sideways 0.08 x the stick; the
  landing test (descending and supported) returns to `0x38` at sub-state 2.
  The lean blend (node "WAIT", `0x00A9F4C0`): `0x00A9F600` → `0x00A94640` →
  `0x00E3FEA0` → `0x00E3E820` adds each child with an integer position that
  `0x00E33A10` stores as a float vector, here (0, 0, -1) `0x4AF`, (0, 0, 0)
  `0x4AE`, (0, 0, +1) `0x4B0`, in that order (so `0x4AF`, the first child,
  gives the node its length); `0x00A947E0` → `0x00E36510` sets the node's
  parameter to (0, 0, lean). DEVIATION (*inferred*): the proxy's support test
  is a ray along the up vector; the camera values and fields `0x38` sets (`0x00A93610`, `+0x13FC`,
  `+0x3EA8..+0x3EB0`) are not ported. `0x3B` (`0x00BA5730`, the same on flat
  ground with `0x4B9`, ends in `0x38` at sub-state 2) and `0x3C` (`0x00BEBA20`,
  back to up (0, 1, 0) relative to `NEWTOWER`) belong to the same family and are
  not ported; nothing in R-00 was traced that starts `0x38` / `0x39` besides the
  run's inputs.
* **Hook for `crate::boss`** (Raiden's side only; the tower objects, RAY,
  the camera and the 55 m end stay with the boss module):
  `Controller::tower_face_up(world, pos)` (the scripts' ray),
  `start_tower_fall(pos, yaw, up)` (add `pha/pa15.dat` to `ctl.lib` first; a
  scripted act playing `pl0010_908a`), `start_tower_run(pos, yaw, up)` (after
  `0xF9`'s paired motion; `Act::TowerRun` reads the pad and moves Raiden
  through the world collision), `end_tower()` (up back to +Y), `ctl.up` /
  `ctl.roll` and `body_rotation()` (draw Raiden with it; `player::mod` does).
  DEVIATION (*inferred*): the units' root motion is not applied in the run;
  the proxy is moved as its foot sphere along the up vector (our capsule is
  vertical); the tower's collision must lean with its bones for the follow
  ray to find the face (our `_col` placement is static).
* Needed to port it: stage objects that play motions and toggle meshes
  (`ba0012`, `ba0015`, `ba0018`), Raiden's movement in a tilted up-frame (the
  controller is Y-up only), the stream's paths, and `em020b`.

**The end.** After the left-arm QTE, the last paired event (`0x0054C9B0` /
`0x005495E0`):

* the sequence is `0x88` / `Pl0010_90a0`, `0x8D` / `90af`, `0x89` / `90a1` (mash X,
  the lift), `0x8A` / `90a2`;
* `bgm_pstart_pa15_btl_ray02_3_start` plays (vocal, QTE2).

### The roof's props *(exe; `boss::props`)*

Three `BehaviorAppBase` classes stand in RAY's rooms (vtables diffed against
`BehaviorAppBase`'s; their own functions only):

* **The bell tower `ba0017`** (`Ba0017`, `BELL`, `0xF0017`; skinned, 40 bones):
  action 0 plays `0000` once (`0x00404AA0`); action 1 (`0x00404800`) plays `0001`
  (8.4 s: the tower collapses; `ba0017_se_collapse`, EST 1 of `ba0017.eff`, a
  rumble) and pulls the pieces' bones `0x005` `0x008` `0x00C` `0x00D` `0x00E`
  `0x010` `0x011` `0x012` toward Raiden in frames (40, 290]: x / z by 0.1 of the
  difference a frame, y kept (`0x00404680`). `0x00404990` puts it back.
  `btl_ray02_2_start`'s script fells it once Raiden's z passes 117.5 in the run,
  puts it back below 102.5 and when the run reaches the left-arm QTE. Port:
  the static instance is hidden and a skinned copy plays the motions at the world
  rate. DEVIATION: its collision stays as placed; the pulled bones' children follow
  by the same move (*inferred*).
* **`TOWER` `ba0012`** (`Ba0012`, `0xF0012`): no bones, one mesh; its motions are
  constant tracks (`9083` is played on it by Raiden's `0xF8` step 0x12 as a timing
  carrier). Its logic — 400 hit points (`0x00402820`), RAY01's blows (`0x00403A90`)
  → `0003` with EST 1 (`0x00403E30`), actions 2 / 3, the `HASHIRA1..4` links — needs
  RAY's attacks against placed objects: not ported. Nothing of it moves.
* **`Ba0105`** (13 in `ra43`): plays `0100` and drops its collision on an event
  name containing `_bridge_start` (`0x004056B0`, `SubPhaseSlot` channel 0x3B); no
  R-00 data carries that name, so it stays as placed.

### The end *(exe, `0x0054C9B0` / `0x005495E0`; ported 2026-10-07)*

The end is scripted, with no Blade Mode cut (the free cut of the first port is gone):

* RAY's action 0x17 plays `0x88` `90a0`, `0x8D` `90af`, `0x89` `90a1` (Raiden mashes X,
  prompt `0x1000`), `0x8A` `90a2`; Raiden's action `0xFB` plays the partner units
  `0x91`, `0x96`, `0x92`, `0x93` on RAY's locator.
* At step 0 RAY makes the third body `Em020b` (`em020b.dat`: RAY already in two halves,
  `R_side` / `L_side`), hidden, running the same action as 0x18.
* Step 8: RAY moves to (305.5, ·, 224.5), plays `0x8B` `90a4` and hides itself
  (`+0x58D`); `Em020b` shows (vtable `+0x1C`) and plays `0x8F` `90ac` — the halves
  falling apart. Raiden plays `0x94` `Pl0010_90a4` (+ `0x9C`, his face).
* Phase event 4 (the ending) at `90a4` frame 490 or on its `Flag0` bit 10.
* Port: `Stage::End`; `Em020b` is a `boss::props::RayProp`; Raiden's `90a4` and the
  camera come from the built event (`crate::cutscene::ray_end_event`), or with
  `--no-movies` Raiden plays it on RAY's locator. Not ported: the layered weights of
  `90a1` (`0x99` / `0x97` / `0x98` / `0x95`), the slash `0x164` a button press makes in
  the lift's first 60 frames, Raiden's face motion.

### RAY's hands *(exe; `boss::props`)*

* **`Em0200RightHand`** (`em0201`, `0x20201`, `cRayRightHand`): QTE1's step 0xC (with
  RAY's `0x102`) hides RAY's `sword_R` and makes the hand on RAY (`0x00ACF8B0`); it
  starts in `0000` with `m017_01` hidden (`0x00AFFE60`). RAY plays `90c5` on it with
  `0x106`, shows `m017_01` when its own arm comes off (flag 10), `90c6` with `0x107`,
  `90c7` with `0x108`; on `0x108` frame 3 the hand breaks into eight Havok bone chains
  (`0x00B00540`; not ported) and it is deleted when the QTE ends.
* **`Em020aLeftHand`** (`em0205`, `0x20205`, `cRayLeftHand`): the left-arm QTE's step 0
  hides RAY's left arm (`qtelh` shows) and makes the hand with `9050`; RAY's `0x66`..`0x69`
  play `9051`..`9054` on it; it is deleted on `9054` frame 142.
* DEVIATION (*inferred*): the hands' root is RAY's root each frame (`0x00ACF8B0`'s
  attach flag not traced), their own root motion is not applied, their motions run at
  the world rate.

### The gauge `hud0022` *(exe)*

* `cEnemyEnergyGauge`, loaded by `UiLayout_loadUid(2, 0x22)` in `0x00D236C0`.
* Its values come from the boss's pre-update `0x00AEAFE0`:
  * `DAT_01DC08E4` is the hit points, `08E8` the maximum, `08EC` the shown value;
  * `DAT_018B4414` is the name: messcore event `0x45291AC1`, "MG RAY <MOD.>".
* State 1 blinks it in, then state 2 holds it lit.
* Node 31 is stretched by the ratio.
* The percentage is drawn on nodes 51 / 52 (integer) and 71 / 72 (`.d%`).

### Command line

```text
mgrr --stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2            the whole fight
     --boss-hp 0.01                                       start RAY at 1 % (weak at the first hits)
     --boss-start qte | roof | run | arm | final          jump to a beat (stream = run)
MGRR_ENEMY_LOG=1                                          RAY state twice a second, beams, missiles, effects
```

Captures (`progress/2026-10-05_14_ray.*`) use the input scripts
`crates/mgrr-game/examples/pa15_ray_fight.input` (the fight through the QTE, 50 s) and
`pa15_ray_roof.input` (`--boss-start stream`: the run, the end).
`pa15_ray_qte.input` replays the QTE alone (`--boss-start qte`);
`pa15_ray_run.input` the run into the left-arm QTE and the end
(`--boss-start run --no-movies`, 38 s).

### Deviations

* **Movement.** RAY's world proxy is an 18 m capsule (37 m tall) in the exe. Against
  our full stage collision that capsule jams. Instead, RAY follows the ground under
  its root (eased 0.5 m a frame) and stops at walls 12 m up.
* **RAY's wreck walls** (2026-10-13, r00-fix): `ra04` `musen_10` (`ra04_3_col.hkx`, with tail) and `musen_20`
  (`ra04_4_col.hkx`, tail cut) are RAY01's lying-wreck footprint; `pa15.trg` #32 / #33 at `btl_ray_ev` pick one by
  flag 0x56 and #203 / #204 turn them off at `city_2`. Flag 0x56 is set in RAY's think `0x00AFFFF0` when part 0x15
  (tail) is cut and cleared by `0x00D66830` when `btl_ray01` is not running; the port sets it in `damage.rs`
  `part_done` (the think's `0x009C6540(9)`, `+0x1D04` and `DAT_01B77CD4 |= 1` are not ported). The wall that kept
  Raiden out of the city after phase 1 was `ra1a_2_col.hkx`, which the exe never loads (see `player.md`).
* **Invisible walls.** Rooms' `<room>_musen_*` bodies block only Raiden. Beams,
  missiles and RAY's probes pass through them, and beams also pass through placed
  objects.
* **Posture and stomp blending.** The posture layers (`00xx` far / `02xx` near) and
  the three stomp distance layers play through `motion::Lean` (a 1-D blend of the
  children at −60 / 0 / +60), not the exe's blend node.
* **Head look-at** *(exe since 2026-10-07, `boss::lookat`)*: the engine's bone look-at
  controller (`0x00A82790` / `0x00A82840` / `0x00A82870` set-up, `0x00A84720`
  release, `0x00A84780` update; angles `0x00A96A40` / `0x00A96830`, ease `0x00A828E0`;
  the rotation multiplied into the bone's world matrix in its own frame by
  `0x00A15310`). Each frame the angles step toward the point by half a degree
  (`Em020a`: a quarter) and are clamped:
  * `Em0200` (`0x00AF6E90`, driven by `0x00B01870`): bones 1 / 2 / 3 yaw only (±5° /
    ±10° / ±20°, measured from the model's +z) at Raiden; bones 4 / 5 / 6 pitch 6° /
    10° / 10° down and 10° up, yaw ±6° / ±10° / ±10°, at Raiden with his height no
    higher than RAY's root. Off unless Raiden is ahead of bone 6 with both feet at
    least 8 m from him (`+0x2034`; off again behind 2 m or within 7 m); held while he
    is under the head (`+0x2038`: |x| < 4 m, z ≤ 5 m; free past 5 / 6 m). Motion flag
    `0x13` turns them off, except what the actions request each frame
    (`+0x1544`..`+0x1560`): the head laser's yaw (steps 2 / 3 and frames 0–237) and
    pitch (268–453) on, held at 90–237 / 358–453; the charge / tail hit / armless
    turn the head and spine off; the slams the spine; the jump holds the head at
    frames 55–80. The laser 2 widens the head's limits (9° / 25° / 25° down, ±6° /
    ±25° / ±25°, 1° a frame) and looks at its aim point (`+0x1570`) while `+0x1564`
    runs. Bone `0x17`'s controller (`+0x1060`, axis mode 0x10) is not ported.
  * `Em020a` (`0x0054D190`, `0x005599B0`): bone 6, pitch ±10°, yaw ±15°, rate 0.06,
    at Raiden; motion flag `0x13` turns it off (the roof laser's sweep is the
    motion's own).
  * The angles are measured in the bones' last matrices, which already carry last
    frame's look-at rotations (the update runs before the model rebuilds them).
    DEVIATION (*inferred*): `+0x4A0`, `DAT_01BEA060`'s event bits, `+0x1F80` and the
    carrier test `+0xA84` are taken as not set.
* **Leap curve** *(exe since 2026-10-07)*: two cubic Bézier segments
  (`0x00AFB2B0`, evaluated by `0x00A581B0` / `0x00A56C00`): apex at the
  middle, the start's height + 30 m (35 beyond 60 m), the points a sixth of
  the leap either side of it, the second / sixth point a sixth of the
  length from the ends; 60 frames + half a frame per metre beyond 30 m.
* **Parry aids.** RAY's damaging volumes within 6 m count as an incoming attack, so
  the parry cue works against its huge areas. (The weak blade slam's
  inferred 24 m lunge is gone: the slam homes 0.1 m a frame at most, as the
  exe.)
* **Lock-on.** The target is the nearest leg capsule point, 3 m up.
* **Lasers.** The laser is a carried bullet object made by `0x00AD09E0` (owner, kind 6,
  the description with the hit kind at `+0x10` — `0xBA` the head laser, `0xBD` the roof
  laser — damage from parameter `0x15` / `0x16` / `0x1A`, BulletId 20) and attached to
  RAY's head by `0x00ACAF30` (kind 0x37, `0x00AD1950` → setup `0x00ACB780` once, then
  `0x00ACC6E0` every frame); `0x00AD0A90` stops it (effect controller fade 30).
  * **Its look** is BulletId 20's `ShotEstId`, em0200 EST 5: a zoom blur, a local blur
    (type 44, not drawn), two glows and two `esp28` beams on bone `0x114` (2.56 m ahead
    of the head bone 6): each beam runs from that bone to a ray hit along the bone's +Z
    (`mgrr_fx::esp_beam`, `docs/fx.md`). The port plays EST 5 on RAY while a beam is on
    and stops it with a 30-frame fade.
  * **Its hits** (`0x00ACC6E0`): the beam's start / end from the effect controller
    (`0x00EA9EC0` / `0x00EA9F00`), an "esp103" ray between them, and on a hit, every 3
    frames, the bullet's `EffectAttr` call (`vtable +0x318` = `0x00AC59C0` →
    `0x00C76DB0`, `AttrCallId` 1283) on the surface (`Effects::beam_of`). The setup
    `0x00ACB780` makes a `0x00D7DEA0` type `0xE` shape of size 20 for `0xBD` (else 2.2;
    × 3 on `0x20600`): its role (the damage volume?) is not traced.
  * **Its damage** stays the bullet of `0x00AD3E80` (hit record `0xBA`, kind 0: 1 m a
    frame, range 100, a "Bullet" sweep between its positions), fired once per beam
    start, so the sweeping beam itself does not hurt and a ninja run off the line dodges
    it. DEVIATION (*inferred*): its line is taken at Raiden's chest when the beam starts
    and turns with RAY's body; the exe aims the head with look-at controllers (`0x00B01870`,
    see "Head look-at"), so the drawn beam (bone `0x114`) and the damage line differ
    until those are ported. The roof's `M000F001_convex_RAY01` / `_RAY02` bodies (phase
    scripts switch them by name, `0x00C14BB0` vtable `+0x44`) stop the drawn beam a few
    metres from the head; whether the effect ray's layer `0x15` collides with them is
    not traced.
* **Missiles.** Shoulder missiles fly a quadratic curve 25 m over the midpoint.
  Explosions are core EST 333 at scale 0.35, and the thruster is the pack's EST 4.
  They are kind 6 (`0x00AE5AD0`): what they hit (`0x00AD8440`) they stick in, with a
  360-frame fuse, the pack's effect 2 on landing and 4 with 120 frames left, then the
  blast (the codec's "Cut that missile before it blows!"). Stuck, its cut object
  (`+0x7B0`) is armed; once cut, `0x008F5990` removes it without a blast. Ours: a
  Blade Mode cut (`blade::RecentCuts`) that reaches its hull (`wpb002_col.hkx`).
  Whether the normal attacks cut it in the exe is not traced (here they do not). The
  exe also plays the missile's own motion `0001` on landing (not played: the model is
  static).
* **Sub-phase music.** `0x00D5E5E0` posts `bgm_psub_p<phase>_<sub>` on a sub-phase
  switch, `0x00D5E1A0` `bgm_pstart_…` on a phase start; ours posts the one the banks
  hold (after RAY's intro: `bgm_pstart_pa15_btl_ray01`, *inferred* choice).
* **The tower.** Between the left-arm QTE and the end, the exe has Raiden fall down
  the `NEWTOWER` while RAY (actions 0x10..0x14, `0x0054A690`) fires the shoulder
  stream along it (`0x00551D10`). Not ported: the end follows the QTE directly.
* **The left-arm QTE.** The exe swaps the arm for the separate object
  `Em020aLeftHand` (`em0205`, its own `9050`..`907f` motions, let go on `9054`
  frame 142). Here RAY's own arm meshes play until frame 8 of `9054`, then vanish.
  In the window's Blade Mode, `Et000d`'s motion is timed at the world rate
  (*inferred*: its time group not traced); the event's aim (`0x00BCF3E0`) swings
  Raiden ±30° around a point 1.5 m above where `9050` left him (`player::event_aim`). RAY's step 4 is set by Raiden's step 4 only (RAY's
  own `9051` is skipped when both reach the end of `9050` together).
* **The run camera.** `btl_ray02_2_start`'s script sets Raiden's `+0x3F10` /
  `+0x3F04` every frame (`0x004F9DC0`): a look point for the run camera
  (`0x00DAD840`, the only reader) — RAY's bone `0x13` + 3 m, or, while the bell
  tower's `0001` is in frames (0, 60] / (60, 100] / (126, 204], its bones `0x10C` /
  `0x110` / `0x101` when within 80° of Raiden's facing. (They are not hop targets,
  as read before.) The camera state is not ported; ours frames the run's goal.
* **Roof cycle.** Entry 9 is skipped and 8 plays the pods' salvo (their bullets are not traced). The side steps move at their cap (the proportional rate not traced). The move's 4 m descent is left out.
* **Not implemented.**
  * The severed arm object `em0201`.
  * Raiden's face motions (`Pl0106`).
* **Flow.** The fight's beats are a director in `boss_tick`. Between the phases the
  phase's own trigger list runs (`pa15.trg`, *exe data*): the arm cut → `btl_ray_ev`
  (#30: codec `pa15_018`, event `0xCF01`, result record end) → `btl_ray01_end` (#35,
  after the result screen) → `city_start` → `city` → `city_2` → `city_end` →
  `waterway_start` (event `0x2000`) → `waterway` → `waterway_end` → `btl_ray02_1_start`
  (#500..#503: event `0x100`, `ForceBattleFlag`, corps 5). That city / waterway run is the
  segue between the two bodies: Raiden plays on from where the event leaves him
  (`Stage::Walk`), the director only waits for a `btl_ray02*` sub-phase and then sets
  the roof up (`to_roof`). Before 2026-10-12 the director jumped to the roof straight
  after `0xCF01`. `--boss-start roof..` and `--no-movies` still jump. Cutscenes of the
  fight itself (the ending) are stubbed as a fade with the event camera.
* **Event cameras.** The exe's event cameras were not traced. Ours frames Raiden's
  hips against RAY's chest with per-beat distances.
* **The end.** As the exe (`90a4` / `Em020b`'s `90ac`, "The end"); the halves are
  `Em020b`'s motion, not cut pieces.
* **A lost QTE** (no presses for 12 s) throws Raiden off and RAY leaps away.
* **Effects (known gap).** Raiden's `pl000f` EST 206 (the parry against the blade)
  and 333 (the QTE landing) are red lens flares: sprites tens of metres wide that the
  game draws as flares, by a method not yet traced. Our fx pass draws them as
  screen-filling rectangles. They are listed in `fx::KNOWN_GAPS` and skipped by
  default; `--fx-known-gaps` spawns them, and the next fx pass should restore them
  (CLAUDE.md §7).

## Jetstream Sam (`em0020`, R-00's end)

Class `Em0020` (object `0x20020`, everything in `em/em0020.dat`; vtable `0x01676874`),
`crate::enemy::em0020::Sam`. The update `0x00438910` (clock `+0x14CC`, side
`+0x1104`), then the R-00 think `0x004377C0`, the think dispatcher `0x00438A80` and the
execute dispatcher `0x00439190`; requests go through `0x00420B80` *(exe)*. Capsule 2.0 /
0.5, gravity × 5 × 0.5 (`0x0041FF10`).

### The R-00 rules *(exe)*

R-00 is `DAT_018B9174 - 0xA00 < 0x100`. Sam's hit points are reset to 3000 every frame
(`0x004377C0`): he cannot be beaten. Battle parameters `0x57` / `0x58` (seconds,
`0x004357E0`) mark when the taunting is over (`0x00418510`; `0x58` after the finish),
twice `0x57` when the finish is due anyway (`+0x14C4`). The distance band `+0x1108`
(`0x0041DD40`, on `+0xA8C`, the distance²): 0 within 10, 1 within 20, 2 beyond; the
frames out of reach count in `+0x10AC`. Requests from the idle family to anything
else draw the sword first (`0x1000B`, unit `0x82` `0008`, then the queued action
`+0x1088`), except in the duel. A wait requested after the taunting is over stays a
battle wait.

* **Idle** (`0x004215F0`): near → the battle wait; out of reach for 200..500 frames
  → a taunt (`0x10001`) or a sheathe-and-pose (`0x10006` from step 2).
* **Battle wait** (`0x00437160`, unit `0x23` `0200`): Raiden beyond ±40° → the turn
  (`0x20001`); within it once `+0x920` (0, 15 or 30 frames) runs out: the picker
  (band 0 always, band 1 4 in 6, band 2 3 in 4). Out of reach 300 frames before the
  time is up → idle again (`0x00422950`).
* **The picker** (`0x004334E0`): before the time is up and with the finish pending →
  `0x00426830` (slashes, a spin or the rush once out of reach for 700 frames); not
  near → wait. Then by band: near — slashes `0x30003`..`0x30006` / the rush `0x30007`
  (or after three attack results the thrust `0x30014`, lunge `0x30016`, hop
  `0x80003`); mid — thrust, lunge, run-in `0x10003`, rush, combo `0x3000A` (+ the
  dash `0x3001A` after the finish); far — dash or rush (combo / dash / rush after).
* **Damage** (`0x00434F00`): no damage counts; hits and damage add up; past battle
  parameter `0x60` hits a heavy blow knocks him back (`0x4000E`), 150 damage when near
  makes him strike back, 75..150 a third chance of the guard stance and a third of a
  strike; in the battle wait he flinches (`0x4000D`, `a658`..`a65a`), which turns into
  the guard stance `0x10008` (`a610`) in its cancel window (`0x00430670`). From the
  stance (`0x00435470`) come the counters `0x30027` / `0x30028` / `0x30029`
  (`0x0042E9D0`). His attack parried (`0x00422E80`, result 4): the recoil `0x40013`
  (`4720`).
* **The finish** (`0x00432480` → `0x0041DA40` → `0x00422F50`): armed once Raiden is
  under half health or the clock passes `+0x14C4`; it comes past `+0x14C4` or with
  Raiden within √3.5 m. Sam sheathes and poses (`0x10006` from step 0) and raises
  phase flag 7, which plays the room event `cf00` (`pa50.trg` #40).

### `pa50`: three fights *(exe)*

`pa50.trg` and `pa50.cpp`'s sub-phase script (`0x00D51790`) run Sam's part of R-00
(`mgrr-tool trg pha/pa50.dat` prints the triggers):

| Sub-phase | What happens |
|---|---|
| `btl_sam` | corps 0 placed (#30), room event `0x1000`; Sam's finish → flag 7 → room event `cf00` (#40) → `btl_sam_end` → `btl_sam_2_start` |
| `btl_sam_2_start` | Raiden's life halved, Sam past his finish (`0x0041DB20`: `+0x1200`, the clock from 0) |
| `btl_sam_2` | corps 1 once corps 0 is gone (#105); the phase steps `0x00D47A60` / `0x00D47AA0` raise flag 0xE when `0x0041DBB0` holds (twice parameter `0x58` after the finish) → ev0040, Sam's victory (#110) |
| `btl_sam_2_end`, `btl_sam_3` | the duel flag `DAT_01BEA090` \|= 0x10, Raiden at 1 hit point; corps 2, codec `pa50_002` |

In the duel (flag 0x10) Sam taunts (`0x10001`) until his clock `+0x123C` passes 700
frames (`0x004377C0`), then strikes from the taunt when Raiden is within √1.5 m
(`0x00436300` → `0x00426760`: the taunt slash `0x30022` before 700, else slashes or the
spin); he never flinches (`0x0041BB80`).

**Lock-on in the duel *(exe)*.** Sam's startup `0x004357E0` registers his one lock-on part (`0x00C151F0` /
`0x00C57830`: the root, reach 100, radius 1, priority 0; also `+0x970`, `+0x6C4..+0x6E8` and `+0x6EC` = 1, the
owner flag the lock-on queries require) only when `DAT_01BEA090` bit 0x10 is clear. `pa50`'s script sets the bit at
`btl_sam_2_end` / `btl_sam_3` (`0x00D51790`) and `pa50.trg` #195 places the duel's Sam (corps 2) in `btl_sam_3`, after
it, so the duel's Sam has no part and cannot be locked on to or switched to; no other code in Sam's range registers one
(all `0x00C57830` callers checked) and nothing clears bit 0x10 in R-00. A Sam started before the flag keeps his part:
`Sam::lock_part` latches the flag at his first active tick (2026-10-13; before, the rewrite dropped the part of any
Sam as soon as the flag was set).

### Dodges *(exe)*

In the battle wait (`0x00437160`), near (band 0) with Raiden swinging at him from in
front (`0x0041D7E0`: Sam within ±90° of Raiden's facing, Raiden in an attack), Sam
dodges away from Raiden's side (`+0x1104` from the yaw to Raiden, `0x00438910`: 0 / 2
→ `0x80001` `0xAF` `2530`, 1 / 3 → `0x80002` `0xB0` `2540`, at 1.5×). Four probe
spheres (`0x0041D320`: 0.5 m, 1 m up, 1.2 m front / back / right / left) pick another
way out (`0x0041BE30`): the other side, the hop back `0x80003`, or cornered `0x80005`
(`0x56`..`0x58`). A dodge's cancel window (flag 4, thinks `0x00434A80` / `0x00434BD0`)
goes to the picker, or with Raiden within 2 m (one in five right, one in two left) to
the slash `0x3000F` (`0x4A` `3200`).

### After the finish: no lethal blow, and the duel's end *(exe)*

After the finish (`+0x1200`), a blow of Sam's that would kill Raiden is armed
(`0x0041EE70`, `+0x10B8`) and his hit hook (`0x004213B0`, vtable +0x1A0) knocks Raiden
back (`0xC9`) instead, noting it (`+0x121C`). Fight 2 is over (`0x0041DBB0`) when Raiden
is within √3.5 m after such a knock-back, or after twice parameter `0x58`. In the duel
the triggers teleport Raiden in front of Sam (`TeleportIndex` 0 → `pa50_pos.bxm`
`TriggerPos` 0) and `pa50`'s step 4 (`0x00D51AB0`) ends it: once Sam's `+0x120C` is set
(Raiden in `0xC9`..`0xCB` during the duel, `0x004377C0`) and Raiden is on his feet again,
the phase jumps to `0xF07` "START" with scene event `0x42` and raises phase flag 0x10.
The same hook turns his thrust / lunge / counter `0x30014` / `0x30016` / `0x30029` into
the grabs `0x30015` / `0x30017` / `0x3002A` (Raiden's vtable +0x150 with `0x1E` / `0x1F`
/ `0x23`), and in the duel before 700 frames forces Raiden's `0xF3`.

### Not ported yet

### Grabs *(exe)*

His thrust / lunge / counter landing (`0x004213B0`) become `0x30015` (`0x65` `92b0`) /
`0x30017` (`0x68` `92c0`) / `0x3002A` (`0x146` `a648` → `0x147` `a649` → guard stance).
Raiden takes `0xF0` / `0xF1` / `0xF7` (`0x00419ED0` / `0x0041A0D0` / `0x0041C230`): his
`Pl0010_92b0` / `92c0` / `a648`+`a649` out of `em0020.dat`, placed by the motion's root on
Sam (yaw + π for `0xF0`), damage of parameter `0x18` (`0x35` for the counter) at each of
Sam's flag-56 windows, then the get-up `0xCE` / `0xCD` or death (`enemy::sam_grab`).
DEVIATION (*inferred*): Raiden is placed from where Sam stood when the grab began; the
thrust grab's extra Raiden unit 7 (`+0xF84`) is not played. Debug: `MGRR_SAM_PICK=0x30014`
makes every pick that attack.

### The wall leap `0x30021` *(exe)*

`0x0041BE30` picks it before a dodge: one in 7 after the finish (16 before) with the camera's
`+0x1E4` (`DAT_01BEB8C0` is the camera; its rotation y, *inferred*) between −160° and −20°.
`0x00429D20`: Sam turns to +X (yaw π/2) and runs to the walkway's side (`3500`, `3501`), the
root motion scaled by `(bound − x) × 3.968` (`0x00AC80A0`'s first argument is the root-motion
scale, not the playback rate) once within speed × 0.252 of the bound `+0x1480` (7.6; 5 after the
finish), rising 0.05 a frame; up (`3502`, `3503`, +0.01 a frame); then turned at Raiden (yaw
to him + π, `3504`) he falls `y / frames` a frame, where frames = the flat distance to 2 m
short of Raiden ÷ (0.252 × speed `+0x12B0` = 2), diving (`3505`, root × 2) until within 4 m of
that point, and lands slashing (`3506`) above the floor (1.8; 6.8 after the finish) → battle
wait. DEVIATION (*inferred*): the extra pushes along `+0x1270` / `+0x12A0` (not traced) are left
out.

### The duel's repel `0xF3` *(exe)*

In the duel's first 700 frames (`+0x123C`) Sam's hit hook turns a blow into Raiden's `0xF3`
(`0x0041B990`): no damage, Raiden turned to Sam's yaw + π playing `0x19F`, then idle. Past 700
frames Sam waits (`0x004215F0` → `0x10001`, `+0x1220`) for Raiden's blow, as in the exe.

### Not ported yet

The paired events with Raiden (`0x2000xx`, e.g. `0x004198F0` with Raiden's
`Pl0010_9290`.. motions, flag 7 too), the QTEs `0x7xxxx`, the guard breaks `0x1000xx`, the duel's
`0x80007` (`0x0041BE30`), the rush's `em0020_fireSlash` ground check (`0x0041F350`),
the battle intro of the event `0x1000`, and phase `0xF07` after ev0042 (the port goes to
the title).

### Deviations (Sam)

* **The dash** `0x3001A` runs straight at 0.5 m a frame; the exe builds a spline
  (`0x00422440`) with a speed from the distance (`0x00418220`).
* **The first Sam leaves** at `btl_sam_2_start` (corps 0 hidden): the exe's
  `EnemyNotSetByNumber(0)` (#105) shows he is gone by then; who removes him (the
  `cf00` event) is not traced.
* **Fight 2's end**: Raiden's vtable +0x1FC in `0x0041DBB0` is taken as true; the
  lethal blow is armed when it lands (the exe arms it when the attack starts).
* **ev0040** plays outside the stage, which is then loaded again at `btl_sam_2_end`.
* **Flinch overrides** `+0x10E4` / `+0x10B4` of `0x0041BB80` stay off.
