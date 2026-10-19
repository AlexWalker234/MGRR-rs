//! Game-work managers and helpers (`0x00C20180..0x00C4D770`): the target
//! manager (`TargetManagerImplement`, `DAT_01BEA108`), the enemy manager's
//! nearest / count queries, the object-load slots, the collectible bit
//! words, the small record copies and the fixed pools.
//!
//! Every manager here guards its lists with a critical section whose "made"
//! flag doubles as a ready flag (the queries return 0 without it); the port
//! keeps that flag as `locked`.
//!
//! A list entry is a [`Unit`]: the handle and the fields the queries read
//! from the entity (`FUN_00a7c8a0`) and its object (`FUN_00a7c800`).
//!
//! DEVIATION (*inferred*): the angle `0x009F8C60` is a view object's yaw
//! towards a point; the port uses the world yaw from the asker
//! ([`crate::enemy::lockon::yaw_to`]), as the lock-on queries do.

use crate::enemy::lockon::{wrap, yaw_to};
use bevy::prelude::*;

/// One entry of a manager's list, as the queries see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    /// The handle stored in the list.
    pub entity: Entity,
    /// The handle object's `+0x28` bit 2 (left out).
    pub skip: bool,
    /// The object's `+0x4C0` bit 0x20.
    pub enemy: bool,
    /// vtable `+0x200`.
    pub targetable: bool,
    /// `+0x6EC` (`piVar[0x1BB]`).
    pub alive: bool,
    /// `+0x4E4` (`piVar[0x139]`) non-zero.
    pub dying: bool,
    /// `+0x4B0`, the object id.
    pub id: u32,
    /// The entity's position `+0x40`.
    pub pos: Vec3,
    /// The object's centre `+0x50` (`None` = no object).
    pub center: Option<Vec3>,
    /// vtable `+0x204`, the aim point.
    pub aim: Vec3,
    /// `FUN_00a7c8b0`, the origin.
    pub origin: Vec3,
}

impl Unit {
    pub fn new(entity: Entity, pos: Vec3) -> Self {
        Self { entity, skip: false, enemy: true, targetable: true, alive: true, dying: false, id: 0, pos, center: Some(pos), aim: pos, origin: pos }
    }
}

fn find(list: &[Unit], e: Entity) -> Option<&Unit> {
    list.iter().find(|u| u.entity == e)
}

/// The best angle so far: `|wrap(yaw_to(from, to) - yaw)| <= best` keeps
/// the later one on a tie.
fn angle(from: Vec3, to: Vec3, yaw: f32) -> f32 {
    wrap(yaw_to(from, to) - yaw).abs()
}

// ---------------------------------------------------------------------------
// Parameter reader and record copies
// ---------------------------------------------------------------------------

/// The fields `0x00C20180` fills from a parameter block.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ParamFields {
    /// `+0x24` (param `0x109`).
    pub p109: f32,
    /// `+0x28` (param `0x10B`).
    pub p10b: f32,
    /// `+0x34..+0x3C` (param `0x10A`).
    pub p10a: Vec3,
    /// `+0x40..+0x48` (`0x106`).
    pub p106: Vec3,
    /// `+0x4C..+0x54` (`0x107`).
    pub p107: Vec3,
    /// `+0x58..+0x60` (`0x108`).
    pub p108: Vec3,
}

impl ParamFields {
    /// Original: 0x00C20180
    ///
    /// `get(axis, id)` is the block's vtable `+0x34` / `+0x3C` / `+0x44`
    /// (axis 0 / 1 / 2); `0x109` and `0x10B` read axis 0 only. No block
    /// (`None`) leaves the fields.
    pub fn read(&mut self, block: Option<&dyn Fn(usize, u32) -> f32>) {
        let Some(get) = block else { return };
        let v = |id| Vec3::new(get(0, id), get(1, id), get(2, id));
        self.p10a = v(0x10A);
        self.p109 = get(0, 0x109);
        self.p10b = get(0, 0x10B);
        self.p106 = v(0x106);
        self.p107 = v(0x107);
        self.p108 = v(0x108);
    }
}

/// A 0x30-byte record: a handle and 11 words (`+0x4..+0x2C`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Record30 {
    pub handle: Option<Entity>,
    /// `+0x04..+0x2C` as raw words (index 0 = `+0x04`).
    pub words: [u32; 11],
}

impl Record30 {
    /// Original: 0x00C22330
    ///
    /// Copies the handle and every word but `+0x0C`.
    pub fn assign(&mut self, src: &Self) {
        self.handle = src.handle;
        for i in 0..11 {
            if i != 2 {
                self.words[i] = src.words[i];
            }
        }
    }

    /// Original: 0x00C28E20
    ///
    /// The handle cleared, `+0x04` / `+0x08` = −1, `+0x10..+0x18` = 0,
    /// `+0x1C` / `+0x20` = 1.0, `+0x24..+0x2C` = 0 (`+0x0C` kept).
    pub fn init(&mut self) {
        self.handle = None;
        self.words[0] = u32::MAX;
        self.words[1] = u32::MAX;
        for i in [3, 4, 5, 8, 9, 10] {
            self.words[i] = 0;
        }
        self.words[6] = 1.0f32.to_bits();
        self.words[7] = 1.0f32.to_bits();
    }
}

/// A 0x3C-byte record: a handle, a u16 `+0x04`, bytes `+0x06` / `+0x07`
/// and the words `+0x08..+0x38`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Record3C {
    pub handle: Option<Entity>,
    pub h4: u16,
    pub b6: u8,
    pub b7: u8,
    pub words: [u32; 13],
}

impl Record3C {
    /// Original: 0x00C232E0
    pub fn assign(&mut self, src: &Self) {
        *self = *src;
    }
}

/// The record `0x00C40800` sets up, as dwords (index = offset / 4) plus
/// its handle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Record84 {
    pub words: [u32; 0x21],
    pub handle: Option<Entity>,
}

impl Record84 {
    /// Original: 0x00C40800
    ///
    /// After the base constructor (`0x00405230`, `base`): words 0, 1, 2,
    /// `0x20`, 6, 7, `0x11` = 0, the handle cleared, the u16 at word 5 =
    /// 0xFFFF and the u16 at word `0x12` = 0 (their high halves kept).
    pub fn init(&mut self, base: impl FnOnce(&mut Self)) {
        base(self);
        for i in [1, 2, 0, 0x20] {
            self.words[i] = 0;
        }
        self.handle = None;
        self.words[5] = (self.words[5] & 0xFFFF_0000) | 0xFFFF;
        self.words[0x12] &= 0xFFFF_0000;
        for i in [0x11, 6, 7] {
            self.words[i] = 0;
        }
    }
}

// ---------------------------------------------------------------------------
// Object-load slots (0x01BE9FCC, 0x14 bytes per channel)
// ---------------------------------------------------------------------------

/// One channel: `[table, count, cur, next, state]`.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadSlot {
    /// The table the slot points at (`table` / `count`); empty = none.
    pub table: Vec<i32>,
    pub cur: i32,
    pub next: i32,
    pub state: u32,
}

impl Default for LoadSlot {
    fn default() -> Self {
        Self { table: Vec::new(), cur: -1, next: -1, state: 0 }
    }
}

/// The calls [`LoadSlot::step`] makes.
pub trait LoadIo {
    /// `0x00A00BD0(id, 0)`.
    fn release(&mut self, id: i32);
    /// `0x00A00A60(id, 0)`.
    fn request(&mut self, id: i32);
    /// `0x00C13D30(table, count)`.
    fn ready(&mut self, table: &[i32]) -> bool;
    /// `0x00C13D80(table, count)`.
    fn done(&mut self, table: &[i32]) -> bool;
    /// The id at `0x018A99F0[next]` (channel 0), `0x018A9A08[next]` or,
    /// for a negative `next`, `0x018A9A38[next]` (the exe's static tables).
    fn entry(&self, channel: usize, next: i32) -> i32;
}

impl LoadSlot {
    /// Original: 0x00C245E0
    ///
    /// State 0: when `next` differs from `cur`, release the current table
    /// (last first, skipping −1) and go to 1. State 1: once the old table is
    /// ready, point at `next`'s one-entry table and request it (no `next`:
    /// back to 0). State 2: once done, `cur` = `next` and back to 0.
    pub fn step(&mut self, channel: usize, io: &mut dyn LoadIo) {
        match self.state {
            0 => {
                if self.next == self.cur {
                    return;
                }
                if self.cur != -1 {
                    for &id in self.table.iter().rev() {
                        if id != -1 {
                            io.release(id);
                        }
                    }
                    self.cur = -1;
                }
                self.state += 1;
            }
            1 => {
                if !io.ready(&self.table) {
                    return;
                }
                if self.next == -1 {
                    self.state = 0;
                    self.cur = -1;
                    return;
                }
                self.table = vec![io.entry(channel, self.next)];
                if self.table[0] != -1 {
                    io.request(self.table[0]);
                }
                self.state += 1;
            }
            2 => {
                if io.done(&self.table) {
                    self.state = 0;
                    self.cur = self.next;
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// The lists at +0x44 / +0x60 (lock flag +0x28)
// ---------------------------------------------------------------------------

/// The manager with two target lists (`+0x44` and `+0x60`).
#[derive(Debug, Clone, Default)]
pub struct TargetLists {
    pub locked: bool,
    pub list1: Vec<Unit>,
    pub list2: Vec<Unit>,
}

impl TargetLists {
    /// Original: 0x00C25110
    ///
    /// The target closest to `yaw` (within `max_angle`, a tie goes to the
    /// later one) whose aim point is within `range` of `src`'s centre:
    /// list 1 skips the `+0x28` bit-2 entries; list 2 is searched only with
    /// `second` and then only when `!no_second`. Both need the target
    /// targetable, alive and with an object, and skip `src` and `exclude`.
    pub fn pick(&self, src: Option<&Unit>, yaw: f32, max_angle: f32, range: f32, exclude: &[Entity], second: bool, no_second: bool) -> Option<Entity> {
        let src = src?;
        if !self.locked {
            return None;
        }
        let from = src.center?;
        let mut best = max_angle;
        let mut out = None;
        let mut scan = |list: &[Unit], check_skip: bool, extra_ok: bool| {
            for u in list {
                if u.entity == src.entity || (check_skip && u.skip) || exclude.contains(&u.entity) {
                    continue;
                }
                if !u.targetable || !u.alive || !extra_ok {
                    continue;
                }
                let Some(c) = u.center else { continue };
                if u.aim.distance_squared(from) > range * range {
                    continue;
                }
                let a = angle(from, c, yaw);
                if a <= best {
                    best = a;
                    out = Some(u.entity);
                }
            }
        };
        scan(&self.list1, true, true);
        if second {
            scan(&self.list2, false, !no_second);
        }
        out
    }

    /// Original: 0x00C26000
    ///
    /// How many list-1 enemies (not bit 2, targetable, alive) have their
    /// centre within `r` of Raiden's (`DAT_01BE8E54`; none = 0).
    pub fn count_near_raiden(&self, raiden_center: Option<Vec3>, r: f32) -> u32 {
        let Some(rc) = raiden_center else { return 0 };
        self.list1
            .iter()
            .filter(|u| !u.skip && u.enemy && u.targetable && u.alive && u.center.is_some_and(|c| c.distance_squared(rc) <= r * r))
            .count() as u32
    }
}

// ---------------------------------------------------------------------------
// TargetManagerImplement (0x24 bytes, DAT_01BEA108)
// ---------------------------------------------------------------------------

/// A stored target and its "set" flag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Slot {
    pub stored: Option<Entity>,
    pub set: bool,
}

/// The target manager: three remembered targets over the global target
/// list (`FUN_00a7ca30`).
///
/// DEVIATION: slot A (`+0x0C`) holds the raw list entry and slots B / C
/// (`+0x14`, `+0x1C`) the resolved entity in the exe; the port stores the
/// handle for all three.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TargetManager {
    /// `+0x0C` / `+0x10`.
    pub a: Slot,
    /// `+0x14` / `+0x18`.
    pub b: Slot,
    /// `+0x1C` / `+0x20`.
    pub c: Slot,
}

impl Slot {
    fn get(&mut self, list: &[Unit]) -> Option<Entity> {
        if let Some(e) = self.stored {
            if !self.set {
                self.stored = None;
            } else if find(list, e).is_none() {
                self.set = false;
                self.stored = None;
            }
        }
        self.stored
    }

    fn put(&mut self, e: Option<Entity>, list: &[Unit]) {
        match e {
            None => self.set = false,
            Some(e) => {
                if find(list, e).is_some() {
                    self.stored = Some(e);
                    self.set = true;
                }
            }
        }
    }
}

impl TargetManager {
    /// Original: 0x00C26530
    ///
    /// The singleton with every slot clear.
    pub fn create(existing: &mut Option<TargetManager>) {
        if existing.is_none() {
            *existing = Some(TargetManager::default());
        }
    }

    /// Original: 0x00C26580
    ///
    /// Drops stale targets: A, then C, then B.
    pub fn validate(&mut self, list: &[Unit]) {
        self.a.get(list);
        self.c.get(list);
        self.b.get(list);
    }

    /// Original: 0x00C26AF0
    pub fn get_a(&mut self, list: &[Unit]) -> Option<Entity> {
        self.a.get(list)
    }
    /// Original: 0x00C26B60
    pub fn set_a(&mut self, e: Option<Entity>, list: &[Unit]) {
        self.a.put(e, list)
    }
    /// Original: 0x00C26BC0
    pub fn get_b(&mut self, list: &[Unit]) -> Option<Entity> {
        self.b.get(list)
    }
    /// Original: 0x00C26C40
    pub fn set_b(&mut self, e: Option<Entity>, list: &[Unit]) {
        self.b.put(e, list)
    }
    /// Original: 0x00C26CB0
    pub fn get_c(&mut self, list: &[Unit]) -> Option<Entity> {
        self.c.get(list)
    }
    /// Original: 0x00C26D30
    pub fn set_c(&mut self, e: Option<Entity>, list: &[Unit]) {
        self.c.put(e, list)
    }

    /// Original: 0x00C26DA0
    pub fn count(list: &[Unit]) -> usize {
        list.len()
    }

    /// Original: 0x00C26DB0
    ///
    /// The target closest to `yaw` (≤ `max_angle`, later wins a tie) with
    /// an object whose aim point is within `range` of `src`'s centre;
    /// skips `src`, bit-2 entries, `exclude` and the untargetable (the alive
    /// flag is not read).
    pub fn pick(list: &[Unit], src: &Unit, yaw: f32, max_angle: f32, range: f32, exclude: &[Entity]) -> Option<Entity> {
        let from = src.center?;
        let mut best = max_angle;
        let mut out = None;
        for u in list {
            if u.entity == src.entity || u.skip || exclude.contains(&u.entity) || !u.targetable {
                continue;
            }
            let Some(c) = u.center else { continue };
            if u.aim.distance_squared(from) > range * range {
                continue;
            }
            let a = angle(from, c, yaw);
            if a <= best {
                best = a;
                out = Some(u.entity);
            }
        }
        out
    }

    /// Original: 0x00C26F40, 0x00C26FC0
    ///
    /// Both walk the list calling vtable `+0x200` and discard the result:
    /// always 0.
    pub fn none() -> u32 {
        0
    }

    /// Original: 0x00C27040
    ///
    /// The first enemy (not bit 2, targetable, alive) whose id has an
    /// offset: `0x20200` −0.2617994, `0x20030` −0.034906585, `0x20040`
    /// 0.20943952. Needs Raiden.
    pub fn yaw_offset(list: &[Unit], has_raiden: bool) -> Option<f32> {
        if !has_raiden {
            return None;
        }
        list.iter().filter(|u| !u.skip && u.enemy && u.targetable && u.alive).find_map(|u| match u.id {
            0x20200 => Some(-0.261_799_4),
            0x20030 => Some(-0.034_906_585),
            0x20040 => Some(0.209_439_52),
            _ => None,
        })
    }

    /// Original: 0x00C27130
    ///
    /// The entry closest to `yaw` (≤ `max_angle`) with an object whose
    /// origin is within `range` of `src`'s centre; skips `src` and bit-2
    /// entries only.
    pub fn pick_any(list: &[Unit], src: &Unit, yaw: f32, max_angle: f32, range: f32) -> Option<Entity> {
        let from = src.center?;
        let mut best = max_angle;
        let mut out = None;
        for u in list {
            if u.entity == src.entity || u.skip {
                continue;
            }
            let Some(c) = u.center else { continue };
            if u.origin.distance_squared(from) > range * range {
                continue;
            }
            let a = angle(from, c, yaw);
            if a <= best {
                best = a;
                out = Some(u.entity);
            }
        }
        out
    }
}

// ---------------------------------------------------------------------------
// The enemy manager's queries (lock flag +0x20, list +0x3C)
// ---------------------------------------------------------------------------

/// The enemy manager's handle list and its per-index slots.
#[derive(Debug, Clone, Default)]
pub struct EnemyQueries {
    pub locked: bool,
    pub units: Vec<Unit>,
    /// `+0x44`.
    pub t44: f32,
    /// `+0x48`.
    pub t48: f32,
    /// `+0x78 + i·8` (flag) / `+0x7C + i·8` (value).
    pub slots: Vec<(bool, u32)>,
}

fn id_ok(u: &Unit, id: i32) -> bool {
    id == -1 || u.id == id as u32
}

impl EnemyQueries {
    /// Original: 0x00C27260
    ///
    /// Seconds to frames (×60).
    pub fn set_t44(&mut self, s: f32) {
        self.t44 = s * 60.0;
    }
    /// Original: 0x00C272A0
    pub fn set_t48(&mut self, s: f32) {
        self.t48 = s * 60.0;
    }

    /// Original: 0x00C27500
    ///
    /// The nearest living enemy other than `exclude` strictly within `r` of
    /// it.
    pub fn nearest_to(&self, exclude: Option<&Unit>, r: f32) -> Option<Entity> {
        let ex = exclude?;
        if !self.locked {
            return None;
        }
        let mut best = r * r;
        let mut out = None;
        for u in &self.units {
            if u.entity == ex.entity || !u.enemy || u.dying {
                continue;
            }
            let d = u.pos.distance_squared(ex.pos);
            if d < best {
                best = d;
                out = Some(u.entity);
            }
        }
        out
    }

    /// Original: 0x00C27610
    ///
    /// [`Self::nearest_to`] Raiden (`DAT_01BEA100` vtable `+0x28(0)`).
    pub fn nearest_to_raiden(&self, raiden: Option<&Unit>, r: f32) -> Option<Entity> {
        self.nearest_to(raiden, r)
    }

    /// Original: 0x00C27650
    ///
    /// The nearest living enemy strictly within `r` of `pos` with the id
    /// (−1 = any).
    pub fn nearest(&self, pos: Vec3, r: f32, id: i32) -> Option<Entity> {
        if !self.locked {
            return None;
        }
        let mut best = r * r;
        let mut out = None;
        for u in &self.units {
            if !u.enemy || u.dying || !id_ok(u, id) {
                continue;
            }
            let d = u.pos.distance_squared(pos);
            if d < best {
                best = d;
                out = Some(u.entity);
            }
        }
        out
    }

    fn matches(&self, pos: Vec3, r: f32, id: i32) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.enemy && !u.dying && id_ok(u, id) && u.pos.distance_squared(pos) <= r * r)
    }

    /// Original: 0x00C27750
    pub fn count(&self, pos: Vec3, r: f32, id: i32) -> u32 {
        self.matches(pos, r, id).count() as u32
    }

    /// Original: 0x00C27B40
    pub fn collect(&self, pos: Vec3, r: f32, out: &mut Vec<Entity>, id: i32) -> u32 {
        let mut n = 0;
        for u in self.matches(pos, r, id) {
            out.push(u.entity);
            n += 1;
        }
        n
    }

    /// Original: 0x00C27C10
    ///
    /// Pushes the living entries that pass `test` (the entity's vtable `+4`
    /// into `DAT_01BE9D20`, then `0x00DD6D80`).
    pub fn collect_by(&self, out: &mut Vec<Entity>, test: &dyn Fn(&Unit) -> bool) -> u32 {
        let mut n = 0;
        for u in &self.units {
            if test(u) && !u.dying {
                out.push(u.entity);
                n += 1;
            }
        }
        n
    }

    /// Original: 0x00C27CB0
    ///
    /// [`Self::collect`] around an entity's position (none = 0).
    pub fn collect_around(&self, of: Option<&Unit>, r: f32, out: &mut Vec<Entity>, id: i32) -> u32 {
        match of {
            Some(u) => self.collect(u.pos, r, out, id),
            None => 0,
        }
    }

    /// Original: 0x00C27F40
    pub fn set_slot(&mut self, i: usize, v: u32) {
        if self.slots.len() <= i {
            self.slots.resize(i + 1, (false, 0));
        }
        self.slots[i] = (true, v);
    }
}

// ---------------------------------------------------------------------------
// Eased value (0x00C2AF30)
// ---------------------------------------------------------------------------

/// The `0x00C1AE60` result: priority `+0x10`, target `+0x14`, rate `+0x18`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EaseHit {
    pub prio: u32,
    pub target: f32,
    pub rate: f32,
}

/// The object's `+0x3AC..+0x3B8`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eased {
    /// `+0x3AC`.
    pub cur: f32,
    /// `+0x3B0`.
    pub from: f32,
    /// `+0x3B4`.
    pub target: f32,
    /// `+0x3B8`.
    pub rate: f32,
}

impl Eased {
    /// Original: 0x00C2AF30
    ///
    /// For each of the 8 entries (16 bytes) with word 0 set, `lookup(i,
    /// min_prio)` (`0x00C1AE60` on the object's `+0x130`) may give a hit
    /// whose priority becomes the new minimum; the last hit sets the target
    /// and rate (none: target 1.0, the old rate). A new target restarts from
    /// the current value; each call steps by (target − start) / rate (rate
    /// > 1) and stops at the target.
    pub fn update(&mut self, entries: &[u32; 8], mut lookup: impl FnMut(usize, u32) -> Option<EaseHit>) {
        let mut prio = 0;
        let mut hit = None;
        for (i, &w) in entries.iter().enumerate() {
            if w != 0 {
                if let Some(h) = lookup(i, prio) {
                    prio = h.prio;
                    hit = Some(h);
                }
            }
        }
        let mut rate = self.rate;
        let mut target = 1.0;
        if let Some(h) = hit {
            target = h.target;
            rate = h.rate;
            self.rate = rate;
        }
        if target != self.target {
            self.from = self.cur;
            self.target = target;
        }
        let mut step = self.target - self.from;
        if rate > 1.0 {
            step /= rate;
        }
        self.cur += step;
        if step <= 0.0 {
            if self.cur < self.target {
                self.cur = self.target;
            }
        } else if self.target < self.cur {
            self.cur = self.target;
        }
    }
}

// ---------------------------------------------------------------------------
// Lock helpers, ray against sphere
// ---------------------------------------------------------------------------

/// The weak-point view fields `0x00C2DDC0` / `0x00C2DE00` clear under the
/// lock (`+0x178`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WeakPointView {
    /// `+0x128`.
    pub w128: u32,
    pub handle: Option<Entity>,
}

impl WeakPointView {
    /// Original: 0x00C2DDC0
    pub fn clear_128(&mut self) {
        self.w128 = 0;
    }
    /// Original: 0x00C2DE00
    pub fn clear_handle(&mut self) {
        self.handle = None;
    }
}

/// Original: 0x00C2E2D0
///
/// The first point of the segment `start → end` (as a ray from `start`)
/// on the sphere (`c`, `r`): `(t, point, w)` with `t` clamped at 0 (start
/// inside), `w` the `w` components interpolated the same way. A zero-length
/// segment points along +Y.
pub fn ray_sphere(start: Vec4, end: Vec4, c: Vec3, r: f32) -> Option<(f32, Vec3, f32)> {
    let s = start.truncate();
    let m = s - c;
    let mut d = end.truncate() - s;
    let dw = end.w - start.w;
    let l2 = d.length_squared();
    if l2 > 0.0 {
        d /= l2.sqrt();
    } else {
        d = Vec3::Y;
    }
    let b = d.dot(m);
    let cc = m.dot(m) - r * r;
    if cc > 0.0 && b > 0.0 {
        return None;
    }
    let disc = b * b - cc;
    if disc < 0.0 {
        return None;
    }
    let t = (-b - disc.sqrt()).max(0.0);
    Some((t, s + d * t, start.w + dw * t))
}

/// Raiden's chest height above his root (`DAT_016420f8`).
pub const PLANE_TEST_HEIGHT: f32 = 1.35;

/// Original: 0x00C44940
///
/// Blade Mode reach test against a weak point's bone. The exe looks up Raiden
/// (`DAT_01bea100` vtable `+0x28`, model `0x00A7C8A0`), the owner's model
/// (`0x00A81330` / `0x00A7C8A0`) and the bone (`0x00A12210(owner +8)`) and
/// returns 0 when any is missing; the port takes the results: Raiden's model
/// matrix, the bone's position (`+0x40`) and matrix (`+0x10`).
///
/// - `A` = Raiden's translation + his up × 1.35; `R` = the bone position.
/// - The capsule centre `B` = the bone translation + `offset` (xyz as a normal
///   through the bone matrix, w copied); its axis `d` = +Y through the Euler
///   matrix of `angles` (`0x00DDC1D0` order 5) and the bone matrix. The ends
///   `B ∓ d·width/2` are pulled in toward each other by `radius` (as a lerp
///   fraction) into `pa` / `pb`.
/// - Hit 1: segment `A → R` against the capsule `pa → pb` of `radius`
///   (`0x00C1CB90`), the point `A + (R − A)·t`; hits 2 / 3: `A → R` entering
///   the spheres (`pa`, `radius`) / (`pb`, `radius`) (`0x00C2E2D0`).
/// - `out` takes hit 1 when non-zero; hits 2 then 3 replace it when non-zero
///   and strictly closer to `A` than `out`'s current xyz (which is the
///   caller's value when hit 1 was zero). Returns whether `out`'s xyz is
///   non-zero. "Non-zero" is "not all three equal to 0".
// DEVIATION: the w lanes of Raiden's up and of `d` are stack slots the exe
// never writes (`D3DXVec3TransformNormal` fills three floats); they are taken
// as 0 here. Only the w of the returned point depends on them.
#[allow(clippy::too_many_arguments)]
pub fn weak_point_plane_test(
    player: Option<&crate::camera_core::Mat>,
    bone: Option<(Vec4, &crate::camera_core::Mat)>,
    width: f32,
    radius: f32,
    offset: Vec4,
    angles: Vec3,
    out: &mut Vec4,
) -> bool {
    use crate::camera_core::transform_normal;
    let (Some(pm), Some((r, bm))) = (player, bone) else {
        return false;
    };
    let row = |m: &crate::camera_core::Mat| Vec4::new(m[12], m[13], m[14], m[15]);
    let up = transform_normal(Vec3::Y, pm);
    let a = row(pm) + up.extend(0.0) * PLANE_TEST_HEIGHT;
    let b = row(bm) + transform_normal(offset.truncate(), bm).extend(offset.w);
    let rot = crate::engine_math::euler_matrix(angles, 5);
    let d = transform_normal(transform_normal(Vec3::Y, &rot), bm).extend(0.0);
    let h = d * width * 0.5;
    let (e1, e2) = (b - h, b + h);
    let pa = e2 + (e1 - e2) * radius;
    let pb = e1 + (e2 - e1) * radius;

    let zero = Vec4::new(0.0, 0.0, 0.0, 1.0);
    let mut hit1 = zero;
    if let (true, Some(t)) =
        crate::player::lock_part::segment_vs_capsule(a.truncate().into(), r.truncate().into(), pa.truncate().into(), pb.truncate().into(), radius)
    {
        hit1 = a + (r - a) * t;
    }
    let sphere = |c: Vec4| ray_sphere(a, r, c.truncate(), radius).map_or(zero, |(_, p, w)| p.extend(w));
    let (hit2, hit3) = (sphere(pa), sphere(pb));

    let nonzero = |v: Vec4| !(v.x == 0.0 && v.y == 0.0 && v.z == 0.0);
    if nonzero(hit1) {
        *out = hit1;
    }
    for h in [hit2, hit3] {
        if nonzero(h) && (a - h).truncate().length() < (a - *out).truncate().length() {
            *out = h;
        }
    }
    nonzero(*out)
}

// ---------------------------------------------------------------------------
// Mark bits (0x00C311F0)
// ---------------------------------------------------------------------------

/// One 0x18-byte entry: the lists at `+0x08` (kind 0) and `+0x10` (kind 1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkEntry {
    pub kind0: Vec<u32>,
    pub kind1: Vec<u32>,
}

/// Original: 0x00C311F0
///
/// Sets bit `i` (MSB first) in `bits` for each entry `i` whose kind list
/// holds `value`; other kinds set nothing.
pub fn mark_bits(entries: &[MarkEntry], kind: u32, value: u32, bits: &mut [u32]) {
    for (i, e) in entries.iter().enumerate() {
        let list = match kind {
            0 => &e.kind0,
            1 => &e.kind1,
            _ => continue,
        };
        if list.contains(&value) {
            bits[i >> 5] |= 0x8000_0000 >> (i & 31);
        }
    }
}

/// The holder `0x00C31470` fills: `[0]` = 1, the bits from `+4`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub filled: bool,
    pub bits: Vec<u32>,
}

impl Marks {
    /// Original: 0x00C31470
    pub fn fill(&mut self, entries: &[MarkEntry], kind: u32, value: u32) {
        let need = entries.len().div_ceil(32);
        if self.bits.len() < need {
            self.bits.resize(need, 0);
        }
        mark_bits(entries, kind, value, &mut self.bits);
        self.filled = true;
    }
}

/// Original: 0x00C3D2A0
///
/// With a handle and the lock, hands the handle's id (`0x00A7C7F0`) to the
/// list's vtable `+8`; a false result logs `DAT_016A6644` (`0x00DD5650`).
pub fn remove_listed(handle: Option<Entity>, locked: bool, remove: impl FnOnce(Entity) -> bool, log: impl FnOnce()) {
    if let Some(h) = handle {
        if locked && !remove(h) {
            log();
        }
    }
}

// ---------------------------------------------------------------------------
// Collectibles (0x01B77CE0..0x01B77CEC, 0x01B73808)
// ---------------------------------------------------------------------------

/// Original: 0x00C3D300
///
/// Whether an object id is of collectible `kind`.
pub fn is_kind(id: u32, kind: u32) -> bool {
    match kind {
        0 => id == 0x310A1,
        1 => id == 0x31011 || id == 0x31013,
        2 => id == 0x31013,
        3 => id == 0x31011,
        4 => id == 0x12040,
        _ => false,
    }
}

/// The counts at which a kind's achievement unlocks (`0x00C3D870`).
pub const THRESHOLDS: [u32; 5] = [9, 5, 5, 5, 4];

/// The five collectible words.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Collectibles {
    pub words: [u32; 5],
}

impl Collectibles {
    /// Original: 0x00C3D750
    pub fn count(&self, kind: u32) -> u32 {
        self.words.get(kind as usize).map_or(0, |w| w.count_ones())
    }

    /// Original: 0x00C3D870
    ///
    /// `Some(kind)` when the kind reached its threshold: the exe then jumps
    /// through `PTR_LAB_00C3D8F8[kind]` (the achievement), left to the
    /// caller.
    pub fn check(&self, kind: u32) -> Option<u32> {
        let t = *THRESHOLDS.get(kind as usize)?;
        (self.count(kind) >= t).then_some(kind)
    }

    /// Original: 0x00C49970
    ///
    /// Takes collectible `n` (1..32) of `kind` (bit `n − 1`, MSB first) and,
    /// when the kind had not reached its threshold before, returns
    /// [`Self::check`].
    pub fn take(&mut self, kind: u32, n: u32) -> Option<u32> {
        if n == 0 || n - 1 > 31 {
            return None;
        }
        let was = THRESHOLDS.get(kind as usize).is_some_and(|&t| self.count(kind) >= t);
        if let Some(w) = self.words.get_mut(kind as usize) {
            *w |= 0x8000_0000 >> (n - 1);
        }
        if !was {
            self.check(kind)
        } else {
            None
        }
    }
}

/// Original: 0x00C3D9D0
///
/// The first 32-byte entry with bit 31 of word 0 set whose word 7 passes
/// `contains` (`0x00D900C0` against the point).
pub fn first_area_entry(entries: &[[u32; 8]], mut contains: impl FnMut(u32) -> bool) -> Option<[u32; 8]> {
    entries.iter().find(|e| e[0] & 0x8000_0000 != 0 && contains(e[7])).copied()
}

/// The globals `0x00C420C0` writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeathRequest {
    /// `DAT_01BEA060`.
    pub flags: u32,
    /// `DAT_01BEA164`.
    pub value: u32,
    /// `DAT_01BEA160`.
    pub requested: bool,
}

impl DeathRequest {
    /// Original: 0x00C420C0
    ///
    /// Bit 0x20000000, the value and the request flag; the exe then runs
    /// the death sequence (`0x00C29A50`), left to the caller.
    pub fn request(&mut self, v: u32) {
        self.flags |= 0x2000_0000;
        self.value = v;
        self.requested = true;
    }
}

// ---------------------------------------------------------------------------
// The handle vector (lock flag [0x20])
// ---------------------------------------------------------------------------

/// A manager's vector of handles (`*param_1`, data `+4`, count `+8`).
#[derive(Debug, Clone, Default)]
pub struct HandleVec {
    pub locked: bool,
    pub units: Vec<Unit>,
}

impl HandleVec {
    /// Original: 0x00C49590
    ///
    /// Removes the first entry with the handle.
    pub fn remove(&mut self, h: Entity) -> bool {
        if !self.locked {
            return false;
        }
        match self.units.iter().position(|u| u.entity == h) {
            Some(i) => {
                self.units.remove(i);
                true
            }
            None => false,
        }
    }

    /// Original: 0x00C49730
    ///
    /// The collectible of `kind` closest to `yaw` (≤ `max_angle`) within
    /// `range` of `src`.
    pub fn pick_kind(&self, src: Option<&Unit>, yaw: f32, max_angle: f32, range: f32, kind: u32) -> Option<Entity> {
        let src = src?;
        let mut best = max_angle;
        let mut out = None;
        for u in &self.units {
            if u.skip || !is_kind(u.id, kind) || u.pos.distance_squared(src.pos) > range * range {
                continue;
            }
            let a = angle(src.pos, u.pos, yaw);
            if a <= best {
                best = a;
                out = Some(u.entity);
            }
        }
        out
    }

    /// Original: 0x00C49880
    ///
    /// How many collectibles of `kind` are within `range` of `src`, pushed
    /// to `out` when given.
    pub fn count_kind(&self, src: Option<&Unit>, range: f32, kind: u32, mut out: Option<&mut Vec<Entity>>) -> u32 {
        let Some(src) = src else { return 0 };
        let mut n = 0;
        for u in &self.units {
            if !u.skip && is_kind(u.id, kind) && u.pos.distance_squared(src.pos) <= range * range {
                n += 1;
                if let Some(o) = out.as_deref_mut() {
                    o.push(u.entity);
                }
            }
        }
        n
    }
}

// ---------------------------------------------------------------------------
// Fixed pools ([?, base, cap, len])
// ---------------------------------------------------------------------------

/// A fixed-capacity array of records with a count.
#[derive(Debug, Clone)]
pub struct Pool<T> {
    /// Every slot up to the capacity (`+4`, `+8`).
    pub slots: Vec<T>,
    /// `+0xC`.
    pub len: usize,
}

impl<T: Clone + Default> Pool<T> {
    pub fn new(cap: usize) -> Self {
        Self::filled(cap, T::default())
    }
}

impl<T: Clone> Pool<T> {
    /// A pool whose `cap` slots all start as `fill`.
    pub fn filled(cap: usize, fill: T) -> Self {
        Self { slots: vec![fill; cap], len: 0 }
    }

    /// Original: 0x00C4ADD0 (0x70), 0x00C4B500 (0x90), 0x00C4B740 (0x30)
    ///
    /// Copy-constructs `src` into the next slot with `assign` (the record's
    /// copy) and returns its index.
    ///
    /// DEVIATION: a full pool returns the pool's first word in the exe (not
    /// a slot); the port returns `None`.
    pub fn push(&mut self, src: &T, assign: impl Fn(&mut T, &T)) -> Option<usize> {
        if self.len >= self.slots.len() {
            return None;
        }
        let i = self.len;
        assign(&mut self.slots[i], src);
        self.len += 1;
        Some(i)
    }

    /// Original: 0x00C4B000 (0x60), 0x00C4B550 (0x90)
    ///
    /// Shifts the later records down with `assign` (fields the record's copy
    /// skips stay in place) and returns `at`.
    pub fn erase(&mut self, at: usize, assign: impl Fn(&mut T, &T)) -> usize {
        let mut i = at;
        while i + 1 < self.len {
            let next = self.slots[i + 1].clone();
            assign(&mut self.slots[i], &next);
            i += 1;
        }
        self.len -= 1;
        at
    }
}

/// `0x00C4B000`'s shift copy of a 0x60 record (24 words): all but
/// `+0x18` / `+0x1C`.
pub fn assign60(dst: &mut [u32; 24], src: &[u32; 24]) {
    for i in 0..24 {
        if i != 6 && i != 7 {
            dst[i] = src[i];
        }
    }
}

/// `0x00C4B550`'s shift copy of a 0x90 record (36 words): all but `+0x0C`,
/// `+0x58` and `+0x5C`.
pub fn assign90(dst: &mut [u32; 36], src: &[u32; 36]) {
    for i in 0..36 {
        if i != 3 && i != 0x16 && i != 0x17 {
            dst[i] = src[i];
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
    fn params_and_records() {
        let mut p = ParamFields::default();
        p.read(None);
        assert_eq!(p, ParamFields::default());
        let get = |axis: usize, id: u32| id as f32 + axis as f32 * 0.25;
        p.read(Some(&get));
        assert_eq!(p.p10a, Vec3::new(266.0, 266.25, 266.5));
        assert_eq!(p.p109, 265.0);
        assert_eq!(p.p108.z, 264.5);

        let mut a = Record30::default();
        a.words[2] = 7;
        let mut b = Record30 { handle: Some(e(1)), words: [9; 11] };
        a.assign(&b);
        assert_eq!(a.words[2], 7);
        assert_eq!(a.words[3], 9);
        b.init();
        assert_eq!(b.handle, None);
        assert_eq!(b.words[0], u32::MAX);
        assert_eq!(f32::from_bits(b.words[6]), 1.0);
        assert_eq!(b.words[2], 9);

        let mut r = Record84 { words: [0xAAAA_BBBB; 0x21], handle: Some(e(2)) };
        r.init(|_| {});
        assert_eq!(r.words[5], 0xAAAA_FFFF);
        assert_eq!(r.words[0x12], 0xAAAA_0000);
        assert_eq!(r.words[3], 0xAAAA_BBBB);
        assert_eq!(r.words[0x20], 0);
        assert_eq!(r.handle, None);
    }

    #[derive(Default)]
    struct Io {
        log: Vec<String>,
        ready: bool,
    }
    impl LoadIo for Io {
        fn release(&mut self, id: i32) {
            self.log.push(format!("rel{id}"));
        }
        fn request(&mut self, id: i32) {
            self.log.push(format!("req{id}"));
        }
        fn ready(&mut self, _: &[i32]) -> bool {
            self.ready
        }
        fn done(&mut self, _: &[i32]) -> bool {
            self.ready
        }
        fn entry(&self, ch: usize, next: i32) -> i32 {
            100 * ch as i32 + next
        }
    }

    #[test]
    fn load_slot_cycle() {
        let mut s = LoadSlot { table: vec![3, -1, 4], cur: 1, next: 2, state: 0 };
        let mut io = Io::default();
        s.step(1, &mut io);
        assert_eq!(io.log, ["rel4", "rel3"]);
        assert_eq!((s.cur, s.state), (-1, 1));
        s.step(1, &mut io);
        assert_eq!(s.state, 1);
        io.ready = true;
        s.step(1, &mut io);
        assert_eq!(s.table, vec![102]);
        assert_eq!(io.log.last().unwrap(), "req102");
        s.step(1, &mut io);
        assert_eq!((s.cur, s.state), (2, 0));
        s.step(1, &mut io);
        assert_eq!(s.state, 0);
        s.next = -1;
        s.step(1, &mut io);
        s.step(1, &mut io);
        assert_eq!((s.cur, s.state), (-1, 0));
    }

    #[test]
    fn target_lists_pick_and_count() {
        let src = Unit::new(e(1), Vec3::ZERO);
        let ahead = Unit::new(e(2), Vec3::new(0.0, 0.0, 5.0));
        let side = Unit::new(e(3), Vec3::new(5.0, 0.0, 0.0));
        let mut far = Unit::new(e(4), Vec3::new(0.0, 0.0, 50.0));
        far.alive = true;
        let mut l = TargetLists { locked: true, list1: vec![src, side, ahead, far], list2: vec![] };
        assert_eq!(l.pick(Some(&src), 0.0, 3.0, 10.0, &[], false, false), Some(e(2)));
        assert_eq!(l.pick(Some(&src), 0.0, 3.0, 10.0, &[e(2)], false, false), Some(e(3)));
        assert_eq!(l.pick(Some(&src), 0.0, 0.1, 10.0, &[e(2)], false, false), None);
        let mut s2 = Unit::new(e(5), Vec3::new(0.0, 0.0, 1.0));
        s2.skip = true;
        l.list2.push(s2);
        assert_eq!(l.pick(Some(&src), 0.0, 3.0, 10.0, &[], true, false), Some(e(5)));
        assert_eq!(l.pick(Some(&src), 0.0, 3.0, 10.0, &[], true, true), Some(e(2)));
        l.locked = false;
        assert_eq!(l.pick(Some(&src), 0.0, 3.0, 10.0, &[], false, false), None);
        assert_eq!(l.count_near_raiden(Some(Vec3::ZERO), 6.0), 3);
        assert_eq!(l.count_near_raiden(None, 6.0), 0);
    }

    #[test]
    fn target_manager_slots() {
        let list = vec![Unit::new(e(1), Vec3::ZERO), Unit::new(e(2), Vec3::X)];
        let mut none = None;
        TargetManager::create(&mut none);
        let mut m = none.unwrap();
        m.set_a(Some(e(9)), &list);
        assert_eq!(m.a, Slot::default());
        m.set_a(Some(e(1)), &list);
        assert_eq!(m.get_a(&list), Some(e(1)));
        m.set_a(None, &list);
        assert_eq!(m.a.stored, Some(e(1)));
        assert_eq!(m.get_a(&list), None);
        m.set_b(Some(e(2)), &list);
        m.set_c(Some(e(2)), &list);
        m.validate(&list[..1]);
        assert_eq!(m.b, Slot::default());
        assert_eq!(m.get_c(&list), None);
        assert_eq!(TargetManager::count(&list), 2);
    }

    #[test]
    fn target_manager_picks() {
        let src = Unit::new(e(1), Vec3::ZERO);
        let mut a = Unit::new(e(2), Vec3::new(0.0, 0.0, 5.0));
        a.alive = false;
        let mut b = Unit::new(e(3), Vec3::new(0.0, 0.0, 6.0));
        b.targetable = false;
        let list = vec![src, a, b];
        assert_eq!(TargetManager::pick(&list, &src, 0.0, 1.0, 10.0, &[]), Some(e(2)));
        assert_eq!(TargetManager::pick_any(&list, &src, 0.0, 1.0, 10.0), Some(e(3)));
        let mut c = Unit::new(e(4), Vec3::ONE);
        c.id = 0x20030;
        assert_eq!(TargetManager::yaw_offset(&[a, c], true), Some(-0.034_906_585));
        assert_eq!(TargetManager::yaw_offset(&[c], false), None);
        assert_eq!(TargetManager::none(), 0);
    }

    #[test]
    fn enemy_queries() {
        let me = Unit::new(e(1), Vec3::ZERO);
        let mut a = Unit::new(e(2), Vec3::new(2.0, 0.0, 0.0));
        a.id = 7;
        let b = Unit::new(e(3), Vec3::new(1.0, 0.0, 0.0));
        let mut d = Unit::new(e(4), Vec3::new(0.5, 0.0, 0.0));
        d.dying = true;
        let mut q = EnemyQueries { locked: true, units: vec![me, a, b, d], ..Default::default() };
        assert_eq!(q.nearest_to(Some(&me), 3.0), Some(e(3)));
        assert_eq!(q.nearest_to_raiden(None, 3.0), None);
        assert_eq!(q.nearest(Vec3::ZERO, 3.0, 7), Some(e(2)));
        assert_eq!(q.nearest(Vec3::ZERO, 2.0, 7), None);
        assert_eq!(q.count(Vec3::ZERO, 2.0, -1), 3);
        let mut out = Vec::new();
        assert_eq!(q.collect_around(Some(&me), 1.0, &mut out, -1), 2);
        assert_eq!(out, vec![e(1), e(3)]);
        out.clear();
        assert_eq!(q.collect_by(&mut out, &|u| u.pos.x > 0.0), 2);
        q.set_t44(0.5);
        assert_eq!(q.t44, 30.0);
        q.set_slot(2, 5);
        assert_eq!(q.slots[2], (true, 5));
        q.locked = false;
        assert_eq!(q.nearest(Vec3::ZERO, 3.0, -1), None);
        assert_eq!(q.count(Vec3::ZERO, 2.0, -1), 3);
    }

    #[test]
    fn eased_steps_to_target() {
        let mut v = Eased { cur: 0.0, from: 0.0, target: 0.0, rate: 4.0 };
        let entries = [1, 0, 0, 0, 0, 0, 0, 0];
        v.update(&entries, |_, _| Some(EaseHit { prio: 1, target: 2.0, rate: 4.0 }));
        assert_eq!((v.cur, v.from, v.target), (0.5, 0.0, 2.0));
        for _ in 0..5 {
            v.update(&entries, |_, _| Some(EaseHit { prio: 1, target: 2.0, rate: 4.0 }));
        }
        assert_eq!(v.cur, 2.0);
        v.update(&[0; 8], |_, _| panic!());
        assert_eq!((v.from, v.target, v.cur), (2.0, 1.0, 1.75));
    }

    #[test]
    fn ray_hits_sphere() {
        let (t, p, w) = ray_sphere(Vec4::new(0.0, 0.0, -5.0, 0.0), Vec4::new(0.0, 0.0, 5.0, 10.0), Vec3::ZERO, 1.0).unwrap();
        assert!((t - 4.0).abs() < 1e-5 && (p.z + 1.0).abs() < 1e-5);
        // Only xyz is normalised (0x00DDF460), so w moves by the raw dw per unit t.
        assert!((w - 40.0).abs() < 1e-4);
        assert!(ray_sphere(Vec4::new(0.0, 0.0, 5.0, 0.0), Vec4::new(0.0, 0.0, 10.0, 0.0), Vec3::ZERO, 1.0).is_none());
        let (t, _, _) = ray_sphere(Vec4::ZERO, Vec4::ZERO, Vec3::ZERO, 1.0).unwrap();
        assert_eq!(t, 0.0);
    }

    #[test]
    fn marks_and_lists() {
        let entries = vec![MarkEntry { kind0: vec![1], kind1: vec![] }, MarkEntry { kind0: vec![2], kind1: vec![1] }];
        let mut m = Marks::default();
        m.fill(&entries, 0, 1);
        assert!(m.filled);
        assert_eq!(m.bits, vec![0x8000_0000]);
        mark_bits(&entries, 1, 1, &mut m.bits);
        assert_eq!(m.bits, vec![0xC000_0000]);
        mark_bits(&entries, 2, 1, &mut m.bits);
        let mut logged = false;
        remove_listed(Some(e(1)), true, |_| false, || logged = true);
        assert!(logged);
    }

    #[test]
    fn collectibles() {
        assert!(is_kind(0x31013, 1) && is_kind(0x31013, 2) && !is_kind(0x31013, 3) && !is_kind(1, 9));
        let mut c = Collectibles::default();
        for n in 1..=8 {
            assert_eq!(c.take(0, n), None);
        }
        assert_eq!(c.words[0], 0xFF00_0000);
        assert_eq!(c.take(0, 9), Some(0));
        assert_eq!(c.take(0, 10), None);
        assert_eq!(c.count(0), 10);
        assert_eq!(c.take(0, 33), None);
        assert_eq!(c.take(7, 1), None);
        assert_eq!(c.count(7), 0);
    }

    #[test]
    fn area_entry_and_death() {
        let entries = [[0, 0, 0, 0, 0, 0, 0, 1], [0x8000_0000, 1, 2, 3, 4, 5, 6, 2], [0x8000_0000, 9, 0, 0, 0, 0, 0, 3]];
        assert_eq!(first_area_entry(&entries, |w| w >= 2).unwrap()[1], 1);
        assert_eq!(first_area_entry(&entries, |w| w == 1), None);
        let mut d = DeathRequest::default();
        d.request(4);
        assert_eq!(d, DeathRequest { flags: 0x2000_0000, value: 4, requested: true });
    }

    #[test]
    fn handle_vec() {
        let src = Unit::new(e(1), Vec3::ZERO);
        let mut a = Unit::new(e(2), Vec3::new(0.0, 0.0, 3.0));
        a.id = 0x12040;
        let mut b = Unit::new(e(3), Vec3::new(3.0, 0.0, 0.0));
        b.id = 0x12040;
        let mut v = HandleVec { locked: true, units: vec![a, b] };
        assert_eq!(v.pick_kind(Some(&src), 0.0, 3.0, 5.0, 4), Some(e(2)));
        assert_eq!(v.pick_kind(Some(&src), 0.0, 3.0, 5.0, 0), None);
        let mut out = Vec::new();
        assert_eq!(v.count_kind(Some(&src), 5.0, 4, Some(&mut out)), 2);
        assert_eq!(out.len(), 2);
        assert_eq!(v.count_kind(None, 5.0, 4, None), 0);
        assert!(v.remove(e(2)));
        assert!(!v.remove(e(2)));
        v.locked = false;
        assert!(!v.remove(e(3)));
    }

    #[test]
    fn pools() {
        let mut p: Pool<Record30> = Pool::new(2);
        let r = Record30 { handle: Some(e(1)), words: [5; 11] };
        assert_eq!(p.push(&r, Record30::assign), Some(0));
        assert_eq!(p.slots[0].words[2], 0);
        assert_eq!(p.push(&r, Record30::assign), Some(1));
        assert_eq!(p.push(&r, Record30::assign), None);

        let mut q: Pool<[u32; 24]> = Pool::new(3);
        for k in 1..=3u32 {
            q.push(&[k; 24], |d, s| *d = *s);
        }
        assert_eq!(q.erase(0, assign60), 0);
        assert_eq!(q.len, 2);
        assert_eq!((q.slots[0][0], q.slots[0][6]), (2, 1));
        assert_eq!((q.slots[1][0], q.slots[1][7]), (3, 2));

        let mut r9: Pool<[u32; 36]> = Pool::filled(2, [0; 36]);
        r9.push(&[1; 36], |d, s| *d = *s);
        r9.push(&[2; 36], |d, s| *d = *s);
        r9.erase(0, assign90);
        assert_eq!((r9.slots[0][0], r9.slots[0][3], r9.slots[0][0x16]), (2, 1, 1));
    }
    #[test]
    fn weak_point_plane_test_hits_capsule_between_raiden_and_bone() {
        let mut ident = [0.0f32; 16];
        for k in 0..4 {
            ident[k * 5] = 1.0;
        }
        let mut bm = ident;
        bm[12..15].copy_from_slice(&[0.0, 1.35, 5.0]);
        let r = Vec4::new(0.0, 1.35, 5.0, 1.0);
        // Capsule centred 2 units in front of Raiden on the A -> R line, axis +Y.
        let off = Vec4::new(0.0, 0.0, -3.0, 0.0);
        let mut out = Vec4::ZERO;
        assert!(!weak_point_plane_test(None, Some((r, &bm)), 1.0, 0.25, off, Vec3::ZERO, &mut out));
        assert!(!weak_point_plane_test(Some(&ident), None, 1.0, 0.25, off, Vec3::ZERO, &mut out));
        assert!(weak_point_plane_test(Some(&ident), Some((r, &bm)), 1.0, 0.25, off, Vec3::ZERO, &mut out));
        let a = Vec3::new(0.0, PLANE_TEST_HEIGHT, 0.0);
        let dist = (out.truncate() - a).length();
        assert!(dist > 1.5 && dist < 2.0, "dist {dist}");
    }
}
