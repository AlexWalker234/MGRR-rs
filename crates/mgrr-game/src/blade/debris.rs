//! The debris manager (`docs/blademode.md` "The debris manager"): what
//! happens to an enemy's cut pieces after the cut.
//!
//! The exe keeps 12 owner slots (0xB0 bytes) of `DebrisHandleList` nodes
//! (0x28 bytes). A cut enemy registers itself and its pieces under its
//! owner id (`0x00942E00` / `0x00941A90`; stage objects' pieces are not
//! registered: `0x00A964F0` adds only enemy-body sources). The first handle
//! sets the slot up: the class's `DebrisExplodeParameter` unit
//! (`0x0093E4F0`), the wait timer `waitFrame`; later handles add `addFrame`
//! up to `waitFrame`.
//!
//! * Blade Mode's end (`0x009408B0`, from Zangeki execute `0x00BD2570`):
//!   every piece of every slot — a slot without parameters, or with
//!   `selfExplode` 0, explodes its pieces at once (`0x005D9490`); else a
//!   piece of at most `weightThreshold` mass gets a 5 s life (it fades
//!   out), a heavier one is queued to explode, each with an order number
//!   and a delay of `selfExplodeInterval` + rand × `selfExplodeAddInterval`
//!   frames.
//! * Each frame (`0x00943400`): a slot with parameters counts its wait down
//!   (1 a frame; in Blade Mode at the world rate, held while `waitZangeki`)
//!   and then queues its pieces the same way (`0x0093F4B0`, *inferred*: its
//!   caller is in a block Ghidra drops from `0x00941F50`); the queued piece
//!   with the lowest order counts its delay down and explodes at 0
//!   (`0x00941F50` / `0x009423C0`, the explosion `0x0093EFC0`) and is
//!   deleted; with `selfExplode`, unqueued heavy pieces farther than
//!   `searchRange` from the slot's centre are queued too (`0x0093EB30`).
//!   A slot without parameters (`0x0093ED00`) deletes its handles 60 frames
//!   after the cut, outside Blade Mode, only while one of them is of type
//!   `0x01BE9C78` (parent `0x01BE9C24`); a piece's type chain
//!   (`0x01B35300` → `0x01BE9C20` → `0x01B7B380`, set by the initialisers
//!   `0x014AA250` / `0x014AFFD0`) does not include it, so a slot of pieces
//!   is never deleted there: its pieces explode on their own timer.
//!
//! The parameters (`core.dat` `debrisExplodeParameter.bxm`, `0x00943B10`)
//! are 22 units; the manager loads one resource per class of the list at
//! `0x018865B8` (`0x00943DC0`) and picks a class's unit by its index in that
//! list (`0x00943E80`) — R-00's soldiers (`Em0010`) are not in it, so their
//! pieces explode when Blade Mode ends.
//!
//! The explosion (`0x005D9490`) is an attribute request on the piece's
//! object with **call id `0x400`** (request `+0x2C`, through `0x009EC4B0`):
//! `EffectAttr.bxm` call 1024 gives `EM0010` its own pack's EST 7, the Gekko
//! and the other listed classes core 129, and an unlisted object (`EM0142`)
//! the `_All` entry of kind 2: no effect. Then the class's notice
//! (`0x00C206D0` vfunc +8). Neither posts a sound, so none is played here.
//! A spot-clear piece (`0x005D93F0`: its call-`0x400` entry has no `Flag`
//! bit 30, or there is none) also gets its own timer at birth
//! (`0x005DF3A0`): it explodes at 3.0 + 0.1 × rand(0..10) seconds of age
//! and is deleted 7 s later (`0x005DDA00`). `Em0010` and unlisted objects
//! (the flagged `_All`) have none.
//! DEVIATION (*inferred*): the piece masses come from Rapier (density 400).

use super::pieces::Piece;
use super::physics::PiecePhysics;
use super::TimeScale;
use crate::game::GameVfs;
use crate::player::PlayerStatus;
use bevy::prelude::*;
use mgrr_formats::bxm::Bxm;
use mgrr_formats::dat::Dat;

/// The classes with a `DebrisExplodeParameter` resource, in the order of
/// the list at `0x018865B8` (unit k = class k).
pub const DEBRIS_CLASSES: [&str; 22] = [
    "Em0030", "Em0033", "Em0035", "Em0060", "Em0070", "Em0071", "Em0100", "Em0180", "Em0181", "Em0182", "Em0190", "Em0220", "Bm0226", "em0120", "bm0301", "bm030e", "bm030f", "bm00ed", "bm0171",
    "bm00ee", "bm00e6", "bm00e7",
];

/// Slots of the manager.
pub const SLOTS: usize = 12;
/// Life given to light pieces at Blade Mode's end (`0x005D84F0(5.0)`).
pub const LIGHT_LIFE: f32 = 5.0;
/// Frames before a slot without parameters deletes its pieces (`0x0093ED00`).
pub const NO_PARAM_FRAMES: f32 = 60.0;
/// The call id of a piece's explosion request (`0x005D9490`: `+0x2C`).
pub const EXPLOSION_CALL: u32 = 0x400;

/// One `DebrisExplodeParameter` unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DebrisUnit {
    pub wait_frame: f32,
    pub add_frame: f32,
    pub slow_zangeki: bool,
    pub wait_zangeki: bool,
    pub search_range: f32,
    pub self_explode: bool,
    pub weight_threshold: f32,
    pub interval: f32,
    pub add_interval: f32,
}

/// `core.dat` `debrisExplodeParameter.bxm` (`0x00944030` / `0x00943B10`).
#[derive(Resource, Debug, Clone, Default)]
pub struct DebrisParams {
    pub units: Vec<(i32, DebrisUnit)>,
}

impl DebrisParams {
    pub fn parse(bytes: &[u8]) -> Option<DebrisParams> {
        let bxm = Bxm::parse(bytes).ok()?;
        let root = bxm.root.find("debrisExplodeParameter")?;
        let mut units = Vec::new();
        for u in root.children_named("unit") {
            let f = |n: &str| u.child_text(n).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0);
            let id = u.child_text("id").and_then(|s| s.trim().parse().ok()).unwrap_or(-1);
            units.push((
                id,
                DebrisUnit {
                    wait_frame: f("waitFrame"),
                    add_frame: f("addFrame"),
                    slow_zangeki: f("slowZangeki") != 0.0,
                    wait_zangeki: f("waitZangeki") != 0.0,
                    search_range: f("searchRange"),
                    self_explode: f("selfExplode") != 0.0,
                    weight_threshold: f("weightThreshold"),
                    interval: f("selfExplodeInterval"),
                    add_interval: f("selfExplodeAddInterval"),
                },
            ));
        }
        Some(DebrisParams { units })
    }

    /// The unit of a class (`0x00943E80` → `0x00944300`: the unit with that
    /// id, else the first), `None` for classes without a resource.
    pub fn for_class(&self, class: &str) -> Option<DebrisUnit> {
        let k = DEBRIS_CLASSES.iter().position(|c| c.eq_ignore_ascii_case(class))? as i32;
        self.units.iter().find(|(id, _)| *id == k).or(self.units.first()).map(|(_, u)| *u)
    }
}

/// A piece the debris manager owns: its enemy (the owner id) and class.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct DebrisHandle {
    pub owner: u64,
    pub class: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Handle {
    entity: Entity,
    /// Queued (`+8`).
    queued: bool,
    /// Done (`+0x14`): a light piece left to its life, or exploded.
    done: bool,
    /// Queued to explode (`+0x18`).
    heavy: bool,
    order: i32,
    /// Frames (`+0xC`).
    delay: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct Slot {
    owner: u64,
    params: Option<DebrisUnit>,
    /// The wait (`+0x18`).
    wait: f32,
    triggered: bool,
    order: i32,
    /// `0x0093ED00`'s frame counter.
    idle: f32,
    centre: Vec3,
    handles: Vec<Handle>,
}

/// A piece's own explosion timer (`0x005DF3A0` / `0x005DDA00`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SelfExplode {
    /// Age at which it explodes (`+0x900`).
    pub at: f32,
    /// Exploded (`+0x8FC`).
    pub done: bool,
}

/// Fixed part of the self-explode delay (`0x005DF3A0`).
pub const SELF_EXPLODE_BASE: f32 = 3.0;
/// Seconds after the explosion before the piece is deleted (`0x005DDA00`).
pub const SELF_EXPLODE_LINGER: f32 = 7.0;

impl SelfExplode {
    /// Original: 0x005DF3A0 — a spot-clear piece (no `Flag` bit 30 on its
    /// call-`0x400` `EffectAttr` entry, `0x005D93F0`) explodes at
    /// 3.0 + 0.1 × rand(0..10) seconds of age.
    pub fn new(roll: u32) -> Self {
        Self { at: SELF_EXPLODE_BASE + (roll % 10) as f32 * 0.1, done: false }
    }

    /// Original: 0x005DDA00 — (explode now, delete now) at `age`.
    pub fn step(&mut self, age: f32) -> (bool, bool) {
        let explode = !self.done && age >= self.at;
        if explode {
            self.done = true;
        }
        (explode, age > self.at + SELF_EXPLODE_LINGER)
    }
}

/// `0x005DDE10`'s early-explosion age (1/6 s).
pub const EARLY_AGE: f32 = 1.0 / 6.0;
/// `0x005DDE10`: the class whose timed pieces may explode early.
pub const EARLY_CLASS: u32 = 0x30330;
/// `0x005DDE10`: the soldier bodies whose in-world pieces (`+0x880`) also
/// run `0x005DCDE0` (*unresolved*, not ported).
pub const SOLDIER_DEBRIS: [u32; 3] = [0x20010, 0x20140, 0x20030];

/// Original: 0x005DDE10 (BehaviorDebrisObject update, after the base
/// update `0x005DDA00`): a piece of class `0x30330` with its timer on
/// (`+0x890`), older than 1/6 s (`+0x884`), with `+0x7B4` set and
/// `0x00916970()` = 0 (`gate_clear`; *unresolved*) re-aims its explosion
/// to `age + 0.1 × r` (`r` = `0x00DDE300(0, 1)`, a random in 0..1).
pub fn early_explode_at(class: u32, timer_on: bool, age: f32, f7b4: bool, gate_clear: bool, r: f32) -> Option<f32> {
    (timer_on && age > EARLY_AGE && class == EARLY_CLASS && f7b4 && gate_clear).then(|| r * 0.1 + age)
}

/// What the manager does to a piece this frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DebrisAction {
    Explode(Entity),
    /// Light piece: its remaining life (seconds).
    Life(Entity, f32),
    Delete(Entity),
}

/// The 12 slots (`DebrisHandleList`).
#[derive(Resource, Debug, Default)]
pub struct DebrisManager {
    slots: Vec<Slot>,
    seed: u32,
}

impl DebrisManager {
    fn roll(&mut self) -> u32 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (self.seed >> 16) & 0x7FFF
    }

    /// A random in 0..=1 (`0x00DDE300(0, 1)`'s role).
    pub fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        ((self.seed >> 8) & 0xFFFF) as f32 / 65_535.0
    }

    /// `0x00942E00` / `0x00941A90`: a piece of `owner`; false when the 12
    /// slots are taken. A new slot's centre starts at `centre`: the added
    /// object's position (`0x0093E110` casts it to the debris class; a
    /// debris takes the mean of its mesh parts' translations, `0x005D9B40`,
    /// any other object its `+0x40`).
    pub fn add(&mut self, owner: u64, params: Option<DebrisUnit>, entity: Entity, centre: Vec3) -> bool {
        self.add_handle(owner, params, entity, centre).is_some()
    }

    /// Original: 0x00941A90 (addHandle) — as [`Self::add`]; on success the
    /// objects of the slot's handles (the new one included), whose age
    /// `+0x884` the exe then sets to 0 when they are debris with neither the
    /// fade started (`+0x944`) nor a set life (`+0x89C`): the caller filters.
    /// Not ported: the slot's `+0x80` = 30 and `+0x00` = 0 (no reader traced),
    /// `+0x08` = 300 when `0x00D466F0()` holds, and the re-pick of the
    /// parameters when the caller's flag is set and the class changed.
    pub fn add_handle(&mut self, owner: u64, params: Option<DebrisUnit>, entity: Entity, centre: Vec3) -> Option<Vec<Entity>> {
        let slot = match self.slots.iter().position(|s| s.owner == owner) {
            Some(i) => i,
            None if self.slots.len() < SLOTS => {
                let wait = params.map_or(0.0, |p| p.wait_frame);
                self.slots.push(Slot { owner, params, wait, triggered: false, order: -1, idle: 0.0, centre, handles: Vec::new() });
                self.slots.len() - 1
            }
            None => {
                warn!("DebrisHandleList:addHandle() no blank, failure.");
                return None;
            }
        };
        let s = &mut self.slots[slot];
        if !s.handles.is_empty() {
            if let Some(p) = s.params {
                s.wait = (s.wait + p.add_frame).min(p.wait_frame);
            }
        }
        s.handles.push(Handle { entity, queued: false, done: false, heavy: false, order: 0, delay: 0.0 });
        Some(s.handles.iter().map(|h| h.entity).collect())
    }

    /// Original: 0x009432A0 (the live handles of `owner`'s slot, at most
    /// `cap`): handles whose object is gone are skipped and not counted.
    pub fn handles_of(&self, owner: u64, cap: usize, alive: &dyn Fn(Entity) -> bool) -> Vec<Entity> {
        let mut out = Vec::new();
        for s in self.slots.iter().filter(|s| s.owner == owner) {
            for h in &s.handles {
                if alive(h.entity) && out.len() < cap {
                    out.push(h.entity);
                }
            }
        }
        out
    }

    /// Original: 0x00941570 / 0x00941600 (a field of every object of class
    /// `0x01BE9C78` in `owner`'s slot: `+0xBFC` / `+0xC00` = the value;
    /// callers: the Zandatsu gut `0x00C5F540`, `0x00AE11F0`, the datsu
    /// registration `0x00C5ABE0`). Returns the objects to set. A slot holds
    /// pieces only (their type chain lacks `0x01BE9C78`), so in the port
    /// the list is empty unless `is_class` says otherwise.
    pub fn class_objects_of(&self, owner: u64, is_class: &dyn Fn(Entity) -> bool) -> Vec<Entity> {
        self.slots.iter().filter(|s| s.owner == owner).flat_map(|s| s.handles.iter().map(|h| h.entity)).filter(|e| is_class(*e)).collect()
    }

    /// Queues a slot's pieces (`0x009408B0` per slot, `0x0093F4B0`): without
    /// parameters or `selfExplode` they explode now.
    fn queue_slot(&mut self, k: usize, mass: &dyn Fn(Entity) -> f32, out: &mut Vec<DebrisAction>) {
        let params = self.slots[k].params;
        let rands: Vec<f32> = (0..self.slots[k].handles.len()).map(|_| self.rand()).collect();
        let s = &mut self.slots[k];
        for (h, r) in s.handles.iter_mut().zip(rands) {
            if h.done {
                continue;
            }
            match params.filter(|p| p.self_explode) {
                None => {
                    h.done = true;
                    out.push(DebrisAction::Explode(h.entity));
                }
                Some(p) => {
                    if h.queued {
                        continue;
                    }
                    h.queued = true;
                    s.order += 1;
                    h.order = s.order;
                    h.delay = r * p.add_interval + p.interval;
                    if mass(h.entity) <= p.weight_threshold {
                        h.done = true;
                        out.push(DebrisAction::Life(h.entity, LIGHT_LIFE));
                    } else {
                        h.heavy = true;
                    }
                }
            }
        }
    }

    /// `0x009408B0`: Blade Mode ended.
    pub fn blade_end(&mut self, mass: &dyn Fn(Entity) -> f32) -> Vec<DebrisAction> {
        let mut out = Vec::new();
        for k in 0..self.slots.len() {
            self.queue_slot(k, mass, &mut out);
        }
        out
    }

    /// `0x00943400`, one frame. `in_blade`: Raiden in Blade Mode; `rate`:
    /// the world's time rate; `alive` / `pos` / `mass` describe the pieces.
    pub fn update(&mut self, in_blade: bool, rate: f32, alive: &dyn Fn(Entity) -> bool, pos: &dyn Fn(Entity) -> Option<Vec3>, mass: &dyn Fn(Entity) -> f32) -> Vec<DebrisAction> {
        let mut out = Vec::new();
        // `0x00941E50`: drop handles of pieces gone, free empty slots.
        for s in &mut self.slots {
            s.handles.retain(|h| alive(h.entity));
        }
        self.slots.retain(|s| !s.handles.is_empty());
        for k in 0..self.slots.len() {
            let Some(p) = self.slots[k].params else {
                // `0x0093ED00`: the counter only runs while the slot holds an
                // object of type `0x01BE9C78`; a piece (`0x01B35300` →
                // `0x01BE9C20` → `0x01B7B380`) is not one, so a slot of
                // pieces resets it and its pieces live on to their own
                // explosion (`0x005DDA00`). The port's slots hold only pieces.
                let s = &mut self.slots[k];
                if in_blade {
                    continue;
                }
                let has_object = false;
                if !has_object {
                    s.idle = 0.0;
                    continue;
                }
                s.idle += 1.0;
                if s.idle > NO_PARAM_FRAMES {
                    out.extend(s.handles.iter().map(|h| DebrisAction::Delete(h.entity)));
                    s.handles.clear();
                }
                continue;
            };
            // `0x009422F0`: the centre of the pieces near the old centre.
            {
                let s = &mut self.slots[k];
                let near: Vec<Vec3> = s.handles.iter().filter(|h| !h.queued).filter_map(|h| pos(h.entity)).filter(|q| s.centre == Vec3::ZERO || q.distance(s.centre) <= p.search_range).collect();
                if !near.is_empty() {
                    s.centre = near.iter().sum::<Vec3>() / near.len() as f32;
                }
            }
            // The step of a wait or a delay (`0x00941F50`): 1 a frame, the
            // world rate in Blade Mode; held at 1 while `waitZangeki`.
            let step = |t: &mut f32| {
                if in_blade {
                    *t -= rate;
                    if p.wait_zangeki && *t < 0.0 {
                        *t = 1.0;
                    }
                } else {
                    *t -= 1.0;
                }
            };
            if !self.slots[k].triggered {
                step(&mut self.slots[k].wait);
                if self.slots[k].wait < 0.0 {
                    self.slots[k].triggered = true;
                    self.queue_slot(k, mass, &mut out);
                }
            }
            // `0x0093EB30`: far heavy pieces join the queue.
            if p.self_explode {
                let rands: Vec<f32> = (0..self.slots[k].handles.len()).map(|_| self.rand()).collect();
                let s = &mut self.slots[k];
                let centre = s.centre;
                for (h, r) in s.handles.iter_mut().zip(rands) {
                    if !h.queued && !h.done && pos(h.entity).is_some_and(|q| q.distance(centre) > p.search_range) && mass(h.entity) > p.weight_threshold {
                        h.queued = true;
                        h.heavy = true;
                        s.order += 1;
                        h.order = s.order;
                        h.delay = r * p.add_interval + p.interval;
                    }
                }
            }
            // `0x009423C0`: the first queued heavy piece explodes after its delay.
            let s = &mut self.slots[k];
            if let Some(h) = s.handles.iter_mut().filter(|h| h.queued && h.heavy && !h.done).min_by_key(|h| h.order) {
                step(&mut h.delay);
                if h.delay < 0.0 {
                    h.done = true;
                    out.push(DebrisAction::Explode(h.entity));
                }
            }
        }
        out
    }
}

/// Loads the parameters.
pub fn load_params(vfs: &GameVfs) -> DebrisParams {
    let p = vfs.read("core.dat").ok().and_then(|b| Dat::parse(&b).ok().and_then(|d| d.get("debrisExplodeParameter.bxm").and_then(DebrisParams::parse)));
    if p.is_none() {
        warn!("debrisExplodeParameter.bxm not read");
    }
    p.unwrap_or_default()
}

/// Original: 0x0093E4F0 (the parameter id remap). Enemy ids (0x009F93B0: `em`)
/// swap their variant digit by phase group, then a few ids share another's unit.
fn param_class(class: &str, phase: u32) -> String {
    use crate::phase_order::{in_group_c, in_group_c_or_d, in_group_d};
    let mut c = class.to_ascii_lowercase();
    if c.starts_with("em") && c.len() == 6 {
        let d = c.as_bytes()[2];
        let nd = if in_group_c(phase) {
            match d { b'c' => b'0', b'd' => b'1', x => x }
        } else if in_group_d(phase) {
            match d { b'8' => b'0', b'9' => b'1', x => x }
        } else {
            d
        };
        c.replace_range(2..3, &(nd as char).to_string());
    }
    if in_group_c_or_d(phase) && (c == "em0080" || c == "em0081") {
        c = "em0030".into();
    }
    if matches!(c.as_str(), "wp0370" | "wp0371" | "wp0372") {
        c = "em0220".into();
    }
    if in_group_d(phase) && c == "sd6036" {
        c = "sd0226".into();
    }
    c
}

/// Fixed step: registers new pieces, Blade Mode's end, the slots' frame.
#[allow(clippy::too_many_arguments)]
pub fn debris_tick(
    mut commands: Commands,
    mut manager: ResMut<DebrisManager>,
    params: Option<Res<DebrisParams>>,
    stage: Option<Res<crate::stage::StageInfo>>,
    added: Query<(Entity, &DebrisHandle), Added<DebrisHandle>>,
    mut pieces: Query<(&mut Piece, &Transform)>,
    handles: Query<&DebrisHandle>,
    mut timers: Query<(Entity, &mut SelfExplode)>,
    status: Res<PlayerStatus>,
    time: Res<TimeScale>,
    mut physics: Option<ResMut<PiecePhysics>>,
    mut fx: Option<ResMut<crate::fx::Effects>>,
    mut was_blade: Local<bool>,
) {
    for (e, h) in &added {
        let phase = stage.as_ref().and_then(|s| s.desc.phase.as_deref()).and_then(mgrr_stage::costume::phase_number).unwrap_or(0);
        let unit = params.as_ref().and_then(|p| p.for_class(&param_class(&h.class, phase)));
        // `0x0093E110` / `0x005D9B40`: a piece's one mesh part is at its
        // transform.
        let centre = pieces.get(e).map_or(Vec3::ZERO, |(_, t)| t.translation);
        if let Some(slot) = manager.add_handle(h.owner, unit, e, centre) {
            // `0x00941A90`: the slot's debris restart their clocks unless
            // fading (`+0x944`) or with a set life (`+0x89C`).
            for o in slot {
                if let Ok((mut p, _)) = pieces.get_mut(o) {
                    let fading = !timers.contains(o) && p.age > p.life - super::pieces::DEBRIS_FADE;
                    if !p.life_set && !fading {
                        p.age = 0.0;
                    }
                }
            }
        }
        let spot_clear = fx.as_ref().and_then(|f| f.attrs.as_ref()).is_none_or(|a| !a.flag_bit30(EXPLOSION_CALL, None, &h.class));
        if spot_clear {
            let t = SelfExplode::new(manager.roll());
            commands.entity(e).insert(t);
        }
    }
    let explode_at = |fx: &mut Option<ResMut<crate::fx::Effects>>, class: &str, p: &Piece, t: &Transform| {
        if let Some(fx) = fx.as_mut() {
            let centre = t.to_matrix().transform_point3((p.bounds.0 + p.bounds.1) * 0.5);
            fx.attr_effect(EXPLOSION_CALL, None, class, Mat4::from_translation(centre));
        }
    };
    for (e, mut timer) in &mut timers {
        let Ok((p, t)) = pieces.get(e) else { continue };
        let (explode, delete) = timer.step(p.age);
        if let (true, Ok(h)) = (explode, handles.get(e)) {
            explode_at(&mut fx, &h.class, p, t);
        }
        if delete {
            if let Some(ph) = physics.as_mut() {
                ph.remove_piece(p.body);
            }
            commands.entity(e).despawn();
        }
    }
    let in_blade = status.blade.is_some();
    let mass = |e: Entity| pieces.get(e).ok().and_then(|(p, _)| physics.as_ref().map(|ph| ph.mass(p.body))).unwrap_or(0.0);
    let mut actions = Vec::new();
    if *was_blade && !in_blade {
        actions = manager.blade_end(&mass);
    }
    *was_blade = in_blade;
    let alive = |e: Entity| pieces.contains(e);
    let pos = |e: Entity| pieces.get(e).ok().map(|(p, t)| t.to_matrix().transform_point3((p.bounds.0 + p.bounds.1) * 0.5));
    actions.extend(manager.update(in_blade, time.world, &alive, &pos, &mass));
    for a in actions {
        match a {
            DebrisAction::Life(e, life) => {
                if let Ok((mut p, _)) = pieces.get_mut(e) {
                    p.set_life(life);
                }
            }
            DebrisAction::Explode(e) => {
                // Original: 0x005D9490 — the effect fires now and +0x8FC is set,
                // but the piece is not deleted: with +0x890 set, 0x005DDA00
                // deletes it once its age passes +0x900 + 7 s.
                let Ok((p, t)) = pieces.get(e) else { continue };
                if let Ok(h) = handles.get(e) {
                    explode_at(&mut fx, &h.class, p, t);
                }
                if let Ok((_, mut timer)) = timers.get_mut(e) {
                    timer.done = true;
                } else {
                    // Inferred: +0x900 is only written for spot-clear pieces
                    // (0x005DF3A0); others keep the constructor's 0.
                    commands.entity(e).insert(SelfExplode { at: 0.0, done: true });
                }
            }
            DebrisAction::Delete(e) => {
                // Original: 0x009FDDE0 (0x0093ED00's idle delete).
                let Ok((p, _)) = pieces.get(e) else { continue };
                if let Some(ph) = physics.as_mut() {
                    ph.remove_piece(p.body);
                }
                commands.entity(e).despawn();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_class_remaps_by_phase_group() {
        assert_eq!(param_class("Emc030", 0xC10), "em0030");
        assert_eq!(param_class("em9130", 0xD10), "em1130");
        assert_eq!(param_class("em9130", 0x100), "em9130");
        assert_eq!(param_class("wp0371", 0x100), "em0220");
        assert_eq!(param_class("sd6036", 0xD10), "sd0226");
        assert_eq!(param_class("em0080", 0xC10), "em0030");
        assert_eq!(param_class("em0080", 0x100), "em0080");
    }

    #[test]
    fn early_explosion() {
        assert_eq!(early_explode_at(EARLY_CLASS, true, 0.5, true, true, 0.5), Some(0.55));
        assert_eq!(early_explode_at(EARLY_CLASS, true, EARLY_AGE, true, true, 0.5), None);
        assert_eq!(early_explode_at(0x20010, true, 0.5, true, true, 0.5), None);
        assert_eq!(early_explode_at(EARLY_CLASS, false, 0.5, true, true, 0.5), None);
    }

    #[test]
    fn owner_handle_scans() {
        let mut m = DebrisManager::default();
        let (a, b, c) = (Entity::from_bits(1 << 32 | 1), Entity::from_bits(1 << 32 | 2), Entity::from_bits(1 << 32 | 3));
        m.add(7, None, a, Vec3::ZERO);
        m.add(7, None, b, Vec3::ZERO);
        m.add(8, None, c, Vec3::ZERO);
        assert_eq!(m.handles_of(7, 4, &|_| true), vec![a, b]);
        assert_eq!(m.handles_of(7, 1, &|_| true), vec![a]);
        assert_eq!(m.handles_of(7, 4, &|e| e != a), vec![b]);
        assert!(m.class_objects_of(7, &|_| false).is_empty());
        assert_eq!(m.class_objects_of(8, &|_| true), vec![c]);
    }

    #[test]
    fn add_handle_lists_the_slot() {
        let mut m = DebrisManager::default();
        let (a, b, c) = (Entity::from_bits(1 << 32 | 1), Entity::from_bits(1 << 32 | 2), Entity::from_bits(1 << 32 | 3));
        assert_eq!(m.add_handle(7, None, a, Vec3::ZERO), Some(vec![a]));
        assert_eq!(m.add_handle(8, None, c, Vec3::ZERO), Some(vec![c]));
        assert_eq!(m.add_handle(7, None, b, Vec3::ZERO), Some(vec![a, b]));
        for k in 0..10 {
            assert!(m.add(100 + k, None, a, Vec3::ZERO));
        }
        assert_eq!(m.add_handle(200, None, a, Vec3::ZERO), None);
    }

    #[test]
    fn self_explode_timer() {
        let mut t = SelfExplode::new(13);
        assert!((t.at - 3.3).abs() < 1e-6);
        assert_eq!(t.step(3.2), (false, false));
        assert_eq!(t.step(3.3), (true, false));
        assert_eq!(t.step(5.0), (false, false));
        assert_eq!(t.step(10.31), (false, true));
    }

    fn unit() -> DebrisUnit {
        DebrisUnit { wait_frame: 80.0, add_frame: 30.0, slow_zangeki: true, wait_zangeki: true, search_range: 10.0, self_explode: true, weight_threshold: 1.0, interval: 30.0, add_interval: 30.0 }
    }

    #[test]
    fn soldiers_have_no_parameters_and_explode_at_blade_end() {
        let p = DebrisParams { units: vec![(0, unit())] };
        assert!(p.for_class("em0010").is_none());
        assert!(p.for_class("em0030").is_some());
        let mut m = DebrisManager::default();
        let (a, b) = (Entity::from_bits(1 << 32 | 1), Entity::from_bits(1 << 32 | 2));
        m.add(7, None, a, Vec3::ZERO);
        m.add(7, None, b, Vec3::ZERO);
        // In Blade Mode nothing happens.
        let none = m.update(true, 0.4, &|_| true, &|_| Some(Vec3::ZERO), &|_| 5.0);
        assert!(none.is_empty());
        let out = m.blade_end(&|_| 5.0);
        assert_eq!(out, vec![DebrisAction::Explode(a), DebrisAction::Explode(b)]);
    }

    #[test]
    fn parameters_queue_heavy_pieces_in_order() {
        let mut m = DebrisManager::default();
        let (a, b, c) = (Entity::from_bits(1 << 32 | 1), Entity::from_bits(1 << 32 | 2), Entity::from_bits(1 << 32 | 3));
        for e in [a, b, c] {
            m.add(3, Some(unit()), e, Vec3::ZERO);
        }
        let mass = |e: Entity| if e == b { 0.5 } else { 5.0 };
        let out = m.blade_end(&mass);
        // The light piece gets 5 s; the heavy ones wait for their delays.
        assert_eq!(out, vec![DebrisAction::Life(b, LIGHT_LIFE)]);
        let mut exploded = Vec::new();
        for _ in 0..200 {
            for x in m.update(false, 1.0, &|_| true, &|_| Some(Vec3::ZERO), &mass) {
                if let DebrisAction::Explode(e) = x {
                    exploded.push(e);
                }
            }
        }
        assert_eq!(exploded, vec![a, c]);
    }
}
