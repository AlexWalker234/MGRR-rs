//! Radar / reticle glue (`cRadarMap`, the radar icon parts, `cEnemyTarget*`,
//! the lock-part marker flags, the 32-slot object register, the objective
//! table reset, the radar-map build gate, the icon boot blink, the kind-2
//! target slots, the `pa10` hint voice) and the attack-data proxies.
//!
//! Engine objects the exe reaches through pointers are passed in as plain
//! values / closures; each item names the exe calls it stands for.

use crate::radio::objective::{Record, MAX_RECORDS};

/// The lock part fields the marker setters touch (records of 0x70 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkFlags {
    /// `+0x08` bit 0.
    pub active: bool,
    /// `+0x40`.
    pub id: u32,
    /// `+0x4C` (byte).
    pub attack_byte: bool,
    /// `+0x50`.
    pub lock: bool,
    /// `+0x54`.
    pub forced: bool,
    /// `+0x58`.
    pub attack: bool,
}

/// Which marker a setter raises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Original: 0x00C4D350 (`+0x50` by id)
    Lock,
    /// Original: 0x00C4D3B0 (`+0x54` by id)
    Forced,
    /// Original: 0x00C4D410 (`+0x4C` byte and `+0x58` by id)
    Attack,
}

/// Raise `mark` on every active part of `id` (no-op without the list's
/// critical section `+0x30`, i.e. an uninitialised manager).
/// Original: 0x00C4D350 / 0x00C4D3B0 / 0x00C4D410
pub fn set_mark(parts: &mut [MarkFlags], ready: bool, id: u32, mark: Mark) {
    if !ready {
        return;
    }
    for p in parts.iter_mut().filter(|p| p.active && p.id == id) {
        match mark {
            Mark::Lock => p.lock = true,
            Mark::Forced => p.forced = true,
            Mark::Attack => {
                p.attack_byte = true;
                p.attack = true;
            }
        }
    }
}

/// Copy the active parts in list order into `out` up to its capacity
/// (`+0x8`); `out`'s count (`+0xC`) restarts at 0.
/// Original: 0x00C4E820
pub fn copy_active<T: Clone>(parts: &[T], active: impl Fn(&T) -> bool, cap: usize, out: &mut Vec<T>) {
    out.clear();
    for p in parts.iter().filter(|p| active(p)) {
        if out.len() >= cap {
            continue;
        }
        out.push(p.clone());
    }
}

/// The table reset: 64 records of (0, 0, 0, 1), id / room −1, type 0,
/// hidden; the count (`+0x800`) 0.
/// Original: 0x00C1C060
pub fn objective_reset() -> Vec<Record> {
    vec![Record { pos: [0.0, 0.0, 0.0, 1.0], id: -1, room: -1, kind: 0, shown: false }; MAX_RECORDS]
}

/// `cRadarMap` (0x1A0 bytes) as its constructor leaves it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadarMapCtrl {
    /// `+0x10`.
    pub enabled: bool,
    /// `+0x48`: shown.
    pub shown: bool,
    /// `+0x58` / `+0x5C`.
    pub flags_58: [bool; 2],
    /// `+0x84`: zoom factor.
    pub zoom: f32,
    /// `+0x150`: −1.
    pub slot_150: i32,
    /// `DAT_01DC1304`: the map render built.
    pub map_built: bool,
}

impl Default for RadarMapCtrl {
    /// Everything else zero; the global `DAT_01DC1500` points at it.
    /// Original: 0x00CD5EF0
    fn default() -> Self {
        Self { enabled: true, shown: false, flags_58: [true; 2], zoom: 1.0, slot_150: -1, map_built: false }
    }
}

/// The factory record: name, `+8` = 5, factory kind 0x37.
/// Original: 0x00D32290
pub const RADAR_MAP_FACTORY: (&str, u32, u32) = ("cRadarMap", 5, 0x37);
/// `cLockOnMarkerDispParts` (0x60 bytes): `+8` = 4, factory kind 0x2B.
/// Original: 0x00D31520
pub const LOCK_ON_MARKER_FACTORY: (&str, u32, u32) = ("cLockOnMarkerDispParts", 4, 0x2B);

/// What `set_shown` reaches: the four parts whose `+0x1C` follow, the part
/// whose `+0x20` follows, and the root node's `+0x3B0`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadarShownTargets {
    /// `+0x188..+0x194` parts' `+0x1C` (present ones).
    pub parts: [Option<bool>; 4],
    /// `+0x198` part's `+0x20`.
    pub part_198: Option<bool>,
    /// Node `+0x34` of the ctrl's layout, `+0x3B0`.
    pub root_node: Option<bool>,
}

/// Show / hide the radar and everything hung on it.
/// Original: 0x00CBDBD0
pub fn set_radar_shown(c: &mut RadarMapCtrl, t: &mut RadarShownTargets, on: bool) {
    c.shown = on;
    for p in t.parts.iter_mut().flatten() {
        *p = on;
    }
    if let Some(p) = t.part_198.as_mut() {
        *p = on;
    }
    if let Some(n) = t.root_node.as_mut() {
        *n = on;
    }
}

/// A radar enemy icon part's slot arrays as constructed: `+0x10` and
/// `+0x1C` set, the per-slot pointers 0 and the two id arrays −1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconParts {
    pub flag_10: bool,
    pub flag_1c: bool,
    pub slots: Vec<Option<u32>>,
    pub ids_a: Vec<i32>,
    pub ids_b: Vec<i32>,
}

impl IconParts {
    fn with(n: usize) -> Self {
        Self { flag_10: true, flag_1c: true, slots: vec![None; n], ids_a: vec![-1; n], ids_b: vec![-1; n] }
    }
    /// Original: 0x00CD69F0 (`cRadarMapEnemyLIconParts`: 5 slots)
    pub fn new_l() -> Self {
        Self::with(5)
    }
    /// Original: 0x00CD6B70 (`cRadarMapEnemyMIconParts`: 10 slots)
    pub fn new_m() -> Self {
        Self::with(10)
    }
    /// Original: 0x00CD6D30 (`cRadarMapEnemySIconParts`: 10 slots)
    pub fn new_s() -> Self {
        Self::with(10)
    }
}

/// Icon part vt reset: layout state 0 (`0x00CDEEC0(0)`) when the layout
/// (`+0x18`) is up, and the owner part's `+4` raised.
/// Original: 0x00CF0FC0 (L), 0x00CF0FF0 (M), 0x00CF1020 (S)
pub fn icon_reset(has_layout: bool, play0: impl FnOnce(), owner_flag: Option<&mut bool>) {
    if has_layout {
        play0();
    }
    if let Some(f) = owner_flag {
        *f = true;
    }
}

/// The radar-map build: with a map object id (`+0`, not −1) whose object
/// exists, make the "RaderMap" work (`0x00A81B80`, id 0xAF000) once, mark
/// the map built (`DAT_01DC1304`, not in the prologue), set its material
/// (`0x00C2ECA0`, *not ported*: the radar is drawn without the scene
/// render) and `+8`; when not built, the ctrl's `+0x88` is raised.
/// Original: 0x00C46540
pub fn radar_map_build(map_id: i32, object_exists: bool, work: &mut bool, prologue: bool, built: &mut bool, ctrl_88: Option<&mut bool>, global_built: &mut bool) {
    if map_id != -1 && object_exists {
        if !*work {
            *work = true;
        }
        if !prologue {
            *global_built = true;
        }
        *built = true;
    }
    if !*built {
        if let Some(f) = ctrl_88 {
            *f = true;
        }
    }
}

/// The three boot icons (`+0x178` kind 4, `+0x17C` / `+0x180` kind 5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IconBoot {
    /// `+0x16C`: start request.
    pub request: bool,
    /// `+0x170`.
    pub state: i32,
    /// `+0x174`.
    pub n: i32,
    /// Visibility of the three parts (their `+4`); `None` = not made.
    pub shown: [Option<bool>; 3],
}

impl IconBoot {
    /// 0 makes the parts hidden on a request; 1 waits for the radar's boot
    /// (`DAT_01DC14F8 +0x228` > 6); 2 blinks part 2 (`(n & 3) < 2`), 3 parts
    /// 1 and 3, 13 frames each; 4 waits 7 frames; 5 blinks all three
    /// (`(n & 3) > 2`) 13 frames; 6 frees them and returns to 0. While in
    /// 1..5 the parts follow the projected points (`0x00CAAC30(2)` through
    /// `0x00D9FA80`; `0x00CBDB40` → `0x00CACCC0` → `0x00CB5540`): left to
    /// the caller.
    /// Original: 0x00D32910
    pub fn step(&mut self, radar_boot: i32) {
        let blink = |n: i32| (n & 3) < 2;
        let next = |s: &mut Self, limit: i32| {
            s.n += 1;
            if s.n > limit {
                s.n = 0;
                s.state += 1;
            }
        };
        match self.state {
            0 => {
                if self.request {
                    self.request = false;
                    self.shown = [Some(false); 3];
                    self.state = 1;
                }
            }
            1 => {
                if radar_boot > 6 {
                    self.state = 2;
                }
            }
            2 => {
                self.shown[1] = Some(blink(self.n));
                next(self, 12);
            }
            3 => {
                self.shown[0] = Some(blink(self.n));
                self.shown[2] = Some(blink(self.n));
                next(self, 12);
            }
            4 => next(self, 6),
            5 => {
                let on = (self.n & 3) > 2;
                self.shown = [Some(on); 3];
                next(self, 12);
            }
            6 => {
                self.shown = [None; 3];
                self.state = 0;
            }
            _ => {}
        }
    }
}

/// One kind-2 target slot (30, `DAT_01DC0340` active / `DAT_01DC02C8`
/// requested, parts at `+0x40`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Kind2Slot {
    pub requested: bool,
    pub active: bool,
    /// The part (factory 0x17) and whether its layout is up.
    pub part: Option<bool>,
    /// `+0x1E4` (on screen) / `+0x1EC`.
    pub on_screen: bool,
    pub fed: bool,
    /// `+0x80` / `+0x84`.
    pub pos: [f32; 2],
}

/// The kind-2 slot pass: unrequested slots go inactive; inactive slots
/// (but slot 0) drop their part; active ones make one, or feed it the
/// projected point (`0x00C15010` then `0x00D9FA80`); requests clear.
/// Original: 0x00D3C080
pub fn kind2_pass(slots: &mut [Kind2Slot; 30], project: impl Fn(usize) -> Option<[f32; 2]>) {
    for (i, s) in slots.iter_mut().enumerate() {
        if !s.requested {
            s.active = false;
        }
        if !s.active {
            if i != 0 {
                s.part = None;
            }
        } else if s.part.is_none() {
            s.part = Some(false);
        } else if s.part == Some(true) {
            s.on_screen = true;
            s.fed = true;
            match project(i) {
                Some(p) => s.pos = p,
                None => s.on_screen = false,
            }
        }
        s.requested = false;
    }
}

/// `cEnemyTargetDisp` (0x84 bytes): 32 part slots and its three global
/// arrays of 32 (`DAT_01DC0CD8`, `DAT_01DC0D58`, `DAT_01DC00A8`) cleared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnemyTargetDisp {
    pub slots: [Option<u32>; 32],
    pub globals: [[u32; 32]; 3],
}

impl Default for EnemyTargetDisp {
    /// Original: 0x00CB89A0
    fn default() -> Self {
        Self { slots: [None; 32], globals: [[0; 32]; 3] }
    }
}

impl EnemyTargetDisp {
    /// Original: 0x00CB8A10 (factory: allocate and construct)
    pub fn create() -> Box<Self> {
        Box::default()
    }
}

/// The 32-slot object register (`DAT_01DBFFB0`): objects of id 0x31013
/// with a handle (`+0x4F0`). An existing slot of the handle is refreshed;
/// otherwise the first empty, unused slot is taken; the handle is attached
/// (`0x00A7C970`) and the slot marked.
/// *inferred*: `0x00A81330` is slot i's handle; the refresh call
/// (`0x00A7C960(0x00A7C7F0())`) is not resolved and is left to `refresh`.
/// Original: 0x00CD4530
pub fn register_object(slots: &mut [(u32, bool); 32], obj_id: u32, handle: u32, refresh: impl FnOnce(usize)) -> Option<usize> {
    if obj_id != 0x31013 || handle == 0 {
        return None;
    }
    if let Some(i) = slots.iter().position(|s| s.0 == handle) {
        refresh(i);
    }
    let mut free = None;
    let mut found = None;
    for (i, s) in slots.iter().enumerate() {
        if s.0 == 0 {
            if !s.1 && free.is_none() {
                free = Some(i);
            }
        } else if s.0 == handle {
            found = Some(i);
            break;
        }
    }
    let i = found.or(free)?;
    slots[i] = (handle, true);
    Some(i)
}

/// Clear the slot of a handle.
/// Original: 0x00CD4630
pub fn unregister_object(slots: &mut [(u32, bool); 32], handle: u32) {
    if handle == 0 {
        return;
    }
    if let Some(s) = slots.iter_mut().find(|s| s.0 == handle) {
        s.1 = false;
    }
}

/// The `pa10` step: on sub-phase 0x118, while the player exists and the
/// menu mode (`0x009C4BF0`) is not 2..4, RAY's hint `R00h1000_121010` is
/// posted on Raiden (`0x00E5E0C0`).
/// Original: 0x00D450C0
pub fn pa10_hint_voice(player: bool, menu_mode: i32, sub_phase: i32) -> Option<&'static str> {
    (player && !(2..=4).contains(&menu_mode) && sub_phase == 0x118).then_some("R00h1000_121010")
}

/// `CollisionAttackData` (0x110): ref count 1, the data pointer at `+8`.
#[derive(Clone, Debug, PartialEq)]
pub enum AttackData<T> {
    /// Original: 0x00D73030 (constructor: the record's own block)
    Own(T),
    /// Original: 0x00D73120 (`CollisionAttackDataProxy` over shared data)
    Shared(std::rc::Rc<T>),
}

impl<T: Clone> AttackData<T> {
    /// A proxy owning a copy of `src` (`0x0043E160`).
    /// Original: 0x00D73BD0
    pub fn own_copy(src: &T) -> Self {
        AttackData::Own(src.clone())
    }

    pub fn get(&self) -> &T {
        match self {
            AttackData::Own(t) => t,
            AttackData::Shared(t) => t,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_and_copy() {
        let mut p = vec![MarkFlags { active: true, id: 7, ..Default::default() }, MarkFlags { active: false, id: 7, ..Default::default() }];
        set_mark(&mut p, true, 7, Mark::Attack);
        set_mark(&mut p, false, 7, Mark::Lock);
        assert!(p[0].attack && p[0].attack_byte && !p[0].lock && !p[1].attack);
        let mut out = vec![];
        copy_active(&[1, 2, 3, 4], |v| *v != 2, 2, &mut out);
        assert_eq!(out, vec![1, 3]);
    }

    #[test]
    fn boot_blink() {
        let mut b = IconBoot { request: true, ..Default::default() };
        b.step(0);
        assert_eq!((b.state, b.shown), (1, [Some(false); 3]));
        b.step(6);
        assert_eq!(b.state, 1);
        b.step(7);
        let mut frames = 0;
        while b.state == 2 {
            b.step(7);
            frames += 1;
        }
        assert_eq!(frames, 13);
        for _ in 0..13 {
            b.step(7);
        }
        assert_eq!(b.state, 4);
        for _ in 0..7 {
            b.step(7);
        }
        assert_eq!(b.state, 5);
    }

    #[test]
    fn register_slots() {
        let mut s = [(0u32, false); 32];
        s[0].1 = true;
        assert_eq!(register_object(&mut s, 0x31013, 9, |_| {}), Some(1));
        assert_eq!(register_object(&mut s, 0x31013, 9, |_| {}), Some(1));
        assert_eq!(register_object(&mut s, 0x1, 5, |_| {}), None);
        unregister_object(&mut s, 9);
        assert!(!s[1].1);
        assert_eq!(pa10_hint_voice(true, 1, 0x118), Some("R00h1000_121010"));
        assert_eq!(pa10_hint_voice(true, 3, 0x118), None);
        assert_eq!(objective_reset()[63].room, -1);
        assert_eq!(IconParts::new_l().ids_b.len(), 5);
    }

    #[test]
    fn kind2() {
        let mut s = [Kind2Slot::default(); 30];
        s[3].requested = true;
        s[3].active = true;
        kind2_pass(&mut s, |_| Some([1.0, 2.0]));
        assert_eq!(s[3].part, Some(false));
        s[3].requested = true;
        s[3].part = Some(true);
        kind2_pass(&mut s, |_| None);
        assert!(s[3].fed && !s[3].on_screen);
        kind2_pass(&mut s, |_| None);
        assert_eq!(s[3].part, None);
    }
}
