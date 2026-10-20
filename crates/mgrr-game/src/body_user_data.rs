//! Collision user data attached to Havok collidables (0xB0 bytes, 44 words)
//! and its accessors (0x008F7780..0x008F9610, "Engine: Physics wrappers").
//!
//! Word 0 is a dirty mask: every slot write sets the slot's bit so the world
//! refresh knows which words changed. Slots: [2] flags (bit 1), [3] (bit 2),
//! [4] (bit 4), [5] (bit 8), [0xC] flag word (bit 0x400), [0x10] bone
//! (-1 = object, 0xFFF = skip), [0x2B] handle.
#![allow(dead_code)]

pub const USER_DATA_WORDS: usize = 44;
pub const WORD_HANDLE: usize = 0x2B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CollisionUserData {
    pub words: [u32; USER_DATA_WORDS],
}

impl Default for CollisionUserData {
    fn default() -> Self {
        CollisionUserData { words: [0; USER_DATA_WORDS] }
    }
}

/// Dirty bit for a word index: the exe's slot `n` lives in word `n + 2` and
/// marks bit `n` of word 0 (slots 0..0x1F) or of word 1 (0x20..0x3F)
/// (`0x00915C00` / `0x00915930` / `0x009158D0`). Returns (dirty word, bit).
fn dirty_bit_at(word: usize) -> (usize, u32) {
    match word.checked_sub(2) {
        Some(n) if n < 0x20 => (0, 1 << n),
        Some(n) if n < 0x40 => (1, 1 << (n - 0x20)),
        _ => (0, 0),
    }
}

/// Dirty bit in word 0 for a slot index (the slots the exe writes).
fn dirty_bit(slot: usize) -> u32 {
    match dirty_bit_at(slot) {
        (0, b) => b,
        _ => 0,
    }
}

impl CollisionUserData {
    /// Set (`on`) or clear `mask` in a slot and mark the slot dirty.
    pub fn set_bits(&mut self, slot: usize, mask: u32, on: bool) {
        self.mark(slot);
        if on {
            self.words[slot] |= mask;
        } else {
            self.words[slot] &= !mask;
        }
    }

    /// Overwrite a slot and mark it dirty.
    pub fn set_word(&mut self, slot: usize, v: u32) {
        self.mark(slot);
        self.words[slot] = v;
    }

    /// Mark a word dirty in word 0 or word 1.
    pub fn mark(&mut self, slot: usize) {
        let (w, b) = dirty_bit_at(slot);
        self.words[w] |= b;
    }
}

/// Body types accepted by [`alloc_user_data`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyType {
    /// Type 1: attach, then 0x01190090.
    Entity,
    /// Type 2: attach, then 0x011A31A0.
    Phantom,
    Other(u32),
}

/// Original: 0x008F8AC0 (allocate collidable user data). `handle` is the
/// result of the handle allocation (None = failure, which the exe logs).
/// Returns the attached user data, or None (exe returns 0).
pub fn alloc_user_data(body: BodyType, handle: Option<u32>, log: &mut Vec<String>) -> Option<CollisionUserData> {
    let Some(h) = handle else {
        log.push("collision user data: handle alloc failed".into());
        return None;
    };
    let mut u = CollisionUserData::default();
    u.words[WORD_HANDLE] = h;
    match body {
        BodyType::Entity | BodyType::Phantom => Some(u),
        BodyType::Other(_) => {
            log.push("collision user data: unknown body type".into());
            None
        }
    }
}

/// Original: 0x008F8C00 (set flag word 0xC). The exe first zeroes the word
/// (when bit 0x400 was not yet dirty), then writes `v`.
pub fn set_flag_word(user: Option<&mut CollisionUserData>, v: u32) {
    // DEVIATION: with no user data the exe writes through a null pointer;
    // the port does nothing.
    let Some(u) = user else { return };
    if u.words[0] & 0x400 == 0 {
        u.set_word(0xC, 0);
    }
    u.set_word(0xC, v);
}

/// Original: 0x008F8C50 (flag word 0xC, 0 without body / user data).
pub fn flag_word(user: Option<&CollisionUserData>) -> u32 {
    user.map_or(0, |u| u.words[0xC])
}

/// Original: 0x008F8CF0 (flag word & mask != 0).
pub fn has_flag(user: Option<&CollisionUserData>, mask: u32) -> bool {
    flag_word(user) & mask != 0
}

/// Original: 0x008F95B0 (set flag word when a body exists).
pub fn set_body_flag_word(body: Option<&mut Option<CollisionUserData>>, v: u32) {
    if let Some(slot) = body {
        set_flag_word(slot.as_mut(), v);
    }
}

/// Original: 0x008F9610 (set or clear bits of the flag word).
pub fn update_flag(body: Option<&mut Option<CollisionUserData>>, mask: u32, on: bool) {
    if let Some(slot) = body {
        let f = flag_word(slot.as_ref());
        let nf = if on { f | mask } else { f & !mask };
        set_flag_word(slot.as_mut(), nf);
    }
}

/// Handle list owned by a physics object (+0x14 lock, +0x50 lock, handles).
#[derive(Clone, Debug, Default)]
pub struct HandleList {
    pub add_locked: u32,
    pub remove_locked: u32,
    pub handles: Vec<u32>,
}

impl HandleList {
    /// Original: 0x008F84A0 (add handle). Skipped while locked or when a
    /// handle already resolves to `target`; `make` is 0x00A7C7F0.
    pub fn add(&mut self, target: u32, resolve: impl Fn(u32) -> Option<u32>, make: impl FnOnce() -> u32) {
        if self.add_locked != 0 {
            return;
        }
        if self.handles.iter().any(|&h| resolve(h) == Some(target)) {
            return;
        }
        self.handles.push(make());
    }

    /// Original: 0x008F9010 (remove handle resolving to `target`).
    pub fn remove(&mut self, target: u32, resolve: impl Fn(u32) -> Option<u32>) {
        if self.remove_locked != 0 {
            return;
        }
        if let Some(i) = self.handles.iter().position(|&h| resolve(h) == Some(target)) {
            self.handles.remove(i);
        }
    }
}

/// Original: 0x008F7780 / 0x008F7F00 / 0x008F7F80 (resolve the owner handle
/// of a collidable): needs a body and user data, then resolves word 0x2B.
pub fn resolve_owner(user: Option<&CollisionUserData>, resolve: impl Fn(u32) -> Option<u32>) -> Option<u32> {
    user.and_then(|u| resolve(u.words[WORD_HANDLE]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_word_round_trip() {
        let mut slot = Some(CollisionUserData::default());
        update_flag(Some(&mut slot), 0x20, true);
        update_flag(Some(&mut slot), 0x40, true);
        assert_eq!(flag_word(slot.as_ref()), 0x60);
        update_flag(Some(&mut slot), 0x20, false);
        assert!(has_flag(slot.as_ref(), 0x40) && !has_flag(slot.as_ref(), 0x20));
        assert_eq!(slot.unwrap().words[0], 0x400);
        set_flag_word(None, 5);
    }

    #[test]
    fn alloc_fails_without_handle() {
        let mut log = Vec::new();
        assert!(alloc_user_data(BodyType::Entity, None, &mut log).is_none());
        assert!(alloc_user_data(BodyType::Other(3), Some(1), &mut log).is_none());
        assert_eq!(alloc_user_data(BodyType::Phantom, Some(9), &mut log).unwrap().words[WORD_HANDLE], 9);
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn handle_list_dedups_and_removes() {
        let mut l = HandleList::default();
        let id = |h: u32| Some(h);
        l.add(5, id, || 5);
        l.add(5, id, || 5);
        l.add(6, id, || 6);
        assert_eq!(l.handles, vec![5, 6]);
        l.remove(5, id);
        assert_eq!(l.handles, vec![6]);
        l.add_locked = 1;
        l.add(7, id, || 7);
        assert_eq!(l.handles.len(), 1);
    }
}
