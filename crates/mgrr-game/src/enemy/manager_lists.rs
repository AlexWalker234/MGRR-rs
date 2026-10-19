//! Small handle lists on the enemy manager (each with its own lock flag,
//! always set in the port).

use bevy::prelude::*;

/// A capped list of handles that refuses duplicates (`[0x20]` lock flag,
/// pushed through `vt+0x08`).
#[derive(Debug, Clone, Default)]
pub struct UniqueList {
    pub items: Vec<Entity>,
    pub cap: usize,
}

impl UniqueList {
    /// Original: 0x00C54F40
    ///
    /// Adds `v` unless present; true when present or pushed (a full list
    /// asserts and gives false).
    pub fn insert(&mut self, v: Entity) -> bool {
        if self.items.contains(&v) {
            return true;
        }
        if self.items.len() >= self.cap {
            return false;
        }
        self.items.push(v);
        true
    }
}

/// The active enemies (`+0x28` lock flag, nodes moved to a free list on
/// removal) and three remembered slots at `+0x74`.
#[derive(Debug, Clone, Default)]
pub struct EnemyList {
    pub active: Vec<Entity>,
    pub slots: [Option<Entity>; 3],
}

impl EnemyList {
    /// Original: 0x00C57120
    ///
    /// Unlinks the first node holding `v`; then the first slot holding it is
    /// cleared (only when a node was found).
    pub fn remove(&mut self, v: Entity) {
        let Some(i) = self.active.iter().position(|e| *e == v) else { return };
        self.active.remove(i);
        if let Some(s) = self.slots.iter_mut().find(|s| **s == Some(v)) {
            *s = None;
        }
    }
}

/// A list with a running count (`+0x48` container, `+0x68` count, `+0x28`
/// lock flag).
#[derive(Debug, Clone, Default)]
pub struct CountedList {
    pub items: Vec<Entity>,
    pub count: u32,
}

impl CountedList {
    /// Original: 0x00C5DEF0
    ///
    /// Inserts `v`; the new count, 0 for no handle.
    pub fn insert(&mut self, v: Option<Entity>) -> u32 {
        let Some(v) = v else { return 0 };
        self.items.push(v);
        self.count += 1;
        self.count
    }
}

/// A fixed-size list (`+0x40`, cap `+0x30`, count `+0x34`, `+0x20` lock
/// flag).
#[derive(Debug, Clone, Default)]
pub struct FixedList {
    pub items: Vec<Entity>,
    pub cap: usize,
}

impl FixedList {
    /// Original: 0x00C5E220
    ///
    /// Inserts `v` while below the cap (a full list asserts); whether it
    /// went in.
    pub fn insert(&mut self, v: Option<Entity>) -> bool {
        match v {
            Some(v) if self.items.len() < self.cap => {
                self.items.push(v);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    #[test]
    fn lists() {
        let mut u = UniqueList { cap: 1, ..Default::default() };
        assert!(u.insert(e(1)) && u.insert(e(1)) && !u.insert(e(2)));
        let mut l = EnemyList { active: vec![e(1), e(2)], slots: [Some(e(2)), Some(e(2)), None] };
        l.remove(e(2));
        assert_eq!((l.active.len(), l.slots), (1, [None, Some(e(2)), None]));
        l.remove(e(2));
        assert_eq!(l.slots[1], Some(e(2)));
        let mut c = CountedList::default();
        assert_eq!((c.insert(None), c.insert(Some(e(1)))), (0, 1));
        let mut f = FixedList { cap: 1, ..Default::default() };
        assert!(f.insert(Some(e(1))) && !f.insert(Some(e(2))));
    }
}
