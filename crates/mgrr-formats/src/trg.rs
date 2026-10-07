//! `<phase>.trg`: a phase's trigger list (`pha/pa10.dat` → `pa10.trg`), the
//! game's scripting of sub-phases, enemy waves, radio calls, flags, camera
//! hints, … (`docs/radio.md` "Triggers").
//!
//! Loaded by `0x00C9C2B0` (one 0x3C-byte runtime trigger per record; the
//! condition factory `0x00C980D0`, ids 0..0x85; the action factory
//! `0x00C99A70`, ids 0..0x200; class names from RTTI, `Trigger::cCond*` /
//! `Trigger::cAct*`).
//!
//! ```text
//! 0x00 "TRG\0", u32 version (17), u32 trigger count
//! 0x0C triggers:
//!      u32 id, u32 repeat (-1 = re-arms after firing), u32 from flag, u32 from hash,
//!      u32 to flag, u32 to hash, f32 delay (seconds; ×60 → frames), u32 0
//!      condition block, action block
//! block: u32 size (incl. these 8 bytes), u32 type, parameters
//! ```
//! `from` / `to` name the sub-phase window the trigger is armed in
//! (`crc32(lowercase name) & 0x7FFFFFFF`, inclusive, in the phase's
//! sub-phase order: `0x00C90C40`); flag 1 marks a special name, `@all`
//! (every sub-phase). Composite conditions (Sequence 0, And 1, Or 2,
//! DisorderedSequence 7) hold `u32 count` × (block, `u32 not`); the action
//! `Array` (0x8A) holds `u32 count` × block.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// Condition ids used by the radio triggers (`0x00C980D0`).
pub mod cond {
    pub const SEQUENCE: u32 = 0x00;
    pub const AND: u32 = 0x01;
    pub const OR: u32 = 0x02;
    pub const TIME: u32 = 0x03;
    pub const AREA: u32 = 0x04;
    pub const DISORDERED_SEQUENCE: u32 = 0x07;
    pub const PHASE_JUMP: u32 = 0x0A;
    pub const ONCE: u32 = 0x0B;
    pub const TRUE: u32 = 0x0C;
    pub const ENEMY_FINISH_BY_NUMBER: u32 = 0x15;
    pub const ENEMY_COUNT_BY_NUMBER: u32 = 0x17;
    pub const IN_CAMERA: u32 = 0x19;
    pub const OUT_CAMERA: u32 = 0x1A;
    pub const ENEMY_FINISH_HP0_BY_NUMBER: u32 = 0x1B;
    pub const FLAG: u32 = 0x1F;
    pub const ENEMY_NOT_SET_BY_NUMBER: u32 = 0x24;
    pub const NOT_FLAG: u32 = 0x26;
    /// Room event (`.evn`) ended (by event number).
    pub const ROOM_EVENT_END: u32 = 0x3A;
    pub const CODEC_SEQ_END: u32 = 0x3B;
    pub const IS_NOW_BATTLE: u32 = 0x57;
    pub const RESULT_END: u32 = 0x58;
    pub const IS_CODEC: u32 = 0x6B;
    pub const IS_ANY_CODEC: u32 = 0x6C;
    pub const IS_DIFFICULTY: u32 = 0x6E;
    pub const GENERIC_FLAG: u32 = 0x73;
}

/// Action ids used by the radio triggers (`0x00C99A70`).
pub mod act {
    pub const SUBPHASE: u32 = 0x0B;
    pub const ENEMY_BY_NUMBER: u32 = 0x0E;
    pub const TELEPORT_INDEX: u32 = 0x17;
    pub const SCR_COLLISION_ON: u32 = 0x08;
    pub const SCR_COLLISION_OFF: u32 = 0x09;
    pub const BATTLE_AREA_ON: u32 = 0x92;
    pub const BATTLE_AREA_OFF: u32 = 0x93;
    pub const FLAG_ON: u32 = 0x2D;
    pub const FLAG_OFF: u32 = 0x2E;
    pub const RADIO_INFO_START: u32 = 0x44;
    pub const RADIO_INFO_END: u32 = 0x45;
    pub const TUTORIAL_START: u32 = 0x4A;
    pub const TUTORIAL_END: u32 = 0x4B;
    /// `cActRoomEvent` with the phase's `.evn` (`0x00C7F450`: not 0x3E).
    pub const PHASE_EVENT: u32 = 0x5A;
    /// `cActRoomEvent` with the room's events (`0x00C7F450`: kind 0x3E).
    pub const ROOM_EVENT: u32 = 0x3E;
    /// `cActMoviePlay` (`0x00C7FED0`): u32 event, char[] sub-phase.
    pub const MOVIE_PLAY: u32 = 0x63;
    /// `cActSceneMovie` (`0x00C7FFF0`): u32 phase, char[32] sub-phase, u32 event.
    pub const SCENE_MOVIE: u32 = 0x69;
    pub const CODEC_START: u32 = 0x70;
    pub const SET_NEXT_CODEC: u32 = 0x7D;
    pub const ARRAY: u32 = 0x8A;
    pub const CODEC_END: u32 = 0x8F;
    pub const CODEC_END_ALL: u32 = 0xA2;
    pub const CODEC_START_FOR_SKIP: u32 = 0xAA;
    pub const NO_CODEC_MENU: u32 = 0xB7;
    /// `cActGenericFlag` (`0x00C81500`): 0xAD sets generic flag `n`
    /// (1..32, `0x00C20790`), 0xAE clears it (`0x00C207B0`).
    pub const GENERIC_FLAG: u32 = 0xAD;
    pub const GENERIC_FLAG_OFF: u32 = 0xAE;
    /// `cActEnemyClearByNumber` (`0x00C193E0` → `0x00CA0B50`): every member
    /// of corps `n` (16 groups × 17 members) deleted, the corps record reset.
    pub const ENEMY_CLEAR_BY_NUMBER: u32 = 0x12;
    /// `cActCollision` (`0x00C7F330`) / `cActCollisionOff` (`0x00C7F410`):
    /// calls of the scenario region manager (`DAT_01BE9A34`, vtable
    /// `0x016632F4`) whose slots `+0x64` / `+0x68` are empty in the retail
    /// build (`0x00A6E520` returns 1, `0x00A6E530` returns): no effect.
    pub const COLLISION: u32 = 0x37;
    pub const COLLISION_OFF: u32 = 0x3C;
    /// `cActPathWayEnd` (`0x00C7F690`): only checks its data; no effect.
    pub const PATH_WAY_END: u32 = 0x49;
    /// `cActObjectivePosSet` (`0x00C80390`): objective `id` shown (bit 0 of
    /// its record `+0x1C`, `0x00C1C0D0`) or hidden, with the value `+0x18`
    /// (`0x00C1BFF0`).
    pub const OBJECTIVE_POS_SET: u32 = 0x75;
    /// `cActCameraAngle` (`0x00C7F050`): the trigger manager's camera block
    /// (`+0x650`) asks for the pitch (degrees → radians) every frame
    /// (`0x00C775F0` → camera slot 2); `CameraAngleOff` (`0x00C7F090`) keeps
    /// it 120 more frames.
    pub const CAMERA_ANGLE: u32 = 0x24;
    pub const CAMERA_ANGLE_OFF: u32 = 0x25;
    /// `cActSetUIAnimStartNone` (`0x00C806C0` → `0x00CAD360`): the UI
    /// manager's `+0xD60`; non-zero also sets `+0xD58` / `+0xD5C`.
    pub const SET_UI_ANIM_START_NONE: u32 = 0x80;
    /// `cActGameFlagOn` (`0x00C87D80`): a bit of the game flags
    /// `DAT_01BEA090` through the table `0x018AB9AC`.
    pub const GAME_FLAG_ON: u32 = 0x6C;
    /// `cActResultRecStart` (`0x00C807E0`): the results recorder starts the
    /// record named by its char[16]; `ResultRecEnd` 0x89, `ResultSetDisp` 0x4E.
    pub const RESULT_REC_START: u32 = 0x88;
    pub const RESULT_REC_END: u32 = 0x89;
    pub const RESULT_SET_DISP: u32 = 0x4E;
    /// `cActForceBattleFlag` (`0x00C7FF20` → `0x00C434A0`).
    pub const FORCE_BATTLE_FLAG: u32 = 0x64;
    /// `cActEmMsgDirectByNumber` (`0x00C88350`): char[32] message, then the
    /// corps, group and flag words (+0x28 / +0x2C / +0x30).
    pub const EM_MSG_DIRECT_BY_NUMBER: u32 = 0x8E;
}

/// `@all`: armed in every sub-phase.
pub const ALL_SUBPHASES: u32 = 0x7E09_2FEE;

/// A condition block.
#[derive(Debug, Clone, PartialEq)]
pub struct Cond {
    pub kind: u32,
    /// Parameter words (composites: empty).
    pub params: Vec<u32>,
    /// Composites: (sub-condition, negated).
    pub children: Vec<(Cond, bool)>,
}

/// An action block.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub kind: u32,
    pub params: Vec<u32>,
    /// `Array`: the actions in order.
    pub children: Vec<Action>,
}

/// Bytes of a block's parameters as a NUL-terminated string (names of
/// sub-phases, codec sequences, messages).
pub fn param_str(params: &[u32]) -> String {
    let mut b = Vec::with_capacity(params.len() * 4);
    for p in params {
        b.extend_from_slice(&p.to_le_bytes());
    }
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).into_owned()
}

impl Cond {
    pub fn name(&self) -> &'static str {
        condition_name(self.kind)
    }
    pub fn text(&self) -> String {
        param_str(&self.params)
    }
    pub fn param(&self, i: usize) -> u32 {
        self.params.get(i).copied().unwrap_or(0)
    }
    pub fn param_f32(&self, i: usize) -> f32 {
        f32::from_bits(self.param(i))
    }
}

impl Action {
    pub fn name(&self) -> &'static str {
        action_name(self.kind)
    }
    pub fn text(&self) -> String {
        param_str(&self.params)
    }
    pub fn param(&self, i: usize) -> u32 {
        self.params.get(i).copied().unwrap_or(0)
    }
    /// The action and its `Array` children, depth first.
    pub fn flatten(&self) -> Vec<&Action> {
        if self.kind == act::ARRAY {
            self.children.iter().flat_map(|c| c.flatten()).collect()
        } else {
            vec![self]
        }
    }
}

/// One trigger.
#[derive(Debug, Clone, PartialEq)]
pub struct Trigger {
    pub id: u32,
    /// Raw `+4`: −1 re-arms the trigger after it fired (*inferred* from the
    /// data: the alternating "Get to the limo" hints).
    pub repeat: bool,
    /// (flag, hash) of the first and last sub-phase the trigger is armed in.
    pub from: (u32, u32),
    pub to: (u32, u32),
    /// Seconds between the condition holding and the action (×60 frames,
    /// `0x00C9C2B0`).
    pub delay: f32,
    pub cond: Cond,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trg {
    pub version: u32,
    pub triggers: Vec<Trigger>,
}

fn words(b: &[u8]) -> Vec<u32> {
    b.as_chunks::<4>().0.iter().map(|w| LE::read_u32(w)).collect()
}

fn cond_block(d: &[u8], at: usize, depth: u32) -> Result<(Cond, usize)> {
    if depth > 16 {
        return Err(Error::Invalid("trg: conditions nested too deep".into()));
    }
    let h = slice(d, at, 8)?;
    let (size, kind) = (LE::read_u32(h) as usize, LE::read_u32(&h[4..]));
    if size < 8 {
        return Err(Error::Invalid(format!("trg: condition block of {size} bytes at {at:#x}")));
    }
    let body = slice(d, at + 8, size - 8)?;
    let mut c = Cond { kind, params: Vec::new(), children: Vec::new() };
    if matches!(kind, cond::SEQUENCE | cond::AND | cond::OR | cond::DISORDERED_SEQUENCE) {
        let n = LE::read_u32(slice(body, 0, 4)?) as usize;
        let mut p = 4;
        for _ in 0..n {
            let (child, used) = cond_block(body, p, depth + 1)?;
            p += used;
            let not = LE::read_u32(slice(body, p, 4)?);
            p += 4;
            c.children.push((child, not == 1));
        }
        if p != body.len() {
            return Err(Error::Invalid(format!("trg: composite condition at {at:#x}: {p} of {} bytes", body.len())));
        }
    } else {
        c.params = words(body);
    }
    Ok((c, size))
}

fn action_block(d: &[u8], at: usize, depth: u32) -> Result<(Action, usize)> {
    if depth > 16 {
        return Err(Error::Invalid("trg: actions nested too deep".into()));
    }
    let h = slice(d, at, 8)?;
    let (size, kind) = (LE::read_u32(h) as usize, LE::read_u32(&h[4..]));
    if size < 8 {
        return Err(Error::Invalid(format!("trg: action block of {size} bytes at {at:#x}")));
    }
    let body = slice(d, at + 8, size - 8)?;
    let mut a = Action { kind, params: Vec::new(), children: Vec::new() };
    if kind == act::ARRAY {
        let n = LE::read_u32(slice(body, 0, 4)?) as usize;
        let mut p = 4;
        for _ in 0..n {
            let (child, used) = action_block(body, p, depth + 1)?;
            p += used;
            a.children.push(child);
        }
        if p != body.len() {
            return Err(Error::Invalid(format!("trg: action array at {at:#x}: {p} of {} bytes", body.len())));
        }
    } else {
        a.params = words(body);
    }
    Ok((a, size))
}

impl Trg {
    pub fn parse(d: &[u8]) -> Result<Trg> {
        check_magic(d, b"TRG\0", "TRG")?;
        let h = slice(d, 0, 12)?;
        let version = LE::read_u32(&h[4..]);
        let n = LE::read_u32(&h[8..]) as usize;
        let mut p = 12;
        let mut triggers = Vec::with_capacity(n);
        // Version 15 (a few test / VR phases) names the window's sub-phases
        // with `char[32]` strings (hashed at load, `0x00C9C080`: a leading
        // `&` or `@` marks a special name) and has no trailing word.
        // Version 16 has the hashes but no trailing word.
        let named = version < 16;
        let head = match version {
            0..=15 => 76,
            16 => 28,
            _ => 32,
        };
        let name = |b: &[u8]| -> (u32, u32) {
            let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            let s = String::from_utf8_lossy(&b[..end]);
            (u32::from(s.starts_with('&') || s.starts_with('@')), if s.is_empty() { 0 } else { crate::mcd::label_hash(&s) })
        };
        for _ in 0..n {
            let h = slice(d, p, head)?;
            let (id, repeat) = (LE::read_u32(h), LE::read_u32(&h[4..]) == u32::MAX);
            let (from, to, delay) = if named {
                (name(&h[8..40]), name(&h[40..72]), LE::read_f32(&h[72..]))
            } else {
                ((LE::read_u32(&h[8..]), LE::read_u32(&h[12..])), (LE::read_u32(&h[16..]), LE::read_u32(&h[20..])), LE::read_f32(&h[24..]))
            };
            let (cond, cs) = cond_block(d, p + head, 0)?;
            let (action, asz) = action_block(d, p + head + cs, 0)?;
            triggers.push(Trigger { id, repeat, from, to, delay, cond, action });
            p += head + cs + asz;
        }
        if p != d.len() {
            return Err(Error::Invalid(format!("trg: {p} of {} bytes consumed", d.len())));
        }
        Ok(Trg { version, triggers })
    }
}

/// `Trigger::cCond*` class of a condition id (`0x00C980D0`'s jump table).
pub fn condition_name(id: u32) -> &'static str {
    const N: [&str; 0x86] = [
        "Sequence", "And", "Or", "Time", "Area", "AreaGroup", "AreaEm", "DisorderedSequence", "StartAnimation", "EndAnimation",
        "PhaseJump", "Once", "True", "IsDoorOpen", "PlayerEngGaugeFull", "IsScrMeshOn", "IsScrMeshOff", "IsScrCollisionOn", "AreaOut",
        "AreaGroupOut", "AreaEmOut", "EnemyFinishByNumber", "EnemyFinishByName", "EnemyCountByNumber", "EnemyCountByName", "InCamera",
        "OutCamera", "EnemyFinishHP0ByNumber", "EnemyFinishHP0ByName", "EnemyCountHP0ByNumber", "EnemyCountHP0ByName", "Flag",
        "IsSubstage", "PastSubstage", "NowPastSubstage", "PlayerHpGaugeFull", "EnemyNotSetByNumber", "EnemyNotSetByName", "NotFlag",
        "IsDoorClose", "PlayerHpGaugeState", "ChainBreak", "PlayerDie", "RoomEvent", "RoomEventEnd", "BehaviorInstruction",
        "Conversation", "ResultFollowMove", "IsLoadRoom", "HackStart", "PlayerEnergyGaugeState", "IsEndPlayMovie", "Gimmick",
        "IsFileExist", "IsNotFileExist", "GameFlag", "NotGameFlag", "?", "RoomEventEnd", "CodecSeqEnd",
        "EnemyEntityCountByNumber", "EnemyEntityCountByName", "EnemyEntityCountHP0ByNumber", "EnemyEntityCountHP0ByName",
        "RoomEventNotEnd", "EnemyGroupFinishByNumber", "EnemyGroupFinishByNumber", "EnemyGroupFinishByName",
        "EnemyGroupFinishHP0ByNumber", "EnemyGroupFinishHP0ByName", "EnemyGroupNotSetByNumber", "EnemyGroupNotSetByName",
        "IsUIAnimEnd", "EnemyGroupCountByNumber", "EnemyGroupCountByName", "EnemyGroupEntityCountByNumber",
        "EnemyGroupEntityCountByName", "EnemyGroupCountHP0ByNumber", "EnemyGroupCountHP0ByName", "EnemyGroupEntityCountHP0ByNumber",
        "EnemyGroupEntityCountHP0ByName", "StaFlag", "NotStaFlag", "StpFlag", "NotStpFlag", "HasItem", "HasNotItem", "IsNowBattle",
        "ResultEnd", "HostageSaved", "LineInfraredHit", "IsBattleAreaOn", "EnemyFinishDebrisByNumber", "EnemyFinishDebrisByName",
        "EnemyGroupFinishDebrisByNumber", "EnemyGroupFinishDebrisByName", "IsAnimPlay", "TimeSta", "EnemyFinishCompByNumber",
        "EnemyFinishCompByName", "EnemyFinishHPCompByNumber", "EnemyFinishHPCompByName", "EnemyFinishDebrisCompByNumber",
        "EnemyFinishDebrisCompByName", "IsEndAntiqueScroll", "IsNowVRMission", "VrEnemyGroupFinishByNumber", "IsCodec", "IsAnyCodec",
        "ResetSequence", "IsDifficulty", "IsZangeki", "IsFade", "IsFadeEnd", "IsRipperMode", "GenericFlag",
        "EnemyGroupIsCautionLevelByNumber", "EnemyGroupIsCautionLevelByNumber", "EnemyIsCautionLevelByNumber", "ScenarioArea",
        "ScenarioAreaGroup", "ScenarioAreaEm", "ScenarioAreaOut", "ScenarioAreaGroupOut", "ScenarioAreaEmOut", "AreaPlCam",
        "AreaPlCamOut", "Gimmick", "CodecSeqEnd", "KgkArea", "FlagDlc2", "NotFlagDlc2", "FlagDlc3", "NotFlagDlc3",
    ];
    N.get(id as usize).copied().unwrap_or("?")
}

/// `Trigger::cAct*` class of an action id (`0x00C99A70`: the id indexes the
/// byte table `0x00C9BA90` whose entry picks the case; several ids share a
/// class, e.g. 0xAD / 0xAE `GenericFlag`).
pub fn action_name(id: u32) -> &'static str {
    const N: [&str; 192] = [
        "?", "Camera", "TeleportExplicit", "StaFlagOn", "Terminate", "DoorOpen", "CamOff", "Animation",
        "ScrCollisionOn", "ScrCollisionOff", "SoftEvent", "Subphase", "Phase", "Boss", "EnemyByNumber",
        "EnemyByName", "EnemyRetreatByNumber", "EnemyRetreatByName", "EnemyClearByNumber", "Effect",
        "Result", "EnemyByNumberForce", "EnemyByNameForce", "TeleportIndex", "EnemyClearByName", "TurnOff",
        "SE", "Funcall", "?", "FollowPath", "AnimationOrigin", "CameraDistance", "?", "CameraDistanceOff",
        "CameraFocusOff", "CameraFocus", "CameraAngle", "CameraAngleOff", "PhaseSubphase", "DoorClose", "?",
        "DebugMessage", "Stage", "Substage", "Text", "FlagOn", "FlagOff", "LoadRoom", "UnloadRoom",
        "TextOut", "?", "PosIndex", "EmMsg", "Scene", "EmMsgDirect", "Collision", "Bgm", "BgmSimple",
        "SESimple", "Sound", "CollisionOff", "SeEntity", "RoomEvent", "EffectRoom", "PlayerDie", "EnemyMove",
        "ReqBehaviorInstruction", "RaderMap", "RadioInfoStart", "RadioInfoEnd", "ConversationStart",
        "ConversationEnd", "PathWayStart", "PathWayEnd", "TutorialStart", "TutorialEnd", "AreaBarrierOff",
        "?", "ResultSetDisp", "?", "EmAnimation", "PlAnimation", "Task", "ResultSetEndDisp",
        "PlayerDeadDemo", "HackEnd", "CamFlag", "?", "?", "ObjAttach", "RoomEvent", "QTEButtonDisp",
        "EnemyRequestEnd", "EnemyRequestEndByName", "EnemyRequestEndBySubPhase", "EnemyRequestEndAll",
        "EnemyRequest", "EnemyRequestByName", "EnemyRequestBySubPhase", "MoviePlay", "ForceBattleFlag",
        "GimmickEnable", "FileRead", "FileRelease", "EnemyFirstRequestEnd", "SceneMovie", "StopObjectType",
        "MvObjectType", "GameFlagOn", "GameFlagOff", "SendSignal", "SendSignalContext", "CodecStart",
        "ObjMeshTrans", "PlayerEffectOn", "PlayerEffectOff", "QTEButtonDispOff", "ObjectivePosSet",
        "EnemyGroupByNumber", "?", "JammingDispStart", "JammingDispEnd", "ReqGpBehaviorInstruction",
        "StaFlagOff", "UIAnimStart", "SetNextCodec", "StpFlagOff", "StpFlagOn", "SetUIAnimStartNone",
        "SetGameoverNormalFlag", "ScrMeshOn", "ScrMeshOff", "VmPlay", "ItemGet", "ActionMessageStart",
        "ActionMessageFlagClear", "ResultRecStart", "ResultRecEnd", "?", "EffectRoomLoop",
        "EffectRoomLoopOff", "MesDispOffSkip", "EmMsgDirectByNumber", "CodecEnd", "AntiqScrMove",
        "AntiqScrReqEnd", "BattleAreaOn", "BattleAreaOff", "?", "EmAnimationByNumber", "?", "ObjectDisp",
        "DoorLock", "ObjectCollision", "VrComplete", "VrMistake", "GimmickFinish", "GimmickRevert",
        "EnemyHide", "EnemyAppear", "GimmickRevivalCancel", "EffectOff", "CodecEndAll", "VrGoalPoint",
        "Fade", "ScrMeshOnAll", "ScrMeshOffAll", "DoorDispOn", "DoorDispOff", "AddExp", "CodecStartForSkip",
        "ItemDelInstallation", "ItemDelDropAll", "GenericFlag", "GenericFlag", "EnemyAppearResetPosByNumber",
        "EnemyGroupAppearResetPosByNumber", "EnemyDestroyByNumber", "ReqVrStart", "PlayerMaxHp",
        "PlayerMaxDryCell", "SeObject", "ItemOnOff", "NoCodecMenu", "VrTimerStop", "CamFocusLock",
        "CamFocusLockOff", "PlKgkPos", "VrBm6000On", "VrBm6000Off", "FlagOnDlc2", "FlagOffDlc2",
    ];
    N.get(id as usize).copied().unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(kind: u32, params: &[u32]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&((8 + params.len() * 4) as u32).to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        for p in params {
            b.extend_from_slice(&p.to_le_bytes());
        }
        b
    }

    /// One trigger: And(Flag 0x2C, not Flag 0x14) → CodecStart "pa15_011".
    #[test]
    fn parse_synthetic() {
        let mut d = b"TRG\0".to_vec();
        for v in [17u32, 1] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let h = crate::mcd::label_hash("btl_ray01");
        for v in [17u32, 0, 0, h, 0, h, 0.5f32.to_bits(), 0] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let mut and_body = 2u32.to_le_bytes().to_vec();
        and_body.extend(block(cond::FLAG, &[0x2C]));
        and_body.extend(0u32.to_le_bytes());
        and_body.extend(block(cond::FLAG, &[0x14]));
        and_body.extend(1u32.to_le_bytes());
        d.extend(((8 + and_body.len()) as u32).to_le_bytes());
        d.extend(cond::AND.to_le_bytes());
        d.extend(and_body);
        let mut name = [0u32; 4];
        for (i, c) in b"pa15_011".as_chunks::<4>().0.iter().enumerate() {
            name[i] = u32::from_le_bytes(*c);
        }
        d.extend(block(act::CODEC_START, &name));
        let t = Trg::parse(&d).unwrap();
        let tr = &t.triggers[0];
        assert_eq!(tr.delay, 0.5);
        assert_eq!(tr.cond.children.len(), 2);
        assert!(tr.cond.children[1].1);
        assert_eq!(tr.action.text(), "pa15_011");
        assert_eq!(tr.action.name(), "CodecStart");
    }
}
