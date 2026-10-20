//! Object base (`Behavior`) motion members in 0x00A94510..0x00A96660
//! (`Blade engine: Object base`): rider notify, the motion map +0x774,
//! play-by-name, the motion-player wrappers (blend, frame, length, rate,
//! stop, flags, scale), the frame-reached test, the seq BXM name, the motion
//! event forward and the attach-state copy.
//!
//! Every wrapper goes through the model (+0x4F0, `0x00A7C890`) and, for most
//! calls, its motion player (`0x00E26E90`); both checks are
//! [`MotionHost::has_model`] / [`MotionHost::has_player`]. The player calls
//! are host methods named by exe callee.
#![allow(dead_code)]

/// One 0x30-byte motion map entry (+0x774): the id, its slot, and the
/// previous frame at +0x28.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MapEntry {
    pub id: i32,
    pub slot: i32,
    pub prev_28: f32,
}

/// Engine calls of the motion wrappers.
pub trait MotionHost {
    /// +0x4F0 set and `0x00A7C890` non-null.
    fn has_model(&self) -> bool;
    /// `0x00E26E90` non-null.
    fn has_player(&self) -> bool;
    /// `0x00E33270(x)`: slot of a motion index (`None` = current).
    fn slot_of(&mut self, idx: Option<i32>) -> i32;
    /// `0x008D7D70`: motion index of a map id.
    fn map_index(&mut self, id: i32) -> i32;
    /// `0x00E36970` current frame / `0x00E36A50` length / `0x00E36840`
    /// play direction / `0x0043F390` loop end of a slot.
    fn frame(&mut self, slot: i32) -> f32;
    fn length(&mut self, slot: i32) -> f32;
    fn direction(&mut self, slot: i32) -> f32;
    fn loop_end(&mut self, slot: i32) -> f32;
    /// `0x00A94CE0`: motion of a slot finished.
    fn finished(&mut self, slot: i32) -> bool;
    /// `0x00A950A0`: the motion past frame t.
    fn past_frame(&mut self, slot: i32, t: f32) -> bool;
    /// `0x00E3A1E0(slot, bit)`: one seq flag.
    fn seq_flag(&mut self, slot: i32, bit: u32) -> bool;
    /// `0x00E366B0`: current motion name.
    fn name(&mut self) -> u32;
    /// `0x00E368B0` set frame / `0x00E36910` set frame (copy form).
    fn set_frame(&mut self, a: u32, b: f32);
    fn set_frame_copy(&mut self, slot: i32, f: f32);
    /// Model +0xF4 vfunc +0x1C.
    fn blend_vt1c(&mut self, v: u32);
    /// Model +0xE4..+0xEC scale.
    fn scale(&mut self) -> &mut [f32; 3];
    /// `0x00E36720` rate, `0x00E3A1A0` stop, `0x00E33870`, `0x00E33780(i)`.
    fn rate(&mut self, a: u32, b: u32);
    fn stop(&mut self, slot: Option<(i32, u32, u32)>);
    fn e33870(&mut self, a: u32, b: u32) -> u32;
    fn e33780(&mut self, i: u32) -> u32;
    /// `0x00E36510` set a blend parameter, `0x00E35DE0` blend nodes (on the
    /// model's +0x98).
    fn blend_param(&mut self, a: u32, b: u32, c: u32, d: u32);
    fn blend_nodes(&mut self, a: u32, b: u32);
    /// Model +0x94 bit 0 and the flag word +0x280.
    fn model_94(&self) -> u32;
    fn model_280(&mut self) -> &mut u32;
}

/// Original: 0x00A945C0 / 0x00A94600 (map entry by id, two copies).
pub fn map_entry(map: &[MapEntry], id: i32) -> Option<&MapEntry> {
    map.iter().find(|e| e.id == id)
}

/// Original: 0x00A95CA0 (slot of an id, -1 when absent).
pub fn map_slot(map: &[MapEntry], id: i32) -> i32 {
    map_entry(map, id).map_or(-1, |e| e.slot)
}

/// Original: 0x00A95CE0 (some entry has slot `slot`; the exe compares the
/// entry's +4).
pub fn map_has_slot(map: &[MapEntry], slot: i32) -> bool {
    map.iter().any(|e| e.slot == slot)
}

/// Rider calls of 0x00A94510.
pub trait RiderHost {
    /// The rider (`0x00A7C8A0`) vfunc +0x260(v, model) / +0x258(v, a, model).
    fn vt_260(&mut self, v: u32, model: u32);
    fn vt_258(&mut self, v: u32, a: u32, model: u32);
}

/// Original: 0x00A94510 (`Behavior` +0x25C: notify the rider / ridden).
pub fn rider_notify(v: u32, a: u32, b: u32, model_4f0: u32, h: &mut dyn RiderHost) {
    if a != 0 {
        h.vt_260(v, model_4f0);
    }
    if b != 0 {
        h.vt_258(v, a, model_4f0);
    }
}

/// The bits of `DAT_018B9174` that mark phases 0xC00 / 0xD00.
pub fn seq_phase(phase_word: u32) -> bool {
    matches!(phase_word & 0xF00, 0xC00 | 0xD00)
}

/// Play calls of 0x00A94640.
pub trait PlayHost {
    fn has_model(&self) -> bool;
    /// `0x00E355E0(name)` + `0x00E3FEA0(..)`: the play; its result.
    fn play(&mut self, name: &str, flags: u32) -> i32;
    /// Vfunc +0x98(0): the object's DAT name.
    fn dat_name(&mut self) -> String;
    /// Vfunc +0x9C(name): the seq BXM of a name.
    fn seq_bxm(&mut self, name: &str) -> u32;
    fn has_player(&self) -> bool;
    /// `0x00E3FA90(bxm, &+0x498, play)`.
    fn seq_bind(&mut self, bxm: u32, w498: u32, play: i32);
}

/// Original: 0x00A94640 (play a motion by name). -1 without a model. In
/// phases 0xC00 / 0xD00 the `<dat>_<name>` seq BXM is bound too unless flag
/// 0x400 is set (the name is cut at 63 characters).
pub fn play_by_name(name: &str, flags: u32, phase_word: u32, w498: u32, h: &mut dyn PlayHost) -> i32 {
    if !h.has_model() {
        return -1;
    }
    let r = h.play(name, flags);
    if !seq_phase(phase_word) {
        return r;
    }
    let mut seq = format!("{}_{}", h.dat_name(), name);
    seq.truncate(0x3F);
    if flags & 0x400 == 0 {
        let bxm = h.seq_bxm(&seq);
        if h.has_player() {
            h.seq_bind(bxm, w498, r);
        }
    }
    r
}

/// Original: 0x00A947E0 (set a blend parameter, `0x00E36510`).
pub fn blend_param(h: &mut dyn MotionHost, a: u32, b: u32, c: u32, d: u32) {
    if h.has_model() && h.has_player() {
        h.blend_param(a, b, c, d);
    }
}

/// Original: 0x00A94BC0 (blend nodes, `0x00E35DE0` on the model's +0x98).
pub fn blend_nodes(h: &mut dyn MotionHost, a: u32, b: u32) {
    if h.has_model() {
        h.blend_nodes(a, b);
    }
}

/// Original: 0x00A94C20 (current motion slot; -1 without a model).
pub fn current_slot(h: &mut dyn MotionHost) -> i32 {
    if h.has_model() {
        h.slot_of(None)
    } else {
        -1
    }
}

/// Original: 0x00A94C70 (slot of a map id; -1 without a model).
pub fn slot_of_id(h: &mut dyn MotionHost, id: i32) -> i32 {
    let i = h.map_index(id);
    if h.has_model() {
        h.slot_of(Some(i))
    } else {
        -1
    }
}

/// Original: 0x00A94D60 (motion of a slot index finished; false without a model).
pub fn finished(h: &mut dyn MotionHost, idx: i32) -> bool {
    if !h.has_model() {
        return false;
    }
    let s = h.slot_of(Some(idx));
    h.finished(s)
}

/// Original: 0x00A94DB0 (motion of a map id finished).
pub fn finished_id(h: &mut dyn MotionHost, id: i32) -> bool {
    let i = h.map_index(id);
    finished(h, i)
}

/// Original: 0x00A95270 (map id past an integer frame, `0x00A950A0`).
pub fn past_frame_id(h: &mut dyn MotionHost, id: i32, frame: i32) -> bool {
    let i = h.map_index(id);
    if !h.has_model() {
        return false;
    }
    let s = h.slot_of(Some(i));
    h.past_frame(s, frame as f32)
}

/// The frame-reached rule of 0x00A952E0 (t in seconds, `prev` the entry's
/// +0x28, `cur` the current frame or -1 without a player, `dir` the play
/// direction when there is a player, `end` the loop end, `lo` =
/// `PTR_0163B564` = 0.0).
pub fn reached(t: f32, prev: f32, cur: f32, dir: Option<f32>, end: impl FnOnce() -> f32) -> bool {
    const LO: f32 = 0.0;
    if prev == cur {
        return false;
    }
    if let Some(d) = dir {
        if d <= 0.0 {
            if d >= 0.0 {
                return false;
            }
            // Backwards.
            if cur < prev {
                return cur <= t && t < prev;
            }
            let e = end();
            if e <= t && t <= prev {
                return true;
            }
            return !(t < cur) && !(0.0 < t);
        }
    }
    if prev < cur {
        return prev < t && t <= cur;
    }
    // Wrapped past the loop end.
    let e = end();
    (t <= e && prev < t) || (LO <= t && t <= cur)
}

/// Original: 0x00A952E0 (frame `frames` (1/60 s) reached this tick). False
/// without a model or for slot -1.
pub fn frame_reached(h: &mut dyn MotionHost, map: &[MapEntry], slot: i32, frames: f32) -> bool {
    if !h.has_model() || slot == -1 {
        return false;
    }
    let t = frames * (1.0 / 60.0);
    let prev = map_entry(map, slot).map_or(0.0, |e| e.prev_28);
    let player = h.has_player();
    let cur = if player { h.frame(slot) } else { -1.0 };
    if prev == cur {
        return false;
    }
    let dir = if h.has_player() { Some(h.direction(slot)) } else { None };
    reached(t, prev, cur, dir, || h.loop_end(slot))
}

/// Original: 0x00A95540 (integer form of 0x00A952E0).
pub fn frame_reached_i(h: &mut dyn MotionHost, map: &[MapEntry], slot: i32, frames: i32) -> bool {
    frame_reached(h, map, slot, frames as f32)
}

/// Original: 0x00A955E0 / 0x00A95630 (frame reached for a map id; float /
/// integer frame).
pub fn frame_reached_id(h: &mut dyn MotionHost, map: &[MapEntry], id: i32, frames: f32) -> bool {
    let i = h.map_index(id);
    let s = h.slot_of(Some(i));
    frame_reached(h, map, s, frames)
}

/// `0x00FDBC60`: float to int (inferred: the CRT truncating `_ftol`).
pub fn ftol(v: f32) -> i32 {
    v as i32
}

fn guarded(h: &mut dyn MotionHost, slot: i32, f: impl FnOnce(&mut dyn MotionHost) -> f32) -> f32 {
    if !h.has_model() || slot == -1 {
        return 0.0;
    }
    if h.has_player() {
        f(h)
    } else {
        -1.0
    }
}

/// Original: 0x00A95680 (motion length in frames; 0 without a model or for
/// slot -1, -1 without a player).
pub fn length(h: &mut dyn MotionHost, slot: i32) -> f32 {
    guarded(h, slot, |h| h.length(slot))
}

/// Original: 0x00A957B0 (length as an int).
pub fn length_i(h: &mut dyn MotionHost, slot: i32) -> i32 {
    ftol(length(h, slot))
}

/// Original: 0x00A95840 (length of a map id as an int). Without a model or
/// slot the exe converts an unset x87 value (inferred: 0).
pub fn length_id_i(h: &mut dyn MotionHost, id: i32) -> i32 {
    let i = h.map_index(id);
    if h.has_model() {
        let s = h.slot_of(Some(i));
        if s != -1 {
            return length_i(h, s);
        }
    }
    0
}

/// Original: 0x00A958C0 (current frame; 0 without a model or for slot -1,
/// -1 without a player).
pub fn frame(h: &mut dyn MotionHost, slot: i32) -> f32 {
    guarded(h, slot, |h| h.frame(slot))
}

/// Original: 0x00A95980 (current frame of a map id; 0 when none).
pub fn frame_id(h: &mut dyn MotionHost, id: i32) -> f32 {
    let i = h.map_index(id);
    if h.has_model() {
        let s = h.slot_of(Some(i));
        if s != -1 {
            return frame(h, s);
        }
    }
    0.0
}

/// Original: 0x00A959F0 (current frame as an int).
pub fn frame_i(h: &mut dyn MotionHost, slot: i32) -> i32 {
    ftol(frame(h, slot))
}

/// Original: 0x00A95D20 (the 32 seq flags of a slot as a bit mask).
pub fn seq_flags(h: &mut dyn MotionHost, slot: i32) -> u32 {
    (0..32).map(|i| 1u32 << i).filter(|&b| h.seq_flag(slot, b)).fold(0, |a, b| a | b)
}

/// Original: 0x00A95DF0 (current motion name; 0 without a model).
pub fn name(h: &mut dyn MotionHost) -> u32 {
    if h.has_model() {
        h.name()
    } else {
        0
    }
}

/// Original: 0x00A95E60 (set the motion frame, `0x00E368B0`).
pub fn set_frame(h: &mut dyn MotionHost, a: u32, f: f32) {
    if h.has_model() && h.has_player() {
        h.set_frame(a, f);
    }
}

/// Original: 0x00A95EE0 (copy another object's frame of `slot`). `other`
/// is the other object's frame lookup: `None` = no other object; its
/// result 0 without a model, -1 without a player.
pub fn copy_frame(h: &mut dyn MotionHost, slot: i32, other: Option<f32>) {
    let Some(f) = other else { return };
    if h.has_model() && h.has_player() {
        h.set_frame_copy(slot, f);
    }
}

/// The other object's side of 0x00A95EE0.
pub fn other_frame(other: &mut dyn MotionHost, slot: i32) -> f32 {
    if !other.has_model() {
        return 0.0;
    }
    if other.has_player() {
        other.frame(slot)
    } else {
        -1.0
    }
}

/// Original: 0x00A95F70 (model +0xF4 vfunc +0x1C).
pub fn blend_vt1c(h: &mut dyn MotionHost, v: u32) {
    if h.has_model() {
        h.blend_vt1c(v);
    }
}

/// Original: 0x00A95FB0 (uniform motion scale +0xE4..+0xEC).
pub fn set_scale(h: &mut dyn MotionHost, s: f32) {
    if h.has_model() {
        *h.scale() = [s; 3];
    }
}

/// Original: 0x00A95FF0 (motion scale vector).
pub fn set_scale_v(h: &mut dyn MotionHost, s: [f32; 3]) {
    if h.has_model() {
        *h.scale() = s;
    }
}

/// Original: 0x00A96030 (motion rate, `0x00E36720`).
pub fn rate(h: &mut dyn MotionHost, a: u32, b: u32) {
    if h.has_model() && h.has_player() {
        h.rate(a, b);
    }
}

/// Original: 0x00A96070 (stop the motion, `0x00E3A1A0`).
pub fn stop(h: &mut dyn MotionHost) {
    if h.has_model() {
        h.stop(None);
    }
}

/// Original: 0x00A96090 (stop the motion of a map id).
pub fn stop_id(h: &mut dyn MotionHost, id: i32, a: u32, b: u32) {
    let s = slot_of_id(h, id);
    if h.has_model() {
        h.stop(Some((s, a, b)));
    }
}

/// Original: 0x00A96130 (`0x00E33870(a, b)`; 0 without a player).
pub fn e33870(h: &mut dyn MotionHost, a: u32, b: u32) -> u32 {
    if h.has_model() && h.has_player() {
        h.e33870(a, b)
    } else {
        0
    }
}

/// Original: 0x00A96270 (+0x790 / +0x794 = `0x00E33780(0 / 1)` for models
/// with bit 0 of +0x94; 0 otherwise).
pub fn read_790(h: &mut dyn MotionHost) -> [u32; 2] {
    let mut out = [0; 2];
    if h.has_model() && h.model_94() & 1 != 0 {
        for (i, o) in out.iter_mut().enumerate() {
            *o = if h.has_player() { h.e33780(i as u32) } else { 0 };
        }
    }
    out
}

/// Original: 0x00A962D0 (model flag word +0x280 bits 0 / 1, models with
/// bit 0 of +0x94): `b` set clears both; else `a` set clears bit 0 and sets
/// bit 1; else bit 0 set and bit 1 cleared.
pub fn set_280(h: &mut dyn MotionHost, a: bool, b: bool) {
    if !(h.has_model() && h.model_94() & 1 != 0) {
        return;
    }
    let p = h.has_player();
    if !p {
        return;
    }
    let w = h.model_280();
    if b {
        *w &= !3;
    } else if a {
        *w = (*w & !1) | 2;
    } else {
        *w = (*w | 1) & !2;
    }
}

/// Original: 0x00A96360 (seq BXM name `<name>_<n>_seq.bxm`, n = vfunc
/// +0x94, loaded by `0x00DE4500`; 63 characters max).
pub fn seq_file_name(name: &str, n: i32) -> String {
    let mut s = format!("{name}_{n}_seq.bxm");
    s.truncate(0x3F);
    s
}

/// The record 0x00A963E0 pushes into the event list +0x7A0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventRec {
    pub w140: u32,
    pub model_24: u32,
    pub w110: u32,
    pub w144: i32,
}

/// Original: 0x00A963E0 (motion event): events with +0x144 != -1 go into
/// the list +0x7A0 (vfunc +8); every event then goes to `0x00E00FB0` on
/// the model +0x24's sequence (`0x00E00260`).
pub fn motion_event(
    ev: EventRec,
    list: Option<&mut Vec<EventRec>>,
    mut forward: impl FnMut(u32, u32),
) {
    if ev.w144 != -1 {
        if let Some(l) = list {
            l.push(ev);
        }
    }
    forward(ev.model_24, ev.w110);
}

/// Original: 0x00A96470 (model +0x54 = 1 when 0).
pub fn model_54_set(w: &mut u32) {
    if *w == 0 {
        *w = 1;
    }
}

/// The motion work's +0x3C flag and +0x40 room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MotionWork3c {
    pub on_3c: u32,
    pub room_40: u32,
}

/// Original: 0x00A96490: +0x674 = 1; the motion work +0x588 is switched on,
/// taking the current room (`0x009F8B60`) when it was off.
pub fn motion_work_on(w674: &mut u32, work: Option<&mut MotionWork3c>, room: u32) {
    *w674 = 1;
    if let Some(w) = work {
        if w.on_3c == 0 {
            w.room_40 = room;
        }
        w.on_3c = 1;
    }
}

/// Original: 0x00A964E0 (empty).
pub fn nop() {}

/// The other object as 0x00A964F0 sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CopySrc {
    pub w51c: u32,
    pub w83c: u32,
    pub w840: u32,
    pub w844: u32,
    pub id_4b0: u32,
    /// `BehaviorEmBody` (RTTI `0x01BE9CA0`); with it, its base
    /// (`0x00ACDEA0`): (+0x83C, +0xA50).
    pub em_body: Option<Option<(u32, u32)>>,
}

/// Original: 0x00A964F0 (copy the attach state of another object): +0x83C
/// from its +0x51C, then `0x00942E00(&model, arg)` calls by its class:
/// non-body objects with +0x83C set (arg 0); bodies through their base when
/// it has +0x83C and this object is no body (arg base +0xA50); baseless
/// bodies by id (0x2C08E / F with `0x00D46780`, 0x2808E / F and 0x20133 with
/// `0x00D467A0`, arg 0). Then +0x840 / +0x844. Returns the args passed.
pub fn copy_attach_state(
    this_is_body: bool,
    src: &CopySrc,
    w83c: &mut u32,
    w840: &mut u32,
    w844: &mut u32,
    d46780: bool,
    d467a0: bool,
) -> Vec<u32> {
    *w83c = src.w51c;
    let mut calls = Vec::new();
    match src.em_body {
        None => {
            if src.w83c != 0 {
                calls.push(0);
            }
        }
        Some(Some((b83c, ba50))) => {
            if b83c != 0 && !this_is_body {
                calls.push(ba50);
            }
        }
        Some(None) => {
            if d46780 && matches!(src.id_4b0, 0x2C08E | 0x2C08F) {
                calls.push(0);
            }
            if d467a0 && matches!(src.id_4b0, 0x2808E | 0x2808F) {
                calls.push(0);
            }
            if d467a0 && src.id_4b0 == 0x20133 {
                calls.push(0);
            }
        }
    }
    *w840 = src.w840;
    *w844 = src.w844;
    calls
}

/// Original: 0x00A96660 (cut request from an attack record with the last
/// argument 0: `0x00A8E5D0(rec, 0)`).
pub use crate::obj_base_a8b::cut_from_attack as cut_from_attack_0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reached_rules() {
        // Forward, no wrap.
        assert!(reached(0.5, 0.4, 0.6, Some(1.0), || 2.0));
        assert!(!reached(0.4, 0.4, 0.6, Some(1.0), || 2.0));
        // Forward wrap: prev 1.9, cur 0.1, end 2.0.
        assert!(reached(1.95, 1.9, 0.1, Some(1.0), || 2.0));
        assert!(reached(0.05, 1.9, 0.1, Some(1.0), || 2.0));
        assert!(!reached(1.0, 1.9, 0.1, Some(1.0), || 2.0));
        // Backwards.
        assert!(reached(0.5, 0.6, 0.4, Some(-1.0), || 2.0));
        assert!(!reached(0.6, 0.6, 0.4, Some(-1.0), || 2.0));
        // Paused.
        assert!(!reached(0.5, 0.4, 0.6, Some(0.0), || 2.0));
        assert!(!reached(0.5, 0.5, 0.5, None, || 2.0));
    }

    #[test]
    fn map_and_names() {
        let m = [MapEntry { id: 3, slot: 7, prev_28: 0.0 }];
        assert_eq!(map_slot(&m, 3), 7);
        assert_eq!(map_slot(&m, 4), -1);
        assert!(map_has_slot(&m, 7));
        assert_eq!(seq_file_name("pl0010_run", 2), "pl0010_run_2_seq.bxm");
        assert!(seq_phase(0x1C05));
        assert!(!seq_phase(0x0E00));
    }

    #[test]
    fn attach_copy() {
        let (mut a, mut b, mut c) = (0, 0, 0);
        let s = CopySrc { w51c: 4, w83c: 1, w840: 5, w844: 6, ..Default::default() };
        assert_eq!(copy_attach_state(false, &s, &mut a, &mut b, &mut c, false, false), [0]);
        assert_eq!((a, b, c), (4, 5, 6));
        let s = CopySrc { em_body: Some(Some((1, 9))), ..Default::default() };
        assert_eq!(copy_attach_state(false, &s, &mut a, &mut b, &mut c, false, false), [9]);
        assert!(copy_attach_state(true, &s, &mut a, &mut b, &mut c, false, false).is_empty());
        let s = CopySrc { em_body: Some(None), id_4b0: 0x20133, ..Default::default() };
        assert_eq!(copy_attach_state(false, &s, &mut a, &mut b, &mut c, true, true), [0]);
        let mut w = (0, MotionWork3c::default());
        motion_work_on(&mut w.0, Some(&mut w.1), 8);
        assert_eq!(w.1, MotionWork3c { on_3c: 1, room_40: 8 });
        motion_work_on(&mut w.0, Some(&mut w.1), 9);
        assert_eq!(w.1.room_40, 8);
    }
}
