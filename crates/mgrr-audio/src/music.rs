//! Interactive music: the Wwise music hierarchy (switch containers,
//! random/sequence playlists, segments, tracks) played on a musical timeline.
//!
//! A Play action on a music object creates a [`MusicInstance`]. The instance
//! keeps a navigation cursor through the hierarchy ([`Nav`]: which switch
//! child, where in which playlist) and a list of scheduled segments, each
//! with an absolute timeline (`t0` = output frame of segment time 0) and the
//! clips of its tracks. Every mixer block:
//!
//! 1. **Switch / state changes**: a music switch whose group value changed
//!    looks up its transition rule (source = what is playing, destination =
//!    the new child; most specific rule wins), computes the sync point in the
//!    playing segment (immediate / next grid / bar / beat / cue / entry / exit
//!    cue, from the segment's tempo and time signature), cuts or fades out the
//!    source there (post-exit region only when leaving at the exit cue) and
//!    schedules the destination so that its entry cue lands on the sync point
//!    (pre-entry region optional), optionally through a transition segment.
//! 2. **Playlists**: shortly before the current segment's exit cue the next
//!    playlist segment is scheduled with its entry cue on that exit cue
//!    (sequence / random groups, loop counts, 0 = infinite).
//! 3. **States** (layers): music tracks carry custom states (`HIRC` type 1)
//!    with volume offsets; MGR:R mutes/unmutes vocal and intensity layers
//!    this way (`bgm_High_Low`, `bgm_Vocal`, `bgm_Zangeki`, ...). A state
//!    change is applied at the node's state-group sync point and ramps over
//!    the transition time from `Init.bnk`'s `STMG` (e.g. Low → High 1 s,
//!    High → Low 5 s).
//!
//! Clips map segment time to source time: the source plays from
//! `play_at + begin_trim` to `play_at + source_duration + end_trim`, looping
//! when the clip is longer than the source.
//!
//! DEVIATIONs (see `docs/audio.md`): stingers, `same time` / random-cue
//! entries and music RTPCs are not implemented; fade offsets are read as the
//! start of the fade relative to the sync point; clip automation values are
//! read in the dB_96_3 (`gain − 1`) scale with x in seconds.

use crate::decode::Pcm;
use crate::engine::{curve_shape, db_to_gain, eval_curve, GameObject, SoundEngine, OUTPUT_RATE};
use mgrr_formats::bnk::{
    prop, ClipAutomation, HircKind, MeterInfo, MusicFade, MusicRanSeq, MusicSegment, PlaylistItem, TransDstRule, TransitionRule,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Output frames per millisecond.
const FPMS: f64 = OUTPUT_RATE as f64 / 1000.0;
/// Schedule the next playlist segment this long before the current exit cue
/// (covers pre-entry regions).
const LOOKAHEAD: i64 = OUTPUT_RATE as i64 * 3;

fn ms(v: f64) -> i64 {
    (v * FPMS).round() as i64
}

/// One frame of playlist iteration: the item at `path` (child indices from
/// the root item), how many of its children were started this round, and
/// completed rounds.
#[derive(Debug, Clone)]
struct PlFrame {
    path: Vec<usize>,
    next: usize,
    rounds: u32,
    order: Vec<usize>,
}

/// Navigation cursor through the hierarchy below the played node.
#[derive(Debug, Clone)]
enum Nav {
    Segment { id: u32, done: bool },
    Playlist { id: u32, stack: Vec<PlFrame> },
    Switch { id: u32, value: u32, child_id: u32, child: Option<Box<Nav>> },
}

/// A clip of a track inside a scheduled segment.
#[derive(Debug, Clone)]
struct ClipVoice {
    track: u32,
    pcm: Arc<Pcm>,
    /// Segment-relative output frames.
    play_at: i64,
    start: i64,
    end: i64,
    /// Static volume (track + ancestors, dB).
    base_db: f32,
    /// Track and its ancestors (state groups are looked up along it).
    chain: Vec<u32>,
    /// Output bus (`bus.rs`).
    bus: u32,
    automation: Vec<ClipAutomation>,
    step: f64,
}

/// A segment on the instance's timeline (absolute output frames).
#[derive(Debug, Clone)]
pub(crate) struct SegPlay {
    pub id: u32,
    t0: i64,
    begin: i64,
    end: i64,
    exit: i64,
    fade_in: Option<(i64, i64, u32)>,
    fade_out: Option<(i64, i64, u32)>,
    clips: Vec<ClipVoice>,
    /// Containers from the played root down to this segment (segment last).
    path: Vec<u32>,
    /// The successor (next playlist segment or transition) is scheduled.
    successor: bool,
}

impl SegPlay {
    fn envelope(&self, f: i64) -> f32 {
        let mut g = 1.0;
        if let Some((a, b, c)) = self.fade_in {
            if f < a {
                return 0.0;
            }
            if f < b {
                g *= curve_shape(c, (f - a) as f32 / (b - a).max(1) as f32);
            }
        }
        if let Some((a, b, c)) = self.fade_out {
            if f >= b {
                return 0.0;
            }
            if f >= a {
                g *= 1.0 - curve_shape(c, (f - a) as f32 / (b - a).max(1) as f32);
            }
        }
        g
    }
}

/// Per-instance state ramp of one state group: the volume offsets of `from`
/// fade into those of `to` over `[start, start + len)`.
#[derive(Debug, Clone, Copy)]
struct StateRamp {
    from: u32,
    to: u32,
    start: i64,
    len: i64,
}

/// A playing music object (one Play action).
#[derive(Debug, Clone)]
pub struct MusicInstance {
    pub root: u32,
    pub event: u32,
    pub object: GameObject,
    nav: Nav,
    pub(crate) segs: Vec<SegPlay>,
    ramps: HashMap<u32, StateRamp>,
    stop: Option<(i64, i64)>,
    /// The navigation has no more segments.
    ended: bool,
    done: bool,
}

/// A switch value change applied to the navigation chain.
struct Retarget {
    switch: u32,
    value: u32,
    target: u32,
    jump_to: u32,
    keep_child: bool,
}

/// What a music instance plays right now (`music_status`).
#[derive(Debug, Clone)]
pub struct MusicStatus {
    pub root: u32,
    /// Segments audible now.
    pub segments: Vec<u32>,
    /// (track, current gain in dB incl. state offsets).
    pub tracks: Vec<(u32, f32)>,
}

/// A transition that happened (for logs and tests).
#[derive(Debug, Clone, PartialEq)]
pub struct MusicEvent {
    /// Output frame.
    pub at: u64,
    pub what: String,
}

fn item_at<'a>(root: &'a PlaylistItem, path: &[usize]) -> &'a PlaylistItem {
    path.iter().fold(root, |it, &i| &it.children[i])
}

fn find_item(it: &PlaylistItem, id: u32, path: &mut Vec<usize>) -> bool {
    if it.id == id {
        return true;
    }
    for (i, c) in it.children.iter().enumerate() {
        path.push(i);
        if find_item(c, id, path) {
            return true;
        }
        path.pop();
    }
    false
}

/// Best rule from `src` to `dst` (sets of ids that the playing / target
/// nodes match; `u32::MAX` in a rule = any): specific beats "any", later
/// rules win ties.
fn best_rule<'a>(rules: &'a [TransitionRule], src: &[u32], dst: &[u32]) -> Option<&'a TransitionRule> {
    let mut best: Option<(u32, &TransitionRule)> = None;
    for r in rules {
        let s = if src.contains(&r.src) { 2 } else if r.src == u32::MAX { 1 } else { 0 };
        let d = if dst.contains(&r.dst) { 2 } else if r.dst == u32::MAX { 1 } else { 0 };
        if s > 0 && d > 0 && best.is_none_or(|(b, _)| s + d >= b) {
            best = Some((s + d, r));
        }
    }
    best.map(|b| b.1)
}

impl SoundEngine {
    fn music_segment(&self, id: u32) -> Option<&MusicSegment> {
        match self.objects.get(&id).map(|o| &o.kind) {
            Some(HircKind::MusicSegment(s)) => Some(s),
            _ => None,
        }
    }

    /// Effective meter of a music node: its own when it overrides the
    /// parent's (or has no music parent), else the nearest ancestor's.
    pub fn music_meter(&self, id: u32) -> Option<MeterInfo> {
        let mut cur = id;
        let mut first = None;
        for _ in 0..32 {
            let m = self.objects.get(&cur)?.music()?;
            first.get_or_insert(m.meter);
            if m.meter_override {
                return Some(m.meter);
            }
            if m.node.parent == 0 || self.objects.get(&m.node.parent).and_then(|o| o.music()).is_none() {
                break;
            }
            cur = m.node.parent;
        }
        first
    }

    fn rules_of(&self, id: u32) -> &[TransitionRule] {
        match self.objects.get(&id).map(|o| &o.kind) {
            Some(HircKind::MusicSwitch(s)) => &s.rules,
            Some(HircKind::MusicRanSeq(s)) => &s.rules,
            _ => &[],
        }
    }

    fn make_nav(&mut self, node: u32, obj: GameObject, jump_to: u32) -> Option<Nav> {
        match self.objects.get(&node).map(|o| o.kind.clone())? {
            HircKind::MusicSegment(_) => Some(Nav::Segment { id: node, done: false }),
            HircKind::MusicRanSeq(c) => {
                let mut path = Vec::new();
                let stack = if jump_to != 0 && jump_to != c.playlist.id && find_item(&c.playlist, jump_to, &mut path) {
                    // Frames for every ancestor positioned after the jump
                    // target, then the target itself.
                    let mut st = Vec::new();
                    for d in 0..path.len() {
                        let n = item_at(&c.playlist, &path[..d]).children.len();
                        st.push(PlFrame { path: path[..d].to_vec(), next: path[d] + 1, rounds: 0, order: (0..n).collect() });
                    }
                    let n = item_at(&c.playlist, &path).children.len();
                    st.push(PlFrame { path, next: 0, rounds: 0, order: (0..n).collect() });
                    st
                } else {
                    vec![self.playlist_frame(&c, Vec::new())]
                };
                Some(Nav::Playlist { id: node, stack })
            }
            HircKind::MusicSwitch(s) => {
                let value = self.switch_value(obj, s.group_type, s.group_id).unwrap_or(s.default_switch);
                let child_id = s
                    .switches
                    .iter()
                    .find(|(v, _)| *v == value)
                    .or_else(|| s.switches.iter().find(|(v, _)| *v == s.default_switch))
                    .map_or(0, |(_, n)| *n);
                let child = if child_id != 0 { self.make_nav(child_id, obj, jump_to).map(Box::new) } else { None };
                Some(Nav::Switch { id: node, value, child_id, child })
            }
            _ => None,
        }
    }

    fn playlist_frame(&mut self, c: &MusicRanSeq, path: Vec<usize>) -> PlFrame {
        let it = item_at(&c.playlist, &path);
        let mut order: Vec<usize> = (0..it.children.len()).collect();
        if matches!(it.rs_type, 2 | 3) {
            // Random groups: weighted shuffle of the children.
            let mut rest: Vec<(usize, f32)> =
                it.children.iter().enumerate().map(|(i, c)| (i, if it.using_weight { c.weight.max(1) as f32 } else { 1.0 })).collect();
            order.clear();
            while !rest.is_empty() {
                let total: f32 = rest.iter().map(|r| r.1).sum();
                let mut x = self.rng.f32() * total;
                let mut k = rest.len() - 1;
                for (j, r) in rest.iter().enumerate() {
                    if x < r.1 {
                        k = j;
                        break;
                    }
                    x -= r.1;
                }
                order.push(rest.remove(k).0);
            }
        }
        PlFrame { path, next: 0, rounds: 0, order }
    }

    /// Next segment of a playlist (`None` when it ended).
    fn playlist_next(&mut self, id: u32, stack: &mut Vec<PlFrame>) -> Option<u32> {
        let Some(HircKind::MusicRanSeq(c)) = self.objects.get(&id).map(|o| o.kind.clone()) else { return None };
        for _ in 0..10_000 {
            let top = stack.last_mut()?;
            let it = item_at(&c.playlist, &top.path);
            let infinite = it.loop_count <= 0;
            if it.children.is_empty() {
                if infinite || top.rounds < it.loop_count as u32 {
                    top.rounds += 1;
                    return Some(it.segment);
                }
                stack.pop();
                continue;
            }
            // Step groups (1 sequence, 3 random) play one child per round.
            let per_round = if matches!(it.rs_type, 1 | 3) { 1 } else { it.children.len() };
            if top.next < per_round {
                let child = if it.rs_type == 1 {
                    // Step sequence: advance through the children across rounds.
                    let st = self.containers.entry((it.id, 0)).or_default();
                    let i = st.index % it.children.len();
                    st.index = i + 1;
                    i
                } else {
                    top.order[top.next % top.order.len()]
                };
                top.next += 1;
                let mut p = top.path.clone();
                p.push(child);
                let f = self.playlist_frame(&c, p);
                stack.push(f);
                continue;
            }
            let top = stack.last_mut()?;
            top.rounds += 1;
            if infinite || top.rounds < it.loop_count as u32 {
                let rounds = top.rounds;
                let path = top.path.clone();
                let mut f = self.playlist_frame(&c, path);
                f.rounds = rounds;
                *stack.last_mut()? = f;
                continue;
            }
            stack.pop();
        }
        None
    }

    /// Next segment under `nav` and its container path.
    fn nav_next(&mut self, nav: &mut Nav) -> Option<(u32, Vec<u32>)> {
        match nav {
            Nav::Segment { id, done } => {
                if *done {
                    return None;
                }
                *done = true;
                Some((*id, vec![*id]))
            }
            Nav::Playlist { id, stack } => {
                let id = *id;
                let seg = self.playlist_next(id, stack)?;
                Some((seg, vec![id, seg]))
            }
            Nav::Switch { id, child, .. } => {
                let (s, mut p) = self.nav_next(child.as_mut()?)?;
                p.insert(0, *id);
                Some((s, p))
            }
        }
    }

    /// Ancestors of `id` (itself first) up to the root of the hierarchy.
    fn chain(&self, id: u32) -> Vec<u32> {
        let mut out = vec![id];
        let mut cur = id;
        for _ in 0..32 {
            let Some(p) = self.objects.get(&cur).and_then(|o| o.node()).map(|n| n.parent).filter(|&p| p != 0) else { break };
            out.push(p);
            cur = p;
        }
        out
    }

    /// Clips of a segment's tracks (sub-track chosen per track type).
    fn segment_clips(&mut self, seg: u32, obj: GameObject) -> Vec<ClipVoice> {
        let Some(s) = self.music_segment(seg).cloned() else { return Vec::new() };
        let mut out = Vec::new();
        for &track in &s.music.children {
            let Some(HircKind::MusicTrack(t)) = self.objects.get(&track).map(|o| o.kind.clone()) else { continue };
            let sub = match t.track_type {
                1 => Some(self.rng.next_u32() % t.sub_tracks.max(1)),
                2 => {
                    let st = self.containers.entry((track, obj)).or_default();
                    let i = st.index as u32 % t.sub_tracks.max(1);
                    st.index += 1;
                    Some(i)
                }
                _ => None,
            };
            let p = self.params(track);
            let (base_db, bus) = (p.volume_db, if p.bus == 0 { crate::bus::MASTER_BUS } else { p.bus });
            let chain = self.chain(track);
            for c in t.clips.iter().filter(|c| sub.is_none_or(|s| c.sub_track == s)) {
                let Some(src) = t.sources.iter().find(|s| s.source_id == c.source_id) else { continue };
                let Some(pcm) = self.pcm_for_media(src.plugin, src.source_id, src.file_id, src.stream_type) else { continue };
                if pcm.frames() < 2 {
                    continue;
                }
                let automation = t.automation.iter().filter(|a| t.clips.get(a.clip as usize) == Some(c)).cloned().collect();
                out.push(ClipVoice {
                    track,
                    step: pcm.sample_rate as f64 / OUTPUT_RATE as f64,
                    pcm,
                    play_at: ms(c.play_at_ms),
                    start: ms(c.start_ms()),
                    end: ms(c.end_ms()),
                    base_db,
                    chain: chain.clone(),
                    bus,
                    automation,
                });
            }
        }
        out
    }

    /// Schedules segment `seg` so that its entry cue is at `sync`.
    fn schedule_segment(&mut self, seg: u32, path: Vec<u32>, sync: i64, dst: Option<&TransDstRule>, obj: GameObject) -> Option<SegPlay> {
        let s = self.music_segment(seg)?.clone();
        let t0 = sync - ms(s.entry_ms());
        let now = self.frame as i64;
        let pre_entry = dst.is_none_or(|d| d.play_pre_entry);
        let begin = if pre_entry { t0.max(now) } else { sync.max(now) };
        let fade_in = dst.filter(|d| d.fade.time_ms > 0).map(|d| {
            let a = sync + ms(d.fade.offset_ms as f64);
            (a, a + ms(d.fade.time_ms as f64), d.fade.curve)
        });
        let clips = self.segment_clips(seg, obj);
        Some(SegPlay {
            id: seg,
            t0,
            begin,
            end: t0 + ms(s.duration_ms),
            exit: t0 + ms(s.exit_ms()),
            fade_in,
            fade_out: None,
            clips,
            path,
            successor: false,
        })
    }

    /// Next sync point at or after `now` in a playing segment
    /// (`AkSyncType`), clamped to its exit cue.
    fn sync_point(&self, seg: &SegPlay, sync_type: u32, now: i64) -> i64 {
        let Some(s) = self.music_segment(seg.id) else { return now.max(seg.exit) };
        let entry = seg.t0 + ms(s.entry_ms());
        let exit = seg.exit;
        let meter = self.music_meter(seg.id);
        let next_on = |period_ms: f64, offset_ms: f64| -> i64 {
            let p = ms(period_ms).max(1);
            let base = entry + ms(offset_ms);
            if now <= base {
                return base;
            }
            base + (now - base + p - 1) / p * p
        };
        let markers = |custom: bool| -> Option<i64> {
            let n = s.markers.len();
            s.markers
                .iter()
                .enumerate()
                .filter(|(i, _)| !custom || (*i != 0 && *i + 1 != n))
                .map(|(_, m)| seg.t0 + ms(m.position_ms))
                .filter(|&f| f >= now)
                .min()
        };
        let t = match (sync_type, meter) {
            (0, _) => now,
            (1, Some(m)) => next_on(m.grid_period_ms, m.grid_offset_ms),
            (2, Some(m)) => next_on(m.bar_ms(), 0.0),
            (3, Some(m)) => next_on(m.beat_ms(), 0.0),
            (4, _) => markers(false).unwrap_or(exit),
            (5, _) => markers(true).unwrap_or(exit),
            (6, _) if entry >= now => entry,
            _ => exit,
        };
        t.min(exit).max(now)
    }

    /// Starts playing music object `node` at output frame `at`.
    pub(crate) fn music_play(&mut self, node: u32, event: u32, obj: GameObject, at: u64) {
        let Some(mut nav) = self.make_nav(node, obj, 0) else { return };
        let mut inst = MusicInstance { root: node, event, object: obj, nav: Nav::Segment { id: 0, done: true }, segs: Vec::new(), ramps: HashMap::new(), stop: None, ended: false, done: false };
        let at = at as i64;
        if let Some((seg, path)) = self.nav_next(&mut nav) {
            // From silence: the segment starts at its beginning (pre-entry
            // included), i.e. its entry cue lands `entry` after `at`.
            let entry = self.music_segment(seg).map_or(0, |s| ms(s.entry_ms()));
            if let Some(sp) = self.schedule_segment(seg, path, at + entry, None, obj) {
                self.log_music(format!("start {} -> segment {seg}", self.names.label(node)));
                inst.segs.push(sp);
            }
        } else {
            inst.ended = true;
        }
        inst.nav = nav;
        // Layers start in the current states without a ramp.
        for (&g, &v) in &self.states {
            inst.ramps.insert(g, StateRamp { from: v, to: v, start: 0, len: 0 });
        }
        self.stats.music_started += 1;
        self.music.push(inst);
    }

    /// Stops music: `target` = root node (None = all), only on `obj` if set.
    pub(crate) fn music_stop(&mut self, target: Option<u32>, obj: Option<GameObject>, at: u64, fade_ms: f32) {
        let len = ms(fade_ms.max(10.0) as f64);
        for m in &mut self.music {
            if target.is_none_or(|t| t == m.root) && obj.is_none_or(|o| o == m.object) && m.stop.is_none() {
                m.stop = Some((at as i64, len));
            }
        }
    }

    fn log_music(&mut self, what: String) {
        if self.verbose {
            println!("music {:.2}s: {what}", self.frame as f64 / OUTPUT_RATE as f64);
        }
        self.music_log.push(MusicEvent { at: self.frame, what });
    }

    /// Transition from the playing segment `cur` to the next segment of
    /// `nav` at `sync` using `rule` (switch changes and playlist steps).
    fn transition(&mut self, inst: &mut MusicInstance, cur: usize, rule: Option<TransitionRule>, sync: i64, next: Option<(u32, Vec<u32>)>) {
        let obj = inst.object;
        {
            let c = &mut inst.segs[cur];
            c.successor = true;
            let full_end = c.end;
            let at_exit = sync >= c.exit;
            let post_exit = rule.as_ref().is_none_or(|r| r.src_rule.play_post_exit);
            if !(at_exit && post_exit) {
                c.end = c.end.min(sync);
            }
            if let Some(r) = rule.as_ref().filter(|r| r.src_rule.fade.time_ms > 0) {
                let f: MusicFade = r.src_rule.fade;
                let a = sync + ms(f.offset_ms as f64);
                let b = a + ms(f.time_ms as f64);
                c.fade_out = Some((a, b, f.curve));
                // The fade may run past the sync point, never past the segment.
                c.end = c.end.max(b).min(full_end);
            }
        }
        let mut entry_at = sync;
        if let Some(t) = rule.as_ref().and_then(|r| r.transition.clone()) {
            let dst = TransDstRule {
                fade: t.fade_in,
                cue_filter: 0,
                jump_to: 0,
                entry_type: 0,
                play_pre_entry: t.play_pre_entry,
                match_source_cue_name: false,
            };
            if let Some(mut sp) = self.schedule_segment(t.segment, vec![t.segment], sync, Some(&dst), obj) {
                sp.successor = true;
                if t.fade_out.time_ms > 0 {
                    let a = sp.exit + ms(t.fade_out.offset_ms as f64);
                    sp.fade_out = Some((a, a + ms(t.fade_out.time_ms as f64), t.fade_out.curve));
                }
                if !t.play_post_exit {
                    sp.end = sp.end.min(sp.exit);
                }
                entry_at = sp.exit;
                inst.segs.push(sp);
            }
        }
        if let Some((seg, path)) = next {
            let dst = rule.as_ref().map(|r| r.dst_rule.clone());
            if let Some(sp) = self.schedule_segment(seg, path, entry_at, dst.as_ref(), obj) {
                inst.segs.push(sp);
            }
        }
    }

    /// Finds a switch in the navigation chain whose value changed; returns
    /// its id, the new value, the new child, the switch's depth in the
    /// segment paths and whether the child stays the same.
    fn changed_switch(&self, nav: &Nav, obj: GameObject, depth: usize) -> Option<(u32, u32, u32, usize, bool)> {
        match nav {
            Nav::Switch { id, value, child_id, child } => {
                let Some(HircKind::MusicSwitch(s)) = self.objects.get(id).map(|o| &o.kind) else { return None };
                let v = self.switch_value(obj, s.group_type, s.group_id).unwrap_or(s.default_switch);
                if v != *value {
                    let target = s.switches.iter().find(|(x, _)| *x == v).map_or(0, |(_, n)| *n);
                    return Some((*id, v, target, depth, target == *child_id));
                }
                child.as_ref().and_then(|c| self.changed_switch(c, obj, depth + 1))
            }
            _ => None,
        }
    }

    /// Sets the value of a switch in the navigation chain and, unless
    /// `keep_child`, replaces its child.
    fn retarget(&mut self, nav: &mut Nav, r: &Retarget, obj: GameObject) {
        if let Nav::Switch { id: sid, value: v, child_id, child } = nav {
            if *sid == r.switch {
                *v = r.value;
                if !r.keep_child {
                    *child_id = r.target;
                    *child = if r.target != 0 { self.make_nav(r.target, obj, r.jump_to).map(Box::new) } else { None };
                }
                return;
            }
            if let Some(c) = child.as_mut() {
                self.retarget(c, r, obj);
            }
        }
    }

    /// Index of the segment that drives transitions: the latest scheduled one.
    fn cursor(inst: &MusicInstance) -> Option<usize> {
        inst.segs.iter().rposition(|s| !s.successor).or(if inst.segs.is_empty() { None } else { Some(inst.segs.len() - 1) })
    }

    /// Per-block music logic (`frames` = block length).
    pub(crate) fn music_update(&mut self, frames: usize) {
        if self.music.is_empty() {
            return;
        }
        let now = self.frame as i64;
        let block_end = now + frames as i64;
        let mut all = std::mem::take(&mut self.music);
        for inst in &mut all {
            let obj = inst.object;
            // 1. Switch changes → transitions.
            if let Some((sw, value, target, depth, same)) = self.changed_switch(&inst.nav, obj, 0) {
                match Self::cursor(inst) {
                    Some(mut cur) if !same && inst.stop.is_none() => {
                        // A successor that has not reached its entry cue yet is
                        // dropped: the transition leaves from its predecessor.
                        let entry_of = |e: &Self, s: &SegPlay| s.t0 + e.music_segment(s.id).map_or(0, |m| ms(m.entry_ms()));
                        if cur > 0 && now < entry_of(self, &inst.segs[cur]) && inst.segs[cur - 1].exit >= now {
                            inst.segs.truncate(cur);
                            cur -= 1;
                            let full = self.music_segment(inst.segs[cur].id).map_or(0, |m| ms(m.duration_ms));
                            let p = &mut inst.segs[cur];
                            p.successor = false;
                            p.fade_out = None;
                            p.end = p.t0 + full;
                        }
                        let c = inst.segs[cur].clone();
                        // Source = what plays below the switch (container or segment).
                        let src: Vec<u32> = c.path.iter().skip(depth + 1).copied().collect();
                        let rule = best_rule(self.rules_of(sw), &src, &[target]).cloned();
                        let sync_type = rule.as_ref().map_or(7, |r| r.src_rule.sync_type);
                        let sync = self.sync_point(&c, sync_type, now);
                        // A successor scheduled after the cursor is replaced.
                        inst.segs.truncate(cur + 1);
                        let jump_to = rule.as_ref().map_or(0, |r| r.dst_rule.jump_to);
                        self.retarget(&mut inst.nav, &Retarget { switch: sw, value, target, jump_to, keep_child: false }, obj);
                        inst.ended = false;
                        let next = self.nav_next(&mut inst.nav);
                        self.log_music(format!(
                            "switch {} = {}: node {} -> {target} at {:.3}s (sync type {sync_type}){}",
                            self.names.label(sw),
                            self.names.label(value),
                            src.first().copied().unwrap_or(0),
                            sync as f64 / OUTPUT_RATE as f64,
                            next.as_ref().map_or(String::new(), |n| format!(", first segment {}", n.0))
                        ));
                        self.transition(inst, cur, rule, sync, next);
                    }
                    _ => self.retarget(&mut inst.nav, &Retarget { switch: sw, value, target, jump_to: 0, keep_child: same }, obj),
                }
            }
            // 2. Playlist / sequence: schedule the successor before the exit cue.
            for _ in 0..8 {
                let Some(cur) = Self::cursor(inst) else { break };
                if inst.ended || inst.stop.is_some() || inst.segs[cur].successor || inst.segs[cur].exit > block_end + LOOKAHEAD {
                    break;
                }
                let c = inst.segs[cur].clone();
                let Some((next_seg, next_path)) = self.nav_next(&mut inst.nav) else {
                    inst.segs[cur].successor = true;
                    inst.ended = true;
                    break;
                };
                // Rule from the deepest container shared by both paths.
                let container = c.path.iter().zip(&next_path).take_while(|(a, b)| a == b).map(|(a, _)| *a).last().unwrap_or(inst.root);
                let rule = best_rule(self.rules_of(container), &[c.id], &[next_seg]).cloned();
                self.log_music(format!("segment {} -> {next_seg} at exit cue {:.3}s", c.id, c.exit as f64 / OUTPUT_RATE as f64));
                self.transition(inst, cur, rule, c.exit, Some((next_seg, next_path)));
            }
            // 3. State changes → per-group ramps at the group's sync point.
            let changes: Vec<(u32, u32)> =
                self.states.iter().filter(|(g, v)| inst.ramps.get(g).is_none_or(|r| r.to != **v)).map(|(g, v)| (*g, *v)).collect();
            for (g, v) in changes {
                let from = inst.ramps.get(&g).map_or(0, |r| r.to);
                let sync_type = inst
                    .segs
                    .iter()
                    .flat_map(|s| s.clips.iter())
                    .flat_map(|c| c.chain.iter())
                    .filter_map(|n| self.objects.get(n).and_then(|o| o.node()))
                    .flat_map(|n| n.state_groups.iter())
                    .find(|sg| sg.group_id == g)
                    .map_or(0, |sg| sg.sync_type as u32);
                let start = match Self::cursor(inst) {
                    Some(cur) if sync_type != 0 => {
                        let c = inst.segs[cur].clone();
                        self.sync_point(&c, sync_type, now)
                    }
                    _ => now,
                };
                let len = ms(self.state_groups.get(&g).map_or(0, |i| i.transition_ms(from, v)) as f64);
                inst.ramps.insert(g, StateRamp { from, to: v, start, len });
                let line = format!(
                    "state {} {} -> {} at {:.2}s over {:.2}s",
                    self.names.label(g),
                    self.names.label(from),
                    self.names.label(v),
                    start as f64 / OUTPUT_RATE as f64,
                    len as f64 / OUTPUT_RATE as f64
                );
                self.log_music(line);
            }
            // 4. Retire finished segments / instances.
            inst.segs.retain(|s| s.end > now);
            if let Some((a, len)) = inst.stop {
                if now >= a + len {
                    inst.done = true;
                }
            }
            if inst.segs.is_empty() {
                inst.done = true;
            }
        }
        all.retain(|m| !m.done);
        // Instances created by events during this update are kept.
        all.append(&mut self.music);
        self.music = all;
    }

    /// Volume offset (dB) of a state for a node chain.
    fn state_offset(&self, chain: &[u32], group: u32, state: u32) -> f32 {
        let mut db = 0.0;
        for n in chain {
            let Some(node) = self.objects.get(n).and_then(|o| o.node()) else { continue };
            for sg in node.state_groups.iter().filter(|sg| sg.group_id == group) {
                for (s, inst) in &sg.states {
                    if *s == state {
                        if let Some(HircKind::State(props)) = self.objects.get(inst).map(|o| &o.kind) {
                            db += props.iter().filter(|p| p.id == prop::VOLUME).map(|p| p.f32()).sum::<f32>();
                        }
                    }
                }
            }
        }
        db
    }

    fn ramp_db(&self, chain: &[u32], ramps: &HashMap<u32, StateRamp>, f: i64) -> f32 {
        let mut db = 0.0;
        for (&g, r) in ramps {
            let b = self.state_offset(chain, g, r.to);
            let a = if r.from == r.to { b } else { self.state_offset(chain, g, r.from) };
            db += if f >= r.start + r.len {
                b
            } else if f < r.start {
                a
            } else {
                // Volume transitions interpolate the linear gain (a dB ramp
                // would leave a hole in the middle of a layer crossfade).
                let t = (f - r.start) as f32 / r.len.max(1) as f32;
                let g = db_to_gain(a) + (db_to_gain(b) - db_to_gain(a)) * t;
                20.0 * g.max(1e-10).log10()
            };
        }
        db
    }

    /// Output buses of the music clips audible in the next `frames` frames.
    pub(crate) fn music_active_buses(&self, set: &mut std::collections::HashSet<u32>, frames: usize) {
        let (b0, b1) = (self.frame as i64, self.frame as i64 + frames as i64);
        for inst in &self.music {
            for seg in &inst.segs {
                for c in &seg.clips {
                    let lo = b0.max(seg.begin).max(seg.t0 + c.start);
                    let hi = b1.min(seg.end).min(seg.t0 + c.end);
                    if lo < hi {
                        set.insert(c.bus);
                    }
                }
            }
        }
    }

    /// Mixes the music instances into `out` (interleaved stereo, current block).
    pub(crate) fn music_mix(&mut self, out: &mut [f32]) {
        if self.music.is_empty() {
            return;
        }
        let frames = (out.len() / 2) as i64;
        let b0 = self.frame as i64;
        let b1 = b0 + frames;
        let master = self.master_gain;
        let music = std::mem::take(&mut self.music);
        for inst in &music {
            let stop_env = |f: i64| match inst.stop {
                Some((a, len)) if f >= a => (1.0 - (f - a) as f32 / len.max(1) as f32).max(0.0),
                _ => 1.0,
            };
            for seg in &inst.segs {
                for c in &seg.clips {
                    let lo = b0.max(seg.begin).max(seg.t0 + c.start);
                    let hi = b1.min(seg.end).max(lo).min(seg.t0 + c.end);
                    if lo >= hi {
                        continue;
                    }
                    // Gain at both ends of the span, linearly ramped between
                    // (the bus gain ramps over the whole block).
                    let (bus0, bus1) = self.buses.block_gain(c.bus);
                    let bus_at = |f: i64| bus0 + (bus1 - bus0) * (f - b0) as f32 / frames.max(1) as f32;
                    let gain_at = |f: i64| {
                        let mut db = c.base_db + self.ramp_db(&c.chain, &inst.ramps, f);
                        let mut g = 1.0;
                        for a in &c.automation {
                            if matches!(a.kind, 0 | 2 | 3) {
                                let x = (f - seg.t0 - c.start) as f32 / OUTPUT_RATE as f32;
                                let curve = mgrr_formats::bnk::Curve { scaling: 2, points: a.points.clone() };
                                g *= (eval_curve(&curve, x) + 1.0).clamp(0.0, 4.0);
                            }
                        }
                        if db < -95.0 {
                            db = -200.0;
                        }
                        db_to_gain(db) * g * master * bus_at(f)
                    };
                    let (g0, g1) = (gain_at(lo), gain_at(hi));
                    if g0 < 1e-5 && g1 < 1e-5 {
                        continue;
                    }
                    let ch = c.pcm.channels as usize;
                    let n = c.pcm.frames() as f64;
                    let s = &c.pcm.samples;
                    let span = (hi - lo) as f32;
                    for f in lo..hi {
                        let env = seg.envelope(f) * stop_env(f);
                        if env <= 0.0 {
                            continue;
                        }
                        let g = (g0 + (g1 - g0) * (f - lo) as f32 / span) * env;
                        let pos = ((f - seg.t0 - c.play_at) as f64 * c.step).rem_euclid(n);
                        let i0 = pos as usize;
                        let i1 = if i0 + 1 >= n as usize { 0 } else { i0 + 1 };
                        let t = (pos - i0 as f64) as f32;
                        let o = ((f - b0) * 2) as usize;
                        if ch == 1 {
                            let x = s[i0] + (s[i1] - s[i0]) * t;
                            out[o] += x * g * std::f32::consts::FRAC_1_SQRT_2;
                            out[o + 1] += x * g * std::f32::consts::FRAC_1_SQRT_2;
                        } else {
                            for k in 0..2 {
                                let a = s[i0 * ch + k];
                                let b = s[i1 * ch + k];
                                out[o + k] += (a + (b - a) * t) * g;
                            }
                        }
                    }
                }
            }
        }
        let mut music = music;
        music.append(&mut self.music);
        self.music = music;
    }

    /// Decodes every media file reachable from a music node (so that
    /// real-time playback does not stall on the first transition).
    pub fn preload_music(&mut self, node: u32) -> usize {
        let mut todo = vec![node];
        let mut seen = std::collections::HashSet::new();
        let mut n = 0;
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            match self.objects.get(&id).map(|o| o.kind.clone()) {
                Some(HircKind::MusicTrack(t)) => {
                    for s in &t.sources {
                        if self.pcm_for_media(s.plugin, s.source_id, s.file_id, s.stream_type).is_some() {
                            n += 1;
                        }
                    }
                }
                Some(HircKind::MusicSwitch(s)) => {
                    todo.extend(s.switches.iter().map(|x| x.1));
                    todo.extend(s.music.children.iter().copied());
                    todo.extend(s.rules.iter().filter_map(|r| r.transition.as_ref().map(|t| t.segment)));
                }
                Some(HircKind::MusicRanSeq(s)) => {
                    todo.extend(s.music.children.iter().copied());
                    todo.extend(s.rules.iter().filter_map(|r| r.transition.as_ref().map(|t| t.segment)));
                }
                Some(HircKind::MusicSegment(s)) => todo.extend(s.music.children.iter().copied()),
                Some(HircKind::Event(actions)) => {
                    for a in actions {
                        if let Some(HircKind::Action(act)) = self.objects.get(&a).map(|o| &o.kind) {
                            todo.push(act.target);
                        }
                    }
                }
                _ => {}
            }
        }
        n
    }

    /// What the music instances play now.
    pub fn music_status(&self) -> Vec<MusicStatus> {
        let now = self.frame as i64;
        self.music
            .iter()
            .map(|m| {
                let segs: Vec<&SegPlay> = m.segs.iter().filter(|s| s.begin <= now && now < s.end).collect();
                let tracks = segs
                    .iter()
                    .flat_map(|s| s.clips.iter())
                    .map(|c| (c.track, c.base_db + self.ramp_db(&c.chain, &m.ramps, now)))
                    .collect();
                MusicStatus { root: m.root, segments: segs.iter().map(|s| s.id).collect(), tracks }
            })
            .collect()
    }

    /// Transitions so far.
    pub fn music_log(&self) -> &[MusicEvent] {
        &self.music_log
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mgrr_formats::bnk::{TransSrcRule, TransitionRule};

    fn rule(src: u32, dst: u32, sync: u32) -> TransitionRule {
        let fade = MusicFade { time_ms: 0, curve: 4, offset_ms: 0 };
        TransitionRule {
            src,
            dst,
            src_rule: TransSrcRule { fade, sync_type: sync, cue_filter: 0, play_post_exit: true },
            dst_rule: TransDstRule { fade, cue_filter: 0, jump_to: 0, entry_type: 0, play_pre_entry: true, match_source_cue_name: false },
            transition: None,
        }
    }

    #[test]
    fn most_specific_rule_wins() {
        let any = u32::MAX;
        let rules = vec![rule(any, any, 7), rule(10, any, 6), rule(any, 20, 2), rule(10, 20, 3)];
        assert_eq!(best_rule(&rules, &[10], &[20]).unwrap().src_rule.sync_type, 3);
        assert_eq!(best_rule(&rules, &[11], &[20]).unwrap().src_rule.sync_type, 2);
        assert_eq!(best_rule(&rules, &[10], &[21]).unwrap().src_rule.sync_type, 6);
        assert_eq!(best_rule(&rules, &[11], &[21]).unwrap().src_rule.sync_type, 7);
        assert!(best_rule(&rules[1..2], &[11], &[21]).is_none());
    }

    #[test]
    fn meter_lengths() {
        let m = MeterInfo { grid_period_ms: 0.0, grid_offset_ms: 0.0, tempo: 120.0, beats_per_bar: 4, beat_value: 4 };
        assert!((m.beat_ms() - 500.0).abs() < 1e-9);
        assert!((m.bar_ms() - 2000.0).abs() < 1e-9);
        let m = MeterInfo { tempo: 115.0, beats_per_bar: 6, beat_value: 8, ..m };
        assert!((m.bar_ms() - 6.0 * 60_000.0 / 115.0 / 2.0).abs() < 1e-6);
    }
}
