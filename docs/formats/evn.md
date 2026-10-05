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
| Move (`MoveSeq`) | `0x00E73540`: `Flag`, `PosAct`, `PosInterAct`, `PosInterAccType`, `PosInterAccRate`, `PosInterDisplaceRate`, `ScaleAct`, `MotionAct`, `NullAct`, `HideAct`, `SequenceAct`, `CollisionAct`, `CollisionType`, `MotResourceKind`, `MotResourceNo`, `MotObjId`, `MotionNo` / `MotionNo0..3`, `SequenceNo`, `InterFrame`, `StartFrame`, `MotionSpeed`, `CollisionNo`, `EventRno`, `PosObjId`, `PosSubNo`, `Pos`, `Rot`, `Scale`, `BlendPos`, `BlendRate` |
| Effect | `0x00E73020`: `EffAct`, `PartsAct`, `RateAct`, `SstAct`, `CombineAct`, `EffResourceKind`, `EffCode`, `MotSeqAct`, `EffModeAct`, `VanishTime`, `Flag`, `EffPartsNo`, `EffResourceNo`, `EffEstId`, `SstRoomNo`, `SstAreaNo` |
| Se | `0x00E73B80`: `SeEventId0` (Wwise id), `PartsNo`, `Flag`, `MotSeqAct`, `ListenerPresetNo`, `ListenerPresetFadeFrame` |
| Bgm | `BgmEventId0` (`0x00E88650`) |
| Control | `0x00E6DE90` / `0x00E6DDA0`: `UnionType` (0 state, 4 custom), `ProgressAct`, `SkipSettingAct`, `PlayableAct`, `CustomFlagAct`, `CustomFlag`, `CustomParamType`, `CustomParamIntArg0..3`, `CustomParamStrArg0..3` (32 chars), `EventSlowAct` / `Type`, `SetSlow{Act,Type,FadeLength,RateBegin,RateEnd}` |
| Graphic | `0x00E6E4A0`: `RateEaseAct`, `RateEaseFrame` |
| ModelControl | `Type`, `OnFlag[4]`, `OffFlag[4]` |
| Vib (movies too) | pad vibration |

Motion names are `"%s_%04x"` of the motion object's name and the motion
number (`0x00E6F8E0`): `pl0010` + `0xA010` → `pl0010_a010`.
