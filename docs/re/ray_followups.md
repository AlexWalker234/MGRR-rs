# RAY follow-ups: hand break, blend nodes, head IK, lane y, stream, tower (read 2026-10-12)

Decompiled on branch `r00-ray`; nothing below is ported yet unless it says so.
Behaviour only (no decompiler text). *Inferred* marks a reading not proven by the code.

## 1. `Em0200RightHand` breaks into bodies

**Raiden's slashes decide the pieces.** Raiden's QTE handler `0x00AEDDA0` (his side of RAY's
QTE 1), steps 0xE / 0xF: the blend node `"RUNSLASH"` (unit `0x115` at 0, `0x11E` at 1),
`+0x920` / `+0x924` / `+0x940` cleared, QTE prompt `0x00CBC8F0(0x1000)`. Eight press windows
(motion frames, `0x00A94E10`: frame in (lo, hi]); a press in window *i* (`+0xCFC & +0xE20`
pressed, or `+0x2568` set) sets bit *i* of `+0x940` and `+0x924` = its slash end frame:

| bit | window | slash until |
|---|---|---|
| 0x01 | 0–13 | 22 |
| 0x02 | 17–25 | 34 |
| 0x04 | 25–36 | 41 |
| 0x08 | 38–43 | 50 |
| 0x10 | 47–55 | 61 |
| 0x20 | 58–63 | 69 |
| 0x40 | 66–72 | 79 |
| 0x80 | 76–82 | 90 |

While the frame is before `+0x924` the node weight `+0x920` eases 0.3 a frame toward 1 (else
toward 0) and `DAT_01BEA060` bit 0x4000000 is set; `em0200_se_dmg_arm_slash` (bone `0x700`)
plays when the frame passes 13, 24, 35, 43, 56, 61, 71, 81 (`0x00A952E0`) inside a slash.
Each press also calls `GameWork +0x34(0)`. Step 0x10 (unit `0x116`) hands `+0x940` to the
hand: `0x00AECF90` writes it to `RAY+0x1C94` (the hand) `+0xA60`.
*Port today* (`boss/mod.rs`, "the run up the arm"): one slash per X press on `9067`, no
windows, no bits — to be replaced by the table above.

**`0x00B00540`** (from QTE 1 `0x00B00770` on `0x108` frame 3). Bone list
`[0x17, 0x900, …, 0x907]`; mesh-name table `0x018A7968` (16-byte entries): `"m017"`,
`"m900"`…`"m907"`. Walk k = 0..7: bone k joins the current group (its index pushed into the
group's `cFixedList` at `+0xA64 + g·0x1C`, `0x00AFFF60`); if bit 7 of `+0xA60` is set the
group closes; `+0xA60 <<= 1`. Bone 8 (`0x907`) then closes the last group. So the first
slash tested is bit 7 (the last window), and *n* set bits give *n* + 1 groups (all eight:
nine single-bone pieces, none: one piece of nine bones). Each closed group g:
`0x00AE4860(g, bones, n)` builds one rigid body into `+0xA0C + g·4`; mass 20
(`0x00915E60` → `0x00913410`, *inferred* setMass); linear velocity (0, −3·g, 0) m/s
(`0x0091A620` → `0x00918990`: skipped for a fixed body or a zero vector; *inferred*
setLinearVelocity, world space).

**`0x00AE4860`** (was described as a constraint chain; it is not): needs the cut/collision
object `+0x7B0`; clears `+0xA4C` bit 0; allocates a 0x3080-byte body; for each bone asks
`+0x7B0` vtable `+0x28(bone)` for its shape (`em0201_col.hkx` has one convex body per bone:
`em0201_COL._017`, `._900`…`._907`) and adds it as a part with the previous bone as parent
(`0x0091D1D0`); one part → `0x00923500` (a part of shape type 10 → a 0x20 shape with radius
0.5 instead), several → `0x00923FF0` (the debris body); failure deletes it. Then layer 0xB
(`0x0091C6C0`), filter 0x80 (`0x0091AFB0`), bone toggles `0x00A8C4B0` / `0x00A8C500`.

**`0x00B00100`** (the hand's update, "Ray RoghtHand"): `+0xA04` / `+0xA08` = the process of
the handle at `+0xA00` (*inferred* the owner RAY). Counts the live groups (body and list
non-empty). For each group with a body: the body's contact points against the world
(`0x0090EC70`, `hkpAllCdPointCollector`); if the first point's y is below `+0xA08`'s
y (`+0x44`) + 1.5: the meshes whose name contains the group's `m0xx` / `m9xx` are hidden,
the list cleared, effect 0x18 of the hand's pack at the point (`0x004039A0`,
`0x00A8C930`), plus effect 0x19 when it was the only live group, and the body deleted.

**Leftovers, read and ported 2026-10-12** (`boss/hand_break.rs`, `collision_layers.rs`):

- `RUNSLASH` (step 0xE, `0x00A9F4C0` + two `0x00A9F650`): children unit `0x115` =
  `Pl0010_9067` (position 0, the first child, so the node length) and `0x11E` =
  `Pl0010_9069` (position 1; names from `em0200_animationMap`); the parameter
  `0x00A947E0` = `+0x920`. Port: `Controller::script_blend` / `script_blend_param`
  (`motion::Lean` with the centre first). The weight is **not** a fixed 0.3 step: every frame
  `w += (target − w)·0.3`, target 1 while the frame (an integer, `0x00A959F0`) is `<= +0x924`,
  else 0.
- `GameWork +0x34(0)` per press in a window = `GameWork::hit(0)` (`gamework.rs`); wired in
  `boss_tick`.
- `DAT_01BEA060` bit 0x4000000 is cleared each frame of step 0xF and set while a slash runs
  (also by `0x004D0180`, `0x00B65480`); its reader `0x009D5B00` is the light proxies' enable
  test (a proxy with `+0x40` bit 0x40000000 is off when the bit is set, bit 0x80000000 when it
  is clear). Kept as `RunSlash::light_flag`; no light proxies are applied.
- Layer 0xB: the world's filter is a `hkpGroupFilter` (`GroupFilterImplement`, built by
  `0x008FD8F0`): 32 mask rows, layer 0 collides with all, the other pairs only as listed (78
  pairs, `collision_layers::PAIRS`). Layer 0xB meets 1 (stage), 2..14 except 0, 17, 19, 25, 29
  and 30 (not 15, 16, 18, 20, 21, 23, 27, 28). Applied to the hand bodies as Rapier groups.
- Filter 0x80 (`0x0091AFB0`): sets the collision-attribute flag word 0 bit 0 (dirty) and ORs
  0x80 into word 2 on every body of the list. **Consumer of bit 0x80 not found** (word 2 bit 0
  = placed from the bone, bit 0x40 = versus filter are known); not applied.
- Bone toggles `0x00A8C4B0` / `0x00A8C500` (`0x008F2440` → `0x008F2390`): for the cut object's
  body whose id equals the group's first bone, mode 0 sets bit 4 of the bone entry's `+0xA2`
  (and takes a Havok write lock, `0x0119F5B0(1)`), mode 1 clears it (`0x0119F5B0(4)`); one
  before, one after building the body, so *inferred*: a guard with no lasting effect. Not
  ported.

Port plan: `PiecePhysics` bodies (one convex hull per group from the `_col.hkx` hulls,
DEVIATION: a single hull instead of Havok's compound), the hand's bones in each group
driven by its body, the contact test against the stage collision.

## 2. Posture / stomp blend node

The engine's 1-D blend (`0x00A9F4C0` → `0x00E36390`, children by `0x00A9F600` /
`0x00A9F650` → `0x00E33A10`, positions as floats): weight of a child =
(1 − |Δx|)(1 − |Δy|)(1 − |Δz|) within 1 on every axis (`0x00E26690`), normalised by the sum
(`0x00E2F020`). With children at 0 / 1 / 2 that is linear between the two neighbours — the
same as `motion::Lean`. The difference is timing: `NodeBlend` takes its length from its
**first** child (`0x00E2EAF0`) and steps / seeks every child to the same fraction
(frame × child length / node length, `0x00E2E8D0` / `0x00E2E950`); `Lean` gives the side
tracks the centre's absolute frame. RAY's nodes: posture `00xx` (first, position 0) /
`02xx` (1); "RHUMITUKE" `0x00AFDCF0`: `0x55` (0, first), `0x52` (1), `0x58` (2), blend 0.5
then 1/12, parameter `+0x924` (1.0 at start). Ported 2026-10-12: fraction sync in `motion::Lean`, stomp clock = 0x55.

## 3. Head IK

Nothing left to port. Besides bones 1–6 (`boss::lookat`), `0x00AF6E90` sets up a controller
on bone `0x17` (`+0x1060`, flag 0x10; pitch +30° / −5°, step 0.1°, ≤ 3°; yaw ±10°, ≤ 3°) and
the slams `0x00AF2480` / `0x00AF2B30` store three words in it (`0x00A828A0`), but no code
updates it (`0x00A84780` is called only for `+0x12D0` / `+0x13A0` / `+0x1470` /
`+0xDF0` / `+0xEC0` / `+0xF90`, `0x00B01870`); `+0x1060` is only released each frame.
(Module doc fixed 2026-10-12.)

## 4. The roof's lane height `+0x20E8`

`+0x20E8` is a **y** (RAY's `+0x54`; earlier notes said z):
* stored = y by the settle `0x00547760` (action 0xA, then action 0), the move `0x0054FF60`
  at its start, the run `0x0054B430`;
* action 2 `0x0054A4F0`: y = `+0x20E8` − 4 at once (unit 8);
* the move: after frame 100 (`0x00A950A0`) y → `+0x20E8` − 4 by `0x00A981B0` with
  k = 0.3^dt, eps 0.1, at most 0.3·dt m;
* the laser `0x005552E0`, side steps `0x00555980`, salvo `0x00556010`, arm shots
  `0x00557130`: each frame y → `+0x20E8` by k = 0.2^dt (`0x0163E060`), eps 0.01, at most
  0.3·dt (`0x0163BAF8`).
Ported 2026-10-12 in `enemy/ray/lane.rs`: `move_ground` leaves y alone for `Em020a`, the actions above ease it.

## 5. The stream (`+0x2268`), bullet paths

Both modes count `+0x226C` down by dt and fire from shoulder pod `0x800 + +0x2270`
(`+0x2270` cycles 0..5): bullet kind 9, `0x3B002`, BulletId `0x57`, battle parameter 0x1C
(damage, level, power via `+0x754` vtable `+0xC` / `+0x14` / `+0x1C`), aimed at Raiden's
matrix position, range 800, path = five points through `0x00ADD9D0` (length 1.0):
P0 the launch point, P1 the pod + pod matrix·(x, 0, 10), P2..P4 in `NEWTOWER`'s frame
(`0x00547990`).

* **Mode 1 `0x00551D10`**: speeds by pod 1.3 / 1.1 / 0.9 / 0.5 / 0.4 / 0.3 m a frame (the
  older note's "1.1 / 0.9" for pods 4 / 5 was wrong); next shot after 5 frames, 30 after
  pod 2, 0 after pods 3 / 4, 60 after pod 5 (set whether or not the bullet was made).
  P1 = pod matrix·(0, 0, 10). P2..P4 by pod: 0 (1.8, 64, 1.7), (1, 182, 0.7), (1, 183, −0.7);
  1 (0, 84, 1.7), (0, 182, 0.7), (0, 183, −0.7); 2 and 5 (read from the listing: the same
  constants) (−1.8, 64, 1.5), (−1, 182, 0.5), (−1, 183, −0.5); 3 (1.8, 64, 1.5), (1, 182, 0.5),
  (1, 183, −0.5); 4 (0, 84, 1.5), (0, 182, 0.5), (0, 183, −0.5). (The older note had pod 2 in
  the 1.7 set: it is the 1.5 set.)
* **Mode 2 `0x00552BE0`** (started by `0x005483F0`: `+0x2268` = 2, `+0x226C` / `+0x2270` /
  `+0x2274` = 0, `+0x2278` = 3): speed 1.0, every 15 frames, pod `+0x2270`; z = 4.2 on Easy
  (`0x00AC4780` = 0) else 0.8 for pods 2 / 5. P1 ahead (x, 0, 10) for pods 0–2, (x, 0, 8) for
  3–5, x = 3 / 0 / −3. Pod 0 (3.8, 44, 6.8), (3, 72, 5.8), (2, 183, 5.8); 1 (5, 63, 1.8),
  (5, 90, 0.8), (1, 183, 0.8); 2 (−2.8, 44, z + 1), (2.8, 74, z), (−2, 183, z); 3 (5.8, 44, 4.8),
  (−5, 72, 3.8), (2, 183, 3.8); 4 (0, 44, 3.8), (0, 72, 2.8), (−1, 183, 2.8); 5 (−2, 44, z + 1),
  (−5, 72, z), (2, 183, z), its path fitted only above Normal (difficulty > 1; else the bullet
  has none). Then `+0x2270` advances (0..5).
  **Second timer** (difficulty > 0): `+0x2274` counts down; below 0 → 8, a shot from pod
  `+0x2270` (already advanced) along path `+0x2278` (then 0..5): P1 as above by path index;
  0 (0.8, 44, 6.8), (r − 4.5, 72, 5.8), (r′ − 4, 183, 5.8), r / r′ = `0x00DDE2D0(5, 0)` (LCG,
  1..5); 1 z = 6.3 on Normal else 0.8: (−5.7, 63, z + 1), (−5.7, 90, z), (−5.7, 183, z); 2 z = 8.3
  on Normal else 0.8: (−4.8, 44, z + 1), (−4.8, 74, z), (−4.8, 183, z); 3 (−4.8, 44, 4.8),
  (−4.8, 72, −6.2), (−4.8, 183, −6.2); 4 (2, 44, 3.8), (2, 72, −7.2), (−3, 183, −7.2); 5 (read
  from the listing) (−4.5, 44, 2.8), (−4.5, 72, −1.2), (−4.5, 183, −1.2).
* **Dispatch**: `0x00559860` runs mode 1 / 2 after the action switch, every frame.
* **`0x00547990`**: `NEWTOWER` (`0xF0015`) bone 1 matrix·point; unchanged when the object
  is missing.
* **Ported (2026-10-12)** in `enemy/ray/stream.rs` (`Ray::roof_stream`, run from
  `execute2`; shots in `Ray::stream_shots`). Callers wired (2026-10-12, §6d): the restore
  starts mode 1, action 0x13 step 4 mode 2, the 90 m think stops it; `Ray::newtower` is set
  from `boss/newtower.rs`. The `MGRR_RAY_STREAM` test hook is removed.
* **Kind 9 flight `0x00AD8570`** (read 2026-10-12, `boss/stream_missile.rs`): the bullet owns the
  curve of `0x00ADD9D0` (`+0x874`; `+0x8D8` = the input point count, 5). Progress `+0x8D4` =
  segment + Bézier parameter, advanced each frame by dt · speed (`+0x2E4`) · scale metres of
  arc length (`0x00A581B0`: per-segment length table at stride 0x20, parameter solved to
  0.1 m; past the last segment the end point and progress = segment count, so the
  `+0x8D8` end test never fires). Scale 1; past progress 2.0 with the target's local z (along
  the missile's axis): 20..30 → 0.4, −3..20 → 0.2. Facing turns toward the tangent
  3 steps ahead (`0x00A585A0`, rate 0.1 / 1.5° a frame, 0.3 / 5° on the last
  segment), roll 4° · rand(0.8, 1). Ends (state 3) on a hit (vtable `+0x308`) or when the
  frames `+0x2FC` (range / speed) run out: sound `em0200_se_atk_missile_exp`, explosion, done.
  Ported with the stand-in's 1.6 m contact test.
* **Stage hits and blast** (read 2026-10-12): state 0 calls `0x00ACBBE0` (bullet attack data
  `0x00D73BD0` + a `CollisionCapsule` group 0xC, length 1.0, radius 0.1, via `0x00ACB020`,
  stored at `+0x870`). The flight's last act each frame is `0x00ACB320` (-> `0x0090FA30`,
  tag "Bullet", flags 5): a stage sweep, radius 0.1, from the previous position along the
  frame's move. Its hit lands in the bullet's hit list (`+0x684`); vtable `+0x308`
  (`0x00ADD6D0`, skips hit kinds 0 / 1 / 2 / 0x147 / 0x1B0) moves the bullet to the hit point and
  state 3 follows next frame. State 3 only plays the effect, the sound and fades out
  (`0x00ACC2F0`, 180 frames): **no blast radius or explosion damage exists in the exe's flight**;
  Raiden is hurt by the capsule's contact (attack data, BattleParameter 0x1C) alone. Ported in
  `stream_missile::stage_sweep` + `Missile::stage_hit`; path missiles now damage only within
  the contact distance (1.6 m, *inferred* for the capsule shape; the hit-kind filter of
  the stage sweep is also *inferred* as stage minus invisible walls). Not found: the exact
  hit-kind meaning of the skipped types, Raiden's hurtbox shape.
* **`0x00ADD9D0`** (point list → curve `+0x8D8` via `0x00A5E090`): output P0, then per
  segment i: c2 = P(i+1) + L·normalize(P(i+1) − P(i+2)) (last segment:
  normalize(P(i) − P(i+1))), c1 = P(i) + L·normalize(c2 − P(i)), then c2, P(i+1): one cubic
  Bézier per segment (a degenerate direction becomes (0, 1, 0) with a warning).

## 6. The tower

* **Think `0x0054A690`** (actions 0x10..0x13): once (`+0x20EC` bit 8) when Raiden's y
  (`+0xA84 +0x44`) ≤ 178: `NEWTOWER` `0xF0018` clears `+0x90` bits 1 / 2 of its motion
  owner, plays `DAT_0163B604` (flags `0x8000000`, end −1), `+0x364` bit 1 off, its position
  x + 0.5, z + 3.5; RAY `+0x2280` = 0, `+0x227C` = 1 (the sound ramp `0x00548420`). While
  `0xF0018`'s motion flag 10 is on, `0xF0015`'s meshes containing `"gareki"` are hidden.
  ≤ 151 (bit 2): action 0x12. ≤ 90 (bit 4): action 0x14 and `+0x226C` / `+0x2268` /
  `+0x2270` = 0 (stream off).
* **`0x00548420`**: while `+0x227C`, with Raiden above 120 m: `+0x2280` eases 0.1 a frame
  toward 181 − 1.2·(y − 120), sent ×1/60 to `0x00E36910(0, v)` on a motion player (*inferred* `0xF0018`'s)
  — a motion scrub, not sound; at or below 120 it stops.
* **Actions 0x12 / 0x13 `0x005511C0`**: placed each frame at `NEWTOWER` (0, 0, 20.22)
  (`0x00547930`); speed 2.5 / 0.45 (0x13: 1 / 1). Steps: `0x41` (blend 1/15), end →
  `0x43` with RAY's effect 4 (`0x00E00FB0`, see §6e; first read as an event camera) → `0x44` (`0x4C` for 0x13, blend 1/30):
  a laser (`0x00AD09E0` kind 6, description word 0x56, parameter 0x1D, BulletId from
  `0x009F8B40`, effect controller fade 60) and the stream 2 (`0x005483F0`) → `0x45`, laser
  off → `SetWait` (vtable `+0x34C`).
* **Action 0x14 `0x005515F0`**: `0x47` (blend 2/15, speed 1.1), yaw step 4.5°, placed at
  (0, 0, 20.22); frame 190 effect 4 (§6e); 227 the laser (parameter 0x1D); from 170
  x / z ease toward `NEWTOWER` (0, 0, 15.02) by `pow` (`0x00FDC1F0`, base not read); 460
  laser off; end → `SetWait`.
* **`0x0054AAD0`** (the arm-cut restore): action 0x10, `+0x4A0` = 2, five Havok bodies
  `+0x2010..+0x2020` removed; once (`+0x1DA8`): parts 6 / 0xE off (`0x00A938C0`), `qtelh`
  shown, `kata_L` / `left_arm` / `missilepod_L` hidden, vtable `+0x358(0x18)`; `+0x20EC`
  bit 0, `+0x226C` = 0, `+0x2268` = 1, `+0x2270` = 0; action 0x13.
* **`btl_ray02_2_end` `0x00D60590`**: event flags (`DAT_01BEA094` |= 0x200000, `…090` |=
  0x80C000, `…060` |= 0x100000), `TOWER` vtable `+0x20`, `NEWTOWER` `+0x1C`, wait 2 s; then
  each frame: when `0x2020B` exists and the player's frame 40 passes, `NEWTOWER` `_before`
  hidden / `_after` shown; after 120 frames with `0x2020B` loaded → `btl_ray02_3_start`.
* **`btl_ray02_3_start` `0x00D59E90`**: the same flags; `TOWER` `+0x20`, `NEWTOWER`
  `+0x1C`, bell `0xF0017` `+0x20` (twice around a 2 s wait); waits for `0x2020B`; Raiden at
  (259.23, 191.64, 270.53) yaw 135°, `0x00B7FC20` (action `0xF9`), `0x00DC1300(4)`; the
  ray (1 m above to 5 m below, mask "Player") repeated each frame until it hits; the face
  into `+0x3EC0` / `+0x3ED0`, `0x00B893E0(face, 1)`. RAY at `NEWTOWER` matrix·(0, 0, 20.22)
  + its position (default (322.87, 17.5, 243.55)), yaw −45° (vtable `+0x6C` / `+0x88`),
  `0x0054AAD0`. Each frame `TOWER` `+0x20` until Raiden's y < 55; then `NEWTOWER`
  `0x00A935D0`, `0x00B8FCE0` (message 0x11), `0x00A33520(1, 0xA00, 5)`, wait for phase
  event 4 (`0x00C81C60`).
* **Raiden's `0xF9` `0x00549250`**: step 0 paired `0x83` on RAY (blend −1), `0x84` with
  `+0xB9C` = 4 when RAY is there; `0x00B7D090(0)`; `NEWTOWER` `_before` off / `_after` on;
  `+0x3B98` = 0. Step 1: at the motion's end `0x00DC1270`, camera limits
  (10°, 20°, 80°: `DAT_01BEA9EC..F4`), action `0x3A` (the run, ported in
  `player::controller::tower`), `+0x3B98` = 1. Step 2 replays `0x83`.

## Not found / open

* What `+0xA00` of the hand holds (owner RAY is *inferred*).
* Pod 5's mode-1 path points (registers lost by Ghidra) and the remainder of mode 2.
* The x / z ease base of action 0x14 (`0x00FDC1F0` argument).

## 6b. Tower: ported (2026-10-12)

Ported in `enemy/ray/tower.rs` (RAY: restore `0x0054AAD0`, think `0x0054A690`, ramp
`0x00548420`, actions 0x12 / 0x13 `0x005511C0`, 0x14 `0x005515F0`; requests to the boss
through `TowerCmd`) and `boss/tower.rs` (`Stage::Tower`: fall, the `btl_ray02_2_end` /
`_3_start` flow, the run, the 55 m end -> `Stage::Final`). Read again from the exe:
action 0x14's ease is `pos += (goal - pos) * pow(2.0, time scale)` (argument order from the
x87 pushes, *inferred*: a factor of 2 per frame, so x / z flip about the goal; kept as read).
Not built: the `NEWTOWER` objects (no `_before` / `_after` swap, tilt motion or "gareki" hide
drawn; the scrub value is kept in `TowerFlow`), Raiden's `0xF9` paired motion (`0x83` /
`0x84`, names not found: the run starts at once), the event camera and stream 2 (recorded
only), the effect fades, the laser's own bullet (the head beam stands in), the event-flag
writes, the wait for body `0x2020B` (2 s + 120 frames used), the Havok bodies of the restore,
the 4.5 degree turn step of action 0x14. The face ray falls back to the upright tower's
normal after 120 tries (our static collision lacks the lean).

## 6c. NEWTOWER objects: ported (2026-10-12)

`boss/newtower.rs` (see its header for the addresses). Read from the exe: `Ba0015` (vtable
`0x01683D7C`, ctor `0x00AAFFD0`) overrides slots `+0x40..+0x50` only (startup `0x00404370`:
damage data on the collision parts named `_damage`); `ba0018` has no class. Vtable `+0x1C` /
`+0x20` of the base object (`0x00A99170` / `0x00A99210`) are appear / disappear: `NEWTOWER` is
hidden by Raiden's `0xF8` (steps 0 / 0xC), `TOWER` goes and `NEWTOWER` appears in
`btl_ray02_2_end` (and Raiden's `0xF8` step 0x13 with `_before` shown / `_after` hidden); the
swap at frame 40 and `0xF9` are as section 6. `0x00548420`'s sink `0x00E36910` is
`Animation::Motion::Unit::setCurrentTimeSlide` (error text), so the tilt scrub is a motion time
(frame = the ramp value); `0x0054A690` plays `0001` (`DAT_0163B604`) on `0xF0018`, nudges it by
(0.5, 0, 3.5) and hides `gareki` meshes while its motion flag 10 is on.
Findings from the data: both models have no skinning (meshes follow bone 0: *inferred* from
`ba0018`'s one-bone tilt); `ba0015_0000` leans bone 0 by 15 degrees and the collision bodies
(`ba0015_COL._000_0` / `_1` / `_damage_06`) move with the bones (`CollisionWorld::move_bodies`),
which gives the script's ray a face (normal (0.68, 0.29, -0.68): the upper side of the leaning
tower) and Raiden runs it to 55 m. Inferred: body to bone by the name's last `_N`, `ba0018`
appears with `NEWTOWER`, the nudge is in world axes, the pose starts when `NEWTOWER` appears.
Not built: the exe's Havok keyframing before the appearance, the `_damage` parts' hit data, the
event camera (the follow camera sees the tower from behind Raiden).
Test: `examples/pa15_ray_tower.input` (W held down the tower).

## 6d. Stream callers and the `NEWTOWER` frame: wired (2026-10-12)

Re-read `0x0054AAD0` (its tail writes `+0x20EC` bit 0, `+0x226C` = 0, `+0x2268` = 1,
`+0x2270` = 0, then action 0x13), `0x005483F0` (`+0x2268` = 2, `+0x226C` / `+0x2270` /
`+0x2274` = 0, `+0x2278` = 3) and `0x00547990`. `0x005511C0` calls `0x005483F0` in its
step 4 only and writes `+0x2268` nowhere else: the two `StreamMode(0)` requests we had in
steps 0 / 2 were not the exe's and are removed. `tower_restore` / `tower_stomp` / the 90 m
think now drive `Ray::roof_stream` directly. `newtower::tick` hands the Tower object's
bone 1 world matrix (placed matrix x bone 1) to `TowerFlow::newtower`, `tower::step` copies it
to `Ray::newtower`. *Inferred*: the exe's bone index 1 is our skeleton bone 1; the
placed-matrix composition. The shots are consumed from `Ray::stream_shots` in `boss/mod.rs`.

## 6e. Tower camera and the tower's Havok bodies (read 2026-10-12)

**Not an event camera.** The "event camera (mode 4)" of actions 0x12 / 0x13 (step 2) and 0x14
(frame 190) is an effect: `0x00E01CA0` clears a request, `0x00DFFB30` puts RAY's effect
controller `+0x1640` into it (`+0x94`), `0x00E021C0` adds RAY as the owner (its process
`+0x4F0`, part 0xFF), `0x00E00260` maps RAY's pack id `+0x4B0` through the alias table, and
`0x00E00FB0(pack, 4, request)` starts effect 4 with a unit scale. `em0200.dat`'s EST 4: 5 parts
on bone 276 (a kind 44 part, particle emitters with delays 40–45), the laser's charge. **Ported 2026-10-12** (`TowerCmd::ChargeStart` / `ChargeStop`, `boss/mod.rs`, `CHARGE_EST`):
effect 4 starts at action 0x12 / 0x13 step 2 and at action 0x14 frame 190, attached to RAY's bones
(*inferred*: like the laser's EST 5). The controller's `vtable +8(60, 0, 0)` (fade 60, delay 0 =
`0x00EAA6E0`'s argument order) stops it at steps 0 and 4 of 0x12 / 0x13 (step 4 is the laser's
start) and at frame 227 of 0x14. Our `stop_id` stops only EST 4 (the controller holds nothing
else). In the capture the effect is live but draws nothing: step 2 lasts about 40 frames and the
parts' delays are 40-45, so the stop with fade 60 comes before the emitters start.

**The camera is `cCameraGame` mode 4** (`crate::tower_cam`). `+0x8B4` is the mode
(`0x00DA10C0` reads it; `0x00DD2250` → `0x00DD1C90`: 1 input + `0x00DCDD10`, 2 `0x00DC1990`,
3 `0x00DC7D60`, 4 input `0x00DB9880(1)` + `0x00DC1AB0`; `0x00DA4C00` tests 5, `0x00DA4E50` ≠ 0).
* `0x00DC1300(mode)`: `+0x8B4` = mode; kind 1 running → warning, else kind 0 with `+0x8C0` = 10,
  `+0x8C4` = 5; `+0x790` / `+0x794` = 0; the blend ease `+0x880..+0x88C` = (0, 0, 1.4, 0).
  `btl_ray02_3_start` calls it with 4 after placing Raiden; Raiden's `0x00BED7D0` (not R-00)
  does the same with the start values below, `0x00DC1270(−1, 0)` and `0x00DA9480(20)`.
* `0x00549250` (`0xF9`) step 0: `0x00DB3E80` on `cCameraGame +0x580` (`+0x54` = 1, ease `+0xB0` =
  (0, 0, 1.4, 1); meaning not traced, not ported); step 1's end: `0x00DC1270(0, 0)` (snap behind)
  and `+0x81C` / `+0x820` / `+0x824` (`DAT_01BEA9EC..F4`) = 10°, 20°, 80°.
* **`0x00B7FE80`** (Raiden, the goals pitch / yaw / fov): 10°, 20°, 80°; y ≤ 110 → yaw 5°.
  Frame `F` = Euler(0, `+0x94`, 0) order 5 × `+0xB0`, row 3 = position; its inverse. 120 ≤ y ≤ 155
  with `0xF0018`: point = its bone 0's position + (−10, 0, 10)·F; y ≤ 90 with `0x2020B`: its bone
  6 · (0, 0, 5) + (0, −8, 0)·F (offset 0 during action `0x39`); either point into F's frame,
  `0x00DDE510` from the origin, pitch × −1. y ≤ 90 also sets `+0x3EE4` when the fov goal is 65°
  (never: it is 80°). Action `0x39`: pitch −10° when `+0x894` > 0, +20° when ≤ 0.
* **`0x00DC1AB0`** (mode 4; the subject is the camera's `+0x370` handle): `F` as above without
  the position; a ray from 1.5 m above Raiden to 22.5 m below (result unused); the goals from
  `0x00B7FE80`, `+0x81C..+0x824` += (goal − v)·pow(0.06, dt) (`0x01640C88`, dt = `DAT_01BE942C`);
  pitch goal = wrap(`+0x81C` + Raiden `+0x90`), yaw goal = wrap(`DAT_01DC5584` + `+0x820`)
  (`DAT_01DC5584`: 0 on disk, no writer found); `+0x4A8` = `+0x824` (fov); the roll: Raiden in
  `NEWTOWER` bone 1's inverse, x · 5° · 0.8 − 15°, clamped −30°..3°. Turns `+0x788` / `+0x78C` =
  wrap(goal − `+0x790` / `+0x794`) · pow(0.2, dt) (0 within 1e-5); `+0x790` += input + reset +
  turn (`+0x780`, `+0x778`, `+0x788`), pitch `+0x360` = wrap of it; the same for yaw. Target goal =
  Raiden + up + (−0.8)·normalize(up × forward) + 0·forward (up / forward = F's rows 1 / 2;
  fallback (0, 1, 0)), `+0x4C0` eased by pow(0.96, dt); distance `+0x4F4` = 1.5; eye goal =
  target + (0, 0, −1.5)·Euler(`+0x360`, `+0x364`, `+0x368`) order 5·F, `+0x4B0` eased by pow(0.94,
  dt); up `+0x4E0` = (0, 1, 0)·F turned about target − eye by the roll (`0x00DDCFE0`). The view
  blend `+0x884` += 1 (clamped to the duration `+0x880`), ease `0x00DB51C0`; below 1: the
  view lerped from the record `+0x830` (moved by the target's motion; `0x00DBEDF0`), else set
  directly (`0x00DB8CB0`: eye, target, up, fov `+0x4F8`, distance). Zero duration from
  `0x00DC1300`: set directly.
* Ported: `tower_cam::{goals, roll, request, run_start, tick}`; `boss/tower.rs` asks for mode 4
  at `btl_ray02_3_start`, counts the run start, ends it at 55 m (*inferred*: the writer that
  ends mode 4, `0x00DC0CE0` writes `+0x8B4`, not traced); `camera.rs` runs it instead of the
  follow / lock-on states. *Inferred*: the snap's turn clear includes `+0x790` / `+0x794`;
  roll sign as D3DX; `+0x368` = 0; Raiden's `+0x90` = 0; the port's tower RAY stands for `0x2020B`.

**Havok bodies.** `Ba0015`'s startup `0x00404370` ends with its own disappear (vtable `+0x20` =
`0x00A99210`: `+0x4C0` bit 0 off, vtable `+0xC8` = `0x00A8F690(0)`: proxy `+0x764`
(`0x008E6C60`), rigid-body collision `+0x7B0` slot `+0xDC` and body `+0x7B4` (`0x0091ACF0`), each
twice, physics off). Appear `0x00A99170`: bit 0 on, `0x00A8F690(1)`, then with `+0x7B0` its slot
`+0x88` and `0x008F3CB0` (applyTransformFromObject: each body from its bone). Update `+0x4C`
`0x00AC7700` = `0x00A99040` + `0x00AA36F0`; post-update `+0x50` `0x00AC7740` (`+0xB24` once:
releases `+0xB20`, sets the process flag `+0x4F0`→`+0x54`) + `0x00A93170` + `0x00AA15C0`, which
keyframes the bodies each frame while shown and `+0x8A4` (else, with `+0x8A8`, the keyframed
proxy `0x008F5990`). Ported in `boss/newtower.rs`: bodies off until the appearance, placed from the
pose when it appears, then following every frame (`+0x8A4`'s writer not traced). `ba0018` (no
class) treated alike (*inferred*). `+0x88` of the collision class: not read.

**`0x00558300` gate, read 2026-10-12** (replaces the *inferred* `head_done`): with Raiden's
`+0x3E18` / `+0x3E1C` set, the head object (`0x2020C`) is looked up; the cut counts as done when
the object is gone or its `+0xA80` is not 0 (its `+0x4C8` bit 1 is tested but does not change the
path). Not done: only region 0x12 swaps the meshes back (`head_down` shown, `in_head_down` hidden), no
camera, no damage. Both paths then remove the head object, ask action 0xD, wait 3..4 s. The done
path in region 0x12 does not touch `head_down` / `in_head_down`; it shows the meshes whose name
contains "st" (`DAT_01641424`, substring match; not ported). `0x00554D40` bit 0 of a mesh's flags is
"shown". Nothing calls `head_down_think` yet: Raiden's `+0x3E18` / `+0x3E1C` and the head object's
`+0xA80` have no counterpart in the port (Raiden's Blade Mode cut result: left to that work).

## 9. The roof's small state machines (ported 2026-10-12, `ray/roof_pool.rs`, `ray/roof_acts.rs`)

* **Head pool** (`+0x2290`, 3 slots of 0xE0 bytes; bones `0xE00` / `0xE10` / `0xE11`): `arm`
  (`0x0054C910`) takes the first slot without bit 0, places its bone, flags 1, state 1, speed
  in `+0x14`. State 1 (`0x005549F0`) flies the bone toward Raiden + (0, 1.3, 0) by `speed ×
  RAY's time` a frame and, when that step passes the point, lands on it and goes to state 2
  (a 16-bit write: sub-step 0). State 2 (`0x0054AF10`) holds bit 1 for 15 frames, then state 1.
  State 0 (`0x0054AE90`) clears the link flag and the effect once. `0x00548550` is true while a
  slot has bits 0 and 1. The roof's missile action (`0x005509C0`, ours `R2_MISSILES`) arms the
  first slot at (309.17, 21, 103.27) speed 0.2 and fires its shoulder missile (every 30 frames)
  **only while a slot is on Raiden** and his `vtable +0x1FC` is false; step 4 resets the pool.
* The decompiler's `a < b != (a == b)` is `a <= b`, `a < b == (a == b)` is `a > b` (x87 flags):
  the tail `if (0 <= timer) timer -= dt` of the roof actions decrements through 0.
* Eases `0x00A981B0(k = base^dt, 0.01, 0.5 dt)`: head hit `0x0054B090` base 0.06 (doubles
  `0x01640C88` ≈ 0.06; z 119.5 = 116.5 + 3 held, then base 0.2 `0x0163E060` for z → 116.5);
  head down `0x00554D40` x → 309.5 base 0.2.
* **Not found / not ported**: `0x00546F50` / `0x00A8D280` (action 3's step 0), `FUN_00A8D580`
  (`0x005470E0`), the operand of the final transform in `0x00547F50` (run mode), the layer
  fades and flags of `0x00554D40`, the gate on the head object in `0x00558300` (*inferred*:
  `head_done`), `vt+0x30C` (*inferred* as subtracting hit points), the tangent function
  `0x00A585A0` (x87 operands unclear; ours takes the motion direction), the hit relay
  `0x0054AF90` (selects hit kinds 0xC / 0x12 / 0x13 by `+0xDC4` bits and spawns a 200 / 100
  object; its caller `0x0054F6A0` is partial). `0x00558760` (Havok shockwave colliders),
  `0x00547BD0` (pod target distance bookkeeping, `0x00B74960`), `0x005470E0`, `0x00558280`,
  `0x0054C820`, `0x00551B80` / `0x00551BF0` have no separate effect here (`replaced`: the
  boss module's commands `RoofCmd`, `damage.rs`, props).
