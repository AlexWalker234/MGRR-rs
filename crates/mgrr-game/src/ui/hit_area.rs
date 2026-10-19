//! UI hit areas (`UICollision::cUIHitData`), hit requests, the fade-in step of
//! custom UI objects and the HUD frame step (0x00CB3C20..0x00D12E40).
//!
//! The critical section guarding the entry list becomes the `lock_ready`
//! flag (the Rust side is single-threaded); log calls are dropped.
#![allow(dead_code)]

/// One hit entry (10 dwords; `[0]` is the unique id, `[1]` the owner key).
pub type HitEntry = [i32; 10];

/// `UICollision::cUIHitData`.
#[derive(Clone, Debug, Default)]
pub struct UiHitData {
    /// `+8`.
    pub id: i32,
    /// `+0x28`: critical section initialised.
    pub lock_ready: bool,
    /// `+0x34`, `+0x3c` count; `+0x38` capacity.
    pub entries: Vec<HitEntry>,
    pub cap: usize,
    /// `+0x40`: the table memory is owned.
    pub owned: bool,
    /// `+0x44`.
    pub initialised: bool,
}

impl UiHitData {
    /// Original: 0x00CFD440 (constructor).
    pub fn new() -> Self {
        Self::default()
    }

    /// Original: 0x00CC5800 (allocate the entry table; fails if one exists).
    pub fn alloc(&mut self, cap: usize) -> bool {
        if self.cap != 0 {
            return false;
        }
        self.entries = Vec::with_capacity(cap);
        self.cap = cap;
        self.owned = true;
        true
    }

    /// Original: 0x00CD0060 (one-time init with id and capacity).
    pub fn init(&mut self, id: i32, cap: usize) -> bool {
        if !self.initialised {
            self.id = id;
            if !self.alloc(cap) {
                return false;
            }
            self.lock_ready = true;
            self.initialised = true;
        }
        true
    }

    /// Original: 0x00CFD4B0 (append an entry; rejects a full table, an
    /// unready lock or a duplicate id).
    pub fn add(&mut self, e: &HitEntry) -> bool {
        if self.entries.len() >= self.cap || !self.lock_ready {
            return false;
        }
        if self.entries.iter().any(|x| x[0] == e[0]) {
            return false;
        }
        self.entries.push(*e);
        true
    }

    /// Original: 0x00CFD730 (does any entry belong to `key`).
    pub fn has_key(&self, key: i32) -> bool {
        self.lock_ready && self.entries.iter().any(|x| x[1] == key)
    }

    /// Original: 0x00CEAA00 (clear and free the table, drop the lock).
    pub fn release(&mut self) {
        self.entries.clear();
        if self.cap != 0 {
            self.owned = false;
            self.entries = Vec::new();
            self.cap = 0;
        }
        self.id = 0;
        self.lock_ready = false;
        self.initialised = false;
    }

    /// Original: 0x00D12E40 (destructor: free the table, delete the lock).
    pub fn destroy(&mut self) {
        self.entries = Vec::new();
        self.owned = false;
        self.cap = 0;
        self.lock_ready = false;
    }
}

/// Handle owning a hit data (`[0]`, `[1]` ids, `[2]` pointer).
#[derive(Clone, Debug, Default)]
pub struct HitHandle {
    pub a: i32,
    pub b: i32,
    pub data: Option<Box<UiHitData>>,
}

/// Original: 0x00CEAA60 (reset a handle, releasing and deleting its data).
pub fn reset_handle(h: Option<&mut HitHandle>) -> bool {
    let Some(h) = h else { return false };
    h.a = -1;
    h.b = -1;
    if let Some(mut d) = h.data.take() {
        d.release();
    }
    true
}

/// Original: 0x00CFD090 (copy the last 6-dword record keyed `key`; needs the
/// table enabled flag at `+0x70`).
pub fn find_record(enabled: bool, table: &[[i32; 6]], key: i32, out: Option<&mut [i32; 6]>) -> bool {
    if !enabled {
        return false;
    }
    let Some(out) = out else { return false };
    match table.iter().rev().find(|r| r[0] == key) {
        Some(r) => {
            *out = *r;
            true
        }
        None => false,
    }
}

/// Original: 0x00CFD830 (index of the triple starting with (a, b), or -1).
pub fn find_pair(table: &[[i32; 3]], a: i32, b: i32) -> i32 {
    table.iter().position(|t| t[0] == a && t[1] == b).map_or(-1, |i| i as i32)
}

/// A pending hit request (`+4` data, `+8` done, `+0x10..0x18` stored args).
#[derive(Clone, Debug, Default)]
pub struct HitRequest {
    pub data: Option<[u32; 8]>,
    pub done: bool,
    pub args: [u32; 3],
}

impl HitRequest {
    /// Original: 0x00D120F0 (submit to the hit manager). `manager` is
    /// `DAT_01dc0730 != 0`; `register` stands in for `FUN_00CFD880`.
    pub fn submit(&mut self, manager: bool, args: [u32; 3], register: impl FnOnce(&[u32; 8], [u32; 3]) -> i32) -> i32 {
        let Some(data) = self.data else { return 0 };
        if !manager {
            return 0;
        }
        let r = register(&data, args);
        if r == 1 {
            self.done = true;
            self.args = args;
            self.data = None;
        }
        r
    }
}

/// Custom UI object fade-in (`+0x14` child, `+0x18` anim, `+0x1c` state,
/// `+0x20` timer, `+0x24`, `+0x28` flags).
#[derive(Clone, Copy, Debug, Default)]
pub struct FadeIn {
    pub has_child: bool,
    pub child_flag: bool,
    pub has_anim: bool,
    pub state: u32,
    pub timer: f32,
    pub hold: bool,
    pub wait_anim: bool,
}

impl FadeIn {
    /// Original: 0x00CECDA0 (start: anim 1, flag the child).
    pub fn start(&mut self, mut anim: impl FnMut(u32)) {
        if self.has_anim {
            anim(1);
        }
        if self.has_child {
            self.child_flag = true;
        }
    }

    /// Original: 0x00CECDD0 (step). `anim` = `FUN_00CDEEC0`, `anim_done` =
    /// `FUN_00CDF400(2)`.
    pub fn step(&mut self, mut anim: impl FnMut(u32), anim_done: impl FnOnce() -> bool) {
        if self.state == 0 {
            self.timer += 1.0;
            if self.timer > 5.0 {
                if self.wait_anim {
                    if self.has_anim {
                        anim(2);
                    }
                    self.state = 1;
                }
                if !self.hold {
                    if self.has_anim {
                        anim(0);
                    }
                    self.state = 2;
                }
            }
        } else if self.state == 1 && self.has_anim && anim_done() {
            self.state = 2;
        }
    }
}

/// Original: 0x00CDEEC0 (play `anim` on every part of a layout entry). Each
/// of the 48 id bytes other than 0xff maps through `table` (ids 1..=99, the
/// u16 table at `+0x86`) or to 0xffffffff, then goes to `play`
/// (`FUN_00CDED00`).
pub fn play_on_parts(ids: &[u8; 48], table: &[u16; 100], anim: u32, mut play: impl FnMut(u32, u32)) {
    for &id in ids {
        if id == 0xff {
            continue;
        }
        let v = if (1..=99).contains(&id) { table[id as usize] as u32 } else { 0xffff_ffff };
        play(v, anim);
    }
}

/// Owner side of `cCustomObjCtrlManager` children.
#[derive(Clone, Copy, Debug, Default)]
pub struct CtrlChild {
    /// `+4`.
    pub active: bool,
    /// `+0x24`.
    pub state: u32,
}

/// Original: 0x00CDE410 / 0x00CE4C10 (manager destructor: detach the child,
/// marking it dead once).
pub fn detach_child(child: &mut Option<CtrlChild>) {
    if let Some(c) = child.as_mut() {
        if c.state & 1 == 0 {
            c.state |= 1;
            c.active = false;
        }
    }
    *child = None;
}

/// Original: 0x00CB3C20 (free the two work buffers at `+0x10c`/`+0x114`).
pub fn free_buffers(a: &mut Option<Vec<u8>>, a_len: &mut u32, b: &mut Option<Vec<u8>>, b_len: &mut u32) {
    *b = None;
    *b_len = 0;
    *a = None;
    *a_len = 0;
}

/// HUD frame fields used by `FUN_00CF72D0`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HudFrame {
    /// `+0xcd0`.
    pub rate: f32,
    /// `+0xae8`.
    pub cursor_moved: bool,
    /// `+0xcb0`.
    pub delta: [f32; 2],
    /// `+0xcb8`.
    pub prev: [f32; 2],
}

impl HudFrame {
    /// Original: 0x00CF72D0 (frame step). Returns the new `DAT_01bea084`;
    /// `build` stands in for the draw-list build `FUN_00CE4290`.
    pub fn step(&mut self, flags_084: u32, cursor: [f32; 2], build: impl FnOnce()) -> u32 {
        self.rate = 60.0;
        let flags = if self.cursor_moved { flags_084 | 0x800 } else { flags_084 & !0x800 };
        build();
        for i in 0..2 {
            self.delta[i] = (cursor[i] - self.prev[i]).min(0.05);
        }
        self.prev = cursor;
        self.cursor_moved = false;
        flags
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_data_lifecycle() {
        let mut h = UiHitData::new();
        let e = |id| {
            let mut x = [0; 10];
            x[0] = id;
            x[1] = 7;
            x
        };
        assert!(!h.add(&e(1)));
        assert!(h.init(3, 2));
        assert!(h.add(&e(1)));
        assert!(!h.add(&e(1)));
        assert!(h.add(&e(2)));
        assert!(!h.add(&e(3)));
        assert!(h.has_key(7));
        h.release();
        assert!(!h.initialised && h.entries.is_empty());
        assert!(h.init(4, 1));
    }

    #[test]
    fn lookups_and_request() {
        let t = [[1, 0, 0, 0, 0, 0], [1, 9, 0, 0, 0, 0]];
        let mut out = [0; 6];
        assert!(find_record(true, &t, 1, Some(&mut out)));
        assert_eq!(out[1], 9);
        assert_eq!(find_pair(&[[1, 2, 0], [3, 4, 0]], 3, 4), 1);
        let mut r = HitRequest { data: Some([0; 8]), ..Default::default() };
        assert_eq!(r.submit(true, [1, 2, 3], |_, _| 1), 1);
        assert!(r.done && r.data.is_none());
        assert_eq!(r.submit(true, [0; 3], |_, _| 1), 0);
    }

    #[test]
    fn fade_and_frame() {
        let mut f = FadeIn { has_anim: true, wait_anim: true, hold: true, ..Default::default() };
        let mut played = vec![];
        for _ in 0..6 {
            f.step(|a| played.push(a), || false);
        }
        assert_eq!((f.state, played.as_slice()), (1, &[2][..]));
        f.step(|_| {}, || true);
        assert_eq!(f.state, 2);
        let mut h = HudFrame { cursor_moved: true, ..Default::default() };
        let fl = h.step(0, [1.0, -1.0], || {});
        assert_eq!(fl, 0x800);
        assert_eq!(h.delta, [0.05, -1.0]);
        let mut c = Some(CtrlChild { active: true, state: 0 });
        let mut tmp = c;
        detach_child(&mut tmp);
        if let Some(x) = c.as_mut() {
            assert!(x.active);
        }
        c = None;
        assert!(c.is_none() && tmp.is_none());
    }
}
