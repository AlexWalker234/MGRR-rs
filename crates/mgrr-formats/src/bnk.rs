//! Audiokinetic Wwise SoundBanks (`.bnk`), bank version 72 (and 70) (Wwise 2012.x) as
//! shipped with MGR:R. Banks are loose (`GameData/sound/Init.bnk`, `bgm/*.bnk`)
//! or members of object DATs (`pl/pl0010.dat` → `pl0010.bnk`).
//!
//! A bank is a list of chunks (`tag[4]`, LE u32 size, body):
//! * `BKHD` version, bank id, language id, feedback flag
//! * `DIDX` media index: (wem id, offset into `DATA`, size) × n
//! * `DATA` embedded `.wem` files
//! * `HIRC` the sound-structure hierarchy: events → actions → sounds /
//!   containers, plus attenuations, buses, states, ...
//! * `STID` bank id → name table (in banks that reference other banks)
//!
//! Field layouts follow the v72 branches of wwiser's reverse-engineered
//! description (bnnm/wwiser), confirmed by parsing every bank in the install
//! with every object consumed byte-exactly (`tests/sound.rs`). See
//! `docs/formats/bnk.md`.

use crate::error::{check_magic, slice, Error, Result};
use byteorder::{ByteOrder, LittleEndian as LE};

/// The newest bank version this parser understands (Wwise 2012.x). A few
/// object banks (`ba0011` ...) are version 70, which has the same layout.
pub const BANK_VERSION: u32 = 72;

/// HIRC object type ids (v72).
pub mod hirc_type {
    pub const STATE: u8 = 1;
    pub const SOUND: u8 = 2;
    pub const ACTION: u8 = 3;
    pub const EVENT: u8 = 4;
    pub const RANSEQ: u8 = 5;
    pub const SWITCH: u8 = 6;
    pub const ACTOR_MIXER: u8 = 7;
    pub const BUS: u8 = 8;
    pub const LAYER: u8 = 9;
    pub const MUSIC_SEGMENT: u8 = 10;
    pub const MUSIC_TRACK: u8 = 11;
    pub const MUSIC_SWITCH: u8 = 12;
    pub const MUSIC_RANSEQ: u8 = 13;
    pub const ATTENUATION: u8 = 14;
    pub const DIALOGUE_EVENT: u8 = 15;
    pub const FX_SHARESET: u8 = 18;
    pub const FX_CUSTOM: u8 = 19;
    pub const AUX_BUS: u8 = 20;
}

/// Property ids of the v72 `AkPropBundle` (`AkPropID`).
pub mod prop {
    pub const VOLUME: u8 = 0x00;
    pub const LFE: u8 = 0x01;
    pub const PITCH: u8 = 0x02;
    pub const LPF: u8 = 0x03;
    pub const BUS_VOLUME: u8 = 0x04;
    pub const PRIORITY: u8 = 0x05;
    pub const PRIORITY_DISTANCE_OFFSET: u8 = 0x06;
    pub const LOOP: u8 = 0x07;
    pub const MUTE_RATIO: u8 = 0x0A;
    pub const PAN_LR: u8 = 0x0B;
    pub const PAN_FR: u8 = 0x0C;
    pub const CENTER_PCT: u8 = 0x0D;
    pub const DELAY_TIME: u8 = 0x0E;
    pub const TRANSITION_TIME: u8 = 0x0F;
    pub const PROBABILITY: u8 = 0x10;
    pub const GAME_AUX_SEND_VOLUME: u8 = 0x16;
    pub const OUTPUT_BUS_VOLUME: u8 = 0x17;
    pub const INITIAL_DELAY: u8 = 0x19;

    /// Properties whose 32-bit value is an integer, not an f32.
    pub fn is_int(id: u8) -> bool {
        matches!(id, PRIORITY | LOOP | DELAY_TIME | TRANSITION_TIME | INITIAL_DELAY)
    }
}

/// Codec plugin ids (`ulPluginID` of a sound source).
pub mod codec {
    pub const PCM: u32 = 0x0001_0001;
    pub const ADPCM: u32 = 0x0002_0001;
    pub const XMA: u32 = 0x0003_0001;
    pub const VORBIS: u32 = 0x0004_0001;
}

/// Little-endian cursor over one HIRC object or chunk body.
struct Rd<'a> {
    b: &'a [u8],
    o: usize,
}

impl<'a> Rd<'a> {
    fn new(b: &'a [u8]) -> Self {
        Rd { b, o: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = slice(self.b, self.o, n)?;
        self.o += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(LE::read_u16(self.take(2)?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(LE::read_u32(self.take(4)?))
    }
    fn i16(&mut self) -> Result<i16> {
        Ok(LE::read_i16(self.take(2)?))
    }
    fn i32(&mut self) -> Result<i32> {
        Ok(LE::read_i32(self.take(4)?))
    }
    fn f32(&mut self) -> Result<f32> {
        Ok(LE::read_f32(self.take(4)?))
    }
    fn rest(&mut self) -> &'a [u8] {
        let r = self.b.get(self.o..).unwrap_or(&[]);
        self.o = self.b.len();
        r
    }
    fn ids(&mut self, n: usize) -> Result<Vec<u32>> {
        (0..n).map(|_| self.u32()).collect()
    }
}

#[derive(Debug, Clone)]
pub struct BankHeader {
    pub version: u32,
    pub id: u32,
    pub language: u32,
    pub feedback: u32,
}

/// One `DIDX` entry: an embedded `.wem` in the `DATA` chunk.
#[derive(Debug, Clone, Copy)]
pub struct MediaEntry {
    pub id: u32,
    pub offset: u32,
    pub size: u32,
}

/// A single property (`AkPropBundle` entry), raw 32-bit value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prop {
    pub id: u8,
    pub raw: u32,
}

impl Prop {
    pub fn f32(&self) -> f32 {
        if prop::is_int(self.id) {
            self.raw as i32 as f32
        } else {
            f32::from_bits(self.raw)
        }
    }
}

/// A randomised property range (`RANGED_MODIFIERS`): the value is offset by a
/// uniform random number in `min..=max` each time the node plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RangedProp {
    pub id: u8,
    pub min: f32,
    pub max: f32,
}

/// One point of an RTPC / attenuation curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurvePoint {
    pub from: f32,
    pub to: f32,
    /// `AkCurveInterpolation` towards the next point: 0 Log3, 1 Sine, 2 Log1,
    /// 3 InvSCurve, 4 Linear, 5 SCurve, 6 Exp1, 7 SineRecip, 8 Exp3, 9 Constant.
    pub interp: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Curve {
    /// `AkCurveScaling`: 0 none, 1 dB_255, 2 dB_96_3, 3 frequency, 4 dB_96_3 (no check).
    pub scaling: u8,
    pub points: Vec<CurvePoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rtpc {
    pub rtpc_id: u32,
    pub param_id: u32,
    pub curve_id: u32,
    pub curve: Curve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateGroup {
    pub group_id: u32,
    pub sync_type: u8,
    /// (state id, state instance id)
    pub states: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Positioning3d {
    /// `AkPositioningType`: 2 = 3D user-defined (path automation), 3 = 3D game-defined.
    pub kind: u32,
    pub attenuation_id: u32,
    pub spatialized: bool,
    /// Game-defined only: `bIsDynamic`.
    pub dynamic: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Positioning {
    /// The node defines its own positioning (else inherits from its parent).
    pub override_parent: bool,
    pub three_d: Option<Positioning3d>,
    pub panner_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AdvSettings {
    pub virtual_queue: u8,
    pub kill_newest: bool,
    pub use_virtual: bool,
    pub max_instances: u16,
    pub global_limit: bool,
    pub below_threshold: u8,
    pub max_instances_override_parent: bool,
    pub virtual_override_parent: bool,
}

/// `NodeBaseParams`: what every sound-structure node (sound, containers,
/// actor-mixer) carries.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeBase {
    pub override_parent_fx: bool,
    /// (fx index, fx id) of the inserted effects.
    pub fx: Vec<(u8, u32)>,
    pub override_bus: u32,
    pub parent: u32,
    pub props: Vec<Prop>,
    pub ranged: Vec<RangedProp>,
    pub positioning: Positioning,
    /// (override game aux, use game aux, override user aux, aux bus ids)
    pub aux: (bool, bool, bool, Vec<u32>),
    pub adv: AdvSettings,
    pub state_groups: Vec<StateGroup>,
    pub rtpcs: Vec<Rtpc>,
}

impl NodeBase {
    pub fn prop(&self, id: u8) -> Option<f32> {
        self.props.iter().find(|p| p.id == id).map(Prop::f32)
    }
    pub fn range(&self, id: u8) -> Option<(f32, f32)> {
        self.ranged.iter().find(|p| p.id == id).map(|p| (p.min, p.max))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub plugin: u32,
    /// 0 = in this bank's `DATA`, 1 = streamed (`sound/stream*.cpk`),
    /// 2 = prefetch (head in the bank, rest streamed).
    pub stream_type: u32,
    pub source_id: u32,
    /// Bank id (embedded) or stream file id.
    pub file_id: u32,
    pub file_offset: u32,
    pub in_memory_size: u32,
    pub source_bits: u8,
    pub plugin_params: Vec<u8>,
    pub node: NodeBase,
}

impl Sound {
    pub fn is_language_specific(&self) -> bool {
        self.source_bits & 1 != 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RanSeqCntr {
    pub node: NodeBase,
    /// 0 = infinite, 1 = play once.
    pub loop_count: u16,
    pub transition_time: f32,
    pub transition_time_min: f32,
    pub transition_time_max: f32,
    pub avoid_repeat_count: u16,
    pub transition_mode: u8,
    /// 0 = normal (weighted random with repeat avoidance), 1 = shuffle.
    pub random_mode: u8,
    /// 0 = random, 1 = sequence. (Inferred from the data: 99 % of MGR:R's
    /// containers are 0 with reset-playlist set and avoid-repeat 1, i.e.
    /// variation pools; the one continuous playlist is 1 without reset.)
    pub mode: u8,
    pub using_weight: bool,
    pub reset_playlist_at_each_play: bool,
    pub restart_backward: bool,
    pub continuous: bool,
    pub global: bool,
    pub children: Vec<u32>,
    /// (child id, weight; 50000 = 50 %)
    pub playlist: Vec<(u32, i32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchParams {
    pub node: u32,
    pub first_only: bool,
    pub continue_playback: bool,
    pub on_switch_mode: u32,
    pub fade_out: i32,
    pub fade_in: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchCntr {
    pub node: NodeBase,
    /// 0 = switch group, 1 = state group.
    pub group_type: u32,
    pub group_id: u32,
    pub default_switch: u32,
    pub continuous_validation: bool,
    pub children: Vec<u32>,
    /// (switch id, node ids)
    pub switches: Vec<(u32, Vec<u32>)>,
    pub params: Vec<SwitchParams>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub node: NodeBase,
    pub children: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    /// `AkActionType`, e.g. 0x0403 Play, 0x0102/0x0103 Stop, 0x1901 SetSwitch,
    /// 0x1204 SetState.
    pub kind: u16,
    pub target: u32,
    pub target_is_bus: bool,
    pub props: Vec<Prop>,
    pub ranged: Vec<RangedProp>,
    /// Type-specific parameters (fade curve, bank id, switch ids, ...).
    pub params: Vec<u8>,
}

pub mod action {
    pub const STOP_E: u16 = 0x0102;
    pub const STOP_E_O: u16 = 0x0103;
    pub const STOP_ALL: u16 = 0x0104;
    pub const STOP_ALL_O: u16 = 0x0105;
    pub const PLAY: u16 = 0x0403;
    pub const PLAY_AND_CONTINUE: u16 = 0x0503;
    pub const SET_STATE: u16 = 0x1204;
    pub const SET_SWITCH: u16 = 0x1901;
}

impl Action {
    pub fn prop(&self, id: u8) -> Option<f32> {
        self.props.iter().find(|p| p.id == id).map(Prop::f32)
    }
    /// Play: the bank id holding the target.
    pub fn play_bank(&self) -> Option<u32> {
        (self.kind == action::PLAY && self.params.len() >= 5).then(|| LE::read_u32(&self.params[1..]))
    }
    /// SetSwitch / SetState: (group, value).
    pub fn group_value(&self) -> Option<(u32, u32)> {
        matches!(self.kind, action::SET_SWITCH | action::SET_STATE)
            .then_some(())
            .filter(|_| self.params.len() >= 8)
            .map(|_| (LE::read_u32(&self.params[0..]), LE::read_u32(&self.params[4..])))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attenuation {
    /// (inside degrees, outside degrees, outside volume dB, low-pass)
    pub cone: Option<[f32; 4]>,
    /// Curve index used for [dry volume, wet volume, low-pass, spread]; −1 = none.
    pub curve_to_use: [i8; 4],
    /// x = distance in metres.
    pub curves: Vec<Curve>,
    pub rtpcs: Vec<Rtpc>,
}

impl Attenuation {
    pub fn curve(&self, slot: usize) -> Option<&Curve> {
        let i = *self.curve_to_use.get(slot)?;
        (i >= 0).then(|| self.curves.get(i as usize)).flatten()
    }
    /// Largest x of the dry-volume curve (the max attenuation distance).
    pub fn max_distance(&self) -> f32 {
        self.curve(0).and_then(|c| c.points.last()).map_or(0.0, |p| p.from)
    }
}

/// `AkBankSourceData`: one media source of a sound or music track.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaSource {
    pub plugin: u32,
    /// 0 = in-bank, 1 = streamed, 2 = prefetch.
    pub stream_type: u32,
    pub source_id: u32,
    pub file_id: u32,
    pub file_offset: u32,
    pub in_memory_size: u32,
    pub source_bits: u8,
    pub plugin_params: Vec<u8>,
}

/// `AkMeterInfo`: the musical grid of a music node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterInfo {
    pub grid_period_ms: f64,
    pub grid_offset_ms: f64,
    /// Beats per minute.
    pub tempo: f32,
    pub beats_per_bar: u8,
    /// Note value of one beat (4 = quarter note).
    pub beat_value: u8,
}

impl MeterInfo {
    /// Duration of one beat in ms (`60000 / tempo`, scaled by the beat value
    /// relative to a quarter note).
    pub fn beat_ms(&self) -> f64 {
        let q = 60_000.0 / (self.tempo.max(1.0) as f64);
        q * 4.0 / (self.beat_value.max(1) as f64)
    }
    pub fn bar_ms(&self) -> f64 {
        self.beat_ms() * self.beats_per_bar.max(1) as f64
    }
}

/// `CAkStinger`: a segment played over the music when a trigger fires.
#[derive(Debug, Clone, PartialEq)]
pub struct Stinger {
    pub trigger: u32,
    pub segment: u32,
    /// `AkSyncType` (see [`TransSrcRule::sync_type`]).
    pub sync_play_at: u32,
    pub cue_filter: u32,
    pub dont_repeat_ms: i32,
    pub lookahead_segments: u32,
}

/// `MusicNodeParams`: what every music object carries.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicNode {
    pub node: NodeBase,
    pub children: Vec<u32>,
    pub meter: MeterInfo,
    /// The node defines its own meter (else inherits the parent's).
    pub meter_override: bool,
    pub stingers: Vec<Stinger>,
}

/// A segment marker (`AkMusicMarkerWwise`). The first marker is the entry
/// cue, the last the exit cue; others are custom cues.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicMarker {
    pub id: u32,
    pub position_ms: f64,
    pub name: String,
}

/// Music segment (type 10): a timeline of tracks with entry/exit cues.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicSegment {
    pub music: MusicNode,
    pub duration_ms: f64,
    pub markers: Vec<MusicMarker>,
}

impl MusicSegment {
    pub fn entry_ms(&self) -> f64 {
        self.markers.first().map_or(0.0, |m| m.position_ms)
    }
    pub fn exit_ms(&self) -> f64 {
        self.markers.last().map_or(self.duration_ms, |m| m.position_ms)
    }
}

/// `AkTrackSrcInfo`: one clip on a music track's timeline. The clip plays
/// source time `begin_trim .. source_duration + end_trim` (looped if longer)
/// starting at segment time `play_at + begin_trim`.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackClip {
    pub sub_track: u32,
    pub source_id: u32,
    pub play_at_ms: f64,
    pub begin_trim_ms: f64,
    /// ≤ 0: trimmed from the source's end.
    pub end_trim_ms: f64,
    pub source_duration_ms: f64,
}

impl TrackClip {
    /// Segment time at which the clip becomes audible.
    pub fn start_ms(&self) -> f64 {
        self.play_at_ms + self.begin_trim_ms
    }
    /// Segment time at which the clip ends.
    pub fn end_ms(&self) -> f64 {
        self.play_at_ms + self.source_duration_ms + self.end_trim_ms
    }
}

/// Clip automation curve (`AkClipAutomationType`: 0 volume, 1 LPF, 2 fade-in,
/// 3 fade-out); x = ms from the clip's start.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipAutomation {
    pub clip: u32,
    pub kind: u32,
    pub points: Vec<CurvePoint>,
}

/// Music track (type 11).
#[derive(Debug, Clone, PartialEq)]
pub struct MusicTrack {
    pub sources: Vec<MediaSource>,
    pub clips: Vec<TrackClip>,
    pub sub_tracks: u32,
    pub automation: Vec<ClipAutomation>,
    pub node: NodeBase,
    /// `AkMusicTrackRanSeqType`: 0 normal, 1 random, 2 sequence (sub-track
    /// picked per play).
    pub track_type: u32,
    pub look_ahead_ms: i32,
}

/// Fade of a music transition (`AkMusicFade`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MusicFade {
    pub time_ms: i32,
    /// `AkCurveInterpolation`.
    pub curve: u32,
    pub offset_ms: i32,
}

/// Source side of a transition rule.
#[derive(Debug, Clone, PartialEq)]
pub struct TransSrcRule {
    pub fade: MusicFade,
    /// `AkSyncType`: 0 immediate, 1 next grid, 2 next bar, 3 next beat,
    /// 4 next cue, 5 custom cue, 6 entry cue, 7 exit cue.
    pub sync_type: u32,
    pub cue_filter: u32,
    pub play_post_exit: bool,
}

/// Destination side of a transition rule.
#[derive(Debug, Clone, PartialEq)]
pub struct TransDstRule {
    pub fade: MusicFade,
    pub cue_filter: u32,
    /// Playlist item to jump to (random/sequence destinations), 0 = start.
    pub jump_to: u32,
    /// `AkEntryType`: 0 entry cue, 1 same time as the source, 2 random cue.
    pub entry_type: u16,
    pub play_pre_entry: bool,
    pub match_source_cue_name: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionSegment {
    pub segment: u32,
    pub fade_in: MusicFade,
    pub fade_out: MusicFade,
    pub play_pre_entry: bool,
    pub play_post_exit: bool,
}

/// `AkMusicTransitionRule`. `src`/`dst` = node id, `u32::MAX` = any,
/// 0 = nothing (silence).
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionRule {
    pub src: u32,
    pub dst: u32,
    pub src_rule: TransSrcRule,
    pub dst_rule: TransDstRule,
    pub transition: Option<TransitionSegment>,
}

/// `AkMusicRanSeqPlaylistItem`: a leaf plays `segment`, a group plays its
/// children in sequence (`rs_type` 0, continuous; 1 = step) or picks one at
/// random (2 continuous / 3 step random). Loop 0 = infinite.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItem {
    pub segment: u32,
    pub id: u32,
    pub rs_type: u32,
    pub loop_count: i16,
    pub weight: u32,
    pub avoid_repeat_count: u16,
    pub using_weight: bool,
    pub shuffle: bool,
    pub children: Vec<PlaylistItem>,
}

/// Music random/sequence container (type 13).
#[derive(Debug, Clone, PartialEq)]
pub struct MusicRanSeq {
    pub music: MusicNode,
    pub rules: Vec<TransitionRule>,
    /// Root of the playlist tree.
    pub playlist: PlaylistItem,
}

/// Music switch container (type 12).
#[derive(Debug, Clone, PartialEq)]
pub struct MusicSwitch {
    pub music: MusicNode,
    pub rules: Vec<TransitionRule>,
    pub continue_playback: bool,
    /// 0 = switch group, 1 = state group.
    pub group_type: u32,
    pub group_id: u32,
    pub default_switch: u32,
    /// (switch/state id, child node id)
    pub switches: Vec<(u32, u32)>,
}

/// Find the transition rule that applies from `src` to `dst` (the most
/// specific one wins; rules are searched last to first like Wwise).
pub fn find_rule(rules: &[TransitionRule], src: u32, dst: u32) -> Option<&TransitionRule> {
    let score = |r: &TransitionRule| {
        let s = if r.src == src { 2 } else if r.src == u32::MAX { 1 } else { 0 };
        let d = if r.dst == dst { 2 } else if r.dst == u32::MAX { 1 } else { 0 };
        (s > 0 && d > 0).then_some(s + d)
    };
    rules.iter().rev().filter_map(|r| score(r).map(|s| (s, r))).max_by_key(|(s, _)| *s).map(|(_, r)| r)
}

#[derive(Debug, Clone, PartialEq)]
pub enum HircKind {
    /// Custom state (type 1): property offsets applied while a state is set.
    State(Vec<Prop>),
    MusicSegment(MusicSegment),
    MusicTrack(MusicTrack),
    MusicSwitch(MusicSwitch),
    MusicRanSeq(MusicRanSeq),
    Sound(Sound),
    Action(Action),
    /// Action ids, executed in order.
    Event(Vec<u32>),
    RanSeq(RanSeqCntr),
    Switch(SwitchCntr),
    ActorMixer(Container),
    Layer(Container),
    Attenuation(Attenuation),
    /// Any other type (buses, states, music objects, effects): raw body after the id.
    Other { ty: u8, body: Vec<u8> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HircObject {
    pub id: u32,
    pub kind: HircKind,
}

impl HircObject {
    /// The `NodeBaseParams` of a sound-structure node.
    pub fn node(&self) -> Option<&NodeBase> {
        match &self.kind {
            HircKind::Sound(s) => Some(&s.node),
            HircKind::RanSeq(c) => Some(&c.node),
            HircKind::Switch(c) => Some(&c.node),
            HircKind::ActorMixer(c) | HircKind::Layer(c) => Some(&c.node),
            HircKind::MusicTrack(t) => Some(&t.node),
            _ => self.music().map(|m| &m.node),
        }
    }
    /// The `MusicNodeParams` of a music segment / switch / random-sequence.
    pub fn music(&self) -> Option<&MusicNode> {
        match &self.kind {
            HircKind::MusicSegment(s) => Some(&s.music),
            HircKind::MusicSwitch(s) => Some(&s.music),
            HircKind::MusicRanSeq(s) => Some(&s.music),
            _ => None,
        }
    }
    pub fn type_id(&self) -> u8 {
        use hirc_type::*;
        match &self.kind {
            HircKind::State(_) => STATE,
            HircKind::MusicSegment(_) => MUSIC_SEGMENT,
            HircKind::MusicTrack(_) => MUSIC_TRACK,
            HircKind::MusicSwitch(_) => MUSIC_SWITCH,
            HircKind::MusicRanSeq(_) => MUSIC_RANSEQ,
            HircKind::Sound(_) => SOUND,
            HircKind::Action(_) => ACTION,
            HircKind::Event(_) => EVENT,
            HircKind::RanSeq(_) => RANSEQ,
            HircKind::Switch(_) => SWITCH,
            HircKind::ActorMixer(_) => ACTOR_MIXER,
            HircKind::Layer(_) => LAYER,
            HircKind::Attenuation(_) => ATTENUATION,
            HircKind::Other { ty, .. } => *ty,
        }
    }
}

/// One "bus to duck" of a bus (`AkDuckInfo`).
#[derive(Debug, Clone, PartialEq)]
pub struct Duck {
    pub bus: u32,
    /// Attenuation applied to `bus` while this bus plays (dB, negative).
    pub volume_db: f32,
    /// Ramp to `volume_db` when ducking starts (ms).
    pub fade_out_ms: i32,
    /// Ramp back to 0 dB after the recovery time (ms).
    pub fade_in_ms: i32,
    /// `AkCurveInterpolation` (4 = linear).
    pub curve: u8,
    /// Ducked property (4 = bus volume).
    pub target_prop: u8,
}

/// The head of a bus object (type 8 / aux bus 20, v72 `CAkBus`): parent,
/// properties (bus volume), playback limit, auto-ducking. Effects, RTPCs and
/// states after the ducks stay raw (`HircKind::Other`). Layout confirmed on
/// `Init.bnk`: `VOICE_RADIO` ducks `BGM` and `SE` by −6 dB (fade out 1 s /
/// 0.5 s, in 1 s), `BGM` ducks `ENV_AMBIENCE` −3 dB (`docs/formats/bnk.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct Bus {
    pub id: u32,
    /// Parent bus (0 = the master bus itself).
    pub parent: u32,
    pub props: Vec<Prop>,
    pub kill_newest: bool,
    pub use_virtual: bool,
    pub max_instances: u16,
    pub max_instances_override_parent: bool,
    pub channel_config: u32,
    /// Time the bus must be silent before its ducks release (ms).
    pub recovery_ms: u32,
    /// Floor of the total ducking applied *to this bus* (dB).
    pub max_duck_db: f32,
    pub ducks: Vec<Duck>,
}

impl Bus {
    /// `body` = the object body after its id (`HircKind::Other`).
    pub fn parse(id: u32, body: &[u8]) -> Result<Bus> {
        let mut r = Rd::new(body);
        let parent = r.u32()?;
        let props = props(&mut r)?;
        let kill_newest = r.u8()? != 0;
        let use_virtual = r.u8()? != 0;
        let max_instances = r.u16()?;
        let max_instances_override_parent = r.u8()? != 0;
        let channel_config = r.u32()?;
        let recovery_ms = r.u32()?;
        let max_duck_db = r.f32()?;
        let n = r.u32()? as usize;
        if n > 64 {
            return Err(Error::Invalid(format!("bus {id}: {n} ducks")));
        }
        let ducks = (0..n)
            .map(|_| Ok(Duck { bus: r.u32()?, volume_db: r.f32()?, fade_out_ms: r.i32()?, fade_in_ms: r.i32()?, curve: r.u8()?, target_prop: r.u8()? }))
            .collect::<Result<_>>()?;
        Ok(Bus { id, parent, props, kill_newest, use_virtual, max_instances, max_instances_override_parent, channel_config, recovery_ms, max_duck_db, ducks })
    }

    /// Bus volume (`BusVolume` + `Volume` properties, dB).
    pub fn volume_db(&self) -> f32 {
        self.props.iter().filter(|p| p.id == prop::BUS_VOLUME || p.id == prop::VOLUME).map(|p| p.f32()).sum()
    }
}

impl HircObject {
    /// The bus head of a bus / aux bus object.
    pub fn bus(&self) -> Option<Bus> {
        match &self.kind {
            HircKind::Other { ty: hirc_type::BUS | hirc_type::AUX_BUS, body } => Bus::parse(self.id, body).ok(),
            _ => None,
        }
    }
}

/// `STMG` state group: default transition time and per-pair overrides.
#[derive(Debug, Clone, PartialEq)]
pub struct StateGroupInfo {
    pub id: u32,
    pub default_transition_ms: u32,
    /// (from state, to state, time ms); state 0 = none / any.
    pub transitions: Vec<(u32, u32, u32)>,
}

impl StateGroupInfo {
    /// Transition time from `from` to `to` (exact pair, then from "none").
    pub fn transition_ms(&self, from: u32, to: u32) -> u32 {
        let find = |f: u32| self.transitions.iter().find(|t| t.0 == f && t.1 == to).map(|t| t.2);
        find(from).or_else(|| find(0)).unwrap_or(self.default_transition_ms)
    }
}

/// A switch group driven by a game parameter: (switch group, rtpc id,
/// points (x, switch id, interp)).
pub type SwitchGroupRtpc = (u32, u32, Vec<(f32, u32, u32)>);

/// `STMG` (Init.bnk only): global settings, state groups, switch→RTPC
/// mappings and game-parameter defaults.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlobalSettings {
    pub volume_threshold: f32,
    pub max_voices: u16,
    pub state_groups: Vec<StateGroupInfo>,
    pub switch_groups: Vec<SwitchGroupRtpc>,
    /// (game parameter id, default value)
    pub game_parameters: Vec<(u32, f32)>,
}

fn parse_stmg(body: &[u8]) -> Result<GlobalSettings> {
    let mut r = Rd::new(body);
    let mut g = GlobalSettings { volume_threshold: r.f32()?, max_voices: r.u16()?, ..Default::default() };
    for _ in 0..r.u32()? {
        let id = r.u32()?;
        let default_transition_ms = r.u32()?;
        let n = r.u32()? as usize;
        let transitions = (0..n).map(|_| Ok((r.u32()?, r.u32()?, r.u32()?))).collect::<Result<_>>()?;
        g.state_groups.push(StateGroupInfo { id, default_transition_ms, transitions });
    }
    for _ in 0..r.u32()? {
        let group = r.u32()?;
        let rtpc = r.u32()?;
        let n = r.u32()? as usize;
        let pts = (0..n).map(|_| Ok((r.f32()?, r.u32()?, r.u32()?))).collect::<Result<_>>()?;
        g.switch_groups.push((group, rtpc, pts));
    }
    for _ in 0..r.u32()? {
        g.game_parameters.push((r.u32()?, r.f32()?));
    }
    if r.o != body.len() {
        return Err(Error::Invalid(format!("STMG: {} of {} bytes consumed", r.o, body.len())));
    }
    Ok(g)
}

#[derive(Debug, Clone)]
pub struct Bank<'a> {
    pub header: BankHeader,
    /// `STMG` (Init banks).
    pub settings: Option<GlobalSettings>,
    pub media: Vec<MediaEntry>,
    /// Body of the `DATA` chunk (media offsets are relative to it).
    pub data: &'a [u8],
    pub hirc: Vec<HircObject>,
    /// `STID`: (bank id, bank name).
    pub bank_names: Vec<(u32, String)>,
    /// Objects whose body was not consumed exactly (should stay empty).
    pub warnings: Vec<String>,
}

fn props(r: &mut Rd) -> Result<Vec<Prop>> {
    let n = r.u8()? as usize;
    let ids = r.take(n)?.to_vec();
    ids.into_iter().map(|id| Ok(Prop { id, raw: r.u32()? })).collect()
}

fn ranged(r: &mut Rd) -> Result<Vec<RangedProp>> {
    let n = r.u8()? as usize;
    let ids = r.take(n)?.to_vec();
    ids.into_iter().map(|id| Ok(RangedProp { id, min: r.f32()?, max: r.f32()? })).collect()
}

fn curve_points(r: &mut Rd, n: usize) -> Result<Vec<CurvePoint>> {
    (0..n).map(|_| Ok(CurvePoint { from: r.f32()?, to: r.f32()?, interp: r.u32()? })).collect()
}

fn rtpcs(r: &mut Rd) -> Result<Vec<Rtpc>> {
    let n = r.u16()? as usize;
    (0..n)
        .map(|_| {
            let rtpc_id = r.u32()?;
            let param_id = r.u32()?;
            let curve_id = r.u32()?;
            let scaling = r.u8()?;
            let size = r.u16()? as usize;
            Ok(Rtpc { rtpc_id, param_id, curve_id, curve: Curve { scaling, points: curve_points(r, size)? } })
        })
        .collect()
}

fn positioning(r: &mut Rd) -> Result<Positioning> {
    let bits = r.u8()?;
    let mut p = Positioning { override_parent: bits & 1 != 0, ..Default::default() };
    if !p.override_parent {
        return Ok(p);
    }
    let has_3d = r.u8()? != 0;
    if !has_3d {
        p.panner_enabled = r.u8()? != 0;
        return Ok(p);
    }
    let kind = r.u32()?;
    let attenuation_id = r.u32()?;
    let spatialized = r.u8()? != 0;
    let mut dynamic = None;
    if kind == 3 {
        dynamic = Some(r.u8()? != 0);
    } else if kind == 2 {
        // Path automation: mode, looping, transition, follow orientation,
        // vertices (x, y, z, duration), playlist (offset, count), ranges (x, y).
        r.u32()?;
        r.u8()?;
        r.i32()?;
        r.u8()?;
        let nv = r.u32()? as usize;
        r.take(nv * 16)?;
        let np = r.u32()? as usize;
        r.take(np * 8)?;
        r.take(np * 8)?;
    }
    p.three_d = Some(Positioning3d { kind, attenuation_id, spatialized, dynamic });
    Ok(p)
}

fn node_base(r: &mut Rd) -> Result<NodeBase> {
    let mut n = NodeBase { override_parent_fx: r.u8()? != 0, ..Default::default() };
    let nfx = r.u8()? as usize;
    if nfx > 0 {
        r.u8()?; // bitsFXBypass
        for _ in 0..nfx {
            let idx = r.u8()?;
            let id = r.u32()?;
            r.u8()?; // bIsShareSet
            r.u8()?; // bIsRendered
            n.fx.push((idx, id));
        }
    }
    n.override_bus = r.u32()?;
    n.parent = r.u32()?;
    r.u8()?; // bPriorityOverrideParent
    r.u8()?; // bPriorityApplyDistFactor
    n.props = props(r)?;
    n.ranged = ranged(r)?;
    n.positioning = positioning(r)?;
    let a = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
    let aux = if a[3] != 0 { r.ids(4)? } else { Vec::new() };
    n.aux = (a[0] != 0, a[1] != 0, a[2] != 0, aux);
    n.adv = AdvSettings {
        virtual_queue: r.u8()?,
        kill_newest: r.u8()? != 0,
        use_virtual: r.u8()? != 0,
        max_instances: r.u16()?,
        global_limit: r.u8()? != 0,
        below_threshold: r.u8()?,
        max_instances_override_parent: r.u8()? != 0,
        virtual_override_parent: r.u8()? != 0,
    };
    let ng = r.u32()? as usize;
    for _ in 0..ng {
        let group_id = r.u32()?;
        let sync_type = r.u8()?;
        let ns = r.u16()? as usize;
        let states = (0..ns).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<_>>()?;
        n.state_groups.push(StateGroup { group_id, sync_type, states });
    }
    n.rtpcs = rtpcs(r)?;
    Ok(n)
}

fn children(r: &mut Rd) -> Result<Vec<u32>> {
    let n = r.u32()? as usize;
    r.ids(n)
}

/// `AkBankSourceData`: one media source (sounds and music tracks).
fn source(r: &mut Rd) -> Result<MediaSource> {
    let plugin = r.u32()?;
    let stream_type = r.u32()?;
    let source_id = r.u32()?;
    let file_id = r.u32()?;
    let (mut file_offset, mut in_memory_size) = (0, 0);
    if stream_type != 1 {
        file_offset = r.u32()?;
        in_memory_size = r.u32()?;
    }
    let source_bits = r.u8()?;
    let mut plugin_params = Vec::new();
    if matches!(plugin & 0xF, 2 | 5) {
        let n = r.u32()? as usize;
        plugin_params = r.take(n)?.to_vec();
    }
    Ok(MediaSource { plugin, stream_type, source_id, file_id, file_offset, in_memory_size, source_bits, plugin_params })
}

fn parse_sound(r: &mut Rd) -> Result<Sound> {
    let s = source(r)?;
    let node = node_base(r)?;
    Ok(Sound {
        plugin: s.plugin,
        stream_type: s.stream_type,
        source_id: s.source_id,
        file_id: s.file_id,
        file_offset: s.file_offset,
        in_memory_size: s.in_memory_size,
        source_bits: s.source_bits,
        plugin_params: s.plugin_params,
        node,
    })
}

fn f64(r: &mut Rd) -> Result<f64> {
    Ok(LE::read_f64(r.take(8)?))
}

/// `MusicNodeParams` (v72: no flags byte): node base, children, meter, stingers.
fn music_node(r: &mut Rd) -> Result<MusicNode> {
    let node = node_base(r)?;
    let children = children(r)?;
    let meter = MeterInfo {
        grid_period_ms: f64(r)?,
        grid_offset_ms: f64(r)?,
        tempo: r.f32()?,
        beats_per_bar: r.u8()?,
        beat_value: r.u8()?,
    };
    let meter_override = r.u8()? != 0;
    let n = r.u32()? as usize;
    let stingers = (0..n)
        .map(|_| {
            Ok(Stinger {
                trigger: r.u32()?,
                segment: r.u32()?,
                sync_play_at: r.u32()?,
                cue_filter: r.u32()?,
                dont_repeat_ms: r.i32()?,
                lookahead_segments: r.u32()?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(MusicNode { node, children, meter, meter_override, stingers })
}

fn fade(r: &mut Rd) -> Result<MusicFade> {
    Ok(MusicFade { time_ms: r.i32()?, curve: r.u32()?, offset_ms: r.i32()? })
}

/// `MusicTransNodeParams` rules (v72: one source and one destination id per
/// rule, the transition-segment block is always present).
fn transition_rules(r: &mut Rd) -> Result<Vec<TransitionRule>> {
    let n = r.u32()? as usize;
    (0..n)
        .map(|_| {
            let src = r.u32()?;
            let dst = r.u32()?;
            let src_rule = TransSrcRule { fade: fade(r)?, sync_type: r.u32()?, cue_filter: r.u32()?, play_post_exit: r.u8()? != 0 };
            let dst_rule = TransDstRule {
                fade: fade(r)?,
                cue_filter: r.u32()?,
                jump_to: r.u32()?,
                entry_type: r.u16()?,
                play_pre_entry: r.u8()? != 0,
                match_source_cue_name: r.u8()? != 0,
            };
            let has_object = r.u8()? != 0;
            let segment = r.u32()?;
            let fade_out = fade(r)?;
            let fade_in = fade(r)?;
            let play_pre_entry = r.u8()? != 0;
            let play_post_exit = r.u8()? != 0;
            let transition = has_object.then_some(TransitionSegment { segment, fade_in, fade_out, play_pre_entry, play_post_exit });
            Ok(TransitionRule { src, dst, src_rule, dst_rule, transition })
        })
        .collect()
}

fn parse_music_segment(r: &mut Rd) -> Result<MusicSegment> {
    let music = music_node(r)?;
    let duration_ms = f64(r)?;
    let n = r.u32()? as usize;
    let markers = (0..n)
        .map(|_| {
            let id = r.u32()?;
            let position_ms = f64(r)?;
            let len = r.u32()? as usize;
            let name = String::from_utf8_lossy(r.take(len)?).trim_end_matches('\0').to_string();
            Ok(MusicMarker { id, position_ms, name })
        })
        .collect::<Result<_>>()?;
    Ok(MusicSegment { music, duration_ms, markers })
}

fn parse_music_track(r: &mut Rd) -> Result<MusicTrack> {
    let n = r.u32()? as usize;
    let sources = (0..n).map(|_| source(r)).collect::<Result<Vec<_>>>()?;
    let n = r.u32()? as usize;
    let clips = (0..n)
        .map(|_| {
            Ok(TrackClip {
                sub_track: r.u32()?,
                source_id: r.u32()?,
                play_at_ms: f64(r)?,
                begin_trim_ms: f64(r)?,
                end_trim_ms: f64(r)?,
                source_duration_ms: f64(r)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let sub_tracks = if n > 0 { r.u32()? } else { 0 };
    let n = r.u32()? as usize;
    let automation = (0..n)
        .map(|_| {
            let clip = r.u32()?;
            let kind = r.u32()?;
            let np = r.u32()? as usize;
            Ok(ClipAutomation { clip, kind, points: curve_points(r, np)? })
        })
        .collect::<Result<_>>()?;
    let node = node_base(r)?;
    let track_type = r.u32()?;
    let look_ahead_ms = r.i32()?;
    Ok(MusicTrack { sources, clips, sub_tracks, automation, node, track_type, look_ahead_ms })
}

fn playlist_item(r: &mut Rd, depth: u32) -> Result<PlaylistItem> {
    if depth > 64 {
        return Err(Error::Invalid("music playlist nested too deep".into()));
    }
    let segment = r.u32()?;
    let id = r.u32()?;
    let n = r.u32()? as usize;
    let rs_type = r.u32()?;
    let loop_count = r.i16()?;
    let weight = r.u32()?;
    let avoid_repeat_count = r.u16()?;
    let using_weight = r.u8()? != 0;
    let shuffle = r.u8()? != 0;
    let children = (0..n).map(|_| playlist_item(r, depth + 1)).collect::<Result<_>>()?;
    Ok(PlaylistItem { segment, id, rs_type, loop_count, weight, avoid_repeat_count, using_weight, shuffle, children })
}

fn parse_music_ranseq(r: &mut Rd) -> Result<MusicRanSeq> {
    let music = music_node(r)?;
    let rules = transition_rules(r)?;
    let _total_items = r.u32()?;
    let playlist = playlist_item(r, 0)?;
    Ok(MusicRanSeq { music, rules, playlist })
}

fn parse_music_switch(r: &mut Rd) -> Result<MusicSwitch> {
    let music = music_node(r)?;
    let rules = transition_rules(r)?;
    let group_type = r.u32()?;
    let group_id = r.u32()?;
    let default_switch = r.u32()?;
    let continue_playback = r.u8()? != 0;
    let n = r.u32()? as usize;
    let switches = (0..n).map(|_| Ok((r.u32()?, r.u32()?))).collect::<Result<_>>()?;
    Ok(MusicSwitch { music, rules, continue_playback, group_type, group_id, default_switch, switches })
}

fn parse_ranseq(r: &mut Rd) -> Result<RanSeqCntr> {
    let node = node_base(r)?;
    let loop_count = r.u16()?;
    let transition_time = r.f32()?;
    let transition_time_min = r.f32()?;
    let transition_time_max = r.f32()?;
    let avoid_repeat_count = r.u16()?;
    let transition_mode = r.u8()?;
    let random_mode = r.u8()?;
    let mode = r.u8()?;
    let f = r.take(5)?;
    let children = children(r)?;
    let n = r.u16()? as usize;
    let playlist = (0..n).map(|_| Ok((r.u32()?, r.i32()?))).collect::<Result<_>>()?;
    Ok(RanSeqCntr {
        node,
        loop_count,
        transition_time,
        transition_time_min,
        transition_time_max,
        avoid_repeat_count,
        transition_mode,
        random_mode,
        mode,
        using_weight: f[0] != 0,
        reset_playlist_at_each_play: f[1] != 0,
        restart_backward: f[2] != 0,
        continuous: f[3] != 0,
        global: f[4] != 0,
        children,
        playlist,
    })
}

fn parse_switch(r: &mut Rd) -> Result<SwitchCntr> {
    let node = node_base(r)?;
    let group_type = r.u32()?;
    let group_id = r.u32()?;
    let default_switch = r.u32()?;
    let continuous_validation = r.u8()? != 0;
    let children = children(r)?;
    let n = r.u32()? as usize;
    let mut switches = Vec::with_capacity(n);
    for _ in 0..n {
        let id = r.u32()?;
        let k = r.u32()? as usize;
        switches.push((id, r.ids(k)?));
    }
    let n = r.u32()? as usize;
    let params = (0..n)
        .map(|_| {
            Ok(SwitchParams {
                node: r.u32()?,
                first_only: r.u8()? != 0,
                continue_playback: r.u8()? != 0,
                on_switch_mode: r.u32()?,
                fade_out: r.i32()?,
                fade_in: r.i32()?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(SwitchCntr { node, group_type, group_id, default_switch, continuous_validation, children, switches, params })
}

fn parse_attenuation(r: &mut Rd) -> Result<Attenuation> {
    let cone = if r.u8()? & 1 != 0 { Some([r.f32()?, r.f32()?, r.f32()?, r.f32()?]) } else { None };
    let c = r.take(4)?;
    let curve_to_use = [c[0] as i8, c[1] as i8, c[2] as i8, c[3] as i8];
    let n = r.u8()? as usize;
    let mut curves = Vec::with_capacity(n);
    for _ in 0..n {
        let scaling = r.u8()?;
        let size = r.u16()? as usize;
        curves.push(Curve { scaling, points: curve_points(r, size)? });
    }
    let rtpcs = rtpcs(r)?;
    Ok(Attenuation { cone, curve_to_use, curves, rtpcs })
}

/// Parses one HIRC object body (after type and size). Returns the object and
/// whether the body was consumed exactly.
pub fn parse_hirc_object(ty: u8, body: &[u8]) -> Result<(HircObject, bool)> {
    let mut r = Rd::new(body);
    let id = r.u32()?;
    let mut exact = true;
    let kind = match ty {
        hirc_type::SOUND => HircKind::Sound(parse_sound(&mut r)?),
        hirc_type::ACTION => {
            let kind = r.u16()?;
            let target = r.u32()?;
            let target_is_bus = r.u8()? & 1 != 0;
            let props = props(&mut r)?;
            let ranged = ranged(&mut r)?;
            HircKind::Action(Action { kind, target, target_is_bus, props, ranged, params: r.rest().to_vec() })
        }
        hirc_type::EVENT => {
            let n = r.u32()? as usize;
            HircKind::Event(r.ids(n)?)
        }
        hirc_type::RANSEQ => HircKind::RanSeq(parse_ranseq(&mut r)?),
        hirc_type::SWITCH => HircKind::Switch(parse_switch(&mut r)?),
        hirc_type::ACTOR_MIXER => {
            let node = node_base(&mut r)?;
            HircKind::ActorMixer(Container { node, children: children(&mut r)? })
        }
        hirc_type::LAYER => {
            let node = node_base(&mut r)?;
            let c = HircKind::Layer(Container { node, children: children(&mut r)? });
            // Layer definitions (crossfade RTPC + associated children) are kept unparsed.
            r.rest();
            c
        }
        hirc_type::ATTENUATION => HircKind::Attenuation(parse_attenuation(&mut r)?),
        hirc_type::STATE => HircKind::State(props(&mut r)?),
        hirc_type::MUSIC_SEGMENT => HircKind::MusicSegment(parse_music_segment(&mut r)?),
        hirc_type::MUSIC_TRACK => HircKind::MusicTrack(parse_music_track(&mut r)?),
        hirc_type::MUSIC_SWITCH => HircKind::MusicSwitch(parse_music_switch(&mut r)?),
        hirc_type::MUSIC_RANSEQ => HircKind::MusicRanSeq(parse_music_ranseq(&mut r)?),
        _ => HircKind::Other { ty, body: r.rest().to_vec() },
    };
    if r.o != body.len() {
        exact = false;
    }
    Ok((HircObject { id, kind }, exact))
}

impl<'a> Bank<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        check_magic(data, b"BKHD", "BKHD")?;
        let mut bank = Bank {
            header: BankHeader { version: 0, id: 0, language: 0, feedback: 0 },
            settings: None,
            media: Vec::new(),
            data: &[],
            hirc: Vec::new(),
            bank_names: Vec::new(),
            warnings: Vec::new(),
        };
        let mut o = 0usize;
        while o + 8 <= data.len() {
            let tag = &data[o..o + 4];
            let size = LE::read_u32(&data[o + 4..]) as usize;
            let body = slice(data, o + 8, size)?;
            match tag {
                b"BKHD" => {
                    let mut r = Rd::new(body);
                    bank.header = BankHeader { version: r.u32()?, id: r.u32()?, language: r.u32()?, feedback: r.u32().unwrap_or(0) };
                    if !(70..=BANK_VERSION).contains(&bank.header.version) {
                        return Err(Error::Invalid(format!("unsupported bank version {}", bank.header.version)));
                    }
                }
                b"DIDX" => {
                    bank.media = body
                        .as_chunks::<12>()
                        .0
                        .iter()
                        .map(|e| MediaEntry { id: LE::read_u32(e), offset: LE::read_u32(&e[4..]), size: LE::read_u32(&e[8..]) })
                        .collect();
                }
                b"DATA" => bank.data = body,
                b"STMG" => bank.settings = Some(parse_stmg(body)?),
                b"HIRC" => {
                    let mut r = Rd::new(body);
                    let n = r.u32()? as usize;
                    bank.hirc.reserve(n);
                    for _ in 0..n {
                        let ty = r.u8()?;
                        let len = r.u32()? as usize;
                        let ob = r.take(len)?;
                        let (obj, exact) = parse_hirc_object(ty, ob)
                            .map_err(|e| Error::Invalid(format!("HIRC type {ty} at {:#x}: {e}", r.o - len)))?;
                        if !exact {
                            bank.warnings.push(format!("HIRC type {ty} id {} not consumed exactly", obj.id));
                        }
                        bank.hirc.push(obj);
                    }
                }
                b"STID" => {
                    let mut r = Rd::new(body);
                    r.u32()?;
                    let n = r.u32()? as usize;
                    for _ in 0..n {
                        let id = r.u32()?;
                        let len = r.u8()? as usize;
                        let name = String::from_utf8_lossy(r.take(len)?).into_owned();
                        bank.bank_names.push((id, name));
                    }
                }
                _ => {}
            }
            o += 8 + size;
        }
        Ok(bank)
    }

    /// Bytes of an embedded `.wem` by media id.
    pub fn media(&self, id: u32) -> Option<&'a [u8]> {
        let e = self.media.iter().find(|m| m.id == id)?;
        self.media_entry(e)
    }

    pub fn media_entry(&self, e: &MediaEntry) -> Option<&'a [u8]> {
        self.data.get(e.offset as usize..(e.offset as usize).checked_add(e.size as usize)?)
    }
}
