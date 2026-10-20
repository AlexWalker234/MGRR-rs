//! The enemy manager's action points: 0x60-byte records (`+0x34`, cap
//! `+0x38`, count `+0x3C`, lock flag `+0x28`) that mark where an owner can be
//! acted on (a cylinder or box around a bone, a facing window, a kind).
//!
//! The list's lock flag is always set in the port (the list exists from
//! startup).

use super::lockon::wrap;
use bevy::prelude::*;

/// One record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActionPoint {
    /// The owner handle (`+0x00`); none = a world point.
    pub owner: Option<Entity>,
    /// `+0x08`: −1 = the owner's root.
    pub bone: i32,
    /// `+0x10`: 0 cylinder, 1 box.
    pub shape: u32,
    /// `+0x14`.
    pub radius: f32,
    /// `+0x20`.
    pub offset: Vec3,
    /// `+0x30`.
    pub height: f32,
    /// `+0x34`: added to the owner's yaw.
    pub facing: f32,
    /// `+0x38`.
    pub half: f32,
    /// `+0x3C`: a box's yaw.
    pub box_yaw: f32,
    /// `+0x40`: the line-of-sight target's height above the base.
    pub ray_height: f32,
    /// `+0x44`: ignored by the line-of-sight ray.
    pub ray_ignore: Option<Entity>,
    /// `+0x48`: test line of sight.
    pub ray: bool,
    /// `+0x58`.
    pub value: f32,
    /// `+0x5C`.
    pub kind: u32,
}

impl ActionPoint {
    /// Original: 0x00C15420
    ///
    /// A cylinder record (shape 0); the ray fields stay clear.
    #[allow(clippy::too_many_arguments)]
    pub fn new(owner: Option<Entity>, bone: i32, offset: Vec3, radius: f32, height: f32, facing: f32, half: f32, value: f32, kind: u32) -> Self {
        Self { owner, bone, shape: 0, radius, offset, height, facing, half, box_yaw: 0.0, ray_height: 0.0, ray_ignore: None, ray: false, value, kind }
    }

    /// Original: 0x00C15370
    ///
    /// The record's world point: the offset itself without an owner, else
    /// the offset turned by the frame and moved to it; `frame(owner, bone)`
    /// gives the bone's (−1 = the owner's root) rotation and position, none
    /// when the owner or bone is gone.
    pub fn world_point(&self, frame: &dyn Fn(Entity, i32) -> Option<(Quat, Vec3)>) -> Option<Vec3> {
        match self.owner {
            None => Some(self.offset),
            Some(o) => frame(o, self.bone).map(|(r, p)| r * self.offset + p),
        }
    }

    /// Original: 0x00C641C0
    ///
    /// Whether an actor at `to` (probe `from`, facing `yaw`) is inside this
    /// cylinder, grown by `r_extra` and with `h_extra` of the actor's height:
    /// within the radius on the ground plane, overlapping the height band,
    /// inside the facing window (`+0x34`, plus the owner's yaw `+0x94`;
    /// `owner(o)` = (yaw, dying), a dying owner fails), and for kinds 8 / 10
    /// facing the point within 0.6168503 rad². `ray(from, to, ignore, owner)`
    /// = blocked. Returns the ground distance².
    #[allow(clippy::too_many_arguments)]
    pub fn contains(
        &self,
        from: Vec3,
        to: Vec3,
        yaw: f32,
        r_extra: f32,
        h_extra: f32,
        frame: &dyn Fn(Entity, i32) -> Option<(Quat, Vec3)>,
        owner: &dyn Fn(Entity) -> Option<(f32, bool)>,
        ray: &mut dyn FnMut(Vec3, Vec3, Option<Entity>, Option<Entity>) -> bool,
    ) -> Option<f32> {
        let base = self.world_point(frame).unwrap_or(Vec3::ZERO);
        let top = base.y + self.height;
        let d2 = Vec2::new(to.x - base.x, to.z - base.z).length_squared();
        let r = self.radius + r_extra;
        if d2 > r * r {
            return None;
        }
        let h = to.y + h_extra;
        let band = (base.y < to.y && to.y <= top) || (base.y <= h && h < top) || (to.y < base.y && top <= h);
        if !band {
            return None;
        }
        let mut facing = self.facing;
        if let Some((oy, dying)) = self.owner.and_then(owner) {
            if dying {
                return None;
            }
            facing = wrap(oy + self.facing);
        }
        let a = wrap((to.x - base.x).atan2(to.z - base.z) - facing);
        if a * a > self.half * self.half {
            return None;
        }
        if self.kind == 8 || self.kind == 10 {
            let b = wrap((base.x - to.x).atan2(base.z - to.z) - yaw);
            if b * b > 0.616_850_3 {
                return None;
            }
        }
        if self.ray && ray(from, Vec3::new(base.x, base.y + self.ray_height, base.z), self.ray_ignore, self.owner) {
            return None;
        }
        Some(d2)
    }

    /// Original: 0x00C64410
    ///
    /// The box form of [`Self::contains`]: the box turns by `+0x3C` and starts
    /// `+0x14` along its own z from the base; `to` must lie in front of that
    /// start (local z > 0), no deeper than 2 × `+0x38`, and within ±`+0x34`
    /// sideways. Then the same height band, a dying owner fails (`0x005F4370`,
    /// `+0x4E4`), kind 8 alone must face the base within 0.6168503 rad², and the
    /// line-of-sight ray (`0x00C61BC0`, given the record's `+0x44` and the
    /// owner) must be clear. Returns the ground distance².
    #[allow(clippy::too_many_arguments)]
    pub fn contains_box(
        &self,
        from: Vec3,
        to: Vec3,
        yaw: f32,
        h_extra: f32,
        frame: &dyn Fn(Entity, i32) -> Option<(Quat, Vec3)>,
        owner: &dyn Fn(Entity) -> Option<(f32, bool)>,
        ray: &mut dyn FnMut(Vec3, Vec3, Option<Entity>, Option<Entity>) -> bool,
    ) -> Option<f32> {
        let base = self.world_point(frame).unwrap_or(Vec3::ZERO);
        let top = base.y + self.height;
        let d2 = Vec2::new(base.x - to.x, base.z - to.z).length_squared();
        let rot = Quat::from_rotation_y(self.box_yaw);
        let origin = base + rot * Vec3::new(0.0, 0.0, self.radius);
        let local = rot.inverse() * (to - origin);
        if local.z <= 0.0 || local.z > 2.0 * self.half || local.x <= -self.facing || local.x >= self.facing {
            return None;
        }
        let h = to.y + h_extra;
        let band = (base.y < to.y && to.y <= top) || (base.y <= h && h < top) || (to.y < base.y && top <= h);
        if !band {
            return None;
        }
        if let Some((_, true)) = self.owner.and_then(owner) {
            return None;
        }
        if self.kind == 8 {
            // The exe fails only when a² > the limit (equal passes).
            let a = wrap((base.x - to.x).atan2(base.z - to.z) - yaw);
            if a * a > 0.616_850_3 {
                return None;
            }
        }
        if self.ray && ray(from, Vec3::new(base.x, base.y + self.ray_height, base.z), self.ray_ignore, self.owner) {
            return None;
        }
        Some(d2)
    }
}

/// The list.
#[derive(Debug, Clone, Default)]
pub struct ActionPoints {
    pub points: Vec<ActionPoint>,
    /// `+0x38`.
    pub cap: usize,
}

impl ActionPoints {
    pub fn with_cap(cap: usize) -> Self {
        Self { points: Vec::with_capacity(cap), cap }
    }

    /// Original: 0x00C4EDD0
    ///
    /// Appends while below the cap; the new index.
    pub fn add(&mut self, p: ActionPoint) -> Option<usize> {
        if self.points.len() >= self.cap {
            return None;
        }
        self.points.push(p);
        Some(self.points.len() - 1)
    }

    /// Original: 0x00C4F070
    ///
    /// Drops the records whose owner no longer resolves (ownerless ones
    /// too).
    pub fn prune(&mut self, exists: &dyn Fn(Entity) -> bool) {
        self.points.retain(|p| p.owner.is_some_and(exists));
    }

    /// Original: 0x00C59380
    pub fn clear(&mut self, exists: &dyn Fn(Entity) -> bool) {
        self.prune(exists);
        self.points.clear();
    }

    /// Original: 0x00C593A0
    ///
    /// A record facing anywhere (facing 0, half-angle π).
    #[allow(clippy::too_many_arguments)]
    pub fn add_round(&mut self, owner: Option<Entity>, bone: i32, offset: Vec3, radius: f32, height: f32, value: f32, kind: u32) -> Option<usize> {
        self.add(ActionPoint::new(owner, bone, offset, radius, height, 0.0, std::f32::consts::PI, value, kind))
    }

    /// Original: 0x00C59410
    #[allow(clippy::too_many_arguments)]
    pub fn add_facing(&mut self, owner: Option<Entity>, bone: i32, offset: Vec3, radius: f32, height: f32, facing: f32, half: f32, value: f32, kind: u32) -> Option<usize> {
        self.add(ActionPoint::new(owner, bone, offset, radius, height, facing, half, value, kind))
    }

    /// Original: 0x00C594F0
    ///
    /// The records' indices by kind (as a float), smallest first.
    pub fn by_kind(&self) -> Vec<usize> {
        let mut v: Vec<(usize, f32)> = self.points.iter().enumerate().map(|(i, p)| (i, p.kind as f32)).collect();
        // DEVIATION: a stable sort for the exe's quicksort (0x00C3FB50).
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v.into_iter().map(|(i, _)| i).collect()
    }

    /// Original: 0x00C66140
    ///
    /// The records an actor at `pos` is inside (probe 0.8 m up), nearest
    /// first, with their distance². Cylinders (`+0x10` = 0) use
    /// [`ActionPoint::contains`] (`0x00C641C0`), boxes (1)
    /// [`ActionPoint::contains_box`] (`0x00C64410`, which ignores `r_extra`),
    /// both given the probe and `pos`; other shapes never match. The exe
    /// collects (record, distance²) pairs, quick-sorts them by distance
    /// (`0x00C3FB50`) and hands each record to the caller's visitor
    /// (`param_6` vt+8); it returns whether any matched.
    #[allow(clippy::too_many_arguments)]
    pub fn inside(
        &self,
        pos: Vec3,
        yaw: f32,
        r_extra: f32,
        h_extra: f32,
        frame: &dyn Fn(Entity, i32) -> Option<(Quat, Vec3)>,
        owner: &dyn Fn(Entity) -> Option<(f32, bool)>,
        ray: &mut dyn FnMut(Vec3, Vec3, Option<Entity>, Option<Entity>) -> bool,
    ) -> Vec<(usize, f32)> {
        let probe = pos + Vec3::new(0.0, 0.8, 0.0);
        let mut out = Vec::new();
        for (i, p) in self.points.iter().enumerate() {
            let d = match p.shape {
                0 => p.contains(probe, pos, yaw, r_extra, h_extra, frame, owner, ray),
                1 => p.contains_box(probe, pos, yaw, h_extra, frame, owner, ray),
                _ => None,
            };
            if let Some(d) = d {
                out.push((i, d));
            }
        }
        out.sort_by(|a, b| a.1.total_cmp(&b.1));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(i: u32) -> Entity {
        Entity::from_raw_u32(i).unwrap()
    }

    #[test]
    fn list_cap_prune_and_kind_order() {
        let mut l = ActionPoints::with_cap(3);
        assert_eq!(l.add_round(Some(e(1)), -1, Vec3::ZERO, 1.0, 2.0, 0.0, 10), Some(0));
        assert_eq!(l.add_round(Some(e(2)), -1, Vec3::ZERO, 1.0, 2.0, 0.0, 3), Some(1));
        assert_eq!(l.add_facing(None, -1, Vec3::ZERO, 1.0, 2.0, 0.0, 1.0, 0.0, 8), Some(2));
        assert_eq!(l.add_round(None, -1, Vec3::ZERO, 1.0, 2.0, 0.0, 1), None);
        assert_eq!(l.by_kind(), vec![1, 2, 0]);
        l.prune(&|o| o == e(1));
        assert_eq!(l.points.len(), 1);
        l.clear(&|_| true);
        assert!(l.points.is_empty());
    }

    #[test]
    fn world_point_and_contains() {
        let p = ActionPoint::new(Some(e(1)), -1, Vec3::new(0.0, 0.0, 1.0), 1.0, 2.0, 0.0, 1.0, 0.0, 0);
        let frame = |_: Entity, _: i32| Some((Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), Vec3::new(5.0, 0.0, 0.0)));
        let wp = p.world_point(&frame).unwrap();
        assert!((wp - Vec3::new(6.0, 0.0, 0.0)).length() < 1e-5);
        assert_eq!(p.world_point(&|_, _| None), None);
        // Owner yaw π/2: the window points along +x from the base.
        let owner = |_: Entity| Some((std::f32::consts::FRAC_PI_2, false));
        let mut ray = |_: Vec3, _: Vec3, _: Option<Entity>, _: Option<Entity>| false;
        let at = Vec3::new(6.5, 0.5, 0.0);
        let d = p.contains(at, at, 0.0, 0.0, 1.0, &frame, &owner, &mut ray).unwrap();
        assert!((d - 0.25).abs() < 1e-5);
        // Behind the window.
        let at = Vec3::new(5.5, 0.5, 0.0);
        assert!(p.contains(at, at, 0.0, 0.0, 1.0, &frame, &owner, &mut ray).is_none());
        // Dying owner.
        let at = Vec3::new(6.5, 0.5, 0.0);
        assert!(p.contains(at, at, 0.0, 0.0, 1.0, &frame, &|_| Some((0.0, true)), &mut ray).is_none());
        let l = ActionPoints { points: vec![p], cap: 4 };
        let got = l.inside(Vec3::new(6.5, 0.5, 0.0), 0.0, 0.0, 1.0, &frame, &owner, &mut ray);
        assert_eq!(got.len(), 1);
        // A box record goes through contains_box.
        let mut b = ActionPoint::new(None, -1, Vec3::ZERO, 1.0, 2.0, 0.5, 1.0, 0.0, 0);
        b.shape = 1;
        let l = ActionPoints { points: vec![b, p], cap: 4 };
        let got = l.inside(Vec3::new(0.0, 0.5, 2.0), 0.0, 0.0, 1.0, &frame, &owner, &mut ray);
        assert_eq!(got.iter().map(|g| g.0).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn box_bounds_and_cone() {
        let mut p = ActionPoint::new(None, -1, Vec3::ZERO, 1.0, 2.0, 0.5, 1.0, 0.0, 0);
        p.shape = 1;
        let frame = |_: Entity, _: i32| None;
        let owner = |_: Entity| None;
        let mut ray = |_: Vec3, _: Vec3, _: Option<Entity>, _: Option<Entity>| false;
        let t = |p: &ActionPoint, at: Vec3, yaw: f32, ray: &mut dyn FnMut(Vec3, Vec3, Option<Entity>, Option<Entity>) -> bool| {
            p.contains_box(at, at, yaw, 1.0, &frame, &owner, ray)
        };
        // Box runs z 1..3, x −0.5..0.5.
        let d = t(&p, Vec3::new(0.0, 0.5, 2.0), 0.0, &mut ray).unwrap();
        assert!((d - 4.0).abs() < 1e-5);
        assert!(t(&p, Vec3::new(0.0, 0.5, 0.9), 0.0, &mut ray).is_none());
        assert!(t(&p, Vec3::new(0.0, 0.5, 3.1), 0.0, &mut ray).is_none());
        assert!(t(&p, Vec3::new(0.6, 0.5, 2.0), 0.0, &mut ray).is_none());
        // Turned a quarter: the box runs along +x.
        p.box_yaw = std::f32::consts::FRAC_PI_2;
        assert!(t(&p, Vec3::new(2.0, 0.5, 0.0), 0.0, &mut ray).is_some());
        // Kind 8: facing back toward the base (−x is yaw −π/2).
        p.kind = 8;
        assert!(t(&p, Vec3::new(2.0, 0.5, 0.0), 0.0, &mut ray).is_none());
        assert!(t(&p, Vec3::new(2.0, 0.5, 0.0), -std::f32::consts::FRAC_PI_2, &mut ray).is_some());
        p.ray = true;
        assert!(t(&p, Vec3::new(2.0, 0.5, 0.0), -std::f32::consts::FRAC_PI_2, &mut |_, _, _, _| true).is_none());
    }
}
