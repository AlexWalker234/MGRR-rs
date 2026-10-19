//! More queries on the enemy manager's lock-on parts (`0x01BEB908`, records
//! at `+0x3C`, count `+0x44`, lock flag `+0x30`): owners, the parts near a
//! point, the dive-kill target, an owner's parts and the screen pick.
//!
//! The list's lock flag (`+0x30`, set once the critical section exists) is
//! always set in the port: [`LockOnParts`] exists from startup.

use super::lockon::{flag, LockOnPart, LockOnParts};
use bevy::prelude::*;

/// What a "LockCheck" ray hit: the owners of the two hit objects
/// (`None` = not an entity).
pub type RayHit = [Option<Entity>; 2];

/// Raiden's side of [`LockOnParts::dive_kill`].
#[derive(Debug, Clone, Copy)]
pub struct DiveFrom {
    pub pos: Vec3,
    pub rotation: Quat,
    /// `0x00A8D230`'s point.
    pub point: Vec3,
}

impl LockOnParts {
    /// Original: 0x00C4D900
    ///
    /// Up to 16 distinct owners in record order (the active bit is not
    /// checked).
    pub fn owners(&self) -> Vec<Entity> {
        let mut out = Vec::new();
        for p in &self.parts {
            if out.len() >= 16 {
                break;
            }
            if !out.contains(&p.owner) {
                out.push(p.owner);
            }
        }
        out
    }

    /// Original: 0x00C4DBF0
    ///
    /// How many parts near `pos` see it: for each active, usable, non-special
    /// part not owned by `exclude` with dist² < (radius `+0x10` + `extra`)²,
    /// the "LockCheck" ray from `pos` to the part counts 1 when it hits
    /// nothing, else 1 for each hit object owned by the part's owner.
    /// `exclude` = none gives 0.
    pub fn seen_from(&self, pos: Vec3, exclude: Option<Entity>, extra: f32, usable: &dyn Fn(&LockOnPart) -> bool, ray: &mut dyn FnMut(Vec3, Vec3) -> Option<RayHit>) -> u32 {
        let Some(exclude) = exclude else { return 0 };
        let mut n = 0;
        for p in &self.parts {
            if p.def.flags & flag::ACTIVE == 0 || !usable(p) || p.def.flags & flag::SPECIAL != 0 || p.owner == exclude {
                continue;
            }
            let r = p.def.radius + extra;
            if p.pos.distance_squared(pos) >= r * r {
                continue;
            }
            match ray(pos, p.pos) {
                None => n += 1,
                Some(hit) => n += hit.iter().filter(|o| **o == Some(p.owner)).count() as u32,
            }
        }
        n
    }

    /// Original: 0x00C4E230
    ///
    /// The dive-kill target: the active, usable, non-special part (not of
    /// `exclude`) closest to Raiden on the ground plane within `range`, whose
    /// owner is alive and accepts it (`vt+0x13C`, `accepts`) and stands lower
    /// than the start point by more than `vt+0x148` (`drop`). The start is
    /// `0x00A8D230`'s point + Raiden's rotation · (0, 1, 1.2); three 0.5 m
    /// sphere sweeps on layer 6 must all miss (`sweep(from, delta)` = hit):
    /// "AHEAD" from Raiden to the start, "DOWN" from the start to the part
    /// and "HEAD" from the part up 4 m.
    pub fn dive_kill(
        &self,
        exclude: Option<Entity>,
        range: f32,
        raiden: Option<DiveFrom>,
        usable: &dyn Fn(&LockOnPart) -> bool,
        accepts: &dyn Fn(Entity) -> bool,
        owner_y: &dyn Fn(Entity) -> f32,
        drop: &dyn Fn(Entity) -> f32,
        sweep: &mut dyn FnMut(Vec3, Vec3) -> bool,
    ) -> Option<&LockOnPart> {
        let exclude = exclude?;
        let r = raiden?;
        let start = r.point + r.rotation * Vec3::new(0.0, 1.0, 1.2);
        let mut best = range * range;
        let mut pick = None;
        for p in &self.parts {
            if p.def.flags & flag::ACTIVE == 0 || !usable(p) || p.def.flags & flag::SPECIAL != 0 || p.owner == exclude {
                continue;
            }
            let d = Vec2::new(p.pos.x - r.pos.x, p.pos.z - r.pos.z).length_squared();
            if !p.alive || !accepts(p.owner) || d >= best || owner_y(p.owner) >= start.y - drop(p.owner) {
                continue;
            }
            if sweep(r.pos, start - r.pos) || sweep(start, p.pos - start) || sweep(p.pos, Vec3::new(0.0, 4.0, 0.0)) {
                continue;
            }
            best = d;
            pick = Some(p);
        }
        pick
    }

    /// Original: 0x00C4E880
    ///
    /// The owner's active parts, at most `cap`.
    pub fn parts_of(&self, owner: Entity, cap: usize) -> Vec<&LockOnPart> {
        self.parts.iter().filter(|p| p.def.flags & flag::ACTIVE != 0 && p.owner == owner).take(cap).collect()
    }

    /// Original: 0x00C4E8F0
    ///
    /// The owner's part to lock from `point` on screen. `project` gives the
    /// offset from the screen centre and the depth; a part is on screen when
    /// depth > 1 and |offset| < `half` on both axes. With one record, that
    /// record when the owner matches. Else every active, enabled part of the
    /// owner gets a mark (on screen); no mark = none. The pick is the usable,
    /// non-special on-screen part with the highest priority (`+0x30`, plus
    /// the extra `+0x3A` within its radius `+0x3C`), nearer winning ties and
    /// a marked higher priority winning outright. Returns the pick's index
    /// and the marks (`+0xE`).
    pub fn screen_pick(&self, point: Vec3, owner: Entity, half: Vec2, usable: &dyn Fn(&LockOnPart) -> bool, project: &dyn Fn(Vec3) -> Option<(Vec2, f32)>) -> (Option<usize>, Vec<bool>) {
        let mut marks = vec![false; self.parts.len()];
        if self.parts.len() == 1 {
            return (if self.parts[0].owner == owner { Some(0) } else { None }, marks);
        }
        let inside = |p: &LockOnPart| match project(p.pos) {
            Some((s, depth)) => depth > 1.0 && s.x.abs() < half.x && s.y.abs() < half.y,
            None => false,
        };
        let mut any = false;
        for (i, p) in self.parts.iter().enumerate() {
            if p.def.flags & flag::ACTIVE != 0 && p.enabled && p.owner == owner {
                marks[i] = inside(p);
                any |= marks[i];
            }
        }
        if !any {
            return (None, marks);
        }
        let (mut best_prio, mut best_d) = (-1, 1.0e6_f32);
        let mut pick = None;
        for (i, p) in self.parts.iter().enumerate() {
            if p.def.flags & flag::ACTIVE == 0 || !usable(p) || p.def.flags & flag::SPECIAL != 0 || p.owner != owner || !inside(p) {
                continue;
            }
            let mut prio = p.def.priority;
            let d = p.pos.distance_squared(point);
            if let Some((add, r)) = p.def.extra {
                if d < r * r {
                    prio += add as i32;
                }
            }
            if prio >= best_prio && (d < best_d || (prio > best_prio && marks[i])) {
                best_prio = prio;
                best_d = d;
                pick = Some(i);
            }
        }
        (pick, marks)
    }

    /// Original: 0x00C4EC80
    ///
    /// The last active part with the `+0x50` handler, else the last active
    /// one with the `+0x54` handler.
    pub fn handler_part(&self, has50: &dyn Fn(&LockOnPart) -> bool, has54: &dyn Fn(&LockOnPart) -> bool) -> Option<usize> {
        let last = |f: &dyn Fn(&LockOnPart) -> bool| self.parts.iter().rposition(|p| p.def.flags & flag::ACTIVE != 0 && f(p));
        last(has50).or_else(|| last(has54))
    }

    /// Original: 0x00C4D100
    ///
    /// Drops `owner`'s registered parts (those with a slot, `+0x60` ≠ −1).
    ///
    /// DEVIATION: the exe clears each record in place (handle, bone −1,
    /// flags, `+0x34`, `+0x38`) and frees its slot; the port removes the
    /// parts, which the other queries never see either way.
    pub fn remove_owner(&mut self, owner: Entity) {
        self.parts.retain(|p| p.owner != owner);
    }

    /// Original: 0x00C4D470
    ///
    /// `owner`'s first active part.
    pub fn first_of(&self, owner: Entity) -> Option<usize> {
        self.parts.iter().position(|p| p.def.flags & flag::ACTIVE != 0 && p.owner == owner)
    }

    fn near_yaw<'a>(&'a self, src: Option<(Entity, Vec3)>, yaw: f32, max_angle: f32, extra: f32, usable: &'a dyn Fn(&LockOnPart) -> bool) -> impl Iterator<Item = usize> + 'a {
        let src = src.into_iter().next();
        self.parts.iter().enumerate().filter_map(move |(i, p)| {
            let (se, sp) = src?;
            let f = p.def.flags;
            let r = p.def.radius + extra;
            let ok = f & flag::ACTIVE != 0
                && usable(p)
                && f & flag::SPECIAL == 0
                && p.owner != se
                && p.def.priority > -2
                && p.pos.distance_squared(sp) < r * r
                && super::lockon::wrap(super::lockon::yaw_to(sp, p.pos) - yaw).abs() <= max_angle;
            ok.then_some(i)
        })
    }

    /// Original: 0x00C4D5F0
    ///
    /// Hands `out` every active, usable, non-special part of another owner
    /// (priority > −2) within its radius + `extra` of `src` and within
    /// `max_angle` of `yaw`; true when any did. `src` = the asker and its
    /// position (none = false).
    pub fn near_in_yaw(&self, src: Option<(Entity, Vec3)>, yaw: f32, max_angle: f32, extra: f32, usable: &dyn Fn(&LockOnPart) -> bool, out: &mut dyn FnMut(usize)) -> bool {
        let mut any = false;
        for i in self.near_yaw(src, yaw, max_angle, extra, usable) {
            out(i);
            any = true;
        }
        any
    }

    /// Original: 0x00C4D770
    ///
    /// [`Self::near_in_yaw`] into a fixed pool (`0x00C4ADD0`): `out` is
    /// emptied, then filled up to `cap`; true when any part matched.
    pub fn near_in_yaw_pool(&self, src: Option<(Entity, Vec3)>, yaw: f32, max_angle: f32, extra: f32, usable: &dyn Fn(&LockOnPart) -> bool, out: &mut Vec<usize>, cap: usize) -> bool {
        if src.is_none() {
            return false;
        }
        out.clear();
        let mut any = false;
        for i in self.near_yaw(src, yaw, max_angle, extra, usable) {
            if out.len() < cap {
                out.push(i);
            }
            any = true;
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::super::lockon::{PartDef, GEKKO, SOLDIER};
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    fn p(owner: u32, pos: Vec3, def: PartDef) -> LockOnPart {
        let mut def = def;
        def.flags |= flag::ACTIVE;
        LockOnPart { owner: e(owner), def, enabled: true, alive: true, pos }
    }

    #[test]
    fn owners_and_seen() {
        let l = LockOnParts { parts: vec![p(1, Vec3::ZERO, SOLDIER[0]), p(2, Vec3::X, GEKKO[0]), p(1, Vec3::Z, SOLDIER[0])] };
        assert_eq!(l.owners(), vec![e(1), e(2)]);
        assert_eq!(l.parts_of(e(1), 8).len(), 2);
        let u = |p: &LockOnPart| p.usable();
        // Radius 1 + 0.5: parts at 0 and X are near (0.5, 0, 0); Z is too.
        let n = l.seen_from(Vec3::new(0.5, 0.0, 0.0), Some(e(9)), 0.5, &u, &mut |_, _| None);
        assert_eq!(n, 3);
        let n = l.seen_from(Vec3::new(0.5, 0.0, 0.0), Some(e(9)), 0.5, &u, &mut |_, to| if to == Vec3::X { Some([Some(e(2)), Some(e(2))]) } else { Some([None, None]) });
        assert_eq!(n, 2);
        assert_eq!(l.seen_from(Vec3::ZERO, None, 0.5, &u, &mut |_, _| None), 0);
    }

    #[test]
    fn screen_pick_prefers_priority() {
        let l = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 5.0), SOLDIER[0]), p(1, Vec3::new(0.0, 0.0, 3.0), GEKKO[0])] };
        let proj = |v: Vec3| Some((Vec2::new(v.x, 0.0), v.z));
        let (pick, marks) = l.screen_pick(Vec3::ZERO, e(1), Vec2::splat(1.0), &|p: &LockOnPart| p.usable(), &proj);
        // Soldier priority 2 beats the Gekko's 1 though farther.
        assert_eq!(pick, Some(0));
        assert_eq!(marks, vec![true, true]);
        let off = |_: Vec3| Some((Vec2::splat(5.0), 3.0));
        assert_eq!(l.screen_pick(Vec3::ZERO, e(1), Vec2::splat(1.0), &|p: &LockOnPart| p.usable(), &off).0, None);
        assert_eq!(l.handler_part(&|_| false, &|_| true), Some(1));
    }

    #[test]
    fn dive_kill_needs_lower_owner_and_clear_sweeps() {
        let l = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 3.0), SOLDIER[0]), p(2, Vec3::new(0.0, 0.0, 6.0), SOLDIER[0])] };
        let r = DiveFrom { pos: Vec3::new(0.0, 10.0, 0.0), rotation: Quat::IDENTITY, point: Vec3::new(0.0, 10.0, 0.0) };
        let u = |p: &LockOnPart| p.usable();
        let got = l.dive_kill(Some(e(9)), 10.0, Some(r), &u, &|_| true, &|_| 0.0, &|_| 2.0, &mut |_, _| false).unwrap();
        assert_eq!(got.owner, e(1));
        // Blocked "DOWN" to the nearer part: the farther one.
        let got = l.dive_kill(Some(e(9)), 10.0, Some(r), &u, &|_| true, &|_| 0.0, &|_| 2.0, &mut |from, d| from.y == 11.0 && d.z < 2.5 && d.z > 0.0).unwrap();
        assert_eq!(got.owner, e(2));
        // Owner not low enough.
        assert!(l.dive_kill(Some(e(9)), 10.0, Some(r), &u, &|_| true, &|_| 10.0, &|_| 2.0, &mut |_, _| false).is_none());
    }

    #[test]
    fn owner_parts_and_yaw_queries() {
        let mut l = LockOnParts { parts: vec![p(1, Vec3::new(0.0, 0.0, 1.0), SOLDIER[0]), p(2, Vec3::new(0.0, 0.0, 1.5), SOLDIER[0]), p(2, Vec3::new(1.5, 0.0, 0.0), SOLDIER[0])] };
        assert_eq!(l.first_of(e(2)), Some(1));
        assert_eq!(l.first_of(e(7)), None);
        let u = |p: &LockOnPart| p.usable();
        let mut got = Vec::new();
        assert!(l.near_in_yaw(Some((e(1), Vec3::ZERO)), 0.0, 0.5, 1.0, &u, &mut |i| got.push(i)));
        assert_eq!(got, vec![1]);
        assert!(!l.near_in_yaw(None, 0.0, 0.5, 1.0, &u, &mut |_| panic!()));
        let mut out = vec![9];
        assert!(l.near_in_yaw_pool(Some((e(9), Vec3::ZERO)), 0.0, 3.2, 1.0, &u, &mut out, 2));
        assert_eq!(out, vec![0, 1]);
        l.remove_owner(e(2));
        assert_eq!(l.parts.len(), 1);
    }
}
