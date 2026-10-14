//! The Zandatsu colour table (`datsuSetTable.bxm` of `core.dat`), its cache
//! and the colour roll / reward of the gut. Parsed at runtime from the game's
//! own file; nothing here ships game data.

use mgrr_formats::bxm::Node;

/// Gut colours in the order the roll tests them (`0x0093C1F0`).
pub const COLOUR_BLUE: i32 = 0;
pub const COLOUR_RED: i32 = 1;
pub const COLOUR_YELLOW: i32 = 2;
pub const COLOUR_WHITE: i32 = 3;
pub const COLOUR_RAINBOW: i32 = 4;
/// Colour 5 ("none") and no hit both mean no gut.
pub const COLOUR_NONE: i32 = 5;

/// One `unit` row: 7 ints at 0x1C bytes (`DatsuSetTableImplement::Unit`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DatsuUnit {
    /// `+0x00` `id`.
    pub id: i32,
    /// `+0x04` `blue`.
    pub blue: i32,
    /// `+0x08` `red`.
    pub red: i32,
    /// `+0x0C` `white`.
    pub white: i32,
    /// `+0x10` `yellow`.
    pub yellow: i32,
    /// `+0x14` `rainbow`.
    pub rainbow: i32,
    /// `+0x18` `none`.
    pub none: i32,
}

impl DatsuUnit {
    /// Original: 0x0093CE40 (DatsuSetTableImplement unit reader). Each of the
    /// seven names is read when present (absent ones stay 0). `field` returns
    /// the value of a named entry of the unit node.
    pub fn read(field: &dyn Fn(&str) -> Option<i32>) -> DatsuUnit {
        let mut u = DatsuUnit::default();
        if let Some(v) = field("id") {
            u.id = v;
        }
        if let Some(v) = field("blue") {
            u.blue = v;
        }
        if let Some(v) = field("red") {
            u.red = v;
        }
        if let Some(v) = field("yellow") {
            u.yellow = v;
        }
        if let Some(v) = field("white") {
            u.white = v;
        }
        if let Some(v) = field("rainbow") {
            u.rainbow = v;
        }
        if let Some(v) = field("none") {
            u.none = v;
        }
        u
    }

    /// The rate of colour index 0..5 in roll order (blue, red, yellow, white,
    /// rainbow, none: unit offsets +4, +8, +0x10, +0xC, +0x14, +0x18).
    pub fn rate(&self, colour: usize) -> i32 {
        match colour {
            0 => self.blue,
            1 => self.red,
            2 => self.yellow,
            3 => self.white,
            4 => self.rainbow,
            _ => self.none,
        }
    }
}

/// Original: 0x0093D3E0 (DatsuSetTableImplement constructor), 0x0093D370 /
/// 0x0093D220 (node open, `countOf` + `unit` loop).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DatsuSetTable {
    pub units: Vec<DatsuUnit>,
}

impl DatsuSetTable {
    /// Parses the `datsuSetTable` node (found anywhere under `root`). A unit
    /// value is taken from the child of that name, else from an attribute
    /// (which BXM form core.dat uses is not recorded in the exe, so both are
    /// accepted; inferred).
    pub fn from_bxm(root: &Node) -> DatsuSetTable {
        let Some(table) = root.find("datsuSetTable") else {
            return DatsuSetTable::default();
        };
        let units = table
            .children_named("unit")
            .map(|n| {
                DatsuUnit::read(&|name| {
                    n.child_text(name)
                        .or_else(|| n.attr(name))
                        .and_then(|t| t.trim().parse().ok())
                })
            })
            .collect();
        DatsuSetTable { units }
    }

    /// The unit for a key; the first one when absent (shared body of the
    /// lookups `0x0093D500` .. `0x0093D6E0`).
    pub fn unit(&self, key: i32) -> Option<&DatsuUnit> {
        self.units.iter().find(|u| u.id == key).or_else(|| self.units.first())
    }

    /// Original: 0x0093D500 (id for a key).
    pub fn id_for(&self, key: i32) -> Option<i32> {
        self.unit(key).map(|u| u.id)
    }

    /// Original: 0x0093D550 .. 0x0093D6E0 (columns by key), column `col`
    /// 1..=6 in unit-offset order (+4 blue, +8 red, +0xC white, +0x10
    /// yellow, +0x14 rainbow, +0x18 none).
    pub fn column(&self, key: i32, col: usize) -> Option<i32> {
        let u = self.unit(key)?;
        Some(match col {
            1 => u.blue,
            2 => u.red,
            3 => u.white,
            4 => u.yellow,
            5 => u.rainbow,
            _ => u.none,
        })
    }

    /// Original: 0x0093C1F0 (colour roll, rates part). `roll` is the 0..99
    /// random draw, `class` the row key (negative -> 0). Returns the colour
    /// (0..4), or -1 for "none" / no hit.
    pub fn roll_colour(&self, class: i32, roll: i32) -> i32 {
        let Some(u) = self.unit(class.max(0)) else {
            return -1;
        };
        let mut sum = 0;
        for i in 0..6usize {
            sum += u.rate(i);
            if (roll & 0xFFFF) <= sum {
                return if i == 5 { -1 } else { i as i32 };
            }
        }
        -1
    }
}

/// Original: 0x0093C1F0 (the kind gate): only set kinds 2 and 4 with a
/// not-yet-rolled slot are rolled.
pub fn should_roll(set_kind: i32, already_rolled: bool) -> bool {
    (set_kind == 2 || set_kind == 4) && !already_rolled
}

struct Entry<T> {
    refs: i32,
    free: bool,
    id: i32,
    table: Option<T>,
}

/// Original: 0x0093D760 / 0x0093C3A0 / 0x0093C7E0 / 0x0093C410 / 0x0093D070 /
/// 0x0093D040 (DatsuSetTableManagerImplement): the refcounted table cache by
/// id. The lock is the caller's (`&mut self`).
pub struct DatsuTableCache<T> {
    entries: Vec<Entry<T>>,
}

impl<T> Default for DatsuTableCache<T> {
    fn default() -> Self {
        DatsuTableCache { entries: Vec::new() }
    }
}

impl<T> DatsuTableCache<T> {
    /// get: refcount +1 on a cached id, else `load` the table and cache it
    /// with refcount 1. Returns the table.
    pub fn get(&mut self, id: i32, load: impl FnOnce() -> T) -> &T {
        let idx = match self.entries.iter().position(|e| e.id == id) {
            Some(i) => {
                self.entries[i].refs += 1;
                i
            }
            None => {
                self.entries.push(Entry { refs: 1, free: false, id, table: Some(load()) });
                self.entries.len() - 1
            }
        };
        self.entries[idx].table.as_ref().unwrap()
    }

    /// release: refcount -1 (first match only), marked free at <= 0.
    pub fn release(&mut self, id: i32) {
        if let Some(e) = self.entries.iter_mut().find(|e| e.id == id) {
            e.refs -= 1;
            if e.refs < 1 {
                e.free = true;
            }
        }
    }

    /// Drop the tables of entries marked free.
    pub fn purge(&mut self) {
        self.entries.retain(|e| !e.free);
    }

    /// Free every loaded table.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The table loaded for an id (the first matching entry).
    pub fn table(&self, id: i32) -> Option<&T> {
        self.entries.iter().find(|e| e.id == id).and_then(|e| e.table.as_ref())
    }

    /// `get` for the seven ids 0..6.
    pub fn get_all(&mut self, mut load: impl FnMut(i32) -> T) {
        for id in 0..7 {
            self.get(id, || load(id));
        }
    }
}

/// One side effect of the gut reward (`0x0093BDD0`), in call order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RewardAction {
    /// Player work `+0x13E0` (reward mode) = value.
    Mode(i32),
    /// Player work `+0x13E8` / `+0x13EC` / `+0x13F0` = value.
    Field13E8(f32),
    Field13EC(f32),
    Field13F0(f32),
    /// Blue: restore call chain `0x00B94770(0x00B7C980(0))`, `0x00BE8310(0x00BC2F00(0))`.
    BlueRestore,
    /// White: object vfunc +0x3C(1000).
    Vfunc3C(i32),
    /// `0x00BDA2B0(value)` (HUD gauge).
    Hud(f32),
}

/// Original: 0x0093BDD0 (gut reward by colour). `player_present` is the
/// held/player-exists gate; the mode `+0x13E0` is reset to 0 first. The
/// engine calls are returned in order; the player struct itself stays the
/// caller's.
pub fn gut_reward(player_present: bool, colour: i32) -> Vec<RewardAction> {
    let mut v = Vec::new();
    if !player_present {
        return v;
    }
    v.push(RewardAction::Mode(0));
    match colour {
        0 => v.push(RewardAction::BlueRestore),
        1 => {
            v.push(RewardAction::Field13E8(480.0));
            v.push(RewardAction::Mode(1));
            v.push(RewardAction::Hud(100.0));
            return v;
        }
        2 => {
            v.push(RewardAction::Mode(4));
            v.push(RewardAction::Field13F0(480.0));
        }
        3 => v.push(RewardAction::Vfunc3C(1000)),
        4 => {
            v.push(RewardAction::Mode(2));
            v.push(RewardAction::Field13EC(480.0));
        }
        _ => return v,
    }
    v.push(RewardAction::Hud(50.0));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> DatsuSetTable {
        DatsuSetTable {
            units: vec![
                DatsuUnit { id: 0, blue: 50, red: 10, white: 5, yellow: 5, rainbow: 5, none: 25 },
                DatsuUnit { id: 3, blue: 0, red: 0, white: 0, yellow: 0, rainbow: 0, none: 100 },
            ],
        }
    }

    #[test]
    fn roll_cumulative_and_none() {
        let t = table();
        assert_eq!(t.roll_colour(0, 0), 0);
        assert_eq!(t.roll_colour(0, 50), 0);
        assert_eq!(t.roll_colour(0, 51), 1);
        assert_eq!(t.roll_colour(0, 60), 1);
        assert_eq!(t.roll_colour(0, 61), 2);
        assert_eq!(t.roll_colour(0, 99), -1);
        assert_eq!(t.roll_colour(3, 10), -1);
        assert_eq!(t.roll_colour(-4, 0), 0);
        assert_eq!(t.roll_colour(77, 0), 0);
    }

    #[test]
    fn cache_refcounts() {
        let mut c: DatsuTableCache<i32> = DatsuTableCache::default();
        c.get(2, || 7);
        c.get(2, || 9);
        c.release(2);
        c.purge();
        assert_eq!(c.table(2), Some(&7));
        c.release(2);
        c.purge();
        assert_eq!(c.table(2), None);
    }

    #[test]
    fn reward_actions() {
        assert!(gut_reward(false, 0).is_empty());
        assert_eq!(gut_reward(true, 1).last(), Some(&RewardAction::Hud(100.0)));
        assert_eq!(gut_reward(true, 3)[1], RewardAction::Vfunc3C(1000));
    }
}
