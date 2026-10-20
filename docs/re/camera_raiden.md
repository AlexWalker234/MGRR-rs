# Raiden camera / Blade Mode batch (2026-10-12)

Decompiled and described from the exe; **not ported yet** (status `documented`).
Offsets: `cCameraGame` is the global `0x01BEA1D0`; its state record `+0x4B0` eye /
`+0x4C0` target / `+0x4D0` pivot offset; the final view `+0x460` eye / `+0x470`
target / `+0x480` offset; `+0x360` / `+0x364` pitch / yaw (exe sign: + pitch = above,
looking down). "Work" = the factor work (`+0x6E8`): `+0x24..+0x2C` the current pivot
offset, `+0xFC` / `+0x80` value flags, `+0x108` control flags, `+0x155` a kind byte.

## 1. Blade Mode spine aim (`0x00BBC8F0`) — not effect objects

The earlier note "effect objects on the blade plane (`0x00BBC8F0`)" was wrong.

* `0x00BBC8F0` (gate): with Raiden's `+0x40C8` = 8 (the event Blade Mode) returns the
  context's `+0xE8`, else 1.
* Its only caller, the `Zangeki` execute `0x00BD2570`, then: Raiden's world matrix
  (`0x00A12210(-1)`) → Euler angles (pitch via `0x00DDBAA0`), the rotation rebuilt
  (order 5, `0x00DDC1D0`) and multiplied by `RotX(context +0x374 × 0.5)` (half the
  aim pitch, ±84° limit `0x00B8BB40`), the angles taken again and (0, 0, 1) turned by
  them = the aim direction `d`. Three aim controllers (`0x00A82640` reset each, then
  `0x00A83330(point, 1)`) at **Raiden `+0x2EE0` / `+0x2FC0` / `+0x30A0`** (0xE0 each)
  turn bones **1, 2, 3** (ids in the Zangeki state `+0x50..+0x58`) toward
  `bone position + d × 2.6` (`DAT_01646BE0`). Afterwards (ungated) state `+0x4C` =
  context `+0x374`.
* Set up by the Zangeki enter `0x00BF1210`: per bone `0x00A82610(model +0x4F0, id,
  −1)` and `0x00A832D0((0,0,0), yaw max 0, pitch max +10° `DAT_0163D0EC`, yaw min 0,
  pitch min −10° `DAT_0163D0F8`)`: pitch only, ±10°. Released (`0x00A83990`) by the
  Zangeki exit `0x00BD2F70` and `0x00BCD390` / `0x00BCD870`.
* `0x00A83330(point, 1)` (decoded 2026-10-12): the point is taken into the model's
  frame at the bone's position, yaw = atan2(x, z), pitch = -atan2(y, sqrt(x^2+z^2)),
  clamped (`+0xC0/+0xC8` pitch, `+0xC4/+0xCC` yaw = 0 here), each eased by
  `0x00DDE210(cur, want, dt * 0.1 (+0xD0), cap 30 deg (+0xD4))`; with the flag 1 both
  are halved and Rx/Ry/Rz hang on the bone (override `+0xA4`). The point lies along the
  aim from every bone, so the wanted pitch is the half aim pitch (+/-10 deg) and each
  bone leans a quarter of the aim pitch at most 5 deg. Ported in `player/spine_aim.rs`
  (`Blade.spine`, fed in `blade_pre`, applied by `Controller::lean_pose`); the lean is
  released with the Blade state. Inferred: rotation in the bone's own frame (the exe's
  is the model's), `dt` = the player's slow rate, gate `0x00BBC8F0` always on (the
  event Blade Mode's `+0xE8` unread). The aim pitch is ported (`Blade::aim`).

## 2. Camera override slots, state blend, sway — the writers

* **Slots** (`0x00DA9630` weight, `0x00DA9660` point, `0x00DA9760` pitch,
  `0x00DA9790` distance): ~45 callers outside Raiden (objects at `0x004B58D0`,
  `0x00519540`, `0x0055A940`, `0x005642D0`/`0x00564480`/`0x00563D60`/`0x00563860`,
  `0x00829040..0x00829C60`, `0x004D51D0`, `0x004D64E0`, `0x006E9F90`, `0x00820790`,
  `0x00842C80`, `0x0084B9E0`, `0x00D5ABD0`, …: not R-00 objects as far as traced).
  The trigger manager's block `+0x650` (`0x00C775F0`, run from `0x00C9BFC0`): flag 1
  pitch (`+0x654`, frames `+0x658`), flag 2 distance (`+0x67C`, frames `+0x684`),
  flag 4 pitch `+0x670` + point `+0x660` at rate `+0x674` (frames `+0x678`), all slot
  2. Flag 4 is set by `0x00C783E0` from `0x00C887A0` (a named point × `DAT_0163B73C`;
  sets `DAT_01BEA070 |= 0x20000`). Trigger acts `CameraDistance` (0x1F),
  `CameraFocus` (0x23) and their Off acts — **R-00's phases (pa10..pa17) use only
  `CameraAngle` / `CameraAngleOff`** (pa15), already driven. Nothing more to drive
  for R-00.
* **State blend** `+0x37C` / `+0x380`: `0x00DA8810(frames)` (blend from the current
  view, `0x00DA01F0` copies it). Raiden callers: QTE end `0x00B96B30` (30 frames),
  `ZangekiDatsuJump` exit `0x00BB2E30` (0), `ZangekiOnParts` `0x00BFFF20` (×8), the
  event states `0x00BF8BD0..0x00BFED00`, `0x00BFD870`, `0x00BFDBD0` (RAY's left-arm),
  `0x00BC14E0`, `0x00BCED60`, `0x00BB53D0`; the camera itself `0x00DC1410`,
  `0x00DCDD10`, `0x00DCF2A0`, the timed turn (`+0x7C4`, `0x00DC4950` / `0x00DD0510`).
  `0x00DB8AD0` steps it (linear, or `0x00DA6B30(t, 1.4)` when `+0x8C8` = 2), run by
  the camera's end step `0x00DD03E0` (after the state, before the sway): the final
  view `+0x460` = lerp(start `+0x410` (or the pointer `+0x384`), state view `+0x4B0`).
  **Ported** (`crate::camera_blend::StateBlend`, after the port's overlays). Frames
  per caller: QTE end 30; short Zandatsu `0x00BB2F50` 20 / 40 (chain); jump Zandatsu
  `0x00BEF4C0` 0 / 10 (chain) at `8580`, 0 at `8581` / `8582`, exit 0; event `0x24`
  end `0x00BFDBD0` 0; `ZangekiOnParts` `0x00BFFF20`: 20, 60, 60, 15, 10, 0, 0 and a
  variable one (`0x00C00254`..`0x00C01EFC`, `DAT_0163CCD8` 20, `0163B958` 60,
  `0163BCD4` 15, `0163B618` 10).
  **Wired (2026-10-13)**:
  * `ZangekiOnParts` (`boss::Stage::PartQte`, the port's steps): phase 1's first frame
    20 + direct (20, snap); phase 4 → 6 at the landing's end 60 + direct (60, snap);
    phase 6's first frame 60 again (state blend only, with the target `0x00A81330`);
    phase 9 (kick) 15 + direct (15, snap); phase 8 (landing) every frame 0 + direct
    (0, no snap); phase 0xC (back to the player) area kind 0xC → 5, else 25 (`+0x38`),
    + direct (same, snap), one frame earlier than the exe (the port ends the run at the
    landing's end). Phase 0xB (`0x3C1` → 7 `0x75` → 8; 10 frames) is never set by this
    function and not reached by the port's flow. Its timed overrides `0x00DC1270`
    (60 / 15 / 0 / 25 or 5; `+0x770` = 0 in phase 8 and = t in 0xC; `+0x7D0` 1 / 0) are
    driven (see **Timed override**); its motions' camera tracks too (phases 1, 4, 8, 9).
  * QTE end `0x00B96B30` (30): its callers are the return to neutral `0x00BE86F0`
    (unconditional), the pick-up input `0x00C07EE0` (action input `0x33`), `0x00BC1D70`
    and enemy objects (`Em0010`'s weapon pick-up `0x00B2B5F0`, the QTE event objects
    `0x0046E870` / `0x0046EC90` / `0x0046ED30`, others). `0x00BE86F0` runs on the first
    frame of every reaction behaviour except the quick get-up `0xCC` (`0x00BC1640`) and
    the get-ups `0xCD` / `0xCE`: `0xC5`, `0xC6`, `0xC9` / `0xCA`, `0xCB`, `0xD0`..`0xD7`,
    `0xDA` (`0x00BF33A0`..`0x00BF4B50`), `0x00BF3800` (`0x440`), `0x00BF38E0` /
    `0x00BE9BE0` (`0x3D8`), `0x00BEBA20` / `0x00BEBD30` / `0x00BEC450` / `0x00BEE6E0`
    (`0x439`), `0x00BEEEF0` (`0x455`), the forced actions `0x00BF54E0` and instant death
    `0x00BF26F0`. Ported as `Controller::neutral_camera` from `start_reaction` and the
    `0xD2` / `0xD6` transitions, with the cue `core_se_btl_qte_out` (2026-10-13). Nothing
    to act on in the port: four handle releases `0x00A7C950`, `+0x654` = −1, `+0x380C` /
    `+0x3814` = 0 (not identified), `DAT_01BEA060 &= ~0x2000000` (only action `0x60` sets
    it), `0x00B90990` (attach request `+0x111C`). The pick-up / `Em0010` / QTE-object callers have no port.
  * Event states `0x00BF8BD0` (type 3), `0x00BF9730` (7), `0x00BFA7C0` (0xA),
    `0x00BFB920` (0xF), `0x00BFCA80` (0x14), `0x00BFCE20` (0x15), `0x00BFD870` (0x19),
    `0x00BFDF60` (0x1A), `0x00BFE5E0` (0x1E), `0x00BFE970` (0x1F), `0x00BFED00` (0x20)
    and the set-ups `0x00BCED60` (3), `0x00BB53D0` (0x21): event types the target sets
    into context `+0x330` (`0x00BE2090` / `0x00C05F10`); R-00 uses 8, 9, 0x16 and 0x24
    only (`docs/blademode.md`), so none is reached. `0x00BC14E0` (from `0x00C050EF`)
    not identified.
  * `0x00B8D3B0` (action input `0x60`, the grab of a held target from the moves,
    `0x00B90920`): with the target accepting message 0x26 / 0x3B / 0x35 / 0x3E,
    `DAT_01BEA060 |= 0x2000000` and `0x00DB3E80(20, 0)`; action `0x60` is not ported.
  * `0x00BF75D0` (QTE-area mapper): `0x00DB3E80(0, 0)` only for area kind 5 (not R-00);
    the RAY part kinds go through `0x00BF5600` → `0x00BE8F50` → `0x00BE8AA0`, which asks
    for the 10-frame timed override `0x00DC1300` (not driven, see above).
* **Camera kind `+0x8C8`** (the timed override's kind; `+0x8C0` time, `+0x8C4` half):
  written by `0x00DC1270(t, kind)` (~87 calls: every Raiden call kind 0; kind 1 only
  from `0x00D50DC0`, `0x00D50E90`, `0x00D554D0`; **no call passes 2 or 3**),
  `0x00DC1300` / `0x00DC1390` / `0x00DC43D0` / `0x00DC6C60` / `0x00DCD850` (0 unless
  kind 1 runs, then only the engine warning `0x00DD5650`), `0x00DC1410` (the per-frame
  step from `0x00DC7BC0`: 0 when it runs out), `0x00DC0CE0` (reset), `0x00DC4700` (3).
  Read by `0x00DB8AD0` (== 2: eased `0x00DA6B30(t, 1.4)`) and `0x00DD1F30` (== 3). So
  the eased state blend is never taken: the port's straight blend is the game's.
* **Direct view slot** `cCameraGame +0x580` (0xC0 bytes; `0x01BEA750`): `+0` set this
  frame, `+0x10` eye, `+0x20` target, `+0x30` up, `+0x44` roll, `+0x50` "own pose"
  (`0x00DC4EE0`), `+0x54` entry blend given, `+0x60` start view, `+0xB0` ease
  (dur, elapsed, s, a); `+0x584` enabled (1 at the resets `0x00DC0C90` / `0x00DC0F20`),
  `+0x570` running. `0x00DB3E80(frames, snap)` (~258 calls, ~236 with `this` =
  `0x01BEA750`; the old note called it a shake: it is not) sets `+0x54` = 1 and the ease
  (frames, 0, 1.4, 1), with `snap` copies the view (`0x00DA8900`) into `+0x60`;
  `0x00DB3ED0(dur, s, a)` the same with a custom ease. Mode 1 (`0x00DCD850`, from
  `0x00DD1A30`) with the slot set: on its first frame `0x00DB3F20` (start view, default
  ease 40 frames unless `+0x54`; `+0x54` = 0; with the state object kind `0xE`
  `0x00DB3ED0(40, 1.4, 0)` first), then each frame `0x00DC4FC0` (elapsed + 1 clamped;
  below dur: `0x00DBECB0` blend start → direct view by `0x00DB51C0`) and the slot
  cleared. The mode-3 path `0x00DC7DA0` (no xref) and `0x00DC8060` use it too.
  **The writer** (found 2026-10-13 through the calls with `ECX = 0x01BEA750`: 264 such
  loads, 239 before `0x00DB3E80`): `0x00DA4F60(eye, target, up, roll, fov, a, b)` sets
  `+0` = 1, `+0x10` / `+0x20` / `+0x30` (4 floats each), `+0x40` roll, `+0x44` fov,
  `+0x48`, `+0x4C`, `+0x50` = 0 (so the earlier `+0x44` "roll" is the fov). Callers:
  `0x009323A0` (the event camera's view, fov ≤ 0 → the camera's `+0x94`; then
  `0x00DB3E80(0, 0)` and `+0x690` = 1: event cameras enter as a cut) from
  `0x00E7E050`, `0x00E80660`, `0x00E74860`, `0x00E75120`, `0x00E80270`, `0x00E802D0`,
  `0x00E80590`; and `0x009330F0` (fov < 0 → `+0x94`) from `0x00E3A2C0`, the motion
  runtime's camera-track output (see **Motion camera tracks** below). Other slot calls: `0x00DA4FF0` (`+0` = 0; Raiden `0x00B953F0`,
  `0x004BC6E0`), `0x00DA5000` (`0x00C7FAEC`). `+0x48` = the owner model, `+0x4C` = its bone (−1 = root): with an owner the direct
  mode moves eye / target / up into the world by that bone's matrix (`0x00DBDFF0`).
* **Motion camera tracks** (2026-10-13; `crate::motion_cam`):
  * Control `cModel +0x338` (`this` of `0x00E3A2C0`; the model update `0x00E3F050`
    passes the motion player `+0x98`): `+0x338` the owner (`0x00E3F940`), `+0x33C`
    bit 0 on / bit 1 held / bit 2 own pose (`0x009317C0` → `0x00DA4FE0`), `+0x340`
    the mode: 1 keeps the bits until a sample fails, **0 clears them after every
    update**. Switched on by `0x00E22F10(0)` (`+0x33C` = 1, or 3 with a non-zero arg)
    after the debug check `0x00E26E90`; mode 1 only from the event loader `0x00E7EBE0`
    (Move command `Flag` bit 5, with `0x00DB3E80(0, 0)`) and the object set-up
    `0x00935E60` (record flag `0x20`; `0x10` → 4). Raiden's states call it on his model
    (`0x00A92F90`) **every frame**: `ZangekiOnParts` `0x00BFFF20` phases 1, 4, 8, 9
    (`+0x34` stays 1 after the first frame), the jump Zandatsu `0x00BEF4C0` phases 1
    (`8580`) and 3 (`8582`), the short Zandatsu `0x00BF0530` (top of every frame),
    event `0x24` `0x00BFDBD0` (target and state `+0x30` ≠ 0; **not wired**, `+0x30` not
    identified); `0x00B7D760` (vtable data) clears `+0x340` / `+0x33C`. About 150 other
    sites (`0x00404B90`..`0x00C83F10`) are other objects'.
  * Data (`0x00E30A10`): mot header flags bit 1; camera `i` = pseudo-bones
    `0x7000 + 2i` (tracks 0..2 eye, 3..5 rotation → up = R·(0, 1, 0) with order 5,
    14 roll, 15 fov, default −1) and `0x7001 + 2i` (0..2 target), model space; the roll
    is wrapped and interpolated by its wrapped difference (`0x00E29AB0`); a mirrored
    layer negates x (`0x00E239D0`, double `DAT_016C4358` = −1). The layer's camera
    index (byte `+0x98`) is only ever 0 (`0x00E36F60`, `0x00E42CB0`), though files hold
    cameras 0..4 (`90F8` animates camera 1). Layers with a camera and weight `+0x44` ≠ 0
    are folded by a running weighted average (`0x00E342F0`; `0x00E34620` / `0x00E34A80`
    the other layer lists, additive). The install: 1587 camera motions, 67 in
    `pl0010` (part QTE `90F0`..`90FD`, jump Zandatsu `8580`..`8582`, `8550`..`8573`, ...).
  * Output `0x009330F0` → `0x00DA4F60(eye, target, up, roll, fov, owner, −1)`; the
    direct mode `0x00DCD850` (from `0x00DD1A30`, which skips the state and the end step
    when it returns 1): first frame (`+0x570` = 0) the entry blend (`0x00DB3F20`), the
    view `0x00DB8CB0` (state view = slot, `+0x37C` / `+0x380` = 0, fov `+0x94`), the
    owner transform `0x00DBDFF0`, the entry step `0x00DC4FC0`, and when no override runs
    (`+0x8C0` = −1, kind 0) a 16-frame one (half 8) for the way back, pitch `+0x360` =
    10°. The frame the slot is empty `0x00DD1A30` resets the ups, re-enters the state
    (`+0x6E4 +0x68` = 1) and `+0x570` = 0.
  * Ported: `motion_cam::{CamTrack, MotionCam, blend_layers, CamSample::to_world}`,
    `MotionLib::camera`, the states' calls (`controller/tick.rs` Zandatsu,
    `boss` part QTE steps 0..2 / 4 / 6), `PlayerStatus::motion_cam` and the direct mode
    in `FollowCam::apply_blends` (the camera's own fov for fov < 0). Not ported: the up
    vector and roll (the port's camera has no up), the layer blend over cross-fades (the
    current track only), the pitch `+0x360` = 10° on return, event `0x24`'s call. The
    boss tick may run after Raiden's, so its calls can reach the camera one tick late.
* **Timed override** `0x00DC1270(t, kind)` / step `0x00DC1410` (2026-10-13;
  `camera_state::OverrideTimer::{request, step, arm_after_direct}`): the step runs
  from `Camera::StateNormal`'s update `0x00DC7BC0` (skipped for state kinds 5, 12..14).
  Kind 0: t = 0 → cut (`+0x37C` / `+0x380` = 0, start copied), t = −1; while half > 0:
  half −= dt and `0x00DA8810(t)` every frame; then (t ≤ −1 idle) t −= dt: above the end
  frames `+0x770` (`DAT_01BEA940`; 2.5 at the resets `DAT_0163D2A0`) `0x00DA8810(t)`,
  half = t / 2 (t = 0 → snap `0x00DC0FF0`), else the end: t = −1 and
  `0x00DA8810(+0x770)`. The player moving (`0x00DB5440` && `0x00DB56A0`: subject and
  `0x00B95E30`) zeroes the half. Kind 1: blend (t − half) / 2 with half += dt until
  t < half, then a cut and kind 0; kinds 2 / 3 (never asked) blend over t once and end
  the same way. `ZangekiOnParts` asks: phase 6 60, phase 9 15, phase 8 0 with `+0x770`
  = 0 (every frame), phase 0xC 25 / 5 with `+0x770` the same (`CamRequest::timed` /
  `timed_end`). Not ported: the snap behind on t = 0 (`0x00DC0FF0`; the follow
  camera's angles are not mapped onto `camera_state::snap_behind`).
* **Sway** (`0x00DBE1B0`, object `cCameraGame +0x530` = `0x01BEA700`): switched only
  by the trigger act `cActCamFlag` (0x56, vtable `0x016AF9A0`, exec `0x00C7FA10`):
  name "HANDSHAKE" with value ≠ 0 starts it (`0x00DA5780`: `+0` = 1, amplitude
  `+0x30` = 5° `DAT_0163CF60`) unless running, value 0 stops it (`0x00DA5790`);
  "ANIMOFF" → `0x00DA5000(value == 0)`. R-00 has no `CamFlag` act: undriven is
  correct for R-00.

## 2b. `0x00DD0E40` (automatic pitch / yaw) — the untranslated cases

* `Pl0000 vtable +0x340` = `0x00B7C730` = **airborne** (`+0x764` proxy and not
  `0x008E2740`); `0x008E2740` = proxy flag `+0x16C & 8` and state `+0x10` == 2
  (grounded). `0x00B7E3F0` = run button held (`+0xE48 & +0xCF8`). `0x00DB57D0` =
  Raiden `+0x265C` (set by `0x00BA6960` / walk `0x00BBEF10`, cleared each frame by
  `0x00B93700`; the walk action ran this frame; see 2c).
* Moving, not handled (`0x00DB56A0`, `+0x8EC` = 0): goal 7°, weight `+0x8E4`; when
  the final view's target y (`+0x474`) is more than 3 m above Raiden: `g` = −pitch of
  (`+0x4C0` − `+0x4B0`) by `0x00DDE510`; if `g` > 7° the goal is `g`, weight 1.
  Velocity = wrap(goal − `+0x360`) × weight; on the ground scaled by
  (120 − `+0x7C0`)/120 × 0.02 (0 when |v| ≤ 0.001); **airborne unscaled**. Then
  `+0x788` clamped to `+0x7B0..+0x7A0`.
* Else, airborne with the run button held and the target > 3 m above: the same goal
  / weight, unscaled.
* Yaw: `0x00DB34C0` (phase `0x470`, flag `DAT_01641F14`, subject id `0x20120`; not
  R-00): yaw velocity = wrap(Raiden yaw − camera yaw) whole. Else with the `AngY`
  group as ported; else moving: **`0x00DCC900` first** (below): when it steers,
  `+0x78C` = its value, `+0x924` = 1 and the normal follow is skipped; otherwise the
  ported 0.2 × weight follow, **halved when `0x00DB57D0`**.

## 2d. World-speed smoothing `0x00DAAEB0` / `0x00DC52A0`: dead code (traced 2026-10-12)

Two near-identical ~3.7 KB camera updates (`__fastcall`, camera in ECX; the subject from
`0x00A81330` / `0x00A7C8A0`; ground casts `0x0090B490` 1.5 m above to 2.5 / 22.5 m below;
target `+0x4C0` eased x / z 0.96, y 0.14). Their speed part (x87 listing, `_CIpow` takes
base = ST1, exponent = ST0, so every call is `pow(base, w)`, `w` = the default handle
`DAT_01BE939C` speed `0x00E049B0` = channel 0, the world rate):

* subject `+0x2664` = 0: `+0x7DC` and `+0x7E0` decay, `v -= v * pow(0.2, w)` (double
  `0x0163E060`);
* else subject height above ground (`+0x764`->`+0xD0`->`+4` + `+0x894`) <= 0: the same decay
  with base `1 - k` (`k` = (subject y - cast y) * 0.5 against `0x0163D224`; min / max side not
  resolved);
* else `+0x7E0 += (+0x7DC * 10 deg - +0x7E0) * pow(0.1, w)` (double `0x0163E130`), and with a
  cast hit `+0x7DC += (hit y - subject y - +0x7DC) * pow(0.1, w)`; `+0x7DC` is then added to
  the target's y.

**Neither function is reached**: no xref, no `CALL` / `JMP` rel32 to either in the
executable blocks, and no dword equal to either address in any initialized block (raw scans
`FindCall.java` / `FindPtr.java` in the ray2 Ghidra copy; the same scan finds
`CameraStateNormal_update`'s vtable slot). Not ported (the port would add behaviour the
shipped game never runs); the live camera's only world-speed read is `0x00DA9260`, the
override slot's countdown (`+0x8DC -= w`; the slot stays on while the owner's `+0x341C`
ChanceSlow time > 0; owners via `0x00DA0F50`: Raiden `0x00BC0FE0`, `0x00BE86F0`, ... --
not traced further).

## 3. Wall steering while running

### `0x00DCC900` (thiscall on `StateNormal +4`: `[0]` ramp, `[1]` offset x, `[2]` weight; result flag at `+0x10`)

Off when work `+0x155` = 4. `StateNormal` update `0x00DD1F30` decays the ramp by 0.1
(≥ 0) and the weight ×0.98 on frames without steering. Steps:

1. `C` = Raiden's position + his up axis × 1.4; `C'` = `C` + 20 × (dx, 0, dz), d =
   Raiden's position `+0x50` − previous position `+0x900` (20 frames ahead).
2. The state record copied with the work's pivot offset (`+0x24..+0x2C`, w 1);
   `o` = the offset in world (`0x00DB9090`); `E` = eye + o, `T` = target + o.
3. Sphere cast (`0x00DC9770`) `C'` → `E`, radius 0.3. No hit → 0.
4. Hit centre `H`, normal `n` flattened (y 0) and normalised (fallback (0,1,0));
   `P` = `H` − n × 0.3 (contact). `A` = `C'` projected on the plane (`H`, n),
   `B` = `E` projected (`0x00DA6920`). `s²` = |C'−E|² − |C'−A|²; `s²` ≤ 0 → 0.
5. `w` = clamp(1 − (dist(P, segment C'→E) − 0.15) × 6.6666665, 0, 1) (`0x00DE19D0`),
   0 distance when a 0.01 m cast `C'` → `E` hits. Speed `k` = min(|d.xz|, 0.1) × 10.
   Ramp `[0]` += 0.1 (≤ 1). `m` = k × w × ramp.
6. `B'` = `A` + normalize(`B` − `A`) × √s² (B = A → 0). Side axis of the record
   (`0x00DC1920`: cross((0,1,0), horizontal forward)); `q` = (B' − E)·side. If
   offset.x × q > 0: q clamped to |offset.x|, weight `[2]` += (1 − `[2]`) × 0.1,
   offset.x −= 0.1 q, `T` −= side × 0.1 q, `[1]` = offset.x.
7. A view record from (`B'`, `T`, offset) (`0x00DB8F60`), its angles (`0x00DA9820`):
   yaw `y'`. `δ` = wrap(y' − camera yaw); `v1` = clamp(δ, ±4° × m)
   (`DAT_0163D308` = 0.0698); `r` = m² × (0.9, or 0.2 with the run button);
   `v` = clamp((1 − r) v1 + r δ, ±6°). Output `v`, but 0 when
   wrap(Raiden yaw − camera yaw) × v ≤ 0 (only turns toward his facing). Returns 1.

Also called by `0x00DD0510` (another state's update, ECX = its `+0x28` block,
skipped while an override slot's `+0x294` rate runs or input / R3 is active).

### `0x00DD03E0` end step (batch 13)

Order: state blend `0x00DB8AD0` → slide `0x00DCA7C0` → wall test `0x00DCAD20` →
`+0x928` = `+0x4A4` when `+0x920`, else −1 → offset `0x00DB9090` → sway `0x00DBE1B0`
(on `+0x460`, switch `*(+0x530)`; off: timer `+0x564` = 0) → shake `0x00DB53C0`
(`+0x500`: when on, the strongest of the 16 shake slots at `DAT_01DC5F60` stride
0x44 by `0x00DB1E20` when `0x00DB1F20` counts any and `DAT_01BEB8E0` = 0; `+0x510`
added to eye and target) → `0x00DE5D10(eye, target, up +0x490)` → `0x00DB8090`
(view / projection matrices). `0x00DB8F60` rebuilds a record from (eye, target,
offset): up (0,1,0), the offset turned by the horizontal view direction and
subtracted from both. `0x00DB8AD0` past the blend copies the state view and
normalises the up `+0x490` (zero → (0,1,0)), fov `+0x94` = `+0x4A8`.
Port: `FollowCam::compose_view` (slide, wall test, latch, offset; runs before the
state blend: DEVIATION), `FollowCam::end_sway`, `screen::CameraShake`.
`0x00DD0E40`: the `+0x788` clamp belongs to the moving branch only (fixed).

### `0x00DCA7C0` (the view slide, `0x00DD03E0` first step after the blend, and `0x00DCEDE0`)

Runs when `+0x920` (wall test on) and `+0x924` (steered this frame) and work `+0x155`
≠ 4:
1. Raiden's matrix: chest (0, 1.4, 0), waist (0, 0.5, 0), head (0, 1.8, 0); a 0.15
   cast waist → head that hits lowers the chest by (hit − head).
2. `E` / `T` = final eye / target + offset world; `+0x4A4` = |T − E| (pre-offset).
   `d` = `+0x928` when > 0 (the last frame's distance, `0x00DD03E0` stores
   `+0x4A4` there when `+0x920`, else −1), else `+0x4A4`.
3. `Q` = chest + normalize(E − chest) × d; cast chest → `Q`, 0.3. Hit with a
   normalisable normal: chest and `E` projected on the plane, `r²` = |chest − E|² −
   |chest − chest'|² (> 0), `Q'` = chest' + normalize(E' − chest') × r, cast from the
   hit centre to `Q'` (0.3) clipping it; eye = clipped × 0.1 + `E` × 0.9.
4. The final record `+0x460` rebuilt from (eye, `T`, offset `+0x480`) (`0x00DB8F60`)
   and the yaw `+0x364` set from its angles (`0x00DA9820`). Returns 1.

## 4. Lock-on pull-back `+0x120` (`0x00DC3B10`)

The condition is on **Raiden** (the camera's subject `+0x378`), not the target:
vertical velocity `+0x894` ≤ 0, a proxy `+0x764`, grounded (`0x008E2740`). Then
`+0x120` += `0x00DBFE60(target pos, ext, 0.05, 0.1)`, clamped to
[0, `LockOnDistMax` (`+0x28`) − `LockOnDistMin` (`+0x24`)] of the group-2 record.
It never decays otherwise (only the clamp).
The update is skipped when `DAT_01BEA094 & 0x20000` is set and the player manager
(`0x00C13920`) returns a player 1 (vt+0x28(1)); never in the one-player port
(`LockOnCam::pull_frozen`). The rest of `0x00DC3B10` (base `+0x24` + 2 in the escape
view, the escape fit `max(0x00DC0240, 0x00DBFFB0)` clamped 0..2 into `+0x128`, the
`+0x124` line pull = `+0x64` above the `+0x60` screen line else × `PTR_0163B564` = 0,
the eased distance) is `lockon_cam.rs` `step_dist` (translated, batch 13).

`0x00DBFE60` (view `this`: eye `+0xA0`, target `+0xB0`): the target's top (pos.y +
2 × ext.y) projected (`0x00DB6E20`), screen height H (`0x00F98AA0`); inside
0.05 H..0.1 H → 0; else edge = 0.05 H (above) or 0.1 H (below) and the result
(edge − y) / H × |(top − eye)·dir| × 2 × tan(`DAT_01640330` = 50°, a double).
Positive while the top is too high on screen, negative below 10 %. (Also called by
`0x00DC92A0`.)

## 2c. Raiden `+0x265C` (walk flag), traced 2026-10-12

* `0x00BBEF10` (`Pl0000` action 2, walk) writes `+0x265C` = 1 on entry every frame it
  runs (also `0x00BA6960`, its sheathed-sub-action branch for state 5, which sets it
  itself). Nothing else in the walk sets it. (The `+0x3B68` = 1 write at the very top
  of `0x00BBEF10` is a different field.)
* `0x00B93700` (per-frame Raiden pre-update) zeroes `+0x2658`..`+0x2668` including it
  (and resets `+0x8A8` = 0.01, ticks down `+0x2384` / `+0x238C`).
* `0x00DB57D0` returns it unless `DAT_01BEA094 & 0x20000` and the player-object
  checks hold, where it returns "`0x00A8CAB0` == 1" instead (not ported; unknown).
* Net: flag = "the walk action executed this frame". Ported as `Controller::walk_flag`
  (cleared at tick start, set in the Walk arm) → `PlayerStatus::walk_flag` →
  `FollowCam::walk_flag`. Order camera vs clear within the frame is *inferred*
  (camera reads the value left by this frame's walk).
* The rest of `0x00BBEF10` (steps 0..5: start 0x1C/0x1D, loop, stops 0x20-0x23 by foot
  phase, QTE/alt animations 0x462.. via `FUN_00416d50` flags, turn limits via vtable
  `+0x308` 0.3 / 0.05 depending on `DAT_01BEA090 & 0x10`) is the existing Rust walk; the
  alt-animation flags (`FUN_00416d50(0/0x1B)`) are not modelled.

## Engine camera states: port status (2026-10-12)

Ported in `camera_core.rs` (vector helpers, look-at, view record, anchors, wall frame),
`camera_hw.rs` (view part, projection, frustum planes / tests, project / unproject,
per-frame matrices) and `camera_state.rs` (override slot / timer, snap behind, reset,
mode dispatch). Layout: the view part sits at `cCameraGame +0xB0`, the projection at
`+0x00` (matrix `+0x10`), the frustum at `+0x2D0`. Constants read from the exe: the
perspective is D3DX right-handed (`q = far / (near - far)`, `[3][2] = q * near`, offsets x -2);
the plane set-up swaps the up's y / z when |up . dir| > 0.99 (the globals are zero in the file
image; 0.99 is the double at `0x01641008`); the ortho flip factor is -1.0.
Inferred: default up (0, 1, 0); `0x00DE6B20` flip factor; roll's atan2 argument order
(`0x00DE5380`, `0x00DA9820`); `0x00DA8EA0` eye offset (0, 0, -distance); `0x00DDF0F0` / `0x00DE2070` reconstructed.
Not resolved (x87 operand aliasing): `0x00DB8650` (sphere framing distance) and its caller
`0x00DC0F70`; they stay `documented`.
`replaced` (field accessors / handle bookkeeping the rewrite holds directly): `0x00DA0880`,
`0x00DA3980`, `0x00DA3990`, `0x00DA39A0` (address of a member), `0x00DA10C0` (mode getter),
`0x00DA8E40` (subject position: `FollowCam` has the player), `0x00DB5480` / `0x00DB8150` (set
subject handle), `0x00DB1DB0` (manager release), `0x00DC0F20` (subject / angle fields reset),
`0x00DB84E0` / `0x00DB8520` (fetch the lock-on part, then `anchor_point`).
