//! Object base (`cObj`) members in 0x00A92F90..0x00A9D3D0 (`Blade engine:
//! Object base`): time-group wrappers, the attached-object record list at
//! +0x7C4, the `_param.bxm` collision filter bits, motion frame-window tests,
//! hit-stop timers, the damage blink, the alive test and the dead-zone turn.
//!
//! Only the fields these members touch are modelled, named by exe offset.
//! Exe calls that are not ported are closures.
#![allow(dead_code)]

/// Which time group a call goes through: the object's model one
/// (`0x00A7C910` when +0x4F0 is set) or the global one (`DAT_01BE939C`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeGroup {
    Model,
    Global,
}

/// One 0x50-byte attached-object record; word 0 is its key and the handle is
/// resolved through `0x00A81330`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttachRecord {
    pub key: u32,
    pub handle: u32,
}

/// The `cObj` fields used by this module.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjA9 {
    /// +0x4C0 flags.
    pub flags_4c0: u32,
    /// +0x4F0 non-null (the object has a model).
    pub has_model_4f0: bool,
    /// +0x604 / +0x608: current and previous state handed to `0x00A8F590`.
    pub state_604: i32,
    pub prev_608: i32,
    /// +0x730 hit-stop rate, +0x734 countdown, +0x738 kind.
    pub rate_730: f32,
    pub count_734: i32,
    pub kind_738: u32,
    /// +0x73C countdown with its rate +0x740 and kind +0x744.
    pub count_73c: i32,
    pub rate_740: f32,
    pub kind_744: u32,
    /// +0x748 countdown with its rate +0x74C and kind +0x750.
    pub count_748: i32,
    pub rate_74c: f32,
    pub kind_750: u32,
    /// +0x7BC collision filter bits.
    pub filter_7bc: u32,
    /// +0x7C4: holder pointer; its first word points to the record list.
    pub attach_7c4: Option<Option<Vec<AttachRecord>>>,
    /// +0x834 blink frame counter.
    pub blink_834: i32,
    /// +0x870 hit points.
    pub hp_870: i32,
    /// +0x8F4 target yaw.
    pub target_yaw_8f4: f32,
    /// +0x9F0 last yaw difference.
    pub yaw_diff_9f0: f32,
}

/// `0x00DDBA30`: wrap into [-pi, pi].
fn wrap(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// The 15 filter bits in `_param.bxm` key order (keys at 0x01665228 down
/// to 0x016651B8).
const FILTER_BITS: [u32; 15] = [
    1, 2, 4, 8, 0x10, 0x1_0000, 0x2_0000, 0x4_0000, 0x8_0000, 0x10_0000, 0x20_0000, 0x40_0000,
    0x80_0000, 0x100_0000, 0x200_0000,
];

/// Original: 0x00A93C80 (collision filter bits from `_param.bxm`).
/// `file` is false when the file does not load (result 0). `read(i)` gives
/// the integer value of the i-th key, `None` when the key is absent. A bit is
/// set when its key is absent or non-zero; all 15 set gives 0.
pub fn filter_bits(file: bool, mut read: impl FnMut(usize) -> Option<i32>) -> u32 {
    if !file {
        return 0;
    }
    let mut bits = 0;
    for (i, b) in FILTER_BITS.iter().enumerate() {
        if read(i).map_or(true, |v| v != 0) {
            bits |= b;
        }
    }
    if bits == 0x3FF_001F {
        0
    } else {
        bits
    }
}

impl ObjA9 {
    /// Original: 0x00A92FB0 (the time group calls go through).
    pub fn time_group(&self) -> TimeGroup {
        if self.has_model_4f0 {
            TimeGroup::Model
        } else {
            TimeGroup::Global
        }
    }

    /// Original: 0x00A92F90 (the model's animation, `0x00A7C890`; none
    /// without a model).
    pub fn anim<A>(&self, get: impl FnOnce() -> Option<A>) -> Option<A> {
        if self.has_model_4f0 {
            get()
        } else {
            None
        }
    }

    /// Original: 0x00A92FF0 (frame time of the time group, `0x00E049B0`).
    pub fn frame_time(&self, time: impl FnOnce(TimeGroup) -> f32) -> f32 {
        time(self.time_group())
    }

    /// Original: 0x00A93020 (`0x00E04A00(a, b, c)` on the time group).
    pub fn set_time_rate(&self, a: u32, b: f32, c: u32, set: impl FnOnce(TimeGroup, u32, f32, u32)) {
        set(self.time_group(), a, b, c);
    }

    /// Original: 0x00A93060 (frame time in seconds: frames × 1/60).
    pub fn frame_seconds(&self, time: impl FnOnce(TimeGroup) -> f32) -> f32 {
        time(self.time_group()) * 0.016_666_668
    }

    /// Original: 0x00A93090 (change state; the old one is kept at +0x608).
    pub fn change_state(&mut self, s: i32, apply: impl FnOnce(i32)) {
        if self.state_604 != s {
            self.prev_608 = self.state_604;
            apply(s);
        }
    }

    /// Original: 0x00A930C0 (back to the previous state).
    pub fn restore_state(&mut self, apply: impl FnOnce(i32)) {
        let prev = self.prev_608;
        if self.state_604 != prev {
            self.prev_608 = self.state_604;
            apply(prev);
        }
    }

    /// Original: 0x00A930F0 (bit 2 of +0x4C0; attached objects get bit 4 of
    /// their model through 0x00A91B20 / 0x00A91B80).
    pub fn set_4c0_bit2(&mut self, on: bool, attached: impl FnOnce(bool)) {
        if on {
            self.flags_4c0 |= 4;
        } else {
            self.flags_4c0 &= !4;
        }
        if self.attach_7c4.is_some() {
            attached(on);
        }
    }

    /// Original: 0x00A93FC0 (store the filter bits and hand them to the
    /// collision at +0x7B0 when its vfunc +0xC says so, and to +0x7B4).
    /// `c7b0` is the +0x7B0 vfunc +0xC answer (`None` without +0x7B0);
    /// `send_7b0` is `0x008F0FA0`, `send_7b4` is `0x0091E520`.
    pub fn apply_filter(
        &mut self,
        bits: u32,
        c7b0: Option<bool>,
        has_7b4: bool,
        send_7b0: impl FnOnce(u32),
        send_7b4: impl FnOnce(u32),
    ) {
        self.filter_7bc = bits;
        if c7b0 == Some(true) {
            send_7b0(bits);
        }
        if has_7b4 {
            send_7b4(bits);
        }
    }

    fn records(&self) -> Option<&Vec<AttachRecord>> {
        self.attach_7c4.as_ref().and_then(|h| h.as_ref())
    }

    /// Original: 0x00A94360 (attached record count).
    pub fn attach_count(&self) -> usize {
        self.records().map_or(0, |r| r.len())
    }

    /// Original: 0x00A94380 (record by index, none out of range).
    pub fn attach_at(&self, i: usize) -> Option<&AttachRecord> {
        self.records().and_then(|r| r.get(i))
    }

    /// Original: 0x00A943E0 (record by key).
    pub fn attach_find(&self, key: u32) -> Option<&AttachRecord> {
        self.records().and_then(|r| r.iter().find(|x| x.key == key))
    }

    /// Original: 0x00A94480 (resolved object by key, `0x00A81330`; 0 when
    /// no record).
    pub fn attach_obj(&self, key: u32, resolve: impl FnOnce(u32) -> u32) -> u32 {
        self.attach_find(key).map_or(0, |r| resolve(r.handle))
    }

    /// Original: 0x00A944D0 (end every attached object, 0x00A91A00, then
    /// free the holder, 0x00DD4920).
    pub fn attach_release(&mut self, end_all: impl FnOnce(&mut Option<Vec<AttachRecord>>)) {
        if let Some(h) = self.attach_7c4.as_mut() {
            end_all(h);
        }
        self.attach_7c4 = None;
    }

    /// Original: 0x00A94E10 (motion frame window). `frame` gives the
    /// current frame of motion `id` (`0x00E36970`), `None` when no motion is
    /// playing (`0x00E26E90` = 0, read as -1). `from` / `to` are in 1/60 s
    /// frames. True when the frame lies between them in either direction.
    pub fn in_frame_window(&self, id: i32, from: f32, to: f32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        if !self.has_model_4f0 || !anim || id == -1 {
            return false;
        }
        let from = from * 0.016_666_668;
        let to = 0.016_666_668 * to;
        let f = frame(id).unwrap_or(-1.0);
        (from < f && f <= to) || (to <= f && f <= from)
    }

    /// Original: 0x00A94EE0 (integer-frame form of 0x00A94E10).
    pub fn in_frame_window_i(&self, id: i32, from: i32, to: i32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        self.in_frame_window(id, from as f32, to as f32, anim, frame)
    }

    /// Original: 0x00A94F00 (0x00A94E10 on a motion looked up by name,
    /// `0x00E33270`).
    /// Original: 0x00A95030 (same, the name first through `0x008D7D70`;
    /// pass that in `lookup`).
    pub fn in_frame_window_named(&self, lookup: impl FnOnce() -> i32, from: f32, to: f32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        if !self.has_model_4f0 || !anim {
            return false;
        }
        self.in_frame_window(lookup(), from, to, anim, frame)
    }

    /// Original: 0x00A950A0 (motion past a frame: current frame > t/60).
    /// Unlike 0x00A94E10 there is no -1 id check.
    pub fn past_frame(&self, id: i32, t: f32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        if !self.has_model_4f0 || !anim {
            return false;
        }
        let t = t * 0.016_666_668;
        t < frame(id).unwrap_or(-1.0)
    }

    /// Original: 0x00A95120 (integer-frame form of 0x00A950A0).
    pub fn past_frame_i(&self, id: i32, t: i32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        self.past_frame(id, t as f32, anim, frame)
    }

    /// Original: 0x00A95140 (0x00A950A0 on a motion looked up by name).
    /// Original: 0x00A95200 (same, the name through `0x008D7D70` first).
    pub fn past_frame_named(&self, lookup: impl FnOnce() -> i32, t: f32, anim: bool, frame: impl FnOnce(i32) -> Option<f32>) -> bool {
        if !self.has_model_4f0 || !anim {
            return false;
        }
        self.past_frame(lookup(), t, anim, frame)
    }

    /// Original: 0x00A97EF0 (hit stop). With a length the rate, kind and
    /// length are stored for 0x00A97F80; with none the countdown is cleared
    /// and `0x00E04A00(kind, rate, 0)` + `0x00E049A0` run now.
    pub fn hit_stop(&mut self, rate: f32, kind: u32, len: i32, mut apply: impl FnMut(TimeGroup, u32, f32)) {
        if len != 0 {
            self.kind_738 = kind;
            self.count_734 = len;
            self.rate_730 = rate;
            return;
        }
        self.count_734 = 0;
        apply(self.time_group(), kind, rate);
    }

    /// Original: 0x00A97F80 (per-frame hit-stop countdowns +0x73C, +0x748,
    /// +0x734; each applies its rate when it reaches zero).
    pub fn tick_hit_stop(&mut self, mut apply: impl FnMut(TimeGroup, u32, f32)) {
        let g = self.time_group();
        if self.count_73c > 0 {
            self.count_73c -= 1;
            if self.count_73c < 1 {
                self.rate_730 = self.rate_740;
                apply(g, self.kind_744, self.rate_740);
            }
        }
        if self.count_748 > 0 {
            self.count_748 -= 1;
            if self.count_748 < 1 {
                self.rate_730 = self.rate_74c;
                apply(g, self.kind_750, self.rate_74c);
            }
        }
        if self.count_734 > 0 {
            self.count_734 -= 1;
            if self.count_734 < 1 {
                apply(g, self.kind_738, self.rate_730);
            }
        }
    }

    /// Original: 0x00A98280 (damage blink).
    /// Original: 0x00A9D3D0 (thunk of 0x00A98280).
    /// Only with bit 17 of +0x4C0. With bit 18 the counter runs 6 frames,
    /// bit 16 off on every other pair, then bits 16..18 clear; without bit
    /// 18 bit 16 is just set.
    pub fn tick_blink(&mut self) {
        let f = self.flags_4c0;
        if f & 0x2_0000 == 0 {
            return;
        }
        if f & 0x4_0000 != 0 {
            self.blink_834 += 1;
            if self.blink_834 > 6 {
                self.flags_4c0 = f & 0xFFF8_FFFF;
                return;
            }
            if ((self.blink_834 - 1) / 2) % 2 != 0 {
                self.flags_4c0 = f & 0xFFFE_FFFF;
                return;
            }
        }
        self.flags_4c0 = f | 0x1_0000;
    }

    /// Original: 0x00A98630 (alive: the process check `0x00A7C7E0` passes
    /// and hp > 0).
    pub fn is_alive(&self, process: bool) -> bool {
        process && self.hp_870 > 0
    }

    /// Original: 0x00A984B0 (turn toward +0x8F4 + `offset`). `rot` is the
    /// rotation (vfunc +0x84 / +0x88, yaw in [1]); `gain` is `DAT_0163D9D0`;
    /// `time` is the frame time (`0x00E049B0`); `step(cur, target, max_a,
    /// max_b)` is `0x00DDE210`. Inside the dead zone nothing turns; else
    /// the speed is scaled by the excess × gain capped at 1. Below speed 1 or
    /// a cap under pi the yaw is stepped, otherwise it snaps.
    #[allow(clippy::too_many_arguments)]
    pub fn turn(
        &mut self,
        rot: &mut [f32; 4],
        mut speed: f32,
        dead: f32,
        cap: f32,
        offset: f32,
        gain: f32,
        mut time: impl FnMut(TimeGroup) -> f32,
        step: impl FnOnce(f32, f32, f32, f32) -> f32,
    ) {
        let target = wrap(self.target_yaw_8f4 + offset);
        let d = wrap(target - rot[1]);
        self.yaw_diff_9f0 = d;
        if dead > 0.0 {
            if -dead < d && d < dead {
                return;
            }
            let ex = (d.abs() - dead) * gain;
            speed *= if ex > 0.0 { ex.min(1.0) } else { 0.0 };
        }
        rot[1] = if speed < 1.0 || cap < std::f32::consts::PI {
            let g = self.time_group();
            let t1 = time(g);
            let t2 = time(g);
            step(rot[1], target, t2 * speed, t1 * cap)
        } else {
            target
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_all_set_is_zero() {
        assert_eq!(filter_bits(false, |_| None), 0);
        assert_eq!(filter_bits(true, |_| None), 0);
        assert_eq!(filter_bits(true, |i| Some((i == 0) as i32)), 1);
        assert_eq!(filter_bits(true, |i| Some((i == 14) as i32)), 0x200_0000);
    }

    #[test]
    fn blink_sequence() {
        let mut o = ObjA9 { flags_4c0: 0x6_0000, ..Default::default() };
        let mut seen = vec![];
        for _ in 0..7 {
            o.tick_blink();
            seen.push(o.flags_4c0 & 0x1_0000 != 0);
        }
        assert_eq!(seen, [true, true, false, false, true, true, false]);
        assert_eq!(o.flags_4c0 & 0x7_0000, 0);
        let mut p = ObjA9 { flags_4c0: 0x2_0000, ..Default::default() };
        p.tick_blink();
        assert_eq!(p.flags_4c0, 0x3_0000);
    }

    #[test]
    fn hit_stop_counts_down() {
        let mut o = ObjA9::default();
        let mut log = vec![];
        o.hit_stop(0.1, 3, 2, |_, k, r| log.push((k, r)));
        assert!(log.is_empty());
        o.tick_hit_stop(|_, k, r| log.push((k, r)));
        o.tick_hit_stop(|_, k, r| log.push((k, r)));
        assert_eq!(log, [(3, 0.1)]);
        o.hit_stop(1.0, 5, 0, |g, k, r| log.push((k + (g == TimeGroup::Global) as u32, r)));
        assert_eq!(log[1], (6, 1.0));
    }

    #[test]
    fn frame_window_both_directions() {
        let o = ObjA9 { has_model_4f0: true, ..Default::default() };
        let f = |_| Some(10.0 / 60.0);
        assert!(o.in_frame_window_i(1, 5, 10, true, f));
        assert!(o.in_frame_window_i(1, 12, 10, true, f));
        assert!(!o.in_frame_window_i(1, 10, 20, true, f));
        assert!(!o.in_frame_window_i(-1, 5, 10, true, f));
        assert!(o.past_frame_i(1, 9, true, f));
        assert!(!o.past_frame_i(1, 9, true, |_| None));
    }

    #[test]
    fn attach_lookup() {
        let mut o = ObjA9::default();
        assert_eq!(o.attach_count(), 0);
        o.attach_7c4 = Some(Some(vec![AttachRecord { key: 7, handle: 70 }, AttachRecord { key: 9, handle: 90 }]));
        assert_eq!(o.attach_count(), 2);
        assert_eq!(o.attach_at(1).unwrap().key, 9);
        assert!(o.attach_at(2).is_none());
        assert_eq!(o.attach_obj(9, |h| h + 1), 91);
        assert_eq!(o.attach_obj(8, |h| h + 1), 0);
        o.attach_release(|l| *l = None);
        assert!(o.attach_7c4.is_none());
    }

    #[test]
    fn turn_dead_zone_and_snap() {
        let mut o = ObjA9 { target_yaw_8f4: 0.1, ..Default::default() };
        let mut r = [0.0; 4];
        o.turn(&mut r, 1.0, 0.2, 4.0, 0.0, 1.0, |_| 1.0, |_, _, _, _| 9.0);
        assert_eq!(r[1], 0.0);
        o.turn(&mut r, 1.0, 0.0, 4.0, 0.0, 1.0, |_| 1.0, |_, _, _, _| 9.0);
        assert_eq!(r[1], 0.1);
        o.target_yaw_8f4 = 1.0;
        o.turn(&mut r, 1.0, 0.0, 1.0, 0.0, 1.0, |_| 1.0, |_, _, _, _| 9.0);
        assert_eq!(r[1], 9.0);
    }
}
