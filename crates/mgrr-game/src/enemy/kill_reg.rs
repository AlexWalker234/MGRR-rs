//! An enemy's kill registration (vtable, `0x00AC8710`; exe, traced
//! 2026-10-19).
//!
//! Once per enemy (`+0x4E8`): when the enemy's set member is not yet marked
//! done in its area's set slots (`0x00C1A4B0` → `0x00C9EFC0` with area
//! `+0xB9C` (< 32, 0x7170-byte areas), slot short `+0xAB2`, member short
//! `+0xAB4`, id `+0x83C`), it is marked (`0x00C1A530` → `0x00C9F000`) and,
//! when asked, the game work counts the kill (`0x00C1B9A0` vfunc `+0x44`
//! with the caller's first argument and the kind: 3 when `+0xD88` is set,
//! else the caller's).
//!
//! The Rust enemy path counts the kill once per enemy
//! (`Enemy::kill_counted` → `GameWork::kill`) without the set-slot check:
//! the area set slots are not wired to the enemies yet. The Gekko counts
//! only through its own calls (`Gekko::kill_reg`: class 3, kind / notify
//! per death path; a hit death without the record's `+0x90` bit 0x800 is
//! registered but not counted).

/// The enemy fields the registration reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KillRegistration {
    /// `+0x4E8`: registered.
    pub registered: bool,
    /// `+0xD88` non-zero: the kind is forced to 3.
    pub d88: bool,
}

/// The kind `0x00AC8710` passes when `+0xD88` is set.
pub const FORCED_KIND: u32 = 3;

impl KillRegistration {
    /// Register the kill once: `done` asks whether the set member is
    /// already marked, `mark` marks it, `count(kind)` is the game work's
    /// `+0x44` (only with `notify`). Returns the kind counted, if any.
    ///
    /// Original: 0x00AC8710
    pub fn register(&mut self, kind: u32, notify: bool, done: impl FnOnce() -> bool, mark: impl FnOnce(), count: impl FnOnce(u32)) -> Option<u32> {
        if self.registered {
            return None;
        }
        self.registered = true;
        if done() {
            return None;
        }
        let kind = if self.d88 { FORCED_KIND } else { kind };
        mark();
        if notify {
            count(kind);
            return Some(kind);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_once_and_marks() {
        let mut r = KillRegistration::default();
        let mut marked = 0;
        let mut counted = Vec::new();
        assert_eq!(r.register(1, true, || false, || marked += 1, |k| counted.push(k)), Some(1));
        assert_eq!(r.register(1, true, || false, || marked += 1, |k| counted.push(k)), None);
        assert_eq!((marked, counted), (1, vec![1]));
    }

    #[test]
    fn done_member_is_not_counted_but_registered() {
        let mut r = KillRegistration::default();
        assert_eq!(r.register(1, true, || true, || panic!("no mark"), |_| panic!("no count")), None);
        assert!(r.registered);
    }

    #[test]
    fn d88_forces_kind_3_and_notify_off_only_marks() {
        let mut r = KillRegistration { d88: true, ..Default::default() };
        assert_eq!(r.register(1, true, || false, || {}, |_| {}), Some(FORCED_KIND));
        let mut q = KillRegistration::default();
        let mut marked = false;
        assert_eq!(q.register(1, false, || false, || marked = true, |_| panic!("no count")), None);
        assert!(marked);
    }
}
