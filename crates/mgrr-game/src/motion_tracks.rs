//! Speed channels, motion track search and blend faders (0x00E03EA0-0x00E239D0).
//!
//! Pure ports. The speed manager (`DAT_01DD9160`) keeps a pool of 0x400 speed objects of
//! 0x34 bytes and four channels of four floats; handles are pool indices (`None` = the
//! handle's `0`). Engine calls (warnings, pool allocation, bone distances) come back as
//! values in the results or arrive as inputs.

/// Pool size of the speed manager (`0x00E086A0`: 0x400 objects).
pub const SPEED_POOL: usize = 0x400;
/// The frame step constant `_DAT_016CC9F0` (a double, about 1/60).
pub fn frame_step() -> f64 {
    f64::from_bits(0x3F91_1111_2000_0000)
}

/// One speed object (fields named by byte offset).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedObject {
    /// `+4` channel.
    pub f04: u32,
    /// `+8` users (reference count).
    pub f08: i32,
    /// `+0xC` factor.
    pub f0c: f32,
    /// `+0x10` factor.
    pub f10: f32,
    /// `+0x14` target.
    pub f14: f32,
    /// `+0x18` result.
    pub f18: f32,
    /// `+0x1C` fading flag.
    pub f1c: u32,
    /// `+0x20` fade-in frames.
    pub f20: i32,
    /// `+0x24` fade-out frames.
    pub f24: i32,
}

/// Speed manager state used by the handle functions.
#[derive(Debug, Clone, PartialEq)]
pub struct SpeedManager {
    /// Pool slots (`+0x18`); `None` = free.
    pub pool: Vec<Option<SpeedObject>>,
    /// Channel factors `+0x3C..+0x78` (4 channels of 4), `[3][3]` is the global speed `+0x78`.
    pub channels: [[f32; 4]; 4],
    /// `+0x88` tick.
    pub tick: f32,
}

/// Messages the original reports through its warning function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeedWarn {
    /// `DAT_016CC124`: no speed manager.
    NoManager,
    /// `DAT_016CC2D0`: pool exhausted / missing.
    CreateFailed,
    /// `DAT_016CC398`: object still referenced at teardown.
    StillReferenced,
}

/// Original: 0x00E086A0 (speed manager init). `pool_alloc_ok` is the pool allocation
/// (`0x00E198A0(0x400)`); `None` when it fails. The tick is `1 / ((1 / rate) * 1000)`.
pub fn speed_manager_init(pool_alloc_ok: bool, frame_rate: f32) -> Option<SpeedManager> {
    if !pool_alloc_ok {
        return None;
    }
    let tick = 1.0f32 / ((1.0f32 / frame_rate) * 1000.0f32);
    Some(SpeedManager { pool: vec![None; SPEED_POOL], channels: [[1.0; 4]; 4], tick })
}

/// Original: 0x00E08740 (speed manager teardown). Returns one warning per object that is
/// still referenced and empties the pool.
pub fn speed_manager_teardown(m: &mut SpeedManager) -> Vec<SpeedWarn> {
    let mut w = Vec::new();
    for slot in m.pool.iter_mut() {
        if let Some(o) = slot.take() {
            if o.f08 > 0 {
                w.push(SpeedWarn::StillReferenced);
            }
        }
    }
    m.pool.clear();
    w
}

/// Original: 0x00E06230 (create a speed object, channel 3, factors 1). Returns the new
/// handle (a pool slot) or the warning when the pool is missing or full.
pub fn speed_create(m: &mut SpeedManager) -> Result<usize, SpeedWarn> {
    if let Some(i) = m.pool.iter().position(|s| s.is_none()) {
        m.pool[i] = Some(SpeedObject {
            f04: 3,
            f08: 1,
            f0c: 1.0,
            f10: 1.0,
            f14: 1.0,
            f18: 1.0,
            f1c: 0,
            f20: 0,
            f24: 0,
        });
        Ok(i)
    } else {
        Err(SpeedWarn::CreateFailed)
    }
}

/// Original: 0x00E049A0 (refresh the handle's result): whether the engine refresh
/// (`0x00E03BD0`) runs, i.e. the handle is set.
pub fn speed_refresh_needed(handle: Option<usize>) -> bool {
    handle.is_some()
}

/// Result of [`speed_read`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedRead {
    pub value: f32,
    pub warn: Option<SpeedWarn>,
}

/// Original: 0x00E049B0 (read an object's speed). Handle set: its result `+0x18`; else the
/// global speed `+0x78`; no manager: 1 with a warning.
pub fn speed_read(obj: Option<&SpeedObject>, manager: Option<&SpeedManager>) -> SpeedRead {
    if let Some(o) = obj {
        return SpeedRead { value: o.f18, warn: None };
    }
    match manager {
        Some(m) => SpeedRead { value: m.channels[3][3], warn: None },
        None => SpeedRead { value: 1.0, warn: Some(SpeedWarn::NoManager) },
    }
}

/// Original: 0x00E04A00 (set a speed target with in / out frame counts).
pub fn speed_set_target(o: &mut SpeedObject, target: f32, in_frames: i32, out_frames: i32) {
    o.f1c = if in_frames < 1 && out_frames < 1 { 0 } else { 1 };
    o.f14 = if in_frames < 1 { 1.0 } else { target };
    o.f10 = if out_frames < 1 { o.f14 } else { 1.0 };
    o.f20 = in_frames;
    o.f24 = out_frames;
}

/// Original: 0x00E060F0 / 0x00E085E0 (release a handle: one user less, handle cleared).
pub fn speed_release(m: &mut SpeedManager, handle: &mut Option<usize>) {
    if let Some(i) = handle.take() {
        if let Some(Some(o)) = m.pool.get_mut(i) {
            o.f08 -= 1;
        }
    }
}

/// Original: 0x00E08600 (assign a handle: release the target's old one, share the source's,
/// one more user). Nothing happens when the source handle is empty.
pub fn speed_assign(m: &mut SpeedManager, dst: &mut Option<usize>, src: Option<usize>) {
    if let Some(s) = src {
        speed_release(m, dst);
        *dst = Some(s);
        if let Some(Some(o)) = m.pool.get_mut(s) {
            o.f08 += 1;
        }
    }
}

/// Original: 0x00E08640 (set an object's channel; creates the object when the handle is
/// empty). `Err(NoManager)` without a manager; `Ok(false)` when the create failed.
pub fn speed_set_channel(
    m: Option<&mut SpeedManager>,
    handle: &mut Option<usize>,
    channel: u32,
) -> Result<bool, SpeedWarn> {
    let m = m.ok_or(SpeedWarn::NoManager)?;
    if let Some(i) = *handle {
        if let Some(Some(o)) = m.pool.get_mut(i) {
            o.f04 = channel;
        }
        return Ok(true);
    }
    match speed_create(m) {
        Ok(i) => {
            *handle = Some(i);
            if let Some(Some(o)) = m.pool.get_mut(i) {
                o.f04 = channel;
            }
            Ok(true)
        }
        Err(_) => Ok(false),
    }
}

/// Original: 0x00E22E40 (model motion: notify the owner). Whether the owner's slot `+0x50`
/// is called: flag 1 of `+0x94` and an owner at `+0x9C`.
pub fn motion_notify_owner(flags_94: u32, owner_9c: u32) -> bool {
    flags_94 & 1 != 0 && owner_9c != 0
}

/// Original: 0x00E22E70 (a motion's frame step). `owner_speed` is the owner's speed
/// (`0x00E049B0` after its refresh `0x00A7C910`); used only when flag 2 applies.
pub fn motion_frame_step(flags_94: u32, owner_9c: u32, owner_speed: f32) -> f32 {
    if flags_94 & 0x10 != 0 {
        return 0.016_666_668;
    }
    if owner_9c != 0 && flags_94 & 2 != 0 {
        return (owner_speed as f64 * frame_step()) as f32;
    }
    0.0
}

/// Original: 0x00E22DE0 (evaluate the current track record by its interpolation kind and
/// advance). `records` are 12-byte records, `idx` the current one; `eval(kind)` stands for the
/// interpolation table `PTR_018CF9C8[kind]` (kind = record byte 3).
pub fn track_eval_advance<F: FnOnce(u8) -> f32>(records: &[u8], idx: &mut usize, eval: F) -> f32 {
    let kind = records[*idx * 12 + 3];
    let v = eval(kind);
    *idx += 1;
    v
}

/// Blend weight fader (`+0` state, `+4` weight, `+8` time, `+0xC` end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlendFader {
    pub state: u32,
    pub weight: f32,
    pub time: f32,
    pub end: f32,
}

impl BlendFader {
    /// Original: 0x00E22F60 (fade-in step).
    pub fn fade_in_step(&mut self, dt: f32) {
        let w = self.weight + (dt * (1.0 - self.weight)) / (self.end - self.time);
        self.weight = w;
        if 1.0 < w {
            self.weight = 1.0;
        }
        self.time += dt;
        if self.end <= self.time {
            self.state = 3;
            self.weight = 1.0;
        }
    }

    /// Original: 0x00E22FD0 (fade-out step).
    pub fn fade_out_step(&mut self, dt: f32) {
        let w = self.weight - (dt * self.weight) / (self.end - self.time);
        self.weight = w;
        if w < 0.0 {
            self.weight = 0.0;
        }
        self.time += dt;
        if self.end <= self.time {
            self.state = 6;
            self.weight = 0.0;
        }
    }

    /// Original: 0x00E23040 (start a fade-in; `force` = the third argument).
    pub fn start_fade_in(&mut self, duration: f32, force: bool) {
        if duration < 0.0 {
            self.state = 1;
            return;
        }
        match self.state {
            0 => self.weight = 0.0,
            2 => {
                if self.end - self.time <= duration {
                    return;
                }
            }
            3 | 5 | 6 => {
                if !force {
                    return;
                }
            }
            _ => {}
        }
        if duration <= 0.0 {
            self.state = 3;
            self.weight = 1.0;
            return;
        }
        self.state = 2;
        self.time = 0.0;
        self.end = duration;
    }

    /// Original: 0x00E230E0 (start a fade-out).
    pub fn start_fade_out(&mut self, duration: f32) {
        if duration < 0.0 {
            self.state = 4;
            return;
        }
        match self.state {
            0 => self.weight = 1.0,
            5 => {
                if self.end - self.time <= duration {
                    return;
                }
            }
            6 => return,
            _ => {}
        }
        if 0.0 < duration {
            self.state = 5;
            self.time = 0.0;
            self.end = duration;
            return;
        }
        self.state = 6;
        self.weight = 0.0;
    }
}

/// Original: 0x00E23310 (retarget a translation by the size ratio of two skeletons per axis).
/// `a` is the translation (`param_2`), `b` the skeleton size (`param_3`), `r` the reference
/// size (`param_4`); an axis with a zero reference becomes `b - r + a`.
pub fn retarget_translation(a: [f32; 3], b: [f32; 3], r: [f32; 3]) -> [f32; 3] {
    let mut o = [0.0f32; 3];
    for i in 0..3 {
        o[i] = if r[i] == 0.0 { (b[i] - r[i]) + a[i] } else { (b[i] / r[i]).abs() * a[i] };
    }
    o
}

/// Original: 0x00E233C0 (ratio of two bone distances). `first` is the first measured
/// distance, `second` the second; 1 when `first` is 0, else `second / first`.
pub fn bone_distance_ratio(first: f32, second: f32) -> f32 {
    if first == 0.0 {
        1.0
    } else {
        second / first
    }
}

/// Name kinds of [`name_kind`].
pub const NAME_NONE: u32 = 0;
pub const NAME_PLAIN: u32 = 1;
pub const NAME_PATH: u32 = 2;

/// Original: 0x00E23740 (name kind). A leading digit gives 0; a name longer than `n` with a
/// `/` or `\` gives 2 (path); a longer name without one gives 1; otherwise 0.
pub fn name_kind(name: &[u8], n: i32) -> u32 {
    let first = name.first().copied().unwrap_or(0);
    if first.is_ascii_digit() {
        return NAME_NONE;
    }
    let len = name.iter().position(|&c| c == 0).unwrap_or(name.len()) as i32;
    if n < len {
        if name[..len as usize].iter().any(|&c| c == b'/' || c == b'\\') {
            return NAME_PATH;
        }
        return NAME_PLAIN;
    }
    NAME_NONE
}

/// Track record bone field at 12-byte stride (`i16` at +0), end marker 0x7FFF.
fn rec_bone(recs: &[u8], i: usize) -> i32 {
    i16::from_le_bytes([recs[i * 12], recs[i * 12 + 1]]) as i32
}

/// Original: 0x00E23860 (index of a bone in sorted 12-byte track records; -1 when absent
/// or no records).
pub fn track_find_bone(recs: Option<&[u8]>, bone: i32) -> i32 {
    let recs = match recs {
        Some(r) => r,
        None => return -1,
    };
    let mut i = 0usize;
    loop {
        let b = rec_bone(recs, i);
        if b == bone {
            return i as i32;
        }
        if b == 0x7FFF || bone < b {
            return -1;
        }
        i += 1;
    }
}

/// Original: 0x00E23900 (advance `idx` to a bone). Returns found; `idx` ends at the match or
/// the stop record.
pub fn track_advance_to_bone(recs: &[u8], idx: &mut usize, bone: i32) -> bool {
    let mut i = *idx;
    loop {
        let b = rec_bone(recs, i);
        if b == bone {
            *idx = i;
            return true;
        }
        if b == 0x7FFF || bone < b {
            *idx = i;
            return false;
        }
        i += 1;
    }
}

/// Original: 0x00E23960 (advance `idx` to a bone and component byte at +2).
pub fn track_advance_to_bone_comp(recs: &[u8], idx: &mut usize, bone: i32, comp: u32) -> bool {
    let mut i = *idx;
    loop {
        let b = rec_bone(recs, i);
        let c = recs[i * 12 + 2] as u32;
        if b == bone && c == comp {
            *idx = i;
            return true;
        }
        if b == 0x7FFF || bone < b || (b == bone && comp < c) {
            *idx = i;
            return false;
        }
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recs(list: &[(i16, u8)]) -> Vec<u8> {
        let mut v = Vec::new();
        for &(b, c) in list.iter().chain(std::iter::once(&(0x7FFF, 0))) {
            let mut r = [0u8; 12];
            r[..2].copy_from_slice(&b.to_le_bytes());
            r[2] = c;
            v.extend_from_slice(&r);
        }
        v
    }

    #[test]
    fn find_and_advance() {
        let r = recs(&[(1, 0), (3, 0), (3, 2), (7, 1)]);
        assert_eq!(track_find_bone(Some(&r), 3), 1);
        assert_eq!(track_find_bone(Some(&r), 4), -1);
        assert_eq!(track_find_bone(None, 4), -1);
        let mut i = 0;
        assert!(track_advance_to_bone_comp(&r, &mut i, 3, 2));
        assert_eq!(i, 2);
        let mut i = 0;
        assert!(!track_advance_to_bone_comp(&r, &mut i, 3, 1));
        assert_eq!(i, 2);
        let mut i = 0;
        assert!(!track_advance_to_bone(&r, &mut i, 5));
        assert_eq!(i, 3);
    }

    #[test]
    fn faders() {
        let mut f = BlendFader { state: 0, weight: 0.0, time: 0.0, end: 0.0 };
        f.start_fade_in(10.0, false);
        assert_eq!((f.state, f.end), (2, 10.0));
        f.fade_in_step(5.0);
        assert!((f.weight - 0.5).abs() < 1e-6);
        f.fade_in_step(5.0);
        assert_eq!((f.state, f.weight), (3, 1.0));
        f.start_fade_out(0.0);
        assert_eq!(f.state, 6);
        f.start_fade_out(-1.0);
        assert_eq!(f.state, 4);
    }

    #[test]
    fn speed_handles() {
        let mut m = speed_manager_init(true, 60.0).unwrap();
        let mut h = None;
        assert_eq!(speed_set_channel(Some(&mut m), &mut h, 2), Ok(true));
        let mut h2 = None;
        speed_assign(&mut m, &mut h2, h);
        assert_eq!(m.pool[h.unwrap()].unwrap().f08, 2);
        speed_release(&mut m, &mut h2);
        assert_eq!(m.pool[h.unwrap()].unwrap().f08, 1);
        let o = m.pool[h.unwrap()].as_mut().unwrap();
        speed_set_target(o, 0.5, 0, 0);
        assert_eq!((o.f14, o.f10, o.f1c), (1.0, 1.0, 0));
        assert_eq!(speed_read(None, None).warn, Some(SpeedWarn::NoManager));
        assert_eq!(speed_manager_teardown(&mut m).len(), 1);
    }

    #[test]
    fn kinds_and_ratio() {
        assert_eq!(name_kind(b"1abc\0", 0), 0);
        assert_eq!(name_kind(b"a/bc\0", 1), 2);
        assert_eq!(name_kind(b"abc\0", 1), 1);
        assert_eq!(name_kind(b"abc\0", 3), 0);
        assert_eq!(bone_distance_ratio(0.0, 5.0), 1.0);
        assert_eq!(retarget_translation([2.0; 3], [4.0; 3], [2.0, 0.0, 1.0]), [4.0, 4.0 + 2.0, 8.0]);
        assert!((motion_frame_step(2, 1, 2.0) - 0.033333335).abs() < 1e-6);
    }
}
