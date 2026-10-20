//! File work requests, the per-work state machine, the per-frame step and
//! the watchdog (`0x00E9C7B0`–`0x00E9FBD0`).

use super::*;

/// Frames a failed allocation / read start waits before retrying.
const RETRY_FRAMES: i32 = 60;
/// Frames a starved allocation waits before a loaded work is evicted.
const STALL_FRAMES: i32 = 90;
/// Taken off the stall counter after each eviction.
const STALL_BACKOFF: i32 = 30;

impl ObjReadSystem {
    /// Original: 0x00E9DF40 (request a file). A live work of the same name is
    /// returned (a warning when its kind, archive or listener differ); else a
    /// new work gets the next id (kind 6 is stored as 7). `alt_heap` is bit 0
    /// of the archive flag. Returns the work's id.
    pub fn request(&mut self, kind: u32, name: &str, archive: u32, alt_heap: bool, listener: Listener) -> Option<u32> {
        let key = make_key(name);
        let stored_kind = if kind == 6 { 7 } else { kind };
        if let Some(i) = self.find_by_key(&key) {
            let w = &self.works[i];
            if w.kind != stored_kind || w.archive != archive || (listener != Listener::None && w.listener != listener) {
                log::debug!("ObjReadSystem: {name} requested with other settings");
            }
            return Some(w.id);
        }
        let priority = match kind {
            5 => 1,
            7 => -1,
            _ => 0,
        };
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let mut w = FileWork::new();
        w.archive = archive;
        w.kind = stored_kind;
        w.id = self.next_id;
        w.priority = priority;
        w.listener = listener;
        w.key = key;
        if alt_heap {
            w.flags |= fw::ALT_HEAP;
        }
        let id = w.id;
        // The exe keeps a work it cannot list (list full) alive but unreachable.
        if self.works.len() < FILE_WORK_CAP {
            self.works.push(w);
        }
        Some(id)
    }

    /// Original: 0x00E9E570 (request + add a reference; returns the id).
    pub fn request_ref(&mut self, kind: u32, name: &str, archive: u32, alt_heap: bool, listener: Listener) -> u32 {
        let Some(id) = self.request(kind, name, archive, alt_heap, listener) else { return 0 };
        // The returned work may still be in state 0 (just created).
        if let Some(i) = self.works.iter().position(|w| w.id == id) {
            let w = &mut self.works[i];
            if w.state == st::FREE {
                w.state = st::ALLOCATE;
            }
            w.refs += 1;
        }
        id
    }

    /// Original: 0x00E9CBC0 (attach: kinds 1..3 go into the file registry,
    /// the listener hears slot 1, the resource system gets the file).
    fn attach(&mut self, h: &mut dyn ReadHooks, i: usize) {
        let w = &mut self.works[i];
        if w.flags & fw::ATTACHED != 0 {
            return;
        }
        w.flags |= fw::ATTACHED;
        if w.data.is_none() {
            return;
        }
        let ev = w.event();
        let l = w.listener;
        if matches!(ev.kind, 1..=3) {
            self.registry.add(ev.id, ev.size, &key_str(&ev.key));
        }
        self.notify(h, l, 1, &ev);
        h.on_attach(&ev);
    }

    /// Original: 0x00E9CC50 (detach: resource system out, listener slot 2,
    /// kinds 1..3 leave the registry and drop effect packs inside the data).
    fn detach(&mut self, h: &mut dyn ReadHooks, i: usize) {
        let w = &mut self.works[i];
        if w.flags & fw::ATTACHED == 0 {
            return;
        }
        w.flags &= !fw::ATTACHED;
        if w.data.is_none() {
            return;
        }
        let ev = w.event();
        let l = w.listener;
        h.on_detach(&ev);
        self.notify(h, l, 2, &ev);
        if matches!(ev.kind, 1..=3) {
            self.registry.remove(ev.id);
        }
    }

    /// Detach and drop the data (the pattern repeated in `0x00E9D9A0`,
    /// `0x00E9E260`, `0x00E9EFB0` and `0x00E9FBD0`).
    fn drop_data(&mut self, h: &mut dyn ReadHooks, i: usize) {
        if self.works[i].data.is_some() {
            self.detach(h, i);
            self.works[i].data = None;
        }
    }

    /// Original: 0x00E9D9A0 (free a work's data, reset counts, state 0).
    fn free_work(&mut self, h: &mut dyn ReadHooks, i: usize) -> bool {
        self.drop_data(h, i);
        let w = &mut self.works[i];
        if w.refs + w.refs2 > 0 {
            log::debug!("ObjReadSystem: {} freed while referenced", w.name());
        }
        w.refs = 0;
        w.refs2 = 0;
        w.state = st::FREE;
        w.wait = 0;
        true
    }

    /// Original: 0x00E9E0A0 (state 1: look the size up and allocate).
    fn state_allocate(&mut self, h: &mut dyn ReadHooks, i: usize) -> bool {
        if !self.works[i].referenced() {
            return self.free_work(h, i);
        }
        let (wait, flags, name) = (self.works[i].wait, self.works[i].flags, self.works[i].name());
        if wait >= 1 {
            self.works[i].wait -= 1;
            return false;
        }
        if flags & fw::EVICT != 0 {
            return false;
        }
        let size = h.file_size(&name);
        let heap = 1 + u32::from(flags & fw::ALT_HEAP != 0);
        let w = &mut self.works[i];
        w.size = size;
        if size == 0 {
            log::debug!("ObjReadSystem: {name} not found");
            w.state = st::FAILED;
            w.wait = 0;
            return false;
        }
        match h.alloc(size, heap) {
            Some(buf) => {
                let w = &mut self.works[i];
                w.data = Some(buf);
                w.flags &= !fw::NO_MEMORY;
                w.state = st::START;
                w.wait = 0;
                true
            }
            None => {
                let w = &mut self.works[i];
                if w.flags & fw::NO_MEMORY == 0 {
                    log::debug!("ObjReadSystem: no memory for {name}");
                }
                w.flags |= fw::NO_MEMORY;
                w.state = st::ALLOCATE;
                w.wait = RETRY_FRAMES;
                false
            }
        }
    }

    /// Original: 0x00E9E170 (state 2: start the read).
    fn state_start(&mut self, h: &mut dyn ReadHooks, i: usize) -> bool {
        if !self.works[i].referenced() {
            return self.free_work(h, i);
        }
        let w = &mut self.works[i];
        if w.wait > 0 {
            w.wait -= 1;
            return false;
        }
        if h.can_start() {
            let name = w.name();
            let prio = w.priority;
            let handle = match w.data.as_mut() {
                Some(buf) => h.start_read(buf, &name, prio),
                None => 0,
            };
            w.handle = handle;
            if handle != 0 {
                w.state = st::FINISH;
                w.wait = 0;
                return true;
            }
        }
        w.state = st::START;
        w.wait = RETRY_FRAMES;
        false
    }

    /// Original: 0x00E9D1E0 (state 3: once the read is done attach and go to
    /// state 6; unreferenced → cancel, state 4).
    fn state_finish(&mut self, h: &mut dyn ReadHooks, i: usize) -> bool {
        if self.works[i].referenced() {
            if h.busy(self.works[i].handle) {
                return false;
            }
            self.attach(h, i);
            self.works[i].state = st::LOADED;
        } else {
            self.works[i].state = st::CANCEL;
        }
        self.works[i].wait = 0;
        true
    }

    /// Original: 0x00E9E260 (state 9: evicted → free and reload; referenced →
    /// loaded again; else free).
    fn state_recheck(&mut self, h: &mut dyn ReadHooks, i: usize) -> bool {
        if self.works[i].flags & fw::EVICT != 0 {
            self.drop_data(h, i);
            let w = &mut self.works[i];
            w.state = st::ALLOCATE;
            w.wait = 0;
            return false;
        }
        if self.works[i].referenced() {
            self.works[i].state = st::LOADED;
            self.works[i].wait = 0;
            return true;
        }
        self.free_work(h, i)
    }

    /// Original: 0x00E9E630 (run one work's state machine until it waits).
    pub(super) fn step_work(&mut self, h: &mut dyn ReadHooks, i: usize) {
        loop {
            let w = &self.works[i];
            let go = match w.state {
                st::ALLOCATE => self.state_allocate(h, i),
                st::START => self.state_start(h, i),
                st::FINISH => self.state_finish(h, i),
                st::CANCEL => {
                    h.cancel(w.handle);
                    self.works[i].state = st::CANCEL_WAIT;
                    self.works[i].wait = 0;
                    true
                }
                st::CANCEL_WAIT => {
                    if h.busy(w.handle) {
                        return;
                    }
                    if !w.referenced() {
                        self.free_work(h, i)
                    } else {
                        self.works[i].state = st::START;
                        self.works[i].wait = 0;
                        true
                    }
                }
                st::LOADED => {
                    if w.flags & fw::EVICT == 0 && (w.refs > 0 || w.refs2 > 0 || w.flags & fw::HOLD != 0) {
                        return;
                    }
                    self.works[i].state = st::RECHECK_ENTER;
                    self.works[i].wait = 0;
                    true
                }
                st::FAILED => {
                    if w.refs > 0 || w.refs2 > 0 || w.flags & fw::HOLD != 0 {
                        return;
                    }
                    self.free_work(h, i)
                }
                st::RECHECK_ENTER => {
                    self.works[i].state = st::RECHECK;
                    self.works[i].wait = 0;
                    true
                }
                st::RECHECK => self.state_recheck(h, i),
                _ => return,
            };
            if !go {
                return;
            }
        }
    }

    /// Free a work and remove it, telling its listener (slot 3).
    fn delete_work(&mut self, h: &mut dyn ReadHooks, i: usize) {
        self.drop_data(h, i);
        let w = &mut self.works[i];
        w.refs = 0;
        w.refs2 = 0;
        let mut ev = w.event();
        ev.has_data = false;
        let l = w.listener;
        self.works.swap_remove(i);
        self.notify(h, l, 3, &ev);
    }

    /// Original: 0x00E9EFB0 (per frame: step every work; a second reference
    /// clears the eviction flag; count idle frames of loaded kind-3 works that
    /// are requested but unused; works back in state 0 are deleted, the last
    /// work moving into their place).
    pub fn step_works(&mut self, h: &mut dyn ReadHooks) {
        let mut i = 0;
        while i < self.works.len() {
            if self.works[i].state != st::FREE {
                if self.works[i].refs2 > 0 {
                    self.works[i].flags &= !fw::EVICT;
                }
                self.step_work(h, i);
                let w = &mut self.works[i];
                if w.kind == 3 && w.state == st::LOADED && w.refs2 < 1 && w.refs != 0 {
                    w.idle += 1;
                } else {
                    w.idle = 0;
                }
                if w.state != st::FREE {
                    i += 1;
                    continue;
                }
            }
            self.delete_work(h, i);
        }
    }

    /// Original: 0x00E9C7B0 (watchdog: while an allocation is starved (state
    /// 1, out of memory) count frames; after 90 the live work idle the longest
    /// is evicted, the count drops by 30 and the first eviction is logged.
    /// Nothing starved → counters and every eviction flag cleared).
    pub fn watchdog(&mut self) {
        let starved = self.works.iter().any(|w| w.state == st::ALLOCATE && w.flags & fw::NO_MEMORY != 0);
        let mut best: Option<usize> = None;
        let mut most = 0;
        for (i, w) in self.works.iter().enumerate() {
            if w.state != st::FREE && most < w.idle {
                most = w.idle;
                best = Some(i);
            }
        }
        if starved {
            self.stall = if best.is_some() { self.stall + 1 } else { 0 };
        } else {
            self.stall = 0;
            self.stall_logged = false;
            self.clear_evictions();
        }
        if self.stall >= STALL_FRAMES {
            if let Some(b) = best {
                self.works[b].flags |= fw::EVICT;
                self.stall -= STALL_BACKOFF;
                if !self.stall_logged {
                    log::debug!("ObjReadSystem: out of memory, evicting {}", self.works[b].name());
                    self.stall_logged = true;
                }
            }
        }
    }

    fn clear_evictions(&mut self) {
        for w in self.works.iter_mut().filter(|w| w.state != st::FREE) {
            w.flags &= !fw::EVICT;
        }
    }

    /// Original: 0x00E9D120 (per frame: the watchdog while the mask is set;
    /// otherwise every eviction flag and the counters are cleared).
    pub fn watchdog_frame(&mut self) {
        if self.mask != 0 {
            self.watchdog();
        } else {
            self.clear_evictions();
            self.stall = 0;
            self.stall_logged = false;
        }
    }

    /// Original: 0x00E9F140 (per frame: step the works, then the watchdog).
    pub fn frame(&mut self, h: &mut dyn ReadHooks) {
        self.step_works(h);
        self.watchdog_frame();
    }

    /// Original: 0x00E9FBD0 (free every file work, listeners told slot 3).
    pub fn free_all_works(&mut self, h: &mut dyn ReadHooks) {
        while !self.works.is_empty() {
            self.delete_work(h, 0);
        }
    }

    /// Original: 0x00E9F150 (teardown: drop the list, free every file work).
    pub fn shutdown(&mut self, h: &mut dyn ReadHooks) {
        self.free_all_works(h);
        self.works = Vec::new();
    }
}
