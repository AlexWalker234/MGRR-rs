//! The Zan (Blade Mode / Zandatsu) target list on the enemy manager: 0x90-byte
//! records at `+0xF0` (count `+0xF8`), the id buffer at `+0x104` (cap
//! `+0x108`, count `+0x10C`), the last id at `+0x118` and the removed flags
//! at `+0x68 + id·4`.

use bevy::prelude::*;
use std::collections::HashSet;

/// One target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ZanTarget {
    /// The owner handle (`+0x00`).
    pub owner: Option<Entity>,
    /// `+0x04` (2 / 4 take the owner's caution, 4 / 8 count as 2).
    pub kind: u32,
    /// `+0x08`: the bone the target sits on.
    pub bone: u32,
    /// `+0x10..+0x18`: the offset from the bone, in bone space.
    pub offset: Vec3,
    /// `+0x20..+0x28`: rotation X / Y / Z (read by 0x00C51ED0, but it never
    /// reaches the result).
    pub rotation: Vec3,
    /// `+0x30`.
    pub size: f32,
    /// `+0x38`.
    pub state: u32,
    /// `+0x3C` (20 when the state is set).
    pub timer: f32,
    /// `+0x40`, `+0x44`, `+0x48`, `+0x50`, `+0x54`.
    pub words: [u32; 5],
    /// `+0x4C` (copied to marker `+0x2C`).
    pub w4c: u32,
    /// `+0x60..+0x6C` (copied to marker `+0x10..+0x1C` by 0x00C5FB10).
    pub w60: [u32; 4],
    /// `+0x8C`.
    pub id: u32,
}

/// The id `0x00C5ABE0` gives when it refuses.
pub const NO_ID: u32 = u32::MAX;

/// Which raw word a setter writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZanWord {
    /// Original: 0x00C52700
    W40,
    /// Original: 0x00C52770
    W44,
    /// Original: 0x00C52850
    W48,
    /// Original: 0x00C529C0
    W50,
    /// Original: 0x00C52AB0
    W54,
}

/// The engine calls [`ZanList::add`] makes.
pub trait ZanHost {
    /// `DAT_01BEA090` bit 31.
    fn blocked(&self) -> bool;
    /// `0x0093E370(owner)`.
    fn owner_busy(&self, owner: Option<Entity>) -> bool;
    /// Kinds 2 / 4: the owner's caution (`0x00445B60`) `+0xC00`. `Some(true)`
    /// = already taken; `Some(false)` = free (the caller then sets it and
    /// calls `0x00941600(+0x51C, 1)`); none = no caution.
    fn take_caution(&mut self, owner: Entity) -> Option<bool>;
    /// `0x009C5600`.
    fn double_size(&self) -> bool;
    /// `0x00C16430`.
    fn next_id(&mut self) -> u32;
    /// Kinds 2 / 4 after the push: `0x0093E2B0(owner +0x51C)`.
    fn added(&mut self, owner: Entity);
}

/// The list.
#[derive(Debug, Clone, Default)]
pub struct ZanList {
    pub targets: Vec<ZanTarget>,
    /// `+0xF4`: the record capacity `0x00C4B500` checks; `None` = not known
    /// (its setter is not traced), no limit.
    pub target_cap: Option<usize>,
    /// `+0x108`.
    pub id_cap: usize,
    /// `+0x118`.
    pub last_id: u32,
    /// `+0x68 + id·4`.
    pub removed: HashSet<u32>,
}

impl ZanList {
    /// Original: 0x00C51830
    ///
    /// Every id, up to the buffer's cap.
    pub fn ids(&self) -> Vec<u32> {
        self.targets.iter().take(self.id_cap).map(|t| t.id).collect()
    }

    /// Original: 0x00C518C0
    ///
    /// A copy of the target with `id` (the last match), else a default one.
    pub fn copy(&self, id: u32) -> ZanTarget {
        self.targets.iter().rev().find(|t| t.id == id).copied().unwrap_or_default()
    }

    /// Original: 0x00C519C0
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.targets.iter().position(|t| t.id == id)
    }

    /// Original: 0x00C51A30
    pub fn has(&self, id: u32) -> bool {
        self.index_of(id).is_some()
    }

    /// Original: 0x00C51AB0
    ///
    /// `same` is `0x00C1C890`.
    pub fn has_same(&self, t: &ZanTarget, same: &dyn Fn(&ZanTarget, &ZanTarget) -> bool) -> bool {
        self.targets.iter().any(|o| same(t, o))
    }

    /// Original: 0x00C52690
    pub fn set_state(&mut self, id: u32, state: u32) {
        for t in self.targets.iter_mut().filter(|t| t.id == id) {
            t.timer = 20.0;
            t.state = state;
        }
    }

    /// `0x00C52700` / `0x00C52770` / `0x00C52850` / `0x00C529C0` /
    /// `0x00C52AB0`.
    pub fn set_word(&mut self, id: u32, w: ZanWord, v: u32) {
        let i = w as usize;
        for t in self.targets.iter_mut().filter(|t| t.id == id) {
            t.words[i] = v;
        }
    }

    /// Original: 0x00C5ABE0
    ///
    /// Adds a target; its new id, or [`NO_ID`] when blocked, already listed
    /// (by id or by `same`), the owner is busy, or (kinds 2 / 4) the owner's
    /// caution is taken.
    pub fn add(&mut self, mut t: ZanTarget, host: &mut dyn ZanHost, same: &dyn Fn(&ZanTarget, &ZanTarget) -> bool) -> u32 {
        if host.blocked() || self.has(t.id) || self.has_same(&t, same) || host.owner_busy(t.owner) {
            return NO_ID;
        }
        let claims = t.kind == 2 || t.kind == 4;
        if claims {
            if let Some(o) = t.owner {
                if host.take_caution(o) == Some(true) {
                    return NO_ID;
                }
            }
        }
        let id = host.next_id();
        self.last_id = id;
        t.id = id;
        if host.double_size() {
            t.size += t.size;
        }
        // 0x00C4B500: a full list drops the record; the id is still
        // returned and the owner's slot still linked.
        if self.target_cap.is_none_or(|c| self.targets.len() < c) {
            self.targets.push(t);
        }
        if claims {
            if let Some(o) = t.owner {
                host.added(o);
            }
        }
        id
    }

    /// Original: 0x00C5AD80
    pub fn remove(&mut self, id: u32) {
        if let Some(i) = self.index_of(id) {
            // DEVIATION: a set for the exe's unchecked flag table (+0x68).
            self.removed.insert(id);
            self.targets.remove(i);
        }
    }

    /// Original: 0x00C5AF90
    ///
    /// The ids of a kind (4 and 8 count as 2), up to the cap; 0x1000 /
    /// 0x2000 / 0x4000 = all of them.
    pub fn ids_of(&self, kind: u32) -> Vec<u32> {
        if matches!(kind, 0x1000 | 0x2000 | 0x4000) {
            return self.ids();
        }
        self.targets
            .iter()
            .filter(|t| if t.kind == 4 || t.kind == 8 { 2 } else { t.kind } == kind)
            .take(self.id_cap)
            .map(|t| t.id)
            .collect()
    }

    /// Original: 0x00C5BBB0
    ///
    /// Runs the marker update (`0x00C5B080(id, forced)`) for each id of the
    /// kind, forced for 0x4000.
    pub fn update_kind(&self, kind: u32, update: &mut dyn FnMut(u32, bool)) {
        for id in self.ids_of(kind) {
            update(id, kind == 0x4000);
        }
    }

    /// Original: 0x00C5BC40
    ///
    /// The marker update for the targets whose owner resolves, of `kind`
    /// (only checked for 0x1000 / 0x2000) and of `owner` (none = any).
    pub fn update_owner(&self, owner: Option<Entity>, kind: u32, exists: &dyn Fn(Entity) -> bool, update: &mut dyn FnMut(u32, bool)) {
        for t in &self.targets {
            let Some(o) = t.owner.filter(|o| exists(*o)) else { continue };
            if (!matches!(kind, 0x1000 | 0x2000) || t.kind == kind) && owner.is_none_or(|w| w == o) {
                update(t.id, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    struct Host {
        id: u32,
        taken: bool,
        added: u32,
    }

    impl ZanHost for Host {
        fn blocked(&self) -> bool {
            false
        }
        fn owner_busy(&self, _: Option<Entity>) -> bool {
            false
        }
        fn take_caution(&mut self, _: Entity) -> Option<bool> {
            let was = self.taken;
            self.taken = true;
            Some(was)
        }
        fn double_size(&self) -> bool {
            true
        }
        fn next_id(&mut self) -> u32 {
            self.id += 1;
            self.id
        }
        fn added(&mut self, _: Entity) {
            self.added += 1;
        }
    }

    #[test]
    fn add_claims_caution_once() {
        let mut l = ZanList { id_cap: 8, ..Default::default() };
        let mut h = Host { id: 10, taken: false, added: 0 };
        let never = |_: &ZanTarget, _: &ZanTarget| false;
        let a = l.add(ZanTarget { owner: Some(e(1)), kind: 2, size: 1.5, id: 99, ..Default::default() }, &mut h, &never);
        assert_eq!(a, 11);
        assert_eq!(l.targets[0].size, 3.0);
        assert_eq!(h.added, 1);
        assert_eq!(l.add(ZanTarget { owner: Some(e(2)), kind: 4, ..Default::default() }, &mut h, &never), NO_ID);
        assert_eq!(l.add(ZanTarget { owner: Some(e(2)), kind: 8, id: 11, ..Default::default() }, &mut h, &never), NO_ID);
        assert_eq!(l.add(ZanTarget { owner: Some(e(2)), kind: 8, ..Default::default() }, &mut h, &never), 12);
        assert_eq!(l.ids_of(2), vec![11, 12]);
        assert_eq!(l.ids_of(0x4000), vec![11, 12]);
        l.set_state(12, 3);
        l.set_word(12, ZanWord::W48, 7);
        assert_eq!((l.copy(12).state, l.copy(12).timer, l.copy(12).words[2]), (3, 20.0, 7));
        let mut seen = Vec::new();
        l.update_kind(0x4000, &mut |id, f| seen.push((id, f)));
        assert_eq!(seen, vec![(11, true), (12, true)]);
        seen.clear();
        l.update_owner(Some(e(2)), 0, &|_| true, &mut |id, f| seen.push((id, f)));
        assert_eq!(seen, vec![(12, false)]);
        l.remove(11);
        assert!(!l.has(11) && l.removed.contains(&11));
        assert_eq!(l.copy(11), ZanTarget::default());
    }
}
