# Animation (`crates/mgrr-anim`) and GPU skinning

Format details of motions: `docs/formats/mot.md`. Skeleton data: WMB4 bones
(`docs/formats/wmb4.md`).

## Pipeline

```
Wmb ──Skeleton::from_wmb──► Skeleton (id, parent, bind_local, bind_world per bone)
Mot ──Motion::bind(&mot, &skeleton)──► Motion (records resolved to local bones)
AnimPlayer::play / update(seconds) / pose(&skeleton, &mut Pose)   cross-fades
Skeleton::skin_matrices(&pose, object, &mut Vec<Mat4>)            world · inverse bind
GpuModel::set_skin(&queue, &matrices)                             (mgrr-render)
  └─ expanded per WMB bone set into the palette storage buffer, read in vs_main
```

`mgrr-anim` is CPU-only and does not depend on `mgrr-render`; the viewer glues
them together.

## Skeleton and transforms

* Bones come from the WMB in file order; parents precede children.
* The **bind pose is translation-only**: WMB4 bones store a local offset and a
  model-space position, no rotation. Inverse bind = translate(−bind_world).
* Local transform = `T · R · S`; `world[i] = world[parent] · local[i]`.
* Untouched channels keep bind values: translation = bind offset, rotation = 0,
  scale = 1. An animated translation **replaces** the bind offset (it is the full
  local offset, not a delta).
* Euler rotation order: **X first, then Y, then Z** (`R = Rz · Ry · Rx`, column
  vectors). Verified on pl0100 + `pl0010_0000` (idle): the ankles move 4.7 mm over
  the whole loop with this order versus 15 mm (and a 3 cm rise) with the reverse
  order; run/idle poses look natural from all sides. The Ghidra function that
  builds the matrix has not been located yet.
* Bone id → local index: `Wmb::bone_by_id` (three-level translate table). MOT
  records use the same global ids; bone −1 is root motion (`Pose::root_motion`).

## Attached parts (`attach.rs`)

Costume parts (hair, visor, sheath, face; `docs/re/player.md`) have their own
skeletons. `AttachedPart` poses one against the body like the game's
`0x00A8C5F0` links: a linked part bone takes the body bone's world matrix
(`BoneLink { parent: body bone id, child: part bone id }`), every other bone is
posed by the part's own motion (`<name>_0000.mot` frame 0, `apply_motion`) under
its parent. `object_matrix(world, bone)` gives the frame of an unskinned part
(the sheath is drawn in its bone 1's frame — our reading).

## Sampling and blending

* Time base: 60 frames per second (`FRAMES_PER_SECOND`), fractional frames.
* Looping motions wrap every `frame_count − 1` frames (the last frame repeats the
  first). Non-looping ones clamp.
* Cross-fade: `AnimPlayer::play(motion, looping, fade_frames)` keeps sampling the
  previous motion and blends linearly over `fade_frames` (translation/scale lerp,
  rotation shortest-path slerp of the per-bone quaternions).
* Non-finite samples (one retail data bug, see mot.md) become 0.
* Tracks 14/15 are ignored (`Motion::ignored_tracks`).

## GPU skinning (`crates/mgrr-render`)

* `GpuVertex` now carries bone indices (`Uint8x4`, location 6) and weights
  (`Unorm8x4`, location 7), 68 bytes per vertex.
* A vertex's bone indices index its **batch's bone set** (WMB batch-data
  `bone_set`, max 48 entries in retail; `0xFFFF` = unskinned). All bone sets are
  flattened into one `array<mat4x4<f32>>` storage buffer (bind group 2, vertex
  stage). Each skinned draw passes `1 + offset of its bone set` as
  `first_instance`; the shader reads `palette[instance_index − 1 + index]`.
  `first_instance = 0` (or all-zero weights) means unskinned.
* Weights are renormalised in the shader; normals and tangents use the upper 3×3
  of the blended matrix (no non-uniform-scale correction).
* The palette is initialised to identity, so models render in bind pose until
  `set_skin` is called. Unused palette slots (`0xFF`) get identity.
* `GpuModel::skinned_bounds(&matrices)` skins the visible vertices on the CPU
  for camera framing.

## Viewer

```
mgrr-viewer pl/pl0100.dat --anim pl0010_0000 --anim-dat pl/pl0010.dat         # window, plays idle
mgrr-viewer pl/pl0100.dat --anim pl0010_0000,pl0010_0021 --anim-dat pl/pl0010.dat \
    --anim-seconds 4 --anim-time 4.45 --yaw 60 --screenshot out.png
mgrr-viewer ... --record out.mp4 --seconds 10 [--orbit 60] [--fade 0.25] [--root-motion]
```

A sequence plays each motion for `--anim-seconds` (looping), then cross-fades to
the next over `--fade` s; the last one loops forever. Frames are evaluated at
absolute times, so headless output is deterministic. Root motion is ignored
(in-place) unless `--root-motion`. Window keys: Space pause, R restart.

Useful Raiden motions (pl/pl0010.dat): `pl0010_0000` idle (131 f),
`pl0010_0011` walk loop (97 f, 1.29 m, 0.8 m/s), `pl0010_0021` run loop (39 f,
6.05 m/s), `pl0010_0020` run start, `pl0010_6001` ninja-run loop (11.56 m/s).

## In the game (`mgrr-game`)

The player controller (`docs/player.md`) plays motions through the animation
map (`pl0010_animationMap.bxm`: motion, loop, blend frames, start frame,
cancel window), cross-fades with `MotionPlayer`, applies `SpeedTrack` rates,
posts `SeTrack` sounds, opens the sword trail on the blade's `AttackTrack`
window and reads the `FlagsTrack` cancel / combo windows of
`<motion>_0_seq.bxm`. Root motion (`Motion::sample_root`, bone −1) moves and
turns the character every tick, including across loop wraps; vault motions
scale it to the obstacle.

## Known gaps

* Rotation sampling follows the exe for bones (`Motion::sample`): the Euler tracks (3..5) are
  evaluated at the two integer frames around the sample time, each triple becomes a quaternion
  (X, then Y, then Z: `0x00DDB6B0` order 5) and the two are slerped the short way by the
  fraction; below 0.001 the first frame is used, above 0.999 the second (`0x00E278A0` /
  `0x00E28240`, `0x00DE21A0`). `0x00DE21A0`'s gimbal handling is ported: with the nearer end's
  pitch within 0.5° of ±90°, both pitches move out of the band by one offset, the slerp's
  result goes back to the Euler triple nearest that end and the offset comes off its pitch
  (*inferred*: the reference triple and the inner branch's sign test). The sampler's flag
  bit 0 (`0x00E24230`) means the time is a whole frame; its direct read equals sampling that
  frame, which the port does. Mirrored sets negate the Euler y and z before and after, which is the
  reflection `BoneTransform::mirrored` already applies. `Motion::sample_root` still returns
  the root's Euler angles interpolated per channel (inferred to be fine for root yaw; not
  checked against the exe). Blending between motions is quaternion-based in the exe too
  (`0x00E3C4C0`, `0x00E38CD0`).
* `0x5xx` helper/twist bones are not driven (they follow their parent rigidly);
  forearm/shoulder twist is therefore stiffer than in the game.
* No IK, foot locking, physics (hair/cloth) or facial animation; `EffectTrack`
  / `VibTrack` events are not played; mirrored animation-map entries play
  unmirrored.
* The viewer still ignores the animation map, and its `--root-motion` does
  not accumulate across loops.
