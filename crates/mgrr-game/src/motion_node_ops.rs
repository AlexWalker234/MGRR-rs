//! `Motion::Node` small members (`Engine: motion nodes`, 0x00E257F0..
//! 0x00E26830): slot pointers, effect binding slots, fades, the bone
//! filter, the play cursor, frame-crossing tests, ranged value events,
//! grid blend weights and the default / unsupported vtable slots.

/// Node slot offsets by index (0x00E257F0's jump table at 0x00E25868).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotAt {
    /// A slot block at this byte offset of the node.
    Offset(u32),
    /// Index 4: no slot.
    None,
    /// Above 8: the extension `+0x430` (its vfunc +4), none without one.
    Extension,
}

/// Original: 0x00E257F0 (node slot by index): 0 and 1 → `+0x10`, 2 →
/// `+0xC0`, 3 → `+0x170`, 4 → none, 5 and 6 → `+0x220`, 7 → `+0x2D0`, 8 →
/// `+0x380`.
pub fn slot_at(i: u32) -> SlotAt {
    match i {
        0 | 1 => SlotAt::Offset(0x10),
        2 => SlotAt::Offset(0xC0),
        3 => SlotAt::Offset(0x170),
        4 => SlotAt::None,
        5 | 6 => SlotAt::Offset(0x220),
        7 => SlotAt::Offset(0x2D0),
        8 => SlotAt::Offset(0x380),
        _ => SlotAt::Extension,
    }
}

/// A motion effect binding (0x440 bytes: six `cEspControler`s, `+0x430` the
/// owner's `+0x10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EffectBinding {
    pub owner: u32,
}

/// Warnings of the effect binding slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingWarn {
    /// `DAT_016CCCA0`: out of memory.
    NoMemory,
    /// `DAT_016CCD00`: all four slots taken.
    Full,
}

/// Four effect binding slots and the owner word (`+0x10`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BindingSlots {
    pub slots: [Option<EffectBinding>; 4],
    pub owner: u32,
}

impl BindingSlots {
    /// Original: 0x00E258F0 (create a binding in the first free slot).
    /// DEVIATION: allocation cannot fail here.
    pub fn create(&mut self, warn: impl FnOnce(BindingWarn)) -> Option<usize> {
        let owner = self.owner;
        match self.slots.iter_mut().enumerate().find(|(_, s)| s.is_none()) {
            Some((i, s)) => {
                *s = Some(EffectBinding { owner });
                Some(i)
            }
            None => {
                warn(BindingWarn::Full);
                None
            }
        }
    }

    /// Original: 0x00E33350 (free all four bindings; `release` is
    /// 0x00E2CFE0 on each, then the owner word `+0x10` = 0).
    pub fn free_all(&mut self, mut release: impl FnMut(&EffectBinding)) {
        for s in self.slots.iter_mut() {
            if let Some(b) = s.take() {
                release(&b);
            }
        }
        self.owner = 0;
    }
}

/// Motion flag 0x10 (a one-shot fade / forced loop mode 2).
pub const MFLAG_10: u32 = 0x10;
/// Motion flag bit 18 (loop).
pub const MFLAG_LOOP: u32 = 0x4_0000;

/// Original: 0x00E259B0 (loop mode of the node's motion flags `+0x64`):
/// 2 with flag 0x10, else bit 18.
pub fn loop_mode(mflags: u32) -> u32 {
    if mflags & MFLAG_10 != 0 {
        2
    } else {
        (mflags >> 18) & 1
    }
}

/// Original: 0x00E259D0 (node fade out by `t`): without the loop bit and
/// flag 0x10, a positive `t` fades out at once (0); otherwise by `t`.
/// Returns the duration handed to 0x00E230E0.
pub fn fade_out_time(mflags: u32, t: f32) -> f32 {
    if mflags & MFLAG_LOOP == 0 && mflags & MFLAG_10 == 0 && t > 0.0 {
        0.0
    } else {
        t
    }
}

/// Fade state of a node (`+0x74` state, `+0x7C` start, `+0x80` time,
/// `+0x84` duration).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fade {
    pub state: u32,
    pub start: f32,
    pub time: f32,
    pub duration: f32,
}

/// Original: 0x00E25A20 (fade progress): 0 in states 0 and 3; 1 in state 6
/// or with no positive duration; else with f = (time − start) / duration,
/// state 2 gives 1 − 1 / (f + 1) and the others 1 − f / (f + 1).
pub fn fade_progress(f: &Fade) -> f32 {
    if f.state == 0 || f.state == 3 {
        return 0.0;
    }
    if f.state != 6 && f.duration > 0.0 {
        let x = (f.time - f.start) / f.duration;
        if f.state != 2 {
            return 1.0 - x / (x + 1.0);
        }
        return 1.0 - 1.0 / (x + 1.0);
    }
    1.0
}

/// Original: 0x00E25AA0 (bone filter): the node's sorted bone list (`+0x90`,
/// count `+0x94`) is an include list, or an exclude list with flag 4 of
/// `+8`. The scan stops at the first entry above `bone`. No list passes.
pub fn bone_passes(list: &[i16], exclude: bool, bone: i32) -> bool {
    if list.is_empty() {
        return true;
    }
    let mut found = false;
    for &b in list {
        if b as i32 == bone {
            found = true;
            break;
        }
        if b as i32 > bone {
            break;
        }
    }
    found != exclude
}

/// A play cursor (`+0` state, `+4` speed, `+8` time, `+0xC`, `+0x10`,
/// `+0x1C` length, `+0x20` wraps this step, `+0x24` total wraps).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Cursor {
    pub state: u32,
    pub speed: f32,
    pub time: f32,
    pub wc: f32,
    pub w10: u32,
    pub length: f32,
    pub wraps: i32,
    pub total: i32,
}

/// Wrap tolerance (`DAT_016460F0`, 0.001).
pub const END_EPS: f32 = 0.001;

impl Cursor {
    /// Original: 0x00E25B50 (start): state 1, `+0xC` = −1, totals cleared.
    /// A start of −1 is 0, or the end for reverse play.
    pub fn start(&mut self, start: f32, speed: f32, length: f32) {
        self.state = 1;
        self.length = length;
        self.total = 0;
        self.speed = speed;
        self.wc = -1.0;
        self.w10 = 0;
        if start == -1.0 && speed < 0.0 {
            self.time = length;
            return;
        }
        self.time = if start == -1.0 { 0.0 } else { start };
    }

    /// Original: 0x00E25BB0 (wrap or clamp after a step of `dt`). Looping:
    /// a time past the end wraps (counting), and lands on 0 with one more
    /// wrap when within 0.001 of the end on a forward step; a negative time
    /// wraps back, landing on 0 when below 0.001 on a reverse step.
    /// Clamping: to `[0, length]`.
    pub fn wrap(&mut self, dt: f32, looping: bool) {
        let len = self.length;
        let mut t = self.time;
        if !looping {
            self.time = if t <= 0.0 {
                0.0
            } else if len > t {
                t
            } else {
                len
            };
            return;
        }
        let mut n = 0i32;
        if t > 0.0 {
            if len > t {
                self.wraps = 0;
                return;
            }
            loop {
                n += 1;
                t -= len;
                if len >= t {
                    break;
                }
            }
            if dt > 0.0 && len - t < END_EPS {
                self.total += n + 1;
                self.wraps = n + 1;
                self.time = 0.0;
                return;
            }
        } else {
            while t < 0.0 {
                n -= 1;
                t += len;
            }
            if dt < 0.0 && t < END_EPS {
                self.total += n;
                self.wraps = n;
                self.time = 0.0;
                return;
            }
        }
        self.total += n;
        self.time = t;
        self.wraps = n;
    }

    /// Original: 0x00E25D10 (reached the end this step): any wrap; forward,
    /// a time at or past `length − 0.001`; reverse, a time at or below 0.001.
    pub fn at_end(&self) -> bool {
        if self.wraps != 0 {
            return true;
        }
        if self.speed > 0.0 {
            !(self.length - END_EPS > self.time)
        } else if self.speed >= 0.0 {
            false
        } else {
            self.time <= END_EPS
        }
    }
}

/// Original: 0x00E25E50 (clear a 0x68-byte record: words zero, word 0x18 =
/// −1). Returns 1.
pub fn clear_record68(w: &mut [u32; 0x1A]) -> u32 {
    *w = [0; 0x1A];
    w[0x18] = u32::MAX;
    1
}

/// Original: 0x00E25F70 (was `frame` crossed between `prev` and `cur`).
/// `dir` is the play direction; a negative `prev` means no previous time
/// (then `include_start` accepts a frame already passed); `wrap` accepts a
/// loop wrap (`cur` behind `prev`).
pub fn frame_crossed(frame: f32, cur: f32, prev: f32, dir: i32, wrap: bool, include_start: bool) -> bool {
    if dir == 0 {
        return prev < 0.0 && cur == frame;
    }
    if dir < 0 {
        if prev >= 0.0 {
            if cur > prev {
                if !wrap {
                    return false;
                }
                return if prev <= frame { cur <= frame } else { true };
            }
            if prev <= frame {
                return false;
            }
            return cur <= frame;
        }
        if include_start && cur <= frame {
            return true;
        }
        return frame == cur;
    }
    if prev >= 0.0 {
        if cur < prev {
            if !wrap {
                return false;
            }
            return prev < frame || frame <= cur;
        }
        if frame <= prev {
            return false;
        }
        return frame <= cur;
    }
    if include_start && frame <= cur {
        return true;
    }
    frame == cur
}

/// Original: 0x00E260C0 (did the play step touch the range `[start, end)`):
/// `cur` / `prev` the current and previous times (`prev` < 0: none), `dir`
/// the direction, `wrap` / `include_start` as in [`frame_crossed`].
pub fn range_crossed(start: f32, end: f32, cur: f32, prev: f32, dir: i32, wrap: bool, include_start: bool) -> bool {
    let inside = |c: f32| start <= c && c < end;
    if dir == 0 {
        return inside(cur);
    }
    if dir < 0 {
        if prev >= 0.0 {
            if prev <= cur {
                if wrap {
                    return cur <= start || end < prev;
                }
                if start <= prev {
                    return false;
                }
                return end <= cur;
            }
            if start < cur {
                return false;
            }
            return end < prev;
        }
        if include_start && cur <= start {
            return true;
        }
        return inside(cur);
    }
    if prev >= 0.0 {
        if cur <= prev {
            if !wrap {
                if prev <= start {
                    return false;
                }
                return end >= cur;
            }
            if start <= cur {
                return true;
            }
            return prev < end;
        }
        return start <= cur && prev < end;
    }
    if include_start && start <= cur {
        return true;
    }
    inside(cur)
}

/// A ranged value record (`+4` start, `+0xA` frames, `+0xC` / `+0x10` the
/// first value's ends, `+0x14` / `+0x18` the second's).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RangedValue {
    pub start: f32,
    pub frames: i16,
    pub a: [f32; 2],
    pub b: [f32; 2],
}

/// Original: 0x00E263A0 (ranged value lerp): f = (t − start) / (frames /
/// 60); `send` is 0x009315F0(target, lerp a, lerp b, frames).
pub fn ranged_value(r: &RangedValue, t: f32, send: impl FnOnce(f32, f32, i32)) {
    let f = (t - r.start) / ((r.frames as f32 / 60.0 + r.start) - r.start);
    send((1.0 - f) * r.a[0] + r.a[1] * f, r.b[0] * (1.0 - f) + r.b[1] * f, r.frames as i32);
}

/// Original: 0x00E26430 (vfuncs +0x60 and +0x64 of a node); returns 1.
pub fn refresh_node(mut rate: impl FnMut(), mut weight: impl FnMut()) -> u32 {
    rate();
    weight();
    1
}

/// Warning of 0x00E26500 (`DAT_016CCE10`): a parameter set from a node
/// other than the parent.
pub const WARN_NOT_PARENT: u32 = 0x016C_CE10;

/// Original: 0x00E26500 (set the node parameter `+0x68`). Only the node
/// itself, its parent (`+0x60`) or any caller of an unparented node may set
/// it; then vfunc +0x64 refreshes.
pub fn set_param(param: &mut u32, value: u32, is_self: bool, parent: Option<u32>, from: u32, refresh: impl FnOnce(), warn: impl FnOnce(u32)) -> bool {
    if !is_self {
        if let Some(p) = parent {
            if p != from {
                warn(WARN_NOT_PARENT);
                return false;
            }
        }
    }
    *param = value;
    refresh();
    true
}

/// Original: 0x00E26540, 0x00E26550, 0x00E26560 (`Motion::Node` slots 17 /
/// 18 / 19 defaults: 0).
pub fn node_default_zero() -> u32 {
    0
}

/// Original: 0x00E26680, 0x00E267C0 (`Motion::Node` slot 23 and a
/// `NodePlay` slot default: nothing).
pub fn node_default_nop() {}

/// The point array of a blend node (`+0x90` points, `+0x94` count,
/// `+0x98..+0xAC` cleared).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlendPoints {
    pub points: Option<Vec<[f32; 4]>>,
    pub count: i32,
    /// `+0x98`, `+0x9C..+0xA4` (the grid centre), `+0xA8`, `+0xAC`.
    pub w98: f32,
    pub centre: [f32; 3],
    pub wa8: u32,
    pub wac: u32,
}

impl BlendPoints {
    /// Original: 0x00E265E0 (allocate n points once). Fails when points or a
    /// count exist; n = −1 sets the count without points; other n < 1 fail.
    pub fn alloc(&mut self, n: i32) -> bool {
        if self.points.is_some() || self.count != 0 {
            return false;
        }
        if n < 1 {
            if n != -1 {
                return false;
            }
        } else {
            self.points = Some(vec![[0.0; 4]; n as usize]);
        }
        self.count = n;
        self.w98 = 0.0;
        self.centre = [0.0; 3];
        self.wa8 = 0;
        self.wac = 0;
        true
    }

    /// Original: 0x00E26690 (grid weight of point `p`): with `p.w` set and
    /// every axis within 1 of the centre, (1 − |dx|)(1 − |dy|)(1 − |dz|).
    pub fn grid_weight(&self, p: [f32; 4]) -> f32 {
        if p[3] == 0.0 {
            return 0.0;
        }
        let d: Vec<f32> = (0..3).map(|k| (p[k] - self.centre[k]).abs()).collect();
        if d.iter().any(|&x| x >= 1.0) {
            return 0.0;
        }
        (1.0 - d[1]) * (1.0 - d[0]) * (1.0 - d[2])
    }
}

/// Warnings of the unsupported `NodeParallel` slots 13..15 (0x00E26760,
/// 0x00E26780, 0x00E267A0).
pub const WARN_PARALLEL: [u32; 3] = [0x016C_CE80, 0x016C_CEC0, 0x016C_CF00];

/// Original: 0x00E26760 / 0x00E26780 / 0x00E267A0 (`NodeParallel` slots
/// 13..15): warn and return −1.
pub fn parallel_unsupported(slot: usize, warn: impl FnOnce(u32)) -> f32 {
    warn(WARN_PARALLEL[slot.min(2)]);
    -1.0
}

/// Original: 0x00E267D0 (`NodePlay` finished): with flag 0x8000000 and not
/// 0x200, a stopped motion (vfunc +0x20) with flag 0x10 or the loop bit;
/// otherwise fade state (`+0x11C`) 6.
pub fn play_finished(mflags: u32, stopped: impl FnOnce() -> bool, fade_state: u32) -> bool {
    if mflags & 0x200 == 0 && mflags & 0x800_0000 != 0 && stopped() && (mflags & MFLAG_10 != 0 || mflags & MFLAG_LOOP != 0) {
        return true;
    }
    fade_state == 6
}

/// Original: 0x00E26820 (`NodePlay` flag 0x40 of `+0xF4`).
pub fn play_flag40(wf4: u32) -> u32 {
    wf4 & 0x40
}

/// The two end callbacks of a `NodePlay` (`+0x138` / `+0x13C`) and its
/// flags `+0xB0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EndCallbacks {
    pub flags: u32,
    pub a: u32,
    pub b: u32,
}

/// Original: 0x00E26830 (set the end callbacks; clears bit 4 of `+0xB0`).
pub fn set_end_callbacks(c: &mut EndCallbacks, a: u32, b: u32) {
    c.flags &= !4;
    c.a = a;
    c.b = b;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_and_modes() {
        assert_eq!(slot_at(0), SlotAt::Offset(0x10));
        assert_eq!(slot_at(5), SlotAt::Offset(0x220));
        assert_eq!(slot_at(4), SlotAt::None);
        assert_eq!(slot_at(9), SlotAt::Extension);
        assert_eq!(loop_mode(0x10), 2);
        assert_eq!(loop_mode(MFLAG_LOOP), 1);
        assert_eq!(fade_out_time(0, 0.5), 0.0);
        assert_eq!(fade_out_time(MFLAG_LOOP, 0.5), 0.5);
    }

    #[test]
    fn fades() {
        let f = Fade { state: 1, start: 0.0, time: 1.0, duration: 1.0 };
        assert_eq!(fade_progress(&f), 0.5);
        assert_eq!(fade_progress(&Fade { state: 3, ..f }), 0.0);
        assert_eq!(fade_progress(&Fade { state: 2, time: 3.0, ..f }), 0.75);
        assert_eq!(fade_progress(&Fade { duration: 0.0, ..f }), 1.0);
    }

    #[test]
    fn filter() {
        assert!(bone_passes(&[1, 4, 9], false, 4));
        assert!(!bone_passes(&[1, 4, 9], false, 5));
        assert!(bone_passes(&[1, 4, 9], true, 5));
        assert!(bone_passes(&[], false, 5));
    }

    #[test]
    fn cursor_wrap_and_end() {
        let mut c = Cursor::default();
        c.start(-1.0, 1.0, 10.0);
        assert_eq!(c.time, 0.0);
        c.start(-1.0, -1.0, 10.0);
        assert_eq!(c.time, 10.0);
        c.time = 23.0;
        c.wrap(1.0, true);
        assert_eq!((c.time, c.wraps, c.total), (3.0, 2, 2));
        c.time = 19.9995;
        c.wrap(1.0, true);
        assert_eq!((c.time, c.wraps), (0.0, 2));
        assert!(c.at_end());
        c.time = -2.0;
        c.wrap(-1.0, true);
        assert_eq!((c.time, c.wraps), (8.0, -1));
        c.time = 12.0;
        c.wrap(1.0, false);
        assert_eq!(c.time, 10.0);
        c.wraps = 0;
        c.speed = 1.0;
        assert!(c.at_end());
        c.time = 5.0;
        assert!(!c.at_end());
    }

    #[test]
    fn crossings() {
        assert!(frame_crossed(5.0, 6.0, 4.0, 1, false, false));
        assert!(!frame_crossed(4.0, 6.0, 4.0, 1, false, false));
        assert!(frame_crossed(9.0, 1.0, 8.0, 1, true, false));
        assert!(!frame_crossed(9.0, 1.0, 8.0, 1, false, false));
        assert!(frame_crossed(5.0, 4.0, 6.0, -1, false, false));
        assert!(frame_crossed(0.0, 3.0, -1.0, 1, false, true));
        assert!(range_crossed(2.0, 4.0, 3.0, 1.0, 1, false, false));
        assert!(!range_crossed(2.0, 4.0, 5.0, 4.5, 1, false, false));
        assert!(range_crossed(2.0, 4.0, 3.0, 0.0, 0, false, false));
    }

    #[test]
    fn grid_points() {
        let mut p = BlendPoints::default();
        assert!(p.alloc(4));
        assert!(!p.alloc(4));
        p.centre = [0.5, 0.0, 0.0];
        assert_eq!(p.grid_weight([0.0, 0.0, 0.0, 1.0]), 0.5);
        assert_eq!(p.grid_weight([0.0, 0.0, 0.0, 0.0]), 0.0);
        assert_eq!(p.grid_weight([2.0, 0.0, 0.0, 1.0]), 0.0);
    }

    #[test]
    fn bindings() {
        let mut b = BindingSlots { owner: 7, ..Default::default() };
        for i in 0..4 {
            assert_eq!(b.create(|_| {}), Some(i));
        }
        let mut w = None;
        assert_eq!(b.create(|x| w = Some(x)), None);
        assert_eq!(w, Some(BindingWarn::Full));
        let mut n = 0;
        b.free_all(|_| n += 1);
        assert_eq!((n, b.owner), (4, 0));
    }
}
