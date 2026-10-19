//! Small HUD state helpers from the UI manager block (0x00CB2250..0x00CC1250):
//! button-icon lookup, id classification, the HUD record table, counters, the
//! 16-slot score accumulator, QTE prompt show/hide words and the HUD message
//! queue. Each original global becomes a field of a plain struct.
#![allow(dead_code)]

/// Original: 0x00CB2250 (button -> icon index for a pad style). Style 1 picks
/// the first of the button's pair, style 2 the second, anything else icon 6.
pub fn button_icon(style: i32, button: i32) -> u32 {
    let (a, b) = match button {
        0 => (0, 1),
        1 => (2, 3),
        2 => (4, 5),
        3 => (6, 7),
        4 => (8, 9),
        6 => (0xc, 0xd),
        7 => (0xe, 0xf),
        8 => (0x14, 0x15),
        9 => (0x16, 0x17),
        10 => (0x18, 0x19),
        11 => (0x1a, 0x1b),
        _ => (10, 11),
    };
    match style {
        1 => a,
        2 => b,
        _ => 6,
    }
}

/// Original: 0x00CB74A0 (is this id one of the special HUD ids). Ids in the
/// 0x2xxxx family count unless they are 0x20200..=0x20203, 0x20205..=0x2020D
/// or 0x21020; otherwise only 0x40500..=0x40502 count.
pub fn is_special_id(id: u32) -> bool {
    if id & 0xf0000 == 0x20000 {
        !((0x20200..=0x20203).contains(&id) || (0x20205..0x2020e).contains(&id) || id == 0x21020)
    } else {
        (0x40500..=0x40502).contains(&id)
    }
}

/// HUD record table (`DAT_01dc4290`, 6 records of 6 dwords).
#[derive(Clone, Debug, Default)]
pub struct HudRecords {
    pub records: [[u32; 6]; 6],
    /// `DAT_01dc0880`.
    pub active: u32,
    /// `DAT_01dc0878`.
    pub dirty: bool,
}

impl HudRecords {
    /// Original: 0x00CB7A40 (set the number of active records, max 6).
    pub fn set_active(&mut self, n: u32) {
        self.active = n.min(6);
    }

    /// Original: 0x00CB7A60 (store a record; marks dirty even when out of range).
    pub fn set(&mut self, i: u32, rec: &[u32; 6]) {
        self.dirty = true;
        if i < self.active {
            self.records[i as usize] = *rec;
        }
    }
}

/// Value tracker of `FUN_00CB7AE0` (`DAT_01dc0884..08a4`).
#[derive(Clone, Copy, Debug, Default)]
pub struct DropTracker {
    pub value: f32,
    pub second: f32,
    pub drops: u32,
    pub rose: bool,
    pub fell: bool,
}

impl DropTracker {
    /// Original: 0x00CB7AE0. A lower first value counts a drop and calls
    /// `on_drop` (the vtable `+0x2c` call on `FUN_00c1b9a0()`); the second
    /// value latches "rose" / "fell" flags while its previous value is non-zero.
    pub fn update(&mut self, v: f32, second: f32, mut on_drop: impl FnMut()) {
        if v < self.value {
            self.drops += 1;
            on_drop();
        }
        if self.second != 0.0 {
            if second > self.second {
                self.rose = true;
            } else if second < self.second {
                self.fell = true;
            }
        }
        self.value = v;
        self.second = second;
    }
}

/// Value tracker of `FUN_00CB8BF0` (`DAT_01dc0dd8..0de4`).
#[derive(Clone, Copy, Debug, Default)]
pub struct DropCounter {
    pub touched: bool,
    pub value: f32,
    pub tag: u32,
    pub drops: u32,
}

impl DropCounter {
    /// Original: 0x00CB8BF0.
    pub fn update(&mut self, v: f32, tag: u32, mut on_drop: impl FnMut()) {
        self.touched = true;
        if v < self.value {
            self.drops += 1;
            on_drop();
        }
        self.value = v;
        self.tag = tag;
    }
}

/// One slot of the 16-slot accumulator (`DAT_01dbfd20/60/a0/e0`).
#[derive(Clone, Copy, Debug, Default)]
pub struct AccumSlot {
    pub key: i32,
    pub amount: i32,
    pub tag: u32,
    pub used: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Accumulator {
    pub slots: [AccumSlot; 16],
    /// `DAT_01dc0e04`.
    pub opened: u32,
    /// `DAT_01dc0e08`: set when the watched slot (`DAT_018b561c`) changes.
    pub watched_changed: bool,
}

impl Accumulator {
    /// Original: 0x00CBAC80 (add `amount` to the slot keyed by `key`, opening
    /// a free slot when none matches; positive amounts only add).
    pub fn add(&mut self, amount: i32, key: i32, tag: u32, watched: i32) {
        if let Some(i) = self.slots.iter().position(|s| s.used && s.key == key) {
            let s = &mut self.slots[i];
            if amount > 0 {
                s.amount += amount;
            }
            s.tag = tag;
            if watched == i as i32 {
                self.watched_changed = true;
            }
        } else if let Some(s) = self.slots.iter_mut().find(|s| !s.used) {
            self.opened += 1;
            *s = AccumSlot { key, amount, tag, used: true };
        }
    }
}

/// QTE prompt words (`DAT_01dc1274..1280`, `DAT_018b56b0`). Only the shared
/// state is modelled; the keycap/mouse prompt art is drawn elsewhere and is
/// not affected.
#[derive(Clone, Copy, Debug, Default)]
pub struct PromptState {
    pub shown: bool,
    pub hide_arg: u32,
    pub hide_word: u32,
    pub show_arg: u32,
    pub show_word: u32,
}

impl PromptState {
    /// Original: 0x00CBC8F0 (show; returns the previous show word).
    pub fn show(&mut self, arg: u32, word: u32) -> u32 {
        self.shown = true;
        self.hide_arg = 0;
        self.show_arg = arg;
        std::mem::replace(&mut self.show_word, word)
    }

    /// Original: 0x00CBC9C0 (hide; returns the previous hide word).
    pub fn hide(&mut self, arg: u32, word: u32) -> u32 {
        self.shown = false;
        self.hide_arg = arg;
        std::mem::replace(&mut self.hide_word, word)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HudMessage {
    pub kind: u32,
    pub a: u32,
    pub b: u32,
    /// `DAT_01dbf80c`: slot in use by the display side.
    pub busy: bool,
    /// `DAT_01dbf830`.
    pub pending: bool,
}

/// HUD message queue (9 slots, `DAT_01dbf7e8..f878`).
#[derive(Clone, Debug, Default)]
pub struct HudMessageQueue {
    pub slots: [HudMessage; 9],
    /// `DAT_01dc1490`.
    pub enabled: bool,
}

impl HudMessageQueue {
    /// Original: 0x00CC1250 (queue a message of kind < 7 in the first slot
    /// whose busy flag is clear; drops it when the queue is off or full).
    pub fn post(&mut self, kind: u32, a: u32, b: u32) {
        if !self.enabled || kind >= 7 {
            return;
        }
        if let Some(s) = self.slots.iter_mut().find(|s| !s.busy) {
            s.kind = kind;
            s.a = a;
            s.b = b;
            s.pending = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_and_ids() {
        assert_eq!(button_icon(1, 8), 0x14);
        assert_eq!(button_icon(2, 5), 11);
        assert_eq!(button_icon(0, 0), 6);
        assert!(is_special_id(0x20204));
        assert!(!is_special_id(0x20201));
        assert!(!is_special_id(0x20208));
        assert!(is_special_id(0x2020e));
        assert!(!is_special_id(0x21020));
        assert!(is_special_id(0x40501));
        assert!(!is_special_id(0x40503));
    }

    #[test]
    fn records_and_accum() {
        let mut r = HudRecords::default();
        r.set_active(9);
        assert_eq!(r.active, 6);
        r.set(7, &[1; 6]);
        assert!(r.dirty);
        let mut a = Accumulator::default();
        a.add(5, 3, 0, 0);
        a.add(-2, 3, 1, 0);
        a.add(4, 3, 2, 0);
        assert_eq!(a.slots[0].amount, 9);
        assert!(a.watched_changed);
        assert_eq!(a.opened, 1);
    }

    #[test]
    fn trackers_and_queue() {
        let mut t = DropTracker::default();
        let mut n = 0;
        t.update(10.0, 1.0, || n += 1);
        t.update(5.0, 2.0, || n += 1);
        assert_eq!((n, t.drops, t.rose), (1, 1, true));
        let mut p = PromptState::default();
        assert_eq!(p.show(1, 7), 0);
        assert_eq!(p.show(1, 8), 7);
        let mut q = HudMessageQueue { enabled: true, ..Default::default() };
        q.slots[0].busy = true;
        q.post(3, 1, 2);
        assert!(q.slots[1].pending);
        q.post(7, 0, 0);
        assert!(!q.slots[2].pending);
    }
}
