//! The item manager (`DAT_01886A60`): the rate tables, the possession list
//! (`DAT_01886EA4`), the stage drop list (`DAT_01886B20`), save / load of the
//! counts, the drop spawners, the info chip drop, and the small wrappers
//! around the drop's world object.
//!
//! Engine calls (vfuncs on drops and objects, sound, HUD, events) are
//! returned as [`Op`] lists in the exe's order; engine queries come in as
//! arguments or closures. The manager's critical section (`DAT_01B37380`,
//! taken when `DAT_01B37398` is set) has no counterpart: the Rust state is
//! borrowed exclusively.

use super::item_collect::{Collectibles, H_3855170F, H_4CBFDA41, H_75D75FE5};
use super::item_possession::{get_message, Desc, Kind, Possession};
use super::item_stage_drop::{DropKind, DropParams, StageDrop, F_COLLECTABLE, F_DEAD};

/// The ids whose counts the save keeps (`DAT_01886950`, 32 words).
pub const SAVE_IDS: [u32; 32] = [
    0x3800_CB76, 0x7089_ED6C, 0x4B20_F7AE, 0x20CE_B102, 0x126F_FCBB, 0x70DC_E4D0, 0x2250_063D, 0x2A56_86E6,
    0x4B21_1EB7, 0x0D92_BB0F, 0x23A6_F56D, 0x3800_CB76, 0x7089_ED6C, 0x4B20_F7AE, 0x20CE_B102, 0x70DC_E4D0,
    0x4B21_1EB7, 0x2A56_86E6, 0x0D92_BB0F, 0x23A6_F56D, 0x4B20_F7AE, 0x20CE_B102, 0x70DC_E4D0, 0x2250_063D,
    0x0D92_BB0F, 0x23A6_F56D, 0x154B_4AAB, 0, 0, 0, 0, 0,
];

/// The heat knife's id (the kind-0xE possession that is not a grenade).
pub const ID_HEAT_KNIFE: u32 = 0x154B_4AAB;
/// The info chip's item id (`0x00955810`).
pub const ID_INFO_CHIP: u32 = 0x7F98_78C5;
/// The viscera ids (`0x00957930`): `b == 1` → mechanical.
pub const ID_VISCERA_MECA: u32 = 0x5E77_DF51;
pub const ID_VISCERA: u32 = 0x36F0_36E1;
/// The drop list's size before it evicts (`0x00950A70`).
pub const DROP_LIST_MAX: usize = 0x40;
/// `DAT_01BEA094` bit that stops the spawners.
pub const NO_DROPS: u32 = 0x0200_0000;
/// Info chips stop spawning at this `DAT_01B37358` count.
pub const CHIP_MAX: i32 = 0x14;

/// The class names.
/// Original: 0x00953340
pub const CHIP_CLASS: &str = "cItemStageDropChip";
/// Original: 0x00953350
pub const CHIP_PARENT_CLASS: &str = "cItemBase";

/// The `DAT_01BEA030` part decides which slice of [`SAVE_IDS`] is used:
/// 8 → `11..20`, 9 → `20..27`, else `0..11`. Inlined in the save and load.
pub fn save_range(part: u32) -> std::ops::Range<usize> {
    match part {
        8 => 11..20,
        9 => 20..27,
        _ => 0..11,
    }
}

/// An engine call, in the exe's order.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `0x00E5E050(name, 0)` / `0x00E5E080(name, pos, ..)`.
    Se(&'static str),
    /// `0x00CC1250(a, b, 0)`: the collectible HUD message.
    Hud(u32, u32),
    /// `0x00B7CA60()` on the player cast to `DAT_01BE9DB8`.
    PlayerB7ca60,
    /// `0x0094F090(id)`.
    Show(u32),
    /// `0x0094E3E0(key)`.
    MarkTaken(i32),
    /// `0x0094E550(key)`.
    ClearEntry(i32),
    /// `0x00953E30(id)`: give the possession.
    Give(u32),
    /// Possession vfunc `+0x18(1)`.
    PossessionAdd1,
    /// `0x00CBAC80(-1, msg)`.
    GetMessage(u32),
    /// The drop object's vfunc `+0x20` (`0x00A7C8A0(+0x50)`).
    KillObj,
    /// `0x00C1B9A0()` vfunc `+0x3C(v)`.
    HudVf3c(u32),
    /// `0x00C81B30(n)`.
    SetFlag(u32),
    /// `0x0093B4A0(name, 0, 0)`.
    Event(&'static str),
    /// Drop vfunc `+0x18(pos)` (the position set).
    DropSetPos([f32; 4]),
    /// Drop vfunc `+0x14()`.
    DropVf14,
    /// Drop vfunc `+0x20(n)`.
    DropVf20(i32),
    /// Drop vfunc `+0x24()`.
    DropVf24,
    /// Drop `+0x64 = v`.
    DropX64(u32),
    /// Drop `+0x80 = v`.
    DropX80(u32),
    /// Drop `+0xA0 = v` (the viscera kind).
    DropXa0(i32),
    /// Drop byte `+0xB0 = 1`, `+0xB4 = sub` (kind 8).
    DropSub(u16),
    /// `0x0094D2D0(sub)` on the drop.
    ColourKind(u32),
    /// `0x00950A70(drop)`: push onto the drop list.
    Push,
    /// The viscera object (`DAT_01B353C0` cast): `+0x920 = 0`, vfunc `+0x30C`.
    VisceraObjReset,
    /// `0x009577E0(id, pos, 0, 0)`.
    DropItem(u32),
    /// `0x00957930(pos, b)`.
    DropViscera(i32),
    /// `0x00955810(pos, n)`.
    DropChips(i32),
}

// ---- rate tables ----------------------------------------------------------

/// One rate table (16 bytes): key, a word, the reference count, and the
/// 12-byte rows (`[0]`, `[1]`, and an owned block in `[2]`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RateEntry {
    pub key: i32,
    pub w1: u32,
    pub refs: i32,
    pub rows: Option<Vec<[u32; 3]>>,
}

/// Free an entry's rows: each row's first two words are zeroed and its block
/// freed, then the array; `[3] = 0`.
/// Original: 0x0094E250
pub fn free_entry(e: &mut RateEntry) {
    if let Some(rows) = e.rows.as_mut() {
        for r in rows.iter_mut() {
            r[0] = 0;
            r[1] = 0;
            r[2] = 0;
        }
    }
    e.rows = None;
}

/// A new table filled from the xml by `fill` (`0x00953960`), pushed, and
/// referenced once. Returns 1.
/// Original: 0x00953AA0
pub fn add_table(tables: &mut Vec<RateEntry>, fill: impl FnOnce(&mut RateEntry)) -> bool {
    let mut e = RateEntry { key: -1, w1: 0, refs: 0, rows: None };
    fill(&mut e);
    tables.push(e);
    if let Some(e) = tables.last_mut() {
        e.refs += 1;
    }
    true
}

/// Reference the table `key`, or add one from `xml` (`None` = null → 0).
/// Original: 0x00954780
pub fn acquire_table<X>(tables: &mut Vec<RateEntry>, key: i32, xml: Option<X>, fill: impl FnOnce(X, &mut RateEntry)) -> bool {
    let Some(x) = xml else { return false };
    if let Some(e) = tables.iter_mut().find(|e| e.key == key) {
        e.refs += 1;
        return true;
    }
    add_table(tables, |e| fill(x, e))
}

/// Drop a reference to `key`; at zero the table is freed and erased. The
/// second search starts at index 1, as in the exe: a table at index 0 is
/// never freed.
/// Original: 0x00950640
pub fn release_table(tables: &mut Vec<RateEntry>, key: i32) -> bool {
    let Some(e) = tables.iter_mut().find(|e| e.key == key) else { return false };
    e.refs -= 1;
    if e.refs != 0 {
        return true;
    }
    if let Some(i) = tables.iter().skip(1).position(|e| e.key == key).map(|i| i + 1) {
        free_entry(&mut tables[i]);
        tables.remove(i);
    }
    true
}

// ---- drop list ------------------------------------------------------------

/// What [`push_drop`] did.
#[derive(Debug, Clone, PartialEq)]
pub enum PushResult {
    Added,
    /// The first drop without `0x10000` was deleted (vfunc `+4(1)`) to make
    /// room.
    Evicted(StageDrop),
    /// The list was full of collectables; the drop is not kept.
    NotAdded,
}

/// Push a drop; past 0x3F drops the oldest non-collectable is deleted, and
/// with none the new drop is not added.
/// Original: 0x00950A70
pub fn push_drop(list: &mut Vec<StageDrop>, drop: StageDrop) -> PushResult {
    let mut r = PushResult::Added;
    if list.len() > DROP_LIST_MAX - 1 {
        match list.iter().position(|d| d.flags & F_COLLECTABLE == 0) {
            None => return PushResult::NotAdded,
            Some(i) => r = PushResult::Evicted(list.remove(i)),
        }
    }
    list.push(drop);
    r
}

// ---- possessions ----------------------------------------------------------

/// Build the possession of a description: kind 0 → gun, 2 → cure, 0xE → heat
/// knife (id [`ID_HEAT_KNIFE`]) or grenade, else the base class. The copy
/// and the init (vfunc `+8`) are [`Possession::new`].
/// Original: 0x00951C80
pub fn make_possession(desc: Desc) -> Possession {
    let kind = match desc.kind {
        0 => Kind::Gun,
        2 => Kind::Cure,
        0xE if desc.id == ID_HEAT_KNIFE => Kind::HeatKnife,
        0xE => Kind::Grenade,
        _ => Kind::Base,
    };
    Possession::new(kind, desc)
}

/// `0x0094EC70` under the manager's lock.
/// Original: 0x00951D60
pub fn set_collected(c: &mut Collectibles, hash: u32, n: i32) -> bool {
    c.set(hash, n)
}

/// The counts for the save: −1 for an empty id or one not possessed, the
/// gun total for kind 0, else the count. Only the part's slice is written.
/// `0x00953D30` saves into `DAT_01B758AC`.
/// Original: 0x009517C0 0x00953D30
pub fn save_counts(possessions: &[Possession], part: u32, out: &mut [i32; 32]) {
    for i in save_range(part) {
        let id = SAVE_IDS[i];
        out[i] = if id == 0 {
            -1
        } else {
            match possessions.iter().find(|p| p.desc.id == id) {
                None => -1,
                Some(p) if p.desc.kind == 0 => p.gun_total(),
                Some(p) => p.count(),
            }
        };
    }
}

/// Rebuild the possessions from saved counts. Nothing happens unless
/// `ready` (`0x00DD3290()` answers non-zero); then the list is emptied
/// (its size zeroed when it has storage); the slice stops at the first zero id;
/// `lookup` is `0x0094DFD0`; `apply` is the possession's vfunc `+0x28(n)`.
/// Original: 0x00953D50
pub fn load_counts(
    list: &mut Vec<Possession>,
    save: &[i32; 32],
    part: u32,
    ready: bool,
    lookup: impl Fn(u32) -> Option<Desc>,
    mut apply: impl FnMut(&mut Possession, i32),
) {
    if !ready {
        return;
    }
    list.clear();
    for i in save_range(part) {
        let id = SAVE_IDS[i];
        if id == 0 {
            return;
        }
        if save[i] == -1 {
            continue;
        }
        if let Some(d) = lookup(id) {
            // DEVIATION: the exe calls vfunc +0x28 on the factory result even
            // when it is null; the factory never fails here, so the push and
            // the call always happen together.
            let mut p = make_possession(d);
            apply(&mut p, save[i]);
            list.push(p);
        }
    }
}

/// Load from `DAT_01B758AC`, then copy the 32 words to `DAT_018869D0`.
/// Original: 0x00954980
pub fn load_and_copy(
    list: &mut Vec<Possession>,
    save: &[i32; 32],
    copy: &mut [i32; 32],
    part: u32,
    ready: bool,
    lookup: impl Fn(u32) -> Option<Desc>,
    apply: impl FnMut(&mut Possession, i32),
) {
    load_counts(list, save, part, ready, lookup, apply);
    *copy = *save;
}

/// Give one of `id`: when any possession's `+8` (`desc.d00`) is `id`, the
/// first with the item id gets vfunc `+0x1C`; else a new possession from
/// `lookup` (`0x0094DFD0`) is pushed and gets it. Returns the index that
/// receives the vfunc `+0x1C` call (the add-one).
/// Original: 0x00953E30
pub fn give(list: &mut Vec<Possession>, id: u32, lookup: impl Fn(u32) -> Option<Desc>) -> Option<usize> {
    if list.iter().any(|p| p.desc.d00 == id) {
        return list.iter().position(|p| p.desc.id == id);
    }
    let d = lookup(id)?;
    list.push(make_possession(d));
    Some(list.len() - 1)
}

/// What [`can_drop`] reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CanDropIn {
    /// `*(+0xC) + 0x20`, `None` when `+0xC` is null.
    pub owner_x20: Option<u32>,
    /// `0x008F7780(p)` found an object, and its `+0x4B4` answers to
    /// `0x009F9480`, `0x009F94A0`, `0x009F9460`, `0x009F94C0`.
    pub obj_ids: Option<[bool; 4]>,
}

/// Whether the enemy `p` (`None` = null) may drop items.
/// Original: 0x00951DA0
pub fn can_drop(p: Option<CanDropIn>) -> bool {
    let Some(p) = p else { return false };
    if p.owner_x20.is_some_and(|v| v != 0) {
        return false;
    }
    !p.obj_ids.is_some_and(|f| f.iter().any(|b| *b))
}

// ---- drop objects ---------------------------------------------------------

/// A drop with its copied description and its world object (`+0x14`).
#[derive(Debug, Clone, PartialEq)]
pub struct Spawned {
    pub drop: StageDrop,
    pub desc: Desc,
    pub obj: u32,
}

/// Which `0x00952xxx` spawn wrapper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spawn {
    /// `0x00952A10`: viscera (0xB0), with a position.
    Viscera,
    /// `0x00952B90`: collectable, with a position.
    CollectableAt,
    /// `0x00952C50`: instant.
    Instant,
    /// `0x00952D00`: collectable.
    Collectable,
    /// `0x00952E60`: DLC collectable.
    CollectableDlc,
    /// `0x00952F10`: the base drop (0x90, built inline).
    Base,
}

/// Make the world object (`obj` is `0x00A82090(desc+0x18, desc[3], info)`'s
/// answer; the position goes into the info for the two positioned kinds),
/// then the drop around it with the description copied and its init
/// (vfunc `+8`) run. No object → `None`.
/// Original: 0x00952A10 0x00952B90 0x00952C50 0x00952D00 0x00952E60 0x00952F10
pub fn spawn(which: Spawn, desc: Desc, obj: Option<u32>, params: DropParams) -> Option<Spawned> {
    let obj = obj?;
    let kind = match which {
        Spawn::Viscera => DropKind::Viscera,
        Spawn::CollectableAt | Spawn::Collectable => DropKind::Collectable,
        Spawn::Instant => DropKind::Instant,
        Spawn::CollectableDlc => DropKind::CollectableDlc,
        Spawn::Base => DropKind::Base,
    };
    // DEVIATION: 0x00952F10 returns an uninitialised stack slot instead of
    // the new drop; all six return the drop here.
    Some(Spawned { drop: StageDrop::new(kind, params), desc, obj })
}

/// The release in every drop destructor: the object at `+0x50` is released
/// (`0x00A805F0`); the memory is freed when the flag has bit 0. Some clear
/// `+0x18` first (`0x00950090`, `0x009546D0`). Returns the object released.
/// Original: 0x0094CD30 0x0094D7D0 0x0094D950 0x0094DA60 0x0094DB00 0x0094F600 0x00950090 0x00950190 0x00950280 0x009503E0
pub fn release_obj(obj: &mut Option<u32>) -> Option<u32> {
    obj.take()
}

/// The empty virtual functions.
/// Original: 0x0094CE00 0x0094CE10 0x0094D440 0x00953360 0x00953370
pub fn noop() {}

/// The two class casts: `class` answers the object's vfunc `+4` for
/// `DAT_01B35390` (`0x0094C820`) or `DAT_01B353C0` (`0x0094C8B0`); null
/// objects give null.
/// Original: 0x0094C820 0x0094C8B0
pub fn class_cast<T>(obj: Option<T>, is: impl FnOnce(&T) -> bool) -> Option<T> {
    obj.filter(|o| is(o))
}

/// The heat knife (0x5C) and grenade (0x60) possession allocations.
/// Original: 0x0094C9A0 0x0094C9D0
pub fn alloc_possession(kind: Kind, desc: Desc) -> Possession {
    Possession::new(kind, desc)
}

/// What the object wrappers read off `+0x50`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ObjQuery {
    /// `+0x50` is set.
    pub present: bool,
    /// `0x00A7C7E0`.
    pub alive: bool,
    /// `0x00A7C8A0(+0x50)` resolved to an object.
    pub resolved: bool,
    /// The class cast the wrapper uses succeeded.
    pub cast: bool,
}

/// Whether `0x005E88C0` (wander start, cast `DAT_01B35398`, `0x0094D0D0`)
/// or `0x005EB860` (cast `DAT_01B353C0`, `0x0094D510`) runs.
/// Original: 0x0094D0D0 0x0094D510
pub fn obj_alive_call(q: ObjQuery) -> bool {
    q.present && q.alive && q.resolved && q.cast
}

/// Whether `0x005E9F50(arg)` (set data, cast `DAT_01B35390`) runs.
/// Original: 0x0094D120
pub fn obj_set_data(q: ObjQuery) -> bool {
    q.present && q.resolved && q.cast
}

/// Whether `0x005E8A00` (store pos) runs: only `+0x50`; the cast's answer is
/// not used.
/// Original: 0x0094D380
pub fn obj_store_pos(q: ObjQuery) -> bool {
    q.present
}

/// Whether `0x00A7CE90(arg)` and the object call run.
/// Original: 0x00949590
pub fn obj_a7ce90(q: ObjQuery) -> bool {
    q.present
}

// ---- active item ----------------------------------------------------------

/// The parts of a list entry the active-item functions read.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ActiveEntry {
    /// `+0x1C`.
    pub x1c: u32,
    /// `+0x24`.
    pub flags: u32,
    /// `+0x4C`.
    pub x4c: u32,
}

/// The first entry with `0x200` and a `+0x1C`; with `0x10` it gives 0 and
/// asks for `0x00938DB0(+0x4C, 0, 0)` when `+0x4C` is set.
/// Returns (value, the `0x00938DB0` argument).
/// Original: 0x009452B0
pub fn find_active(list: &[ActiveEntry]) -> (u32, Option<u32>) {
    let Some(e) = list.iter().find(|e| e.flags & 0x200 != 0 && e.x1c != 0) else { return (0, None) };
    if e.flags & 0x10 != 0 {
        return (0, (e.x4c != 0).then_some(e.x4c));
    }
    (e.x1c, None)
}

/// Every object `0x00A81540` finds within `radius` of `pos` (up to 0x40)
/// gets vfunc `+0x20` then is released; then `0x0093DB80`. `gather` answers
/// the search; the returned list is the vfunc order.
/// Original: 0x00948180
pub fn kill_near<T>(pos: [f32; 4], radius: f32, gather: impl FnOnce([f32; 4], f32, usize) -> Vec<T>) -> Vec<T> {
    let mut v = gather(pos, radius, 0x40);
    v.truncate(0x40);
    v
}

/// What [`take_active`] asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ActiveOp {
    /// Object vfunc `+0x324`, then `0x005E2DD0`.
    ObjUse,
    /// [`kill_near`] at the player's position, 3 m.
    KillNear([f32; 4], f32),
    /// The `+0x1EC` object's vfunc `+0x114(0x009F8B40())`.
    Vf114,
}

/// Take the first `0x1000` entry into `this+0x18`; with a `+0x1C` object,
/// use it, and with a player (`0x00C13920` vfunc `+0x28(-1)`) clear what is
/// within 3 m of it and run the vfunc `+0x114` of the object at the item's
/// `+0x7B0` (word 0x1EC; the earlier note read it as byte `+0x1EC`).
/// Original: 0x009484D0
pub fn take_active(list: &[ActiveEntry], slot: &mut Option<usize>, player: Option<[f32; 4]>, has_1ec: bool) -> Vec<ActiveOp> {
    let mut v = Vec::new();
    let Some(i) = list.iter().position(|e| e.flags & 0x1000 != 0) else { return v };
    *slot = Some(i);
    if list[i].x1c == 0 {
        return v;
    }
    v.push(ActiveOp::ObjUse);
    if let Some(p) = player {
        v.push(ActiveOp::KillNear(p, 3.0));
        if has_1ec {
            v.push(ActiveOp::Vf114);
        }
    }
    v
}

// ---- the info chip drop ---------------------------------------------------

/// `cItemStageDropChip` (0xF0): a base drop with a list of up to ten
/// entities.
#[derive(Debug, Clone, PartialEq)]
pub struct Chip {
    pub drop: StageDrop,
    /// `+0x58` / `+0x5C`: `DAT_01B37448`, `DAT_01B37444`.
    pub x58: u32,
    pub x5c: u32,
    /// `+0x90`, `+0x94`.
    pub x90: u32,
    pub x94: u32,
    /// `+0xA0..+0xA8`.
    pub xa0: [u32; 3],
    /// `+0xAC`.
    pub xac: f32,
    /// byte `+0xB0`, `+0xB4`.
    pub xb0: u8,
    pub xb4: u32,
    /// `StaticArray<Entity*, 10>` at `+0xB8`.
    pub entities: Vec<u32>,
}

impl Chip {
    /// Original: 0x00953290
    pub fn new(d01b37448: u32, d01b37444: u32) -> Self {
        let mut drop = StageDrop::new(DropKind::Base, DropParams::default());
        drop.flags = 0x1100;
        drop.x64 = -1;
        drop.x68 = -1;
        Chip {
            drop,
            x58: d01b37448,
            x5c: d01b37444,
            x90: 1,
            x94: 0,
            xa0: [0; 3],
            xac: 1.0,
            xb0: 0,
            xb4: 0,
            entities: Vec::with_capacity(10),
        }
    }

    /// The 0xF0 allocation and the constructor.
    /// Original: 0x009544A0
    pub fn alloc(d01b37448: u32, d01b37444: u32) -> Box<Self> {
        Box::new(Self::new(d01b37448, d01b37444))
    }

    /// The destructor: the list emptied, then the object released.
    /// Original: 0x009546D0
    pub fn destroy(&mut self, obj: &mut Option<u32>) -> Option<u32> {
        self.entities.clear();
        release_obj(obj)
    }
}

// ---- pick-ups -------------------------------------------------------------

/// The collectable pick-up: the get sound, the HUD message for the two
/// special ids (0x3855170F only with a player; `player_cast` = the
/// `DAT_01BE9DB8` cast), the collected bit (`+0x90`), the show slot, the
/// count message for 0x75D75FE5, then dead and marked.
/// Original: 0x00953180
pub fn collectable_pick_up(drop: &mut StageDrop, id: u32, c: &mut Collectibles, player: Option<bool>) -> Vec<Op> {
    let mut v = vec![Op::Se("core_se_sys_item_get")];
    if id == H_3855170F {
        if let Some(cast) = player {
            if cast {
                v.push(Op::PlayerB7ca60);
            }
            v.push(Op::Hud(4, 0));
        }
    } else if id == H_4CBFDA41 {
        v.push(Op::Hud(5, 0));
    }
    set_collected(c, id, drop.x90 as i32);
    v.push(Op::Show(id));
    if id == H_75D75FE5 {
        v.push(Op::Hud(3, c.count(id)));
    }
    drop.flags |= F_DEAD;
    if drop.flags & F_COLLECTABLE != 0 {
        v.push(Op::MarkTaken(drop.x68));
    }
    v
}

/// What the P220 sewer check reads (`0x009544C0`): phase `DAT_018B9174`,
/// `0x00C81C60(0x57)`, `0x00D4F120("P220_SEWER_4", 0)`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct P220 {
    pub phase: u32,
    pub flag57: bool,
    pub sewer4: bool,
}

const P220_ID: u32 = 0x2A56_86E6;

fn p220(drop: &StageDrop, id: u32, s: P220, v: &mut Vec<Op>) {
    if id == P220_ID && s.phase == 0x220 && drop.x68 == 0 && !s.flag57 && !s.sewer4 {
        v.push(Op::SetFlag(0x57));
        v.push(Op::Event("P220_DANBO"));
    }
}

/// The base drop pick-up. `possession` is the first possession with the id:
/// `Some(full)` (vfunc `+0x2C`). None → give it (`0x00953E30`); not full →
/// add one; full → nothing while `0x00A4A350(phase)` (`busy`), else the
/// "got" message and the HUD vfunc `+0x3C(+0x1C)`. `present` = `+0x50`.
/// Original: 0x009544C0
pub fn base_pick_up(drop: &mut StageDrop, id: u32, x1c: u32, possession: Option<bool>, busy: bool, s: P220, present: bool) -> Vec<Op> {
    let mut v = Vec::new();
    match possession {
        Some(true) => {
            if busy {
                return v;
            }
            p220(drop, id, s, &mut v);
            drop.flags |= F_DEAD;
            v.push(Op::GetMessage(get_message(id)));
            v.push(Op::Se("core_se_sys_item_get"));
            if drop.flags & F_COLLECTABLE != 0 {
                v.push(Op::MarkTaken(drop.x68));
            }
            if present {
                v.push(Op::KillObj);
            }
            v.push(Op::HudVf3c(x1c));
        }
        other => {
            v.push(if other.is_none() { Op::Give(id) } else { Op::PossessionAdd1 });
            drop.flags |= F_DEAD;
            v.push(Op::Se("core_se_sys_item_get"));
            p220(drop, id, s, &mut v);
            if drop.flags & F_COLLECTABLE != 0 {
                v.push(Op::MarkTaken(drop.x68));
            }
            if present {
                v.push(Op::KillObj);
            }
        }
    }
    v.push(Op::Show(id));
    if drop.x68 != -1 {
        v.push(Op::ClearEntry(drop.x68));
    }
    v
}

// ---- spawners -------------------------------------------------------------

/// The ground probe `0x009568F0` (2 m, 10 m): `Some((hit, value))` or a miss.
/// A hit places the item 0.5 m above it and gives `+0x64` its value; a miss
/// keeps `pos` and 0.
pub fn probe_pos(pos: [f32; 4], probe: Option<([f32; 4], u32)>) -> ([f32; 4], u32) {
    match probe {
        Some((mut p, v)) => {
            p[1] += 0.5;
            (p, v)
        }
        None => (pos, 0),
    }
}

/// Spawn the info chips: none while `NO_DROPS` or at [`CHIP_MAX`] chips;
/// `make` is `0x00954A90` for the [`ID_INFO_CHIP`] description. The drop is
/// pushed before its position (vfunc `+0x18`) and count (`+0x20(n)`) are
/// set.
/// Original: 0x00955810
pub fn spawn_chips(flags: u32, chips: i32, have_desc: bool, make: impl FnOnce() -> bool, pos: [f32; 4], n: i32) -> Vec<Op> {
    if flags & NO_DROPS != 0 || !have_desc || chips >= CHIP_MAX || !make() {
        return Vec::new();
    }
    vec![Op::Push, Op::DropSetPos(pos), Op::DropVf20(n)]
}

/// Drop an item from a rate table. `roll` is `0x0094E140` (the description
/// found, and the sub index, −1 = none); `make` is `0x00954A90` and answers
/// the made drop's kind (`+0xC`). `p4` goes to `+0x80`.
/// Original: 0x00957480
pub fn drop_item(
    flags: u32,
    pos: [f32; 4],
    probe: Option<([f32; 4], u32)>,
    roll: impl FnOnce([f32; 4]) -> Option<i16>,
    make: impl FnOnce() -> Option<i32>,
    p4: u32,
) -> Vec<Op> {
    let mut v = Vec::new();
    if flags & NO_DROPS != 0 {
        return v;
    }
    let (pos, x64) = probe_pos(pos, probe);
    let Some(sub) = roll(pos) else { return v };
    v.push(Op::Se("core_se_sys_item_drop"));
    let Some(kind) = make() else { return v };
    v.extend([Op::DropX64(x64), Op::DropSetPos(pos), Op::DropVf14, Op::DropX80(p4), Op::DropVf24, Op::DropVf20(1)]);
    if sub != -1 {
        if kind == 8 {
            v.push(Op::DropSub(sub as u16));
        }
        if kind == 5 {
            v.push(Op::ColourKind(sub as u16 as u32));
        }
    }
    v.push(Op::Push);
    v
}

/// Drop viscera (`b == 1` → [`ID_VISCERA_MECA`], else [`ID_VISCERA`]) through
/// `0x00952A10`; `spawned` = that made a drop (a description was found and
/// the object made); `obj_cast` = its object resolves and casts to
/// `DAT_01B353C0`.
/// Original: 0x00957930
pub fn drop_viscera(pos: [f32; 4], b: i32, probe: Option<([f32; 4], u32)>, spawn: impl FnOnce(u32, [f32; 4]) -> bool, obj_cast: bool) -> Vec<Op> {
    let mut v = Vec::new();
    let (pos, x64) = probe_pos(pos, probe);
    let id = if b == 1 { ID_VISCERA_MECA } else { ID_VISCERA };
    if !spawn(id, pos) {
        return v;
    }
    v.extend([Op::Se("core_se_sys_item_drop"), Op::DropVf14, Op::DropX64(x64), Op::DropVf24, Op::DropXa0(b), Op::Push]);
    // DEVIATION: the exe writes through the cast result even when it is
    // null; the write and the call are skipped here.
    if obj_cast {
        v.push(Op::VisceraObjReset);
    }
    v
}

/// Drop collectable `id` row `sub` unless already collected
/// (`0x0094BBD0`); `spawn` is `0x00952B90` with the found description.
/// Original: 0x00957BD0
pub fn drop_collectable(
    c: &Collectibles,
    pos: [f32; 4],
    id: u32,
    sub: i8,
    probe: Option<([f32; 4], u32)>,
    have_desc: bool,
    spawn: impl FnOnce([f32; 4]) -> bool,
) -> Vec<Op> {
    let mut v = Vec::new();
    if c.has(id, sub as i32) {
        return v;
    }
    let (pos, x64) = probe_pos(pos, probe);
    if !have_desc {
        return v;
    }
    v.push(Op::Se("core_se_sys_item_drop"));
    if spawn(pos) {
        v.extend([Op::DropX64(x64), Op::DropVf14, Op::Push, Op::ColourKind(sub as i32 as u32)]);
    }
    v
}

/// An enemy's death drop by kind: 0 repair, 1 viscera, 2 one chip, 3..5
/// `rand_short` (`0x00DDE2D0`) chips in 1..2, 1..5, 10..20.
/// Original: 0x00AC5D00
pub fn death_drop(kind: i32, mut rand_short: impl FnMut(i32, i32) -> i32) -> Option<Op> {
    Some(match kind {
        0 => Op::DropItem(super::item_possession::ID_REPAIR),
        1 => Op::DropViscera(0),
        2 => Op::DropChips(1),
        3 => Op::DropChips(rand_short(1, 2)),
        4 => Op::DropChips(rand_short(1, 5)),
        5 => Op::DropChips(rand_short(10, 20)),
        _ => return None,
    })
}

/// What the enemy death step (`0x00ACCB40`) asks for after `0x00A96490`,
/// `+0x588`'s `+0xE4 = +0xB90`, `+0xF24 = 0`, `0x00A933E0`, `0x00A934C0`:
/// the death drop unless the phase is 0xF14 / 0xF10, then the HUD vfunc
/// `+0x3C(+0x120C)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeathOp {
    A96490,
    Set588E4(u32),
    ClearF24,
    A933e0,
    A934c0,
    /// [`death_drop`]`(+0x1120, this + 0x130)`.
    Drop(i32),
    HudVf3c(u32),
}

/// Original: 0x00ACCB40
pub fn enemy_death(has_588: bool, xb90: u32, phase: u32, drop_kind: i32, x120c: u32) -> Vec<DeathOp> {
    let mut v = vec![DeathOp::A96490];
    if has_588 {
        v.push(DeathOp::Set588E4(xb90));
    }
    v.extend([DeathOp::ClearF24, DeathOp::A933e0, DeathOp::A934c0]);
    if phase != 0xF14 && phase != 0xF10 {
        v.push(DeathOp::Drop(drop_kind));
    }
    v.push(DeathOp::HudVf3c(x120c));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(kind: i32, id: u32) -> Desc {
        Desc { kind, id, max: 9, ..Default::default() }
    }

    #[test]
    fn rate_tables() {
        let mut t = Vec::new();
        assert!(!acquire_table::<u32>(&mut t, 5, None, |_, _| {}));
        assert!(acquire_table(&mut t, 5, Some(5), |k, e| e.key = k));
        assert!(acquire_table(&mut t, 5, Some(5), |_, _| unreachable!()));
        assert!(acquire_table(&mut t, 7, Some(7), |k, e| {
            e.key = k;
            e.rows = Some(vec![[1, 2, 3]]);
        }));
        assert_eq!(t[0].refs, 2);
        assert!(release_table(&mut t, 7));
        assert_eq!(t.len(), 1);
        assert!(release_table(&mut t, 5));
        assert!(release_table(&mut t, 5));
        // index 0 is never freed
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].refs, 0);
        assert!(!release_table(&mut t, 9));
    }

    #[test]
    fn drop_list_evicts() {
        let mut l: Vec<StageDrop> = (0..DROP_LIST_MAX).map(|_| StageDrop::new(DropKind::Base, DropParams::default())).collect();
        l[0].flags |= F_COLLECTABLE;
        let mut d = StageDrop::new(DropKind::Base, DropParams::default());
        d.x90 = 7;
        assert!(matches!(push_drop(&mut l, d.clone()), PushResult::Evicted(_)));
        assert_eq!(l.len(), DROP_LIST_MAX);
        assert_eq!(l[0].flags & F_COLLECTABLE, F_COLLECTABLE);
        for x in l.iter_mut() {
            x.flags |= F_COLLECTABLE;
        }
        assert_eq!(push_drop(&mut l, d), PushResult::NotAdded);
    }

    #[test]
    fn factory_save_load() {
        assert_eq!(make_possession(desc(0xE, ID_HEAT_KNIFE)).kind, Kind::HeatKnife);
        assert_eq!(make_possession(desc(0xE, 1)).kind, Kind::Grenade);
        assert_eq!(make_possession(desc(2, 1)).kind, Kind::Cure);
        assert_eq!(make_possession(desc(3, 1)).kind, Kind::Base);
        let mut list = vec![make_possession(desc(5, 0x0D92_BB0F))];
        list[0].count = 3;
        let mut out = [7; 32];
        save_counts(&list, 0, &mut out);
        assert_eq!(out[9], 3);
        assert_eq!(out[0], -1);
        assert_eq!(out[11], 7);
        let mut l2 = Vec::new();
        let mut copy = [0; 32];
        load_and_copy(&mut l2, &out, &mut copy, 0, true, |id| Some(desc(5, id)), |p, n| p.count = n);
        assert_eq!(l2.len(), 1);
        assert_eq!(l2[0].count, 3);
        assert_eq!(copy, out);
        assert_eq!(save_range(9), 20..27);
    }

    #[test]
    fn give_and_can_drop() {
        let mut l = Vec::new();
        assert_eq!(give(&mut l, 4, |id| Some(desc(5, id))), Some(0));
        l[0].desc.d00 = 4;
        assert_eq!(give(&mut l, 4, |_| unreachable!()), Some(0));
        assert!(!can_drop(None));
        assert!(can_drop(Some(CanDropIn::default())));
        assert!(!can_drop(Some(CanDropIn { owner_x20: Some(1), obj_ids: None })));
        assert!(!can_drop(Some(CanDropIn { owner_x20: Some(0), obj_ids: Some([false, false, true, false]) })));
    }

    #[test]
    fn pick_ups() {
        let mut d = StageDrop::new(DropKind::Collectable, DropParams::default());
        d.flags |= F_COLLECTABLE;
        d.x90 = 2;
        d.x68 = 4;
        let mut c = Collectibles::default();
        let v = collectable_pick_up(&mut d, H_75D75FE5, &mut c, None);
        assert_eq!(v, vec![Op::Se("core_se_sys_item_get"), Op::Show(H_75D75FE5), Op::Hud(3, 1), Op::MarkTaken(4)]);
        let mut b = StageDrop::new(DropKind::Base, DropParams::default());
        b.x68 = 0;
        let s = P220 { phase: 0x220, ..Default::default() };
        let v = base_pick_up(&mut b, P220_ID, 0, None, false, s, true);
        assert_eq!(v[0], Op::Give(P220_ID));
        assert_eq!(v[2..4], [Op::SetFlag(0x57), Op::Event("P220_DANBO")]);
        assert_eq!(*v.last().unwrap(), Op::ClearEntry(0));
        assert!(base_pick_up(&mut b, 1, 0, Some(true), true, s, true).is_empty());
    }

    #[test]
    fn spawners() {
        assert!(spawn_chips(NO_DROPS, 0, true, || true, [0.0; 4], 1).is_empty());
        assert_eq!(spawn_chips(0, 0, true, || true, [0.0; 4], 3)[2], Op::DropVf20(3));
        let v = drop_item(0, [0.0; 4], Some(([1.0, 2.0, 3.0, 1.0], 9)), |_| Some(4), || Some(8), 0);
        assert_eq!(v[1], Op::DropX64(9));
        assert_eq!(v[2], Op::DropSetPos([1.0, 2.5, 3.0, 1.0]));
        assert!(v.contains(&Op::DropSub(4)));
        let v = drop_viscera([0.0; 4], 1, None, |id, _| id == ID_VISCERA_MECA, false);
        assert_eq!(v.last(), Some(&Op::Push));
        assert_eq!(death_drop(5, |a, b| a + b), Some(Op::DropChips(30)));
        assert_eq!(enemy_death(false, 0, 0xF10, 1, 2).len(), 5);
        let (val, call) = find_active(&[ActiveEntry { x1c: 3, flags: 0x210, x4c: 6 }]);
        assert_eq!((val, call), (0, Some(6)));
        let mut slot = None;
        let v = take_active(&[ActiveEntry { x1c: 1, flags: 0x1000, x4c: 0 }], &mut slot, Some([0.0; 4]), true);
        assert_eq!(v.len(), 3);
        let ch = Chip::alloc(1, 2);
        assert_eq!((ch.x90, ch.xac, ch.entities.capacity() >= 10), (1, 1.0, true));
    }
}
