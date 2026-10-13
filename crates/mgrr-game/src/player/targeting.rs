//! Raiden's target handles *(exe)*: the lock-on toggle, the lock target, the
//! forced target and the attack target, all kept as handles to the enemies'
//! lock-on parts (`enemy::lockon`, the manager's `cLockOnParts`).
//!
//! The exe keeps them in `Pl0000`:
//!
//! | field | handle | what |
//! |---|---|---|
//! | `+0xE0C` | | lock-on on (toggled by a press of the `+0xE08` button, `0x00B93790`) |
//! | `+0x129C` / `+0x12A0` / `+0x12A4` | lock target | part, timer, keep flag |
//! | `+0x12A8` / `+0x12AC` / `+0x12B0` | forced target | set by grabs / events for 480 frames |
//! | `+0x1290` / `+0x1294` / `+0x1298` | attack target | refreshed every frame, 30 frames |
//! | `+0x12B4` / `+0x12B8` / `+0x12BC` | third handle | Blade Mode's (not used here) |
//! | `+0x1370` | grab target | read first by `0x00B7B180` (never set here) |
//!
//! A handle is `{part, timer, keep}`; `0x00B794F0` counts the timer down by
//! `+0x910` per frame unless `keep` is set and drops the handle when its part
//! stops being usable (`0x00C26190`).
//!
//! The per-frame upkeep is `0x00B85D20`: the timers, the attack target (the
//! best part of `0x00B85BE0(0)`, else the 45° / 12 m cone around the camera
//! yaw), the marker flags (`0x00C4D2F0` clears them, then lock `+0x50`,
//! forced `+0x54` and attack `+0x58` are set), and the lock-on upkeep
//! `0x00B856E0`. `Combat` (`combat.rs`) runs it once per tick.
//!
//! DEVIATIONS / *inferred*:
//!
//! * `Pl0000` vtable `+0x1D8` (the "wide" flag that opens the searches to
//!   180°) is the base class's field `+0x68C` that Raiden's attack inputs set
//!   with `vtable +0x1D4(1)`; here: Raiden is in an attack (`wide`).
//! * the line of sight of the searches (`vtable +0x280`) and the cast of
//!   `0x00C4D9A0` are the caller's closure (open in the game);
//! * `+0x910` (the frame step) is 1.0 per tick; `+0x11A4` (the freeze of the
//!   attack target's timer) is a flag the caller passes (none sets it yet);
//! * not ported: the target switch of `0x00B856E0` (a flick of the right
//!   stick, `0x00C57F00`: its sort `0x00C152E0` is undecoded), the lock-on
//!   manager's soft targets for Blade Mode, the second fallback of
//!   `0x00B7B380`.

use crate::enemy::lockon::{flag, LockOnPart, LockOnParts};
use bevy::prelude::*;

/// The stick counts as pushed past this squared length (`+0xD28`, 300²).
pub const PUSHED2: f32 = 90_000.0;
/// 46° (`DAT_0163B…`, 0.80285144): the normal search cone's half angle.
pub const CONE: f32 = 0.802_851_44;
/// 40° (0.6981317): Blade-less `0x00B85AE0` mode 1.
pub const CONE_NARROW: f32 = 0.698_131_7;
/// The half angle of a wide search.
pub const CONE_WIDE: f32 = std::f32::consts::PI;
/// 60° (1.0471976): how far the stick may be from a target before the
/// attack target is searched again.
pub const STICK_AWAY: f32 = 1.047_197_6;
/// 45° around the camera yaw (0.7853982): the fallback search of `0x00B85D20`.
pub const FALLBACK_CONE: f32 = std::f32::consts::FRAC_PI_4;
/// The fallback search's range.
pub const FALLBACK_RANGE: f32 = 12.0;
/// How long the attack target is kept without being refreshed.
pub const ATTACK_TIMER: f32 = 30.0;
/// How long a forced target lasts (`0x00B7B380`, `0x00B7EBA0`).
pub const FORCED_TIMER: f32 = 480.0;
/// The lock drops this far (m) beyond the part's reach (`0x00B856E0`: 15 + 5).
pub const LOCK_SLACK: f32 = 20.0;

/// A part as the handles hold it: its owner and its registration (the bone
/// and sub id; the exe keeps the manager's record address).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartKey {
    pub owner: Entity,
    pub bone: i16,
    pub sub: i16,
}

impl PartKey {
    pub fn of(p: &LockOnPart) -> Self {
        Self { owner: p.owner, bone: p.def.bone, sub: p.def.sub }
    }
}

/// One handle with its timer and keep flag (`0x00B794F0`'s object).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Handle {
    pub key: Option<PartKey>,
    pub timer: f32,
    pub keep: bool,
}

impl Handle {
    pub fn set(&mut self, key: PartKey, timer: f32, keep: bool) {
        *self = Self { key: Some(key), timer, keep };
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Original: 0x00B794F0 (handle upkeep) -- a handle whose part is no
    /// longer usable is cleared; else, unless `keep` or `freeze`, the timer
    /// loses `dt` and the handle is cleared when it goes below 0. True while
    /// the handle stays set.
    pub fn tick(&mut self, dt: f32, usable: bool, freeze: bool) -> bool {
        if self.key.is_none() {
            return false;
        }
        if !usable {
            self.clear();
            return false;
        }
        if !self.keep && !freeze {
            let left = self.timer - dt;
            self.timer = left;
            if left < 0.0 {
                self.clear();
                return false;
            }
        }
        true
    }
}

/// What Raiden's side gives the searches (`Pl0000`'s fields).
pub struct Ctx<'a> {
    pub parts: &'a LockOnParts,
    /// His position (`+0x40..+0x48`).
    pub pos: Vec3,
    /// His facing (`+0x94`).
    pub yaw: f32,
    /// The stick's squared length (`+0xD28`) and its yaw (`+0xD30`).
    pub stick_len2: f32,
    pub stick_yaw: f32,
    /// The camera's yaw (`+0xD34`).
    pub cam_yaw: f32,
    /// `vtable +0x1D8` (see the module doc).
    pub wide: bool,
    /// `+0x910`.
    pub dt: f32,
    /// `+0x11A4`: the attack target's timer stands still.
    pub freeze_attack: bool,
    /// `0x00C26190` for the owner (alive, in the game).
    pub usable: &'a dyn Fn(&LockOnPart) -> bool,
    /// The searches' line of sight (`vtable +0x280`).
    pub clear: &'a dyn Fn(Vec3, Vec3) -> bool,
}

impl<'a> Ctx<'a> {
    /// The yaw the searches look along: the stick's when pushed, else his own.
    pub fn aim_yaw(&self) -> f32 {
        if self.stick_len2 > PUSHED2 { self.stick_yaw } else { self.yaw }
    }

    pub fn pushed(&self) -> bool {
        self.stick_len2 > PUSHED2
    }

    /// A handle's part, if it is still there and usable.
    pub fn part(&self, key: Option<PartKey>) -> Option<&'a LockOnPart> {
        let key = key?;
        self.parts.parts.iter().find(|p| PartKey::of(p) == key && (self.usable)(p))
    }

    /// Original: 0x00C58490 asked as Raiden: the best part along `yaw`.
    pub fn best(&self, yaw: f32, half_angle: f32, range: f32) -> Option<&'a LockOnPart> {
        // `usable` is part of the part list's own filter; owners that are not
        // in the game are skipped by re-checking the winner's owner below.
        let parts = self.parts;
        let found = parts.best(self.pos, yaw, half_angle, range, None, |a, b| (self.clear)(a, b))?;
        (self.usable)(found).then_some(found)
    }

    /// Original: 0x00B85AE0 (input `0x4A`: pick a target) -- mode 1: 6 m /
    /// 40° (8 m / 180° when wide); mode 2: 10 m / 46°; else 10 m / 46° (180°
    /// when wide), along the stick (pushed) or his facing.
    pub fn pick_target(&self, mode: u32) -> Option<&'a LockOnPart> {
        let (range, angle) = match mode {
            1 if self.wide => (8.0, CONE_WIDE),
            1 => (6.0, CONE_NARROW),
            2 => (10.0, CONE),
            _ if self.wide => (10.0, CONE_WIDE),
            _ => (10.0, CONE),
        };
        self.best(self.aim_yaw(), angle, range)
    }

    /// Original: 0x00B85BE0 (the same search) -- mode 1: 5 m, mode 2: 10 m,
    /// both 46°; any other mode 10 m / 46° (180° when wide).
    pub fn search(&self, mode: u32) -> Option<&'a LockOnPart> {
        let (range, angle) = match mode {
            1 => (5.0, CONE),
            2 => (10.0, CONE),
            _ if self.wide => (10.0, CONE_WIDE),
            _ => (10.0, CONE),
        };
        self.best(self.aim_yaw(), angle, range)
    }
}

/// Wraps an angle to (−π, π] (`0x00DDBA30`).
fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let r = (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI;
    if r <= -std::f32::consts::PI { std::f32::consts::PI } else { r }
}

/// The marker flags the upkeep leaves on the parts (`+0x50`, `+0x54`,
/// `+0x58`; cleared by `0x00C4D2F0` every frame).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Marks {
    pub lock: Option<PartKey>,
    pub forced: Option<PartKey>,
    pub attack: Option<PartKey>,
}

/// Raiden's target state.
#[derive(Debug, Clone, Default)]
pub struct Targeting {
    /// `+0xE0C`.
    pub lock_on: bool,
    /// `+0x266C`: lock-on was on at the last upkeep.
    pub lock_flag: bool,
    /// `+0x129C`.
    pub lock: Handle,
    /// `+0x12A8`.
    pub forced: Handle,
    /// `+0x1290`.
    pub attack: Handle,
    /// `+0x1370`.
    pub grab: Option<PartKey>,
    pub marks: Marks,
}

/// Original: 0x00B93790 (the toggle part) -- a press of the `+0xE08` button
/// flips the lock-on (unless `DAT_01BEA094 & 0x400`); the press itself is
/// `+0xE10`.
pub fn toggle(lock_on: bool, pressed: bool, blocked: bool) -> (bool, bool) {
    if !blocked && pressed { (!lock_on, true) } else { (lock_on, false) }
}

impl Targeting {
    /// Original: 0x00B7B310 -- the lock target if its part is usable, else
    /// the forced one.
    pub fn current_lock<'a>(&self, ctx: &Ctx<'a>) -> Option<&'a LockOnPart> {
        ctx.part(self.lock.key).or_else(|| ctx.part(self.forced.key))
    }

    /// Original: 0x00B7B180 -- the part Raiden's attacks aim at: the grab
    /// target, else the forced one, else the attack target.
    pub fn attack_aim<'a>(&self, ctx: &Ctx<'a>) -> Option<&'a LockOnPart> {
        ctx.part(self.grab).or_else(|| ctx.part(self.forced.key)).or_else(|| ctx.part(self.attack.key))
    }

    /// Original: 0x00B7B380 (pick-up search) -- the nearest part of `owner`
    /// to `at` becomes the forced target for 480 frames. With
    /// `needs_priority` a part of priority below 1 does not count.
    pub fn force_target(&mut self, ctx: &Ctx, owner: Entity, at: Vec3, needs_priority: bool) -> bool {
        match nearest_part_of(ctx.parts, owner, at, &ctx.usable) {
            Some(p) if !(p.def.priority < 1 && needs_priority) && p.def.flags & flag::ACTIVE != 0 && p.enabled => {
                self.forced.set(PartKey::of(p), FORCED_TIMER, false);
                true
            }
            _ => false,
        }
    }

    /// Original: 0x00B7EBA0 (pick-up search 2) -- as `force_target` around
    /// Raiden's own position; whatever the result, the keep flag of the lock
    /// is set, the lock target becomes the forced one and lock-on turns on.
    pub fn lock_onto(&mut self, ctx: &Ctx, owner: Entity) {
        if let Some(p) = nearest_part_of(ctx.parts, owner, ctx.pos, &ctx.usable) {
            if p.def.flags & flag::ACTIVE != 0 && p.enabled {
                self.forced.set(PartKey::of(p), FORCED_TIMER, false);
            }
        }
        self.lock = Handle { key: self.forced.key, timer: self.lock.timer, keep: true };
        self.lock_on = true;
    }

    /// Original: 0x00B86010 (attack target), called as an attack starts --
    /// with the lock target (when `use_lock`) or the forced one set, the
    /// attack target stays unless the pushed stick is more than 60° off it;
    /// then, like with no such target, the parts along the stick / facing are
    /// searched (10 m, 46°, 180° when wide) and the best becomes the attack
    /// target for 30 frames.
    pub fn choose_attack_target(&mut self, ctx: &Ctx, use_lock: bool) {
        let anchor = if use_lock { ctx.part(self.lock.key) } else { None }.or_else(|| ctx.part(self.forced.key));
        let off_stick = |p: &LockOnPart| {
            let d = p.pos - ctx.pos;
            wrap(d.x.atan2(d.z) - ctx.stick_yaw).abs() > STICK_AWAY && ctx.pushed()
        };
        let search = match anchor {
            Some(p) => off_stick(p),
            None => match ctx.part(self.attack.key) {
                Some(p) => off_stick(p),
                None => true,
            },
        };
        if search {
            let angle = if ctx.wide { CONE_WIDE } else { CONE };
            if let Some(found) = ctx.best(ctx.aim_yaw(), angle, 10.0) {
                self.attack.set(PartKey::of(found), ATTACK_TIMER, false);
            }
        }
    }

    /// Original: 0x00B85D20 (the upkeep, once per frame) -- see the module
    /// doc. `lock_pressed` is this frame's press of the lock button,
    /// `blocked` is `DAT_01BEA094 & 0x400`, `neighbour` the target switch
    /// (`0x00C57F00`: the part left / right of the lock target on screen,
    /// asked after a right-stick flick), none when not ported.
    pub fn update(&mut self, ctx: &Ctx, lock_pressed: bool, blocked: bool, neighbour: Option<PartKey>) {
        let usable = |h: &Handle| h.key.is_some_and(|_| ctx.part(h.key).is_some());
        let u = usable(&self.attack);
        self.attack.tick(ctx.dt, u, ctx.freeze_attack);
        let u = usable(&self.forced);
        self.forced.tick(ctx.dt, u, false);
        let u = usable(&self.lock);
        self.lock.tick(ctx.dt, u, false);

        // The attack target: the best of the 46° search, else the cone
        // around the camera.
        let found = ctx.search(0).or_else(|| ctx.best(ctx.cam_yaw, FALLBACK_CONE, FALLBACK_RANGE));
        let cur = ctx.part(self.attack.key);
        match (cur, found) {
            (Some(c), Some(f)) if PartKey::of(c) == PartKey::of(f) => self.attack.set(PartKey::of(f), ATTACK_TIMER, false),
            (None, Some(f)) => self.attack.set(PartKey::of(f), ATTACK_TIMER, false),
            _ => {}
        }

        self.lock_upkeep(ctx, lock_pressed, blocked, neighbour);

        self.marks = Marks { lock: self.lock.key, forced: self.forced.key, attack: self.attack.key };
    }

    /// Original: 0x00B856E0 (lock-on target upkeep).
    fn lock_upkeep(&mut self, ctx: &Ctx, pressed: bool, blocked: bool, neighbour: Option<PartKey>) {
        if self.lock_on && ctx.part(self.lock.key).is_some() && !blocked {
            if let Some(n) = neighbour {
                self.lock.set(n, self.lock.timer, true);
            }
        }
        self.lock_flag = false;
        if !self.lock_on {
            self.lock.clear();
            return;
        }
        self.lock_flag = true;
        if !pressed {
            if let Some(held) = ctx.part(self.lock.key) {
                let reach = self.current_lock(ctx).map_or(f32::INFINITY, |p| p.def.reach + LOCK_SLACK);
                if held.pos.distance_squared(ctx.pos) < reach * reach {
                    return;
                }
                self.lock.clear();
            }
            self.lock_on = false;
        } else if let Some(f) = ctx.part(self.forced.key) {
            self.lock.set(PartKey::of(f), self.lock.timer, true);
            self.forced.clear();
        } else if let Some(a) = ctx.part(self.attack.key) {
            self.lock.set(PartKey::of(a), self.lock.timer, true);
        } else {
            self.lock_on = false;
        }
    }
}

/// Original: 0x00C4E710 -- the part of `owner` nearest to `at` within 500 m
/// (the registered ones that are usable and not special).
pub fn nearest_part_of<'a>(parts: &'a LockOnParts, owner: Entity, at: Vec3, usable: &dyn Fn(&LockOnPart) -> bool) -> Option<&'a LockOnPart> {
    parts
        .parts
        .iter()
        .filter(|p| p.owner == owner && p.def.flags & flag::ACTIVE != 0 && p.def.flags & flag::SPECIAL == 0 && usable(p))
        .map(|p| (p.pos.distance_squared(at), p))
        .filter(|(d, _)| *d < 250_000.0)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
}

/// Original: 0x00C4DF80 (the nearest part within `radius` for the light
/// attack opener) -- from Raiden's position + 0.8 m, the usable non-special
/// parts of other owners within `radius` whose cast ("Xcombo", layer 6) is
/// not blocked by something other than Raiden. `preferred(owner)` is the
/// owner's `vtable +0x1F4` (meaning not decoded): the nearest preferred part
/// wins, else the nearest part.
pub fn nearest_in_radius<'a>(
    parts: &'a LockOnParts,
    from: Vec3,
    radius: f32,
    usable: &dyn Fn(&LockOnPart) -> bool,
    blocked: &dyn Fn(Vec3, Vec3) -> bool,
    preferred: &dyn Fn(Entity) -> bool,
) -> Option<&'a LockOnPart> {
    let origin = from + Vec3::Y * 0.8;
    let mut best_pref: Option<(&LockOnPart, f32)> = None;
    let mut best_any: Option<(&LockOnPart, f32)> = None;
    for p in &parts.parts {
        if p.def.flags & flag::ACTIVE == 0 || p.def.flags & flag::SPECIAL != 0 || !usable(p) {
            continue;
        }
        let d = p.pos.distance_squared(origin);
        if d >= radius * radius || blocked(origin, p.pos) {
            continue;
        }
        if preferred(p.owner) && best_pref.is_none_or(|b| d < b.1) {
            best_pref = Some((p, d));
        }
        if best_any.is_none_or(|b| d < b.1) {
            best_any = Some((p, d));
        }
    }
    best_pref.or(best_any).map(|b| b.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy::lockon::PartDef;

    fn ent(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    fn part(owner: u32, pos: Vec3, priority: i32) -> LockOnPart {
        let e = ent(owner);
        LockOnPart {
            owner: e,
            def: PartDef { bone: 3, offset: Vec3::ZERO, flags: flag::ACTIVE, radius: 1.0, reach: 8.0, priority, sub: 0, extra: None },
            enabled: true,
            alive: true,
            pos,
        }
    }

    fn parts(v: Vec<LockOnPart>) -> LockOnParts {
        LockOnParts { parts: v }
    }

    fn ctx<'a>(p: &'a LockOnParts, usable: &'a dyn Fn(&LockOnPart) -> bool, clear: &'a dyn Fn(Vec3, Vec3) -> bool) -> Ctx<'a> {
        Ctx { parts: p, pos: Vec3::ZERO, yaw: 0.0, stick_len2: 0.0, stick_yaw: 0.0, cam_yaw: 0.0, wide: false, dt: 1.0, freeze_attack: false, usable, clear }
    }

    #[test]
    fn handle_timer_and_keep() {
        let k = PartKey { owner: ent(1), bone: 3, sub: 0 };
        let mut h = Handle::default();
        assert!(!h.tick(1.0, true, false));
        h.set(k, 2.0, false);
        assert!(h.tick(1.0, true, false));
        assert!(h.tick(1.0, true, false)); // 0.0 is not below 0
        assert!(!h.tick(1.0, true, false)); // -1 < 0
        assert_eq!(h.key, None);
        h.set(k, 0.0, true);
        for _ in 0..10 {
            assert!(h.tick(1.0, true, false));
        }
        h.set(k, 1.0, false);
        assert!(h.tick(1.0, true, true)); // frozen
        assert_eq!(h.timer, 1.0);
        assert!(!h.tick(1.0, false, false)); // not usable
        assert_eq!(h.key, None);
    }

    #[test]
    fn toggle_flips_on_press_only() {
        assert_eq!(toggle(false, true, false), (true, true));
        assert_eq!(toggle(true, true, false), (false, true));
        assert_eq!(toggle(true, false, false), (true, false));
        assert_eq!(toggle(false, true, true), (false, false));
    }

    #[test]
    fn search_ranges_follow_the_modes() {
        let ps = parts(vec![part(1, Vec3::new(0.0, 0.0, 5.5), 1)]);
        let (u, c) = (|_: &LockOnPart| true, |_: Vec3, _: Vec3| true);
        let mut x = ctx(&ps, &u, &c);
        // The part's reach is 8 m + the search range: in every mode.
        assert!(x.search(1).is_some());
        // Behind: only a wide search sees it.
        let behind = parts(vec![part(1, Vec3::new(0.5, 0.0, -5.0), 1)]);
        x.parts = &behind;
        assert!(x.search(0).is_none());
        assert!(x.pick_target(1).is_none());
        x.wide = true;
        assert!(x.search(0).is_some());
        assert!(x.pick_target(1).is_some());
        // Mode 2 ignores the wide flag.
        assert!(x.pick_target(2).is_none());
    }

    #[test]
    fn upkeep_picks_the_attack_target_and_the_lock_takes_it() {
        let ps = parts(vec![part(1, Vec3::new(0.0, 0.0, 3.0), 2), part(2, Vec3::new(4.0, 0.0, 3.0), 1)]);
        let (u, c) = (|_: &LockOnPart| true, |_: Vec3, _: Vec3| true);
        let x = ctx(&ps, &u, &c);
        let mut t = Targeting::default();
        t.update(&x, false, false, None);
        assert_eq!(t.attack.key.map(|k| k.owner), Some(ent(1))); // the higher priority
        assert_eq!(t.attack.timer, ATTACK_TIMER);
        // Press the lock button: lock-on goes on and takes the attack target.
        let (on, pressed) = toggle(t.lock_on, true, false);
        t.lock_on = on;
        t.update(&x, pressed, false, None);
        assert!(t.lock_on && t.lock_flag);
        assert_eq!(t.lock.key, t.attack.key);
        assert!(t.lock.keep);
        assert_eq!(t.marks.lock, t.attack.key);
        // Released: it stays while the part is in reach + 20 m.
        t.update(&x, false, false, None);
        assert!(t.lock_on);
        // Far away: drops.
        let far = parts(vec![part(1, Vec3::new(0.0, 0.0, 40.0), 2)]);
        let xf = ctx(&far, &u, &c);
        t.update(&xf, false, false, None);
        assert!(!t.lock_on);
        assert_eq!(t.lock.key, None);
    }

    #[test]
    fn lock_with_nothing_to_take_turns_off() {
        let ps = parts(vec![]);
        let (u, c) = (|_: &LockOnPart| true, |_: Vec3, _: Vec3| true);
        let x = ctx(&ps, &u, &c);
        let mut t = Targeting::default();
        t.lock_on = true;
        t.update(&x, true, false, None);
        assert!(!t.lock_on);
    }

    #[test]
    fn a_forced_target_goes_first() {
        let ps = parts(vec![part(1, Vec3::new(0.0, 0.0, 3.0), 2), part(2, Vec3::new(0.0, 0.0, 6.0), 1)]);
        let (u, c) = (|_: &LockOnPart| true, |_: Vec3, _: Vec3| true);
        let x = ctx(&ps, &u, &c);
        let mut t = Targeting::default();
        assert!(t.force_target(&x, ent(2), Vec3::ZERO, true));
        assert_eq!(t.forced.timer, FORCED_TIMER);
        assert_eq!(t.attack_aim(&x).map(|p| p.owner), Some(ent(2)));
        t.lock_on = true;
        t.update(&x, true, false, None);
        assert_eq!(t.lock.key.map(|k| k.owner), Some(ent(2)));
        assert_eq!(t.forced.key, None);
        // The priority gate: owner 3's part has priority 0.
        let mut z = parts(vec![part(3, Vec3::new(0.0, 0.0, 2.0), 0)]);
        z.parts[0].def.priority = 0;
        let xz = ctx(&z, &u, &c);
        assert!(!t.force_target(&xz, ent(3), Vec3::ZERO, true));
        assert!(t.force_target(&xz, ent(3), Vec3::ZERO, false));
    }

    #[test]
    fn the_attack_target_is_searched_again_toward_a_pushed_stick() {
        let ps = parts(vec![part(1, Vec3::new(0.0, 0.0, 3.0), 1), part(2, Vec3::new(3.0, 0.0, 0.0), 1)]);
        let (u, c) = (|_: &LockOnPart| true, |_: Vec3, _: Vec3| true);
        let mut x = ctx(&ps, &u, &c);
        let mut t = Targeting::default();
        t.update(&x, false, false, None);
        let first = t.attack.key.map(|k| k.owner);
        assert_eq!(first, Some(ent(1)));
        // The stick points 90° to the right: the attack target switches.
        x.stick_len2 = 1_000_000.0;
        x.stick_yaw = std::f32::consts::FRAC_PI_2;
        t.choose_attack_target(&x, true);
        assert_eq!(t.attack.key.map(|k| k.owner), Some(ent(2)));
        // The stick still toward it (within 60°): unchanged.
        t.choose_attack_target(&x, true);
        assert_eq!(t.attack.key.map(|k| k.owner), Some(ent(2)));
    }

    #[test]
    fn nearest_part_queries() {
        let ps = parts(vec![part(1, Vec3::new(0.0, 0.0, 3.0), 1), part(1, Vec3::new(0.0, 0.0, 1.0), 1), part(2, Vec3::new(0.0, 0.0, 0.5), 1)]);
        let u = |_: &LockOnPart| true;
        let n = nearest_part_of(&ps, ent(1), Vec3::ZERO, &u).unwrap();
        assert_eq!(n.pos.z, 1.0);
        let free = |_: Vec3, _: Vec3| false;
        let r = nearest_in_radius(&ps, Vec3::ZERO, 2.0, &u, &free, &|_| false).unwrap();
        assert_eq!(r.owner, ent(2));
        let pref = nearest_in_radius(&ps, Vec3::ZERO, 2.0, &u, &free, &|e| e == ent(1)).unwrap();
        assert_eq!(pref.owner, ent(1));
        let all_blocked = |_: Vec3, _: Vec3| true;
        assert!(nearest_in_radius(&ps, Vec3::ZERO, 20.0, &u, &all_blocked, &|_| false).is_none());
    }
}
