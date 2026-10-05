# EVN — in-engine events (`.evn`)

Parser: `crates/mgrr-formats/src/evn.rs` (`Event`, `Seq`, `phase_events`).
Player: `crates/mgrr-game/src/cutscene.rs`, camera `event_camera.rs`
(`docs/cutscenes.md`). Test: `cargo test -p mgrr-formats --test events --
--include-ignored` — **53 / 53** scene events (`event/ev*.evn`) and **259 /
259** phase / room events (`<name>.evn` inside `pha/` and room DATs) parse,
3,299 commands.

## Where

| Kind | File | Loaded by |
|---|---|---|
| scene event (movie or in-engine) | `event/ev%04x.evn` (+ `.evt`) | `0x00E77000`; for movies only `CutList` / `BgmSeq` / `VibSeq` |
| phase event | `pha/<phase>.dat` → `<phase>.evn` → `ev%04x.evn` | `Event::ReadUnitPhase`; `cActRoomEvent` action 0x5A |
| room event | room DAT → `<room>.evn` → `ev%04x.evn` | `Event::ReadUnitRoom`; action 0x3E |

## Members (a DAT of `XML\0` binary XML)

| Member | Content (reader) |
|---|---|
| `CutList.bxm` | `<lib MotionRate PlayRate DataRate><Cut CutNo FrameNum/>` — frames per cut (60 Hz) |
| `CameraList.bxm` | camera sub-numbers |
| `ObjList.bxm` | objects (`0x00E6D070`): `ObjId` (`pl0010`, `em020a`, `ba0053`, …), `SubNo`, `AttachType`, `HasParent` (+ `ParentId` / `ParentSubNo` / `AttachSubNo`), `CreateType`, `ReleaseType`, `CreateArgs[4]`, `ReleaseArgs[4]`, `Identifier` |
| `StateData.bxm` | (`0x00E6EE60`) `ProgressFrameRateType`, `MotionFrameRateType`, `GraphicMode`, `DrawFrameRateType`, `VariableFrameType`, `EndCameraInterFrame`, `EndCameraResetPattern`, `SettingParamIntArgs[4]` |
| `ev%04x_<Kind>Seq.seq` | `<SeqRoot HeaderFlag HeaderFps SeqNum><Seq …/>` commands |
| `ev%04x_00.gad` | the event's lighting / filter (GAD) |
| `<phase>ev%04x.eff` | the event's effect pack |

Every command starts with the launch header (`0x00E6EC80`): `LaunchId`
(object id: `prefix << 16 | number`, `pl` 1, `em` 2, `ba` 0xF; `0x7F0000` =
the event itself), `LaunchSubNo`, `LaunchCutNo`, `LaunchFrame` (60 Hz frame in
the cut), `LaunchFrameDeicmal` (sic), `LaunchFlag`, `LaunchSkipAct`,
`LaunchPassAct`, `LaunchLength`.

| Kind (class) | Fields (reader) |
|---|---|
| Camera (`CameraSeq`, 0x7C bytes) | `0x00E72A90`: `CommonFlag` +0x18, `Type` +0x1C (0 fixed, 1 motion, 2 start view, 3 / 4 game camera), `InterType` +0x1D, `AccType` +0x1E, `InterTarget` +0x1F, `KeepFrame` +0x20, `InterFrame` +0x22, `AccRate` +0x24, `DisplaceRate` +0x28, `JiggleSpeed` +0x30, `HandJiggleRate` +0x34, `RollJiggleRate` +0x38; fixed (`0x00E6D7C0`): `Flag`, `Pos`, `Target`, `Roll`, `Fovy` (radians, used with `Flag` bit 0), `PosParentType` / `TargetParentType`, `PosParent{Id,SubNo,PartsNo}`, `TargetParent{…}`; motion (`0x00E6D9E0`): `MotResourceKind`, `MotResourceNo`, `MotObjId`, `MotionNo`, `StartFrame`, `ParentId`, `ParentSubNo` |
| Move (`MoveSeq`, 0x94 bytes) | `0x00E73540`: +0x18 `Flag` (bit 0 motion from the resource / launch object's name, bit 1 `MotObjId`'s name, bit 2 clears motion flag `0x8000000`, bit 3 motion flag `0x40`, bit 4 `EventRno`, bit 5 `+0x340`), +0x1C `PosAct` (1 pos + rot, 2 pos, 3 rot, 4 rot from the object, 5 the start place, 6 `PosObjId`'s), +0x1D `PosInterAct` (1 linear, 2 spline), +0x1E `PosInterAccType`, +0x1F `ScaleAct`, +0x20 `MotionAct` (1 / 4 / 6 / 7 / 8 play, 2 speed, 3 release, 4 / 5 layer), +0x21 `NullAct`, +0x22 `HideAct` (1 hide, 2 show), +0x23 `SequenceAct`, +0x24 `CollisionAct` (1 on, 2 off), +0x25 `CollisionType`, +0x26 `MotResourceKind`, +0x28 `MotResourceNo`, +0x2C `MotObjId`, +0x30 `MotionNo` / `MotionNo0..3` (u16), +0x38 `BlendPos` (12 bytes), +0x44 `BlendRate` (3), +0x48 `SequenceNo`, +0x4C `InterFrame`, +0x50 `StartFrame`, +0x54 `MotionSpeed`, +0x58 `PosInterAccRate`, +0x5C `PosInterDisplaceRate`, +0x60 `CollisionNo`, +0x64 `EventRno`, +0x68 `PosObjId`, +0x6C `PosSubNo`, +0x70 `Pos`, +0x7C `Rot` (only y used), +0x88 `Scale` (x used) |
| Effect (0x3C bytes) | `0x00E73020`: +0x18 `EffAct` (1 start, 2 end), +0x19 `PartsAct`, +0x1A `RateAct`, +0x1B `SstAct` (1 on, 2 off, 3 reset), +0x1C `CombineAct`, +0x1D `EffResourceKind` (0 / 3 the event's, 1 / 2 / 4 by number), +0x1E `EffCode` (slot 0..31), +0x1F `MotSeqAct`, +0x20 `EffModeAct`, +0x22 `VanishTime`, +0x24 `SstAreaNo`, +0x28 `Flag`, +0x2C `EffPartsNo`, +0x30 `EffResourceNo`, +0x34 `EffEstId`, +0x38 `SstRoomNo` |
| Se (0x28 bytes) | `0x00E73B80`: +0x18 `SeEventId0` (Wwise id), +0x1C `PartsNo`, +0x20 `Flag` (bit 0 listener preset), +0x24 `MotSeqAct`, +0x25 `ListenerPresetNo`, +0x26 `ListenerPresetFadeFrame` |
| Bgm (0x1C bytes) | `BgmEventId0` (`0x00E88650`) |
| Control (0xC0 bytes) | `0x00E6DE90` / `0x00E6DDA0` / `0x00E6DBD0`: `UnionType` (0 state, 1 slow, 2 cut jump, 3, 4 custom, 5), state: +0x1C `ProgressAct`, +0x1D `SkipSettingAct`, +0x1E `PlayableAct` (1 playable, 2 locked), +0x1F `CustomFlagAct`, +0x20 `CustomFlag`; custom: +0x1C `CustomParamType`, `CustomParamIntArg0..3` (+0x20..), `CustomParamStrArg0..3` (+0x40.., 32 chars); slow: `EventSlowAct` / `Type`, `SetSlow{Act,Type,FadeLength,RateBegin,RateEnd}` |
| Graphic (0x38 bytes) | `UnionType` 0 (`0x00E6E4A0`): +0x1C `RateEaseAct` (1 in, 2 out), +0x1E `RateEaseFrame`; 1 focus (`0x00E6E510`: `SetAct`, `InterTarget`, `FocusPosition`, `FocusObjId` / `SubNo` / `PartsNo`); 2 fade (`0x00E6E620`): +0x1C `SetAct`, +0x1D `FadeFlag`, +0x1E `FadeTime`, +0x20 `BeginColor`, +0x24 `EndColor` (bytes A, R, G, B); `PatternAct` / `PatternNo` (`0x00E6E9D0`), `Culling` (`0x00E6EA40`) |
| ModelControl (0x3C bytes) | `0x00E68CC0`: +0x18 `Type` (0..3), +0x1C `OnFlag[4]`, +0x2C `OffFlag[4]` (128 mesh bits each), `MeshNo` |
| Vib (0x3C bytes; movies too) | `0x00E6EFC0`: `PatternAct` / `PatternNo`, +0x19 `LoopTimes`, +0x1C `AttackTime`, +0x1E `HoldTime`, +0x20 `ReleaseTime` (frames), +0x24 / +0x28 `AttackForceL` / `R`, +0x2C / +0x30 `HoldForceL` / `R`, +0x34 / +0x38 `ReleaseForceL` / `R` |
| Actor / Scr / Ui | holders exist (`SeqDataHolderType<Event::ActorSeq>` …); no R-00 event has them |

Record header (`0x00E6EC80`, every kind): +0x0 `LaunchId`, +0x4
`LaunchSubNo`, +0x8 the object's index in `ObjList` (resolved at load,
`0x00E8B2D0`), +0xA `LaunchCutNo`, +0xC `LaunchFrame`, +0xE
`LaunchFrameDeicmal`, +0x10 `LaunchFlag` (bit 31 = invalid record, bit 0
done), +0x14 `LaunchSkipAct` (2 not while skipping, 3 only while
skipping), +0x15 `LaunchPassAct`, +0x16 `LaunchLength`. Records are sorted
by time at load (comb sort, `0x00E8AFD0`).

Motion names are `"%s_%04x"` of the motion object's name and the motion
number (`0x00E6F8E0`): `pl0010` + `0xA010` → `pl0010_a010`.
