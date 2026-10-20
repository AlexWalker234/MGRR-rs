//! Object base (`Behavior` / `BehaviorAppBase` / `BehaviorBgBase`) members
//! in 0x00A96670..0x00A98EE0 (`Blade engine: Object base`): bone aim, the
//! hit effect kind, ride / detach / riding, the lock-on points, the nearest
//! bone, the navigation route helpers, the `BehaviorAppBase` init tail, the
//! behaviour factory and the small `BehaviorBgBase` overrides.
//!
//! Fields keep their exe offsets ([`Fields`]); engine calls go through the
//! host traits, one method per exe callee.
#![allow(dead_code)]

use bevy::prelude::Vec3;

use crate::camera_core::{euler5, mul, transform_normal, Mat};
use crate::obj_base_a9b::{Fields, Handle};

/// Original: 0x00A96670, the tail (bone aim angles): the pitch / yaw of the
/// target in the bone's frame (`0x00DDE510`) minus the base angles, each
/// wrapped (`0x00DDBA30`), the pitch negated. The frame build in front of it
/// is the caller's (stack-mangled in the decompile).
pub fn aim_deltas(pitch: f32, yaw: f32, base_pitch: f32, base_yaw: f32) -> (f32, f32) {
    let p = crate::boss::lookat::wrap(pitch - base_pitch);
    let y = crate::boss::lookat::wrap(yaw - base_yaw);
    (-p, y)
}

/// Original: 0x00A96C00 (`Behavior` +0x1AC hit effect): the kind from the
/// hit's flags +0x8C (0x20000000 → 3, 0x800000 → 2, none for 0x10100000,
/// else 1); the effect itself goes through `0x009D18F0(0, 1)` /
/// `0x009EC4B0`.
pub fn hit_effect_kind(flags_8c: u32) -> Option<u32> {
    if flags_8c & 0x2000_0000 != 0 {
        Some(3)
    } else if flags_8c & 0x80_0000 != 0 {
        Some(2)
    } else if flags_8c & 0x1010_0000 != 0 {
        None
    } else {
        Some(1)
    }
}

/// Engine calls of ride / detach.
pub trait RideHost {
    /// `0x00A7C8A0` of the target handle non-null.
    fn target_obj(&mut self, target: Handle) -> bool;
    /// `0x00A12210(bone)` of the target (bone -1 = the root, always there).
    fn has_bone(&mut self, bone: i32) -> bool;
    fn log(&mut self, msg: &str);
    /// `0x008F3C80` / `0x008F3C70`: proxy off / on.
    fn proxy_off(&mut self);
    fn proxy_on(&mut self);
    /// `0x00917420` / `0x009174C0`: body off / on.
    fn body_off(&mut self);
    fn body_on(&mut self);
    /// The target's time-group state +0x604.
    fn target_604(&mut self) -> i32;
    /// `0x00A93090(state)`: change the time-group state.
    fn set_state(&mut self, s: i32);
    /// `0x009F8B40` → `0x009F8AE0`: take the target's room.
    fn take_room(&mut self);
    /// `0x00A7C7F0` → `0x00A7C940` / `0x00A7C960`: the parent handle.
    fn set_parent(&mut self, target: Handle);
    /// `0x00A7C970(0)`: clear the parent.
    fn clear_parent(&mut self);
    /// `0x00A8F590(obj, old)`: queue the time-group change.
    fn queue_state(&mut self, old: i32);
    /// `0x009F8B10`: room restore.
    fn restore_room(&mut self);
    /// The root bone flag word +0xA2 (`0x00A12210(0xF00)`, else the object).
    fn root_a2(&mut self) -> &mut u16;
    /// Proxy +0x7B0 vfuncs +0x64 (limits), +0x3C (velocity), +0xA4, +0xB0,
    /// +0x7C, +0x58.
    fn proxy_fall(&mut self, limits: [f32; 3], vel: u32, a4: f32, b0: f32, c7: f32, x58: f32);
}

/// Original: 0x00A96C90 (`Behavior` +0x168 ride another object's bone).
/// False without a target, a model, or the bone (logged); else physics
/// off, the state put after the target's, its room and parent taken,
/// +0x670 = bone, +0x65C = 1.
pub fn ride(f: &mut Fields, target: Handle, bone: i32, h: &mut dyn RideHost) -> bool {
    if target == 0 || !h.target_obj(target) || f.get(0x4F0) == 0 {
        return false;
    }
    if bone != -1 && !h.has_bone(bone) {
        h.log(&format!("ride: no bone {bone}"));
        return false;
    }
    if f.get(0x7B0) != 0 {
        h.proxy_off();
    }
    if f.get(0x7B4) != 0 {
        h.body_off();
    }
    let t = h.target_604();
    if f.get(0x604) as i32 <= t {
        h.set_state(t + 1);
    }
    h.take_room();
    h.set_parent(target);
    f.seti(0x670, bone);
    f.set(0x65C, 1);
    true
}

fn detach_tail(f: &mut Fields, h: &mut dyn RideHost) {
    let old = f.get(0x608);
    if f.get(0x604) != old {
        f.set(0x608, f.get(0x604));
        h.queue_state(old as i32);
    }
    h.restore_room();
    if f.get(0x7B0) != 0 {
        h.proxy_on();
    }
    if f.get(0x7B4) != 0 {
        h.body_on();
    }
    *h.root_a2() &= !4;
}

/// Original: 0x00A96D80 (`Behavior` +0x16C detach).
pub fn detach(f: &mut Fields, h: &mut dyn RideHost) {
    h.clear_parent();
    f.set(0x65C, 0);
    detach_tail(f, h);
}

/// Proxy angle limits of 0x00A96E10 (160°, 200°, 140°).
pub const FALL_LIMITS: [f32; 3] = [2.792_526_7, 3.490_658_5, 2.443_461];

/// Original: 0x00A96E10 (`Behavior` +0x174 detach and fall): +0x660 = 1,
/// the proxy gets the limits, the velocity, 1.0, 0.6, 120 and 200.
pub fn detach_fall(f: &mut Fields, vel: u32, h: &mut dyn RideHost) {
    h.clear_parent();
    f.set(0x65C, 0);
    f.set(0x660, 1);
    if f.get(0x7B0) != 0 {
        h.proxy_fall(FALL_LIMITS, vel, 1.0, 0.6, 120.0, 200.0);
    }
    detach_tail(f, h);
}

/// Original: 0x00A96F60 (riding): with +0x65C and a live parent bone the
/// world matrix +0x10 = (scale +0x70 × rotation +0x90, order 5, at +0x50)
/// × the bone's matrix; the caller sets bit 2 of +0xA2 and runs the full
/// pose update (`0x00A17A40`). The +0x50 translation is inferred (the
/// decompile's stack slots).
pub fn riding_matrix(pos_50: Vec3, scale_70: Vec3, rot_90: Vec3, bone: &Mat) -> Mat {
    let mut s = crate::camera_core::IDENTITY;
    s[0] = scale_70.x;
    s[5] = scale_70.y;
    s[10] = scale_70.z;
    let mut local = mul(&s, &euler5(rot_90));
    local[12] = pos_50.x;
    local[13] = pos_50.y;
    local[14] = pos_50.z;
    mul(&local, bone)
}

/// Inputs of the lock-on points 0x00A97030 / 0x00A97190.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockOnIn {
    /// The player (`0x00C13920` vfunc +0x28(0)) and its object exist and
    /// +0x6FC is set.
    pub player_aims: bool,
    /// The player's +0x266C (a part is already chosen).
    pub chosen_266c: bool,
    /// The object position +0x40.
    pub pos_40: [f32; 4],
}

/// Original: 0x00A97030 (`Behavior` +0x204 lock-on point). `pick` runs the
/// screen-centre part pick `0x00A86B20` (half the screen, `0x00F98AA0` /
/// `0x00F98A90`) and stores the part at +0x710 / +0x720 (`Some(point)` when
/// a part was found). `part` is the part +0x710 (matrix, position) with the
/// offset +0x720; `bone` the target bone +0x6C4 (matrix, position) with the
/// offset +0x6D0.
pub fn lockon_point(
    i: &LockOnIn,
    pick: impl FnOnce() -> Option<[f32; 4]>,
    part: Option<(&Mat, Vec3, Vec3)>,
    bone: Option<(&Mat, Vec3, Vec3)>,
) -> [f32; 4] {
    let at = |m: &Mat, p: Vec3, off: Vec3| {
        let v = transform_normal(off, m) + p;
        [v.x, v.y, v.z, 0.0]
    };
    if i.player_aims {
        if !i.chosen_266c {
            if let Some(p) = pick() {
                return p;
            }
        } else if let Some((m, p, off)) = part {
            return at(m, p, off);
        }
        return i.pos_40;
    }
    match bone {
        Some((m, p, off)) => at(m, p, off),
        None => i.pos_40,
    }
}

/// Original: 0x00A97190 (`Behavior` +0x208 lock-on point, second form):
/// the same pick (into a local part, not +0x710), the part +0x710 with
/// +0x720, else the bone +0x6E4's position.
pub fn lockon_point2(
    i: &LockOnIn,
    pick: impl FnOnce() -> Option<[f32; 4]>,
    part: Option<(&Mat, Vec3, Vec3)>,
    bone_pos: Option<[f32; 4]>,
) -> [f32; 4] {
    if i.player_aims {
        if !i.chosen_266c {
            if let Some(p) = pick() {
                return p;
            }
        } else if let Some((m, p, off)) = part {
            let v = transform_normal(off, m) + p;
            return [v.x, v.y, v.z, 0.0];
        }
        return i.pos_40;
    }
    bone_pos.unwrap_or(i.pos_40)
}

/// Original: 0x00A974F0 (nearest bone to a point): the id (+0xA0, i16) of
/// the bone (0xB0-byte records +0x350, count +0x358 of the parent +0x360
/// or the object) with the smallest squared distance below 10000; -1
/// without bones or none that close.
pub fn nearest_bone(bones: &[(Vec3, i16)], p: Vec3) -> i32 {
    let mut best = 10000.0f32;
    let mut id = -1;
    for (pos, bid) in bones {
        let d = (p - *pos).length_squared();
        if d < best {
            best = d;
            id = *bid as i32;
        }
    }
    id
}

/// The navigation work +0x7D8 fields used here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavRoute {
    /// +0x82C route exists.
    pub route_82c: bool,
    /// +0x810 planner, +0x814 next point.
    pub planner_810: bool,
    pub next_814: Option<[f32; 3]>,
}

/// Original: 0x00A979D0 (route exists).
pub fn nav_has_route(nav: Option<&NavRoute>) -> bool {
    nav.is_some_and(|n| n.route_82c)
}

/// Original: 0x00A979F0 (the route's next point, else the goal +0x7F0).
pub fn nav_next_point(nav: Option<&NavRoute>, goal_7f0: [f32; 3]) -> [f32; 3] {
    match nav {
        Some(n) if n.route_82c => n.next_814.unwrap_or(goal_7f0),
        _ => goal_7f0,
    }
}

/// Wall limit of 0x00A97B30: a hit normal with y below this is a wall.
pub const WALL_NY: f32 = 0.86;

/// Original: 0x00A97B30 (next node unless a wall): the node from
/// `0x00C6B9B0(out, 0)`; a "findnode" ray (`0x0090DC50`, layer
/// `0x009F8B40 << 16 | mask`, mask = the collision work's +0x110 & 0x1F
/// or 7) from 0.1 above the object to 0.1 above the node; a hit with
/// normal y < 0.86 re-routes through `0x00C6BAA0(out, hit, out - hit, 0)`.
/// `ray` returns (hit point, normal).
pub fn nav_next_node(
    nav: Option<&NavRoute>,
    pos_40: Vec3,
    mut next: impl FnMut() -> Option<Vec3>,
    ray: impl FnOnce(Vec3, Vec3) -> Option<(Vec3, Vec3)>,
    reroute: impl FnOnce(Vec3, Vec3) -> Option<Vec3>,
) -> Option<Vec3> {
    if !nav.is_some_and(|n| n.planner_810) {
        return None;
    }
    let node = next()?;
    let from = pos_40 + Vec3::new(0.0, 0.1, 0.0);
    let to = node + Vec3::new(0.0, 0.1, 0.0);
    if let Some((hit, n)) = ray(from, to) {
        if n.y < WALL_NY {
            return reroute(hit, node - hit);
        }
    }
    Some(node)
}

/// Original: 0x00A97E60 (set work +0x808 reached): within `r` of its point
/// (`0x00A8D790`; x / z only when `flat`) the work is notified
/// (`0x00C9DA70`) and the result is true.
pub fn work_808_reached(has_808: bool, pos: Vec3, point: Vec3, r: f32, flat: bool) -> bool {
    if !has_808 {
        return false;
    }
    let d = pos - point;
    let d2 = if flat { d.x * d.x + d.z * d.z } else { d.length_squared() };
    d2 < r * r
}

/// Original: 0x00A982F0 (`BehaviorAppBase` +0x30): +0x674 = 1, the motion
/// work +0x588 on (its room +0x40 from `0x009F8B60` when it was off), then
/// vfunc +0x300 (the caller's).
pub fn app_show(w674: &mut u32, work: Option<&mut crate::obj_base_a9c::MotionWork3c>, room: u32) {
    crate::obj_base_a9c::motion_work_on(w674, work, room);
}

/// Original: 0x00A98340 (`BehaviorAppBase` +0x40 init) after the base init
/// 0x00A91E90 and vfunc +0x304: rate 2.0, slots, ids 0x16 / 0x12 at
/// +0x87C / +0x880, the identity matrix at +0x990, 8 colour words
/// 0xFEFEFEFE at +0x8B8, and time group 3 (`0x00E08640(3)` on the model's
/// time group `0x00A7C910`, the caller's).
pub fn app_init_tail(f: &mut Fields) {
    f.setf(0x6E8, 2.0);
    for o in [0x6C4, 0x6E4, 0x6D0, 0x6D4, 0x6D8, 0x9D0, 0x9E0, 0x9E4, 0x9E8, 0x9EC, 0x9F0, 0x878] {
        f.set(o, 0);
    }
    // inferred: +0x6DC takes an uninitialised stack word; modelled as 0.
    f.set(0x6DC, 0);
    f.set(0x6EC, 1);
    f.set(0x87C, 0x16);
    f.set(0x880, 0x12);
    for i in 0..16u32 {
        f.setf(0x990 + i * 4, if i % 5 == 0 { 1.0 } else { 0.0 });
    }
    for i in 0..8 {
        f.set(0x8B8 + i * 4, 0xFEFE_FEFE);
    }
}

/// Behaviour factory calls of 0x00A98940.
pub trait FactoryHost {
    /// `0x00A8F420(id)`: the class info (its constructor vfunc +4 and class
    /// id +8); `None` when the id has no class.
    fn class_info(&mut self, id: u32) -> Option<u32>;
    /// Class vfunc +4(arg): construct (0 = failed).
    fn construct(&mut self, class: u32, arg: u32) -> Handle;
    /// The class id +8.
    fn class_id(&mut self, class: u32) -> u32;
    /// New object: +0x604 / +0x608 = class id, vfunc +0x114(&[class id, arg]).
    fn set_ids(&mut self, obj: Handle, cid: u32, arg: u32);
    /// +0x4F0 = model; vfunc +0x40 init.
    fn init(&mut self, obj: Handle, model: u32) -> bool;
    /// Vfunc +0x44 then delete.
    fn destroy(&mut self, obj: Handle);
}

/// Original: 0x00A98940 (behaviour factory): `rec` is the create record
/// and whether its +0x4C is set; with it the record becomes the object's
/// +0x4F0 and the init runs, deleting the object on failure.
pub fn create_behavior(rec: Option<(u32, bool)>, id: u32, arg: u32, arg2: u32, h: &mut dyn FactoryHost) -> Handle {
    let Some((rec, has_4c)) = rec else { return 0 };
    let Some(class) = h.class_info(id) else { return 0 };
    let o = h.construct(class, arg);
    if o == 0 {
        return 0;
    }
    let cid = h.class_id(class);
    h.set_ids(o, cid, arg2);
    if has_4c && !h.init(o, rec) {
        h.destroy(o);
        return 0;
    }
    o
}

/// `BehaviorBgBase` calls.
pub trait BgHost {
    /// `0x0091EA00(obj)`: sync the body +0x7B4 to the object.
    fn body_sync(&mut self);
    /// Proxy +0x7B0 vfunc +0x124 / +0x114(room).
    fn proxy_124(&mut self);
    fn proxy_room(&mut self, room: u32);
    /// `0x00A924A0`: the `BehaviorAppBase` room set.
    fn app_set_room(&mut self, room: u32);
    /// `0x0091C760(room)`: the body's room.
    fn body_room(&mut self, room: u32);
    /// `0x00957480(id +0x4B4, +0x4EC, +0x130, room)`: the item drop.
    fn item_drop(&mut self, id: u32, w4ec: u32, room: u32);
}

/// Original: 0x00A98E10 (`BehaviorBgBase` +0x7C move, `0x00A92820`, then
/// the body sync) and 0x00A98E40 (+0x78 warp, `0x00A928B0`, then the sync):
/// the sync half.
pub fn bg_sync_after_move(f: &Fields, h: &mut dyn BgHost) {
    if f.get(0x7B4) != 0 {
        h.body_sync();
    }
}

/// Original: 0x00A98E70 (`BehaviorBgBase` +0x28): +0x4E0 = v, proxy +0x124.
pub fn bg_set_4e0(f: &mut Fields, v: u32, h: &mut dyn BgHost) {
    f.set(0x4E0, v);
    if f.get(0x7B0) != 0 {
        h.proxy_124();
    }
}

/// Original: 0x00A98EA0 (`BehaviorBgBase` +0x3C set room).
pub fn bg_set_room(f: &Fields, room: u32, h: &mut dyn BgHost) {
    h.app_set_room(room);
    if f.get(0x7B4) != 0 {
        h.body_room(room);
    }
    if f.get(0x7B0) != 0 {
        h.proxy_room(room);
    }
}

/// The model work's collision words written by 0x00A98EE0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorkColl {
    pub on_2c: u32,
    pub filter_30: u32,
    pub on_98: u32,
    pub mass_9c: u32,
}

/// Original: 0x00A98EE0 (`BehaviorBgBase` +0x2C break): the item drop,
/// then the model work +0x588 takes the filter +0x7BC and the mass +0x7C0.
pub fn bg_break(f: &Fields, room: u32, work: Option<&mut WorkColl>, h: &mut dyn BgHost) {
    h.item_drop(f.get(0x4B4), f.get(0x4EC), room);
    if let Some(w) = work {
        w.on_2c = 1;
        w.filter_30 = f.get(0x7BC);
        w.mass_9c = f.get(0x7C0);
        w.on_98 = 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_bones() {
        assert_eq!(hit_effect_kind(0x2000_0000), Some(3));
        assert_eq!(hit_effect_kind(0x80_0000), Some(2));
        assert_eq!(hit_effect_kind(0x10_0000), None);
        assert_eq!(hit_effect_kind(0), Some(1));
        let b = [(Vec3::ZERO, 3), (Vec3::new(1.0, 0.0, 0.0), 7)];
        assert_eq!(nearest_bone(&b, Vec3::new(0.9, 0.0, 0.0)), 7);
        assert_eq!(nearest_bone(&b, Vec3::new(500.0, 0.0, 0.0)), -1);
        assert_eq!(nearest_bone(&[], Vec3::ZERO), -1);
        assert_eq!(aim_deltas(0.5, 0.25, 0.25, 0.0), (-0.25, 0.25));
    }

    #[test]
    fn nav_helpers() {
        let n = NavRoute { route_82c: true, planner_810: true, next_814: Some([1.0, 2.0, 3.0]) };
        assert!(nav_has_route(Some(&n)));
        assert_eq!(nav_next_point(Some(&n), [0.0; 3]), [1.0, 2.0, 3.0]);
        assert_eq!(nav_next_point(None, [4.0; 3]), [4.0; 3]);
        let wall = nav_next_node(
            Some(&n),
            Vec3::ZERO,
            || Some(Vec3::X),
            |_, _| Some((Vec3::new(0.5, 0.0, 0.0), Vec3::X)),
            |h, _| Some(h),
        );
        assert_eq!(wall, Some(Vec3::new(0.5, 0.0, 0.0)));
        let floor = nav_next_node(Some(&n), Vec3::ZERO, || Some(Vec3::X), |_, _| Some((Vec3::ZERO, Vec3::Y)), |_, _| None);
        assert_eq!(floor, Some(Vec3::X));
        assert!(work_808_reached(true, Vec3::new(0.0, 5.0, 0.0), Vec3::ZERO, 1.0, true));
        assert!(!work_808_reached(true, Vec3::new(0.0, 5.0, 0.0), Vec3::ZERO, 1.0, false));
    }

    #[test]
    fn lockon_and_init() {
        let i = LockOnIn { player_aims: false, chosen_266c: false, pos_40: [1.0, 2.0, 3.0, 0.0] };
        assert_eq!(lockon_point(&i, || None, None, None), i.pos_40);
        let m = crate::camera_core::IDENTITY;
        let p = lockon_point(&i, || None, None, Some((&m, Vec3::ONE, Vec3::X)));
        assert_eq!(p, [2.0, 1.0, 1.0, 0.0]);
        let a = LockOnIn { player_aims: true, ..i };
        assert_eq!(lockon_point2(&a, || Some([9.0; 4]), None, None), [9.0; 4]);
        let mut f = Fields::default();
        app_init_tail(&mut f);
        assert_eq!(f.get(0x87C), 0x16);
        assert_eq!(f.get(0x8D4), 0xFEFE_FEFE);
        assert_eq!(f.f(0x990), 1.0);
        assert_eq!(f.f(0x9A4), 1.0);
        let r = riding_matrix(Vec3::new(1.0, 0.0, 0.0), Vec3::ONE, Vec3::ZERO, &m);
        assert_eq!(r[12], 1.0);
    }
}
