//! The enemies' lock-on parts: the enemy manager's table of `cLockOnParts`
//! (`0x01BEB908` `+0x3C`, 0x70-byte records) that Raiden's lock-on and Blade
//! Mode read.
//!
//! From the exe:
//!
//! * a record is filled by `0x00C151F0` (owner, bone `+0x04`, offset `+0x20`
//!   in the bone's frame, flags `+0x08`, radius `+0x10`, reach `+0x18`,
//!   priority `+0x30`, enabled `+0x34`, sub id `+0x38`) and registered by
//!   `0x00C57830` (first free slot, flags | 1, id `+0x40`). `0x00C15270`
//!   sets flag 2 with `+0x3A` / `+0x3C`. The part's point is the bone's world
//!   matrix applied to the offset (`0x00C15010`; bone −1 = the root);
//! * the classes register in their startups: `Em0010` (`0x00B53390`), `Em0030`
//!   (`0x00B722B0`), `Em0020` (`0x004357E0`, not for the duel's Sam, see `Sam::lock_part`), `Em0200`
//!   (`0x00AF6E90`) and `Em020a` (`0x0054D190`) — `REGISTRATIONS`;
//! * `0x00C4D1A0(owner, v)` / `0x00C4D210(owner, sub, v)` switch `+0x34`
//!   (the soldier's death `0x00B32620` and vanish `0x00B346D0` pass 0); a
//!   part counts only while it is enabled and its owner alive with `+0x6EC`
//!   set (`0x00C26190`);
//! * queries: `0x00C58490` the best part in a direction (highest priority,
//!   then the smallest angle, within the radius `+0x10` + extra, else a
//!   second pass within the reach `+0x18` + extra; line of sight by the
//!   asker's vtable `+0x280`; the winner's owner is then handed to
//!   `0x00C4E8F0`, `screen_pick`, whose on-screen pick replaces it), `0x00C58180` the parts on screen, `0x00C58840` /
//!   `0x00C58B60` / `0x00C58E90` the parts with flag 4 / 8 / 0x10 within
//!   radius + extra and an angle (`0x00C58E90`, Blade Mode's Intercept
//!   `0x00BFF980`, also takes the on-screen ones), nearest first.
//!
//! DEVIATIONS (*inferred*): `+0x64` (a per-frame field the queries require)
//! and the owner's `+0x6EC` are taken as set; the angle `0x009F8C60` (a view
//! object's frame) is the world yaw from the asker; no R-00 class sets flag
//! 0x10 at registration (its setter was not found), so the Intercept query
//! finds nothing until one does.

use super::brain::Brain;
use super::Enemy;
use crate::anim::Animator;
use bevy::prelude::*;

/// Flag bits (`+0x08`).
pub mod flag {
    pub const ACTIVE: u32 = 1;
    /// `0x00C15270`: `+0x3A` / `+0x3C` set.
    pub const EXTRA: u32 = 2;
    /// Left out of the normal queries; `0x00C58840` asks for it.
    pub const SPECIAL: u32 = 4;
    /// `0x00C58B60`.
    pub const KIND8: u32 = 8;
    /// `0x00C58E90` (Blade Mode Intercept).
    pub const INTERCEPT: u32 = 0x10;
}

/// One registration (`0x00C151F0`'s arguments).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartDef {
    pub bone: i16,
    pub offset: Vec3,
    pub flags: u32,
    pub radius: f32,
    pub reach: f32,
    pub priority: i32,
    pub sub: i16,
    /// `0x00C15270` (`+0x3A`, `+0x3C`).
    pub extra: Option<(i16, f32)>,
}

const fn part(bone: i16, offset: Vec3, reach: f32, radius: f32, priority: i32, sub: i16) -> PartDef {
    PartDef { bone, offset, flags: 0, radius, reach, priority, sub, extra: None }
}

/// `Em0010` (`0x00B53390`): bone 3, reach 8, radius 1, priority 2.
pub const SOLDIER: [PartDef; 1] = [part(3, Vec3::ZERO, 8.0, 1.0, 2, 0)];
/// `Em0030` (`0x00B722B0`): bone 3 at (0, 0, −0.29), reach 30, radius 1,
/// priority 1.
pub const GEKKO: [PartDef; 1] = [part(3, Vec3::new(0.0, 0.0, -0.29), 30.0, 1.0, 1, 0)];
/// `Em0020` (`0x004357E0`, unless `DAT_01BEA090` bit 0x10): the root, reach
/// 100, radius 1, priority 0.
pub const SAM: [PartDef; 1] = [part(-1, Vec3::ZERO, 100.0, 1.0, 0, 0)];
/// `Em0200` (`0x00AF6E90`): bone 6 at (0, 0, 2.8) reach 200 radius 3
/// priority 2; bones `0x20` / `0x2B` reach 200 radius 1.5 priority 1 with
/// `0x00C15270(1, 9.0)`.
pub const RAY01: [PartDef; 3] = [
    part(6, Vec3::new(0.0, 0.0, 2.8), 200.0, 3.0, 2, 0),
    PartDef { bone: 0x20, offset: Vec3::ZERO, flags: flag::EXTRA, radius: 1.5, reach: 200.0, priority: 1, sub: 0, extra: Some((1, 9.0)) },
    PartDef { bone: 0x2B, offset: Vec3::ZERO, flags: flag::EXTRA, radius: 1.5, reach: 200.0, priority: 1, sub: 0, extra: Some((1, 9.0)) },
];
/// `Em020a` (`0x0054D190`): bone 6 at (0, 0, 2.8) reach 200 radius 3
/// priority 2, then the arms' bones `0x806..0x815` reach 50 radius 1
/// priority 2, sub id 1 (even bones) / 2 (odd).
pub fn ray02() -> Vec<PartDef> {
    let mut v = vec![part(6, Vec3::new(0.0, 0.0, 2.8), 200.0, 3.0, 2, 0)];
    for b in 0x806..=0x815i16 {
        v.push(part(b, Vec3::ZERO, 50.0, 1.0, 2, if b % 2 == 0 { 1 } else { 2 }));
    }
    v
}

/// The parts an enemy registers at its startup.
pub fn registrations(brain: &Brain) -> Vec<PartDef> {
    match brain {
        Brain::Soldier(_) => SOLDIER.to_vec(),
        Brain::Gekko(_) => GEKKO.to_vec(),
        // Registered at the startup unless the duel flag was set then.
        Brain::Sam(s) if s.lock_part.unwrap_or(!s.duel) => SAM.to_vec(),
        Brain::Sam(_) => Vec::new(),
        Brain::Ray(r) => match r.kind {
            super::ray::RayBody::Ray01 => RAY01.to_vec(),
            super::ray::RayBody::Ray02 => ray02(),
        },
    }
}

/// A live part this tick.
#[derive(Debug, Clone, Copy)]
pub struct LockOnPart {
    pub owner: Entity,
    pub def: PartDef,
    /// `+0x34`.
    pub enabled: bool,
    /// The owner is alive (`+0x4E4` = 0).
    pub alive: bool,
    /// The part's world point (`0x00C15010`).
    pub pos: Vec3,
}

impl LockOnPart {
    /// `0x00C26190`.
    pub fn usable(&self) -> bool {
        self.def.flags & flag::ACTIVE != 0 && self.enabled && self.alive
    }
}

/// The manager's parts, refreshed every tick after the enemies.
#[derive(Resource, Debug, Default)]
pub struct LockOnParts {
    pub parts: Vec<LockOnPart>,
}

pub(crate) fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    let d = to - from;
    d.x.atan2(d.z)
}

pub(crate) fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI
}

impl LockOnParts {
    /// Original: 0x00C58490 (the two passes; the caller applies the
    /// `0x00C4E8F0` pick, see `player::targeting::Ctx::best`)
    ///
    /// The best part for an asker at `from` looking along `yaw` within
    /// `half_angle`: the highest priority, then the smallest angle; the
    /// first pass (the code that runs first in the exe) takes the parts
    /// within the radius `+0x10` + `extra`, and only when it finds none the
    /// second takes those within the reach `+0x18` + `extra`; a part counts
    /// when `0x00C414C0` holds (active, `+0x64`, `0x00C26190`, not flag 4);
    /// `clear(from, part)` is the line-of-sight test (vtable `+0x280`).
    /// `exclude` = the asker.
    pub fn best(&self, from: Vec3, yaw: f32, half_angle: f32, extra: f32, exclude: Option<Entity>, clear: impl Fn(Vec3, Vec3) -> bool) -> Option<&LockOnPart> {
        for use_reach in [false, true] {
            let mut best: Option<(&LockOnPart, i32, f32)> = None;
            for p in &self.parts {
                if !p.usable() || p.def.flags & flag::SPECIAL != 0 || Some(p.owner) == exclude {
                    continue;
                }
                let r = if use_reach { p.def.reach } else { p.def.radius } + extra;
                if p.pos.distance_squared(from) >= r * r {
                    continue;
                }
                if best.is_some_and(|b| p.def.priority < b.1) {
                    continue;
                }
                let a = wrap(yaw_to(from, p.pos) - yaw).abs();
                let better = match best {
                    Some((_, prio, ang)) if p.def.priority <= prio => a < ang,
                    _ => a < half_angle,
                };
                if better && clear(from, p.pos) {
                    best = Some((p, p.def.priority, a));
                }
            }
            if let Some(b) = best {
                return Some(b.0);
            }
        }
        None
    }

    /// `0x00C58840` (`mask` = `flag::SPECIAL`), `0x00C58B60` (`KIND8`),
    /// `0x00C58E90` (`INTERCEPT`): the parts with `mask` within radius +
    /// `extra` and `half_angle` of `yaw` (or on screen, `on_screen`, for
    /// `0x00C58E90`), nearest first, one per owner. The owner `exclude` is
    /// left out.
    pub fn around(&self, mask: u32, from: Vec3, yaw: f32, half_angle: f32, extra: f32, exclude: Option<Entity>, on_screen: impl Fn(Vec3) -> bool) -> Vec<(f32, &LockOnPart)> {
        let mut out: Vec<(f32, &LockOnPart)> = Vec::new();
        for p in &self.parts {
            if !p.usable() || p.def.flags & mask == 0 || Some(p.owner) == exclude {
                continue;
            }
            let d2 = p.pos.distance_squared(from);
            let r = p.def.radius + extra;
            if d2 >= r * r {
                continue;
            }
            let a = wrap(yaw_to(from, p.pos) - yaw).abs();
            if a >= half_angle && !(mask == flag::INTERCEPT && on_screen(p.pos)) {
                continue;
            }
            match out.iter_mut().find(|o| o.1.owner == p.owner) {
                Some(o) if d2 < o.0 => *o = (d2, p),
                Some(_) => {}
                None => out.push((d2, p)),
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// `0x00C58180`: the parts on screen (`project` → pixels from the
    /// screen centre and depth) within the window (`half` pixels, at most
    /// half the screen) and a radius `0x016A6F08` from the centre, nearest
    /// the centre first. `radius2` is that constant (pixels²).
    pub fn on_screen(&self, exclude: Option<Entity>, half: Vec2, radius2: f32, project: impl Fn(Vec3) -> Option<(Vec2, f32)>) -> Vec<(f32, &LockOnPart)> {
        let mut out = Vec::new();
        for p in &self.parts {
            if !p.usable() || p.def.flags & flag::SPECIAL != 0 || Some(p.owner) == exclude {
                continue;
            }
            let Some((s, depth)) = project(p.pos) else { continue };
            if depth <= 1.0 || s.x.abs() >= half.x || s.y.abs() >= half.y {
                continue;
            }
            let d2 = s.length_squared();
            if d2 < radius2 {
                out.push((d2, p));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}

/// Fixed step, after the enemies moved: every enemy's registered parts at
/// their bones this tick.
pub fn update_parts(mut parts: ResMut<LockOnParts>, enemies: Query<(Entity, &Enemy, &Brain, Option<&Animator>, &Transform)>) {
    parts.parts.clear();
    for (e, enemy, brain, anim, tf) in &enemies {
        if !enemy.active {
            continue;
        }
        let root = tf.to_matrix();
        let alive = brain.alive();
        for def in registrations(brain) {
            let frame = if def.bone < 0 {
                Some(root)
            } else if let Brain::Ray(r) = brain {
                r.bone_world(def.bone)
            } else {
                anim.and_then(|a| a.bone_world(def.bone)).map(|m| root * m)
            };
            let Some(m) = frame else { continue };
            parts.parts.push(LockOnPart { owner: e, def: PartDef { flags: def.flags | flag::ACTIVE, ..def }, enabled: alive, alive, pos: m.transform_point3(def.offset) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(owner: u32, pos: Vec3, def: PartDef) -> LockOnPart {
        LockOnPart { owner: Entity::from_raw_u32(owner).unwrap(), def: PartDef { flags: def.flags | flag::ACTIVE, ..def }, enabled: true, alive: true, pos }
    }

    #[test]
    fn best_prefers_priority_then_angle() {
        let parts = LockOnParts {
            parts: vec![p(1, Vec3::new(0.0, 0.0, 5.0), SOLDIER[0]), p(2, Vec3::new(1.0, 0.0, 6.0), GEKKO[0]), p(3, Vec3::new(-0.5, 0.0, 4.0), SOLDIER[0])],
        };
        let b = parts.best(Vec3::ZERO, 0.0, 1.0, 0.0, None, |_, _| true).unwrap();
        assert_eq!(b.owner, Entity::from_raw_u32(1).unwrap());
        // Beyond the soldiers' reach (8 m): the Gekko (30 m).
        let far = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 9.0), SOLDIER[0]), p(2, Vec3::new(0.0, 0.0, 20.0), GEKKO[0])] };
        assert_eq!(far.best(Vec3::ZERO, 0.0, 1.0, 0.0, None, |_, _| true).unwrap().owner, Entity::from_raw_u32(2).unwrap());
        assert_eq!(ray02().len(), 17);
    }

    #[test]
    fn best_tries_the_radius_before_the_reach() {
        // 0x00C58490: a Gekko within its radius (1 m) + 5 m wins over a
        // higher-priority soldier that only its reach (8 m) + 5 m covers.
        let parts = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 10.0), SOLDIER[0]), p(2, Vec3::new(0.0, 0.0, 5.5), GEKKO[0])] };
        assert_eq!(parts.best(Vec3::ZERO, 0.0, 1.0, 5.0, None, |_, _| true).unwrap().owner, Entity::from_raw_u32(2).unwrap());
        // Nothing within a radius: the reach pass finds the soldier.
        let parts = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 10.0), SOLDIER[0])] };
        assert_eq!(parts.best(Vec3::ZERO, 0.0, 1.0, 5.0, None, |_, _| true).unwrap().owner, Entity::from_raw_u32(1).unwrap());
    }
}
