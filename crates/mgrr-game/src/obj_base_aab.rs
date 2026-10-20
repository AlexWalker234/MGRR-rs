//! Object base members in 0x00AA0920..0x00AC2080 (`Blade engine: Object
//! base`): the navigation / set works, ground info, the `BehaviorAppBase`
//! update hooks and hit dispatch, the set-object and weapon cleanups, the
//! weapon drop, the skill damage scale, the motion bookkeeping (+0x64), the
//! hit-volume name helpers, the bullet init, the member-destructor bodies
//! of several classes, the attack work / hit pool and the attack collector.
//!
//! Engine calls that are not ported go through host traits (one method per
//! exe callee, named in its doc comment).
#![allow(dead_code)]

use bevy::prelude::{Vec3, Vec4};

use crate::camera_core::Mat;
use crate::obj_base_a9b::Handle;
use crate::obj_base_a9g::{EffectAttr, NamedEntry};

// ---------------------------------------------------------------------------
// Navigation / set works
// ---------------------------------------------------------------------------

/// `DAT_01D64500`: the default route.
pub const DEFAULT_ROUTE: u32 = 0x01D6_4500;
/// Object id used for ground owned by the stage.
pub const STAGE_OWNER: u32 = 0x70_0000;

/// The navigation fields of an object (+0x7D8..+0x808).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NavState {
    /// +0x7D8 navigation work (0x8A0 bytes).
    pub work_7d8: Handle,
    /// +0x7E0, +0x804 re-path counter.
    pub w7e0: u32,
    pub repath_804: i32,
    /// +0x7F0 goal.
    pub goal_7f0: Vec4,
    /// +0x808 set work (0x1C bytes).
    pub set_808: Handle,
}

/// Engine calls of the navigation members.
pub trait NavHost {
    /// `0x00C730C0` + two `0x00905CE0` + `0x00DD4920`: free a nav work.
    fn nav_free(&mut self, w: Handle);
    /// `0x00DD3500(0x8A0)` + `0x00C6A9A0(route data)`; 0 when out of memory.
    fn nav_new(&mut self, route_data: u32) -> Handle;
    /// `0x00C68660(route)`: the route data of an index.
    fn route_data(&mut self, route: i32) -> u32;
    /// `0x00DD4920`: free a block.
    fn free(&mut self, w: Handle);
    /// `0x00C1A020(set, route)`: route record (0 none).
    fn route_record(&mut self, set: i32, route: i32) -> Handle;
    /// `0x00DD3500(0x1C)` with word 0 cleared; then `0x00C9DA40(rec)` on it.
    fn set_new(&mut self, rec: Handle) -> Handle;
    /// `0x00C9DA40(rec)` on the existing set work.
    fn set_bind(&mut self, set: Handle, rec: Handle);
    /// `DAT_01D5BAD4`: the default set.
    fn default_set(&self) -> i32;
    /// The work's +0x82C (path), +0x840 (blocked), +0x814 (current node),
    /// +0x818 (goal node).
    fn nav_path(&self, w: Handle) -> bool;
    fn nav_blocked(&self, w: Handle) -> bool;
    fn nav_current(&self, w: Handle) -> Handle;
    fn nav_goal(&self, w: Handle) -> Handle;
    /// Radius +0x10 of a node.
    fn node_radius(&self, n: Handle) -> f32;
    /// `0x00A97B30(pos)`: node near the object.
    fn node_near(&mut self) -> Handle;
    /// `0x00A91C40` / `0x00A91C60`: the object's two remembered nodes.
    fn node_a91c40(&mut self) -> Handle;
    fn node_a91c60(&mut self) -> Handle;
    /// `0x00C70F90(pos)`: node reachable.
    fn node_reachable(&mut self) -> bool;
    /// `0x00C70800`: stop / arrive.
    fn nav_stop(&mut self);
    /// `0x00C6C8F0`: busy.
    fn nav_busy(&mut self) -> bool;
    /// `0x00A8D640`: object flag test.
    fn a8d640(&mut self) -> bool;
    /// `0x00C6AB00` / `0x00C6AB70(pos)`: squared distance to the node
    /// (negative = none).
    fn node_dist2(&mut self, mode: bool) -> f32;
    /// `0x00C68AA0(0x1D)`.
    fn nav_flag_1d(&mut self) -> bool;
    /// `0x00C6B9B0(goal, 0)`: the node of the goal (0 none).
    fn goal_node(&mut self, goal: Vec4) -> Handle;
    /// `0x00C70730(from, to)`: advance.
    fn nav_next(&mut self, from: Handle, to: Handle) -> bool;
}

/// Original: 0x00AA0920 (create the navigation work for a route; route < 0
/// = [`DEFAULT_ROUTE`]).
pub fn nav_create(s: &mut NavState, route: i32, h: &mut dyn NavHost) {
    if s.work_7d8 != 0 {
        h.nav_free(s.work_7d8);
        s.work_7d8 = 0;
    }
    let data = if route < 0 { DEFAULT_ROUTE } else { h.route_data(route) };
    let w = h.nav_new(data);
    s.w7e0 = 0;
    s.repath_804 = 0;
    s.work_7d8 = w;
}

/// Original: 0x00AA09C0 (navigation update toward a goal). `radius` < 0
/// takes the current node's radius; `mode` picks the distance test.
pub fn nav_update(s: &mut NavState, goal: Vec4, radius: f32, mode: bool, h: &mut dyn NavHost) -> bool {
    s.goal_7f0 = goal;
    let w = s.work_7d8;
    if w == 0 || !h.nav_path(w) {
        return false;
    }
    let mut next: Handle = 0;
    if h.nav_blocked(w) {
        s.repath_804 += 1;
        if s.repath_804 > 9 {
            s.repath_804 = 0;
            let n = h.node_near();
            if n != 0 {
                if h.node_a91c40() == n {
                    h.nav_stop();
                } else if h.nav_current(w) != n && h.node_a91c60() != n && h.node_reachable() {
                    next = n;
                }
            }
        }
    }
    if h.nav_busy() {
        return false;
    }
    if !h.a8d640() && next == 0 {
        let d = h.node_dist2(mode);
        if d < 0.0 {
            return false;
        }
        let r = if radius < 0.0 { h.node_radius(h.nav_current(w)) } else { radius };
        if r * r <= d {
            return false;
        }
    }
    let flag = h.nav_flag_1d();
    let g = h.goal_node(goal);
    if g != 0 {
        let same = !flag && g == h.nav_goal(w);
        if !(same && next == 0) {
            if next == 0 && !same {
                next = h.nav_current(w);
            }
            return h.nav_next(next, g);
        }
    }
    h.nav_stop();
    true
}

/// Original: 0x00AA0BA0 (create the set work for a route; set < 0 = the
/// default set). 1 when the route exists.
pub fn set_create(s: &mut NavState, route: i32, set: i32, h: &mut dyn NavHost) -> bool {
    if s.set_808 != 0 {
        h.free(s.set_808);
        s.set_808 = 0;
    }
    if route < 0 {
        return false;
    }
    let set = if set < 0 { h.default_set() } else { set };
    let rec = h.route_record(set, route);
    if rec == 0 {
        return false;
    }
    s.set_808 = h.set_new(rec);
    true
}

/// One contact of +0x5F0 / +0x5F4: the body's material word +0x2C and the
/// owning object's id (`0x008F7780`, its +0x4B4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    pub material: Option<u32>,
    pub owner_id: Option<u32>,
}

/// Original: 0x00AA0C30 (`BehaviorAppBase` +0xF4 ground info): (material,
/// owner id) of contact 0 / 1; the stage owner when the body has no object.
/// `None` (outputs untouched) without a contact.
pub fn ground_info(contact: Option<Contact>) -> Option<(u32, u32)> {
    let c = contact?;
    Some((c.material.unwrap_or(0), c.owner_id.unwrap_or(STAGE_OWNER)))
}

// ---------------------------------------------------------------------------
// BehaviorAppBase update / hit dispatch
// ---------------------------------------------------------------------------

/// Engine calls of the `BehaviorAppBase` hooks beyond [`UpdateHost`].
pub trait AppHost: crate::obj_base_a9g::UpdateHost {
    /// Vfunc +0x328(1.0).
    fn vt_328(&mut self, v: f32);
    /// Model present (+0x4F0 / `0x00A7C890`) with +0x94 bit 0.
    fn model_on(&mut self) -> bool;
    /// `0x00E36970(0)` on model +0xF4; `None` without a player.
    fn motion_time(&mut self) -> Option<f32>;
}

/// The words the `BehaviorAppBase` post-update touches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AppPost {
    /// +0x764 effect work (its +0x170 time scale, +0x10C done flag).
    pub work_764: Option<(f32, u32)>,
    /// +0x570.
    pub w570: u32,
    /// +0x8B4 motion frame.
    pub frame_8b4: i32,
}

/// Original: 0x00AA0C90 (`BehaviorAppBase` +0x48 pre-update: 0x00A9D2F0,
/// vfunc +0x328(1.0)).
pub fn app_pre_update(s: &mut crate::obj_base_a9g::UpdateState, h: &mut dyn AppHost) {
    crate::obj_base_a9g::pre_update(s, h);
    h.vt_328(1.0);
}

/// Original: 0x00AA0CB0 (`BehaviorAppBase` +0x50 post-update): the base
/// post-update, the effect work's time scale, +0x8B4 = the motion time × 60
/// (-1 without a player), the pose update while the effect work runs or
/// +0x570 is set.
pub fn app_post_update(base: &crate::obj_base_a9g::UpdateState, s: &mut AppPost, h: &mut dyn AppHost) {
    crate::obj_base_a9g::post_update(base, h);
    if let Some(w) = s.work_764.as_mut() {
        w.0 = h.time_scale();
    }
    if h.model_on() {
        let t = h.motion_time().unwrap_or(-1.0);
        s.frame_8b4 = crate::obj_base_a9c::ftol(t * 60.0);
    }
    let effect_running = matches!(s.work_764, Some((_, 0)));
    if effect_running || s.w570 != 0 {
        h.pose();
    }
}

/// The hit fields 0x00AA0DE0 reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitIn {
    /// +0x40 matrix, +0x100 the hit point.
    pub m_40: Mat,
    pub point_100: Vec3,
    /// +0x84 hit bone (-1 none), +0x144 kind, +0x12C word.
    pub bone_84: i16,
    pub kind_144: u32,
    pub w12c: u32,
}

/// The two hit paths of 0x00AA0DE0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitCall {
    /// Vfunc +0x1AC(kind, hit, +0x12C, matrix with the hit point as its
    /// translation).
    Effect { kind: u32, w12c: u32, m: Mat },
    /// Vfunc +0x1A8(hit, arg, self).
    Bone,
}

/// Original: 0x00AA0DE0 (`BehaviorAppBase` +0x19C hit dispatch).
pub fn hit_dispatch(hit: &HitIn) -> HitCall {
    if hit.bone_84 != -1 {
        return HitCall::Bone;
    }
    let mut m = hit.m_40;
    m[12] = hit.point_100.x;
    m[13] = hit.point_100.y;
    m[14] = hit.point_100.z;
    HitCall::Effect { kind: hit.kind_144, w12c: hit.w12c, m }
}

// ---------------------------------------------------------------------------
// Set objects (0x00AA12D0 / 0x00AA14B0)
// ---------------------------------------------------------------------------

/// The sound / work fields of a set object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SetObj {
    /// +0x898 stop SE pending, +0x89C loop SE.
    pub se_898: u32,
    pub loop_89c: Handle,
    /// +0x4B0 object id.
    pub id_4b0: u32,
    pub hit_work_7b8: Handle,
    pub proxy_7b0: Handle,
    pub body_7b4: Handle,
    pub sound_888: Handle,
    pub work_884: Handle,
    pub w9f4: u32,
    /// +0xA54 marker on, +0xA58 / +0xA5C its two ids (-1 none).
    pub marker_a54: u32,
    pub marker_a58: i32,
    pub marker_a5c: i32,
}

/// Engine calls of the set-object members.
pub trait SetObjHost {
    /// `0x00E5CA30(se, 3.0)`: stop a loop SE with a 3-frame fade.
    fn se_stop(&mut self, se: Handle, fade: f32);
    /// `0x009F8EA0`: id as a name.
    fn id_name(&mut self, id: u32) -> String;
    /// `0x00E5E080(name, pos, 0, -1, 0)`: play an SE at the position.
    fn se_play(&mut self, name: &str);
    /// `0x00A934C0` / `0x00A933E0` / `0x00A93450`.
    fn free_lists(&mut self);
    /// Vfunc 0 (1) / vfunc +4 (1) deleting destructors.
    fn delete0(&mut self, w: Handle);
    fn delete4(&mut self, w: Handle);
    /// `0x0091F210` + free / `0x0092B460` + free.
    fn body_free(&mut self, w: Handle);
    fn work884_free(&mut self, w: Handle);
    /// Vfunc +8(1.0, 0, 0) + `0x00EAA840` on the sound work.
    fn sound_stop(&mut self, w: Handle);
    /// `0x00A8C820`.
    fn effect_controllers_free(&mut self);
    /// `0x00983FD0(self)` / `0x009841C0(self)`.
    fn w9f4_release(&mut self);
    fn release_9841c0(&mut self);
    /// `0x00C5AD80(id)` / `0x00C4D100(id)`.
    fn marker_a58(&mut self, id: i32);
    fn marker_a5c(&mut self, id: i32);
    /// `0x00A81330` → `0x00A805F0` + `0x00A7C950`: end the child process.
    fn end_child(&mut self);
    /// `0x00A9D130`.
    fn base_free(&mut self);
    /// `0x0092BCD0` on the +0x884 work, its +0x20 byte, `0x0092B680`,
    /// `0x00928DE0`.
    fn work884_step(&mut self);
    fn work884_on(&mut self) -> bool;
    fn work884_active(&mut self) -> bool;
    fn work884_value(&mut self) -> f32;
}

/// `<id>_se_setobj_stop` at the object (after stopping the loop SE).
fn stop_se(s: &mut SetObj, h: &mut dyn SetObjHost) {
    if s.loop_89c != 0 {
        h.se_stop(s.loop_89c, 3.0);
        s.loop_89c = 0;
    }
    let mut id = h.id_name(s.id_4b0);
    id.truncate(9);
    h.se_play(&format!("{id}_se_setobj_stop"));
    s.se_898 = 0;
}

/// Original: 0x00AA12D0 (set-object cleanup).
pub fn setobj_free(s: &mut SetObj, h: &mut dyn SetObjHost) {
    if s.se_898 != 0 {
        stop_se(s, h);
    }
    h.free_lists();
    if let Some(w) = take(&mut s.hit_work_7b8) {
        h.delete0(w);
    }
    if let Some(w) = take(&mut s.proxy_7b0) {
        h.delete4(w);
    }
    if let Some(w) = take(&mut s.body_7b4) {
        h.body_free(w);
    }
    if s.sound_888 != 0 {
        h.sound_stop(s.sound_888);
        if let Some(w) = take(&mut s.sound_888) {
            h.delete0(w);
        }
    }
    h.effect_controllers_free();
    if let Some(w) = take(&mut s.work_884) {
        h.work884_free(w);
    }
    if s.w9f4 != 0 {
        h.w9f4_release();
    }
    if s.marker_a54 != 0 {
        if s.marker_a58 != -1 {
            h.marker_a58(s.marker_a58);
        }
        if s.marker_a5c != -1 {
            h.marker_a5c(s.marker_a5c);
        }
    }
    h.release_9841c0();
    h.end_child();
    h.base_free();
}

/// The visibility word +0x470..+0x472: culled when +0x470, +0x472 bit 7 and
/// +0x471 are all set.
pub fn culled(b470: u8, b471: u8, b472: u8) -> bool {
    b470 != 0 && b472 & 0x80 != 0 && b471 != 0
}

/// Original: 0x00AA14B0 (set-object pre-update): the base pre-update (done by
/// the caller through 0x00A9D2F0); with flag +0x4C0 bit 0, the +0x884 work
/// and not culled: the work steps, and when it is on, active and its value
/// is <= 0 (`PTR_0163B564` = 0.0) the stop SE plays.
pub fn setobj_pre_update(s: &mut SetObj, flags_4c0: u32, is_culled: bool, h: &mut dyn SetObjHost) {
    if flags_4c0 & 1 == 0 || s.work_884 == 0 || is_culled {
        return;
    }
    h.work884_step();
    if h.work884_on() && h.work884_active() && h.work884_value() <= 0.0 && s.se_898 != 0 {
        stop_se(s, h);
    }
}

fn take(h: &mut Handle) -> Option<Handle> {
    let v = std::mem::take(h);
    (v != 0).then_some(v)
}

// ---------------------------------------------------------------------------
// Weapons (0x00AA1C50 / 0x00AA1D30 / 0x00AA51D0)
// ---------------------------------------------------------------------------

/// Engine calls of the weapon members.
pub trait WeaponHost {
    /// `0x008F1F80` + vfunc +4 (1) on the proxy.
    fn proxy_free(&mut self, p: Handle);
    /// `0x00910DA0()` vfunc +0x28(&slot): release a body slot.
    fn body_release(&mut self, slot: Handle);
    /// `0x00A9D130`.
    fn base_free(&mut self);
    /// Owner (`0x00A7C8A0`) vfunc +0x260(v, model) / +0x258(v, give, model).
    fn owner_give(&mut self, v: u32);
    fn owner_take(&mut self, v: u32, give: bool);
    /// Vfunc +0xD8(1).
    fn vt_d8(&mut self);
    /// `0x00DDE300(lo, hi)`: a random float.
    fn rand(&mut self, lo: f32, hi: f32) -> f32;
    /// `0x00A99DC0(a, b, 180.0)`: the drop body.
    fn drop_body(&mut self, a: Vec4, b: Vec4, c: f32);
}

/// Original: 0x00AA1C50 (`BehaviorWeapon` cleanup): the proxy +0x7B0, the
/// body slots +0x8A0 and +0x8A8 (the latter also when +0x8A4 is set), then
/// 0x00A9D130.
pub fn weapon_free(proxy_7b0: &mut Handle, body_8a0: &mut Handle, body_8a8: &mut Handle, b8a4: u8, h: &mut dyn WeaponHost) {
    if let Some(p) = take(proxy_7b0) {
        h.proxy_free(p);
    }
    if *body_8a0 != 0 {
        h.body_release(*body_8a0);
    }
    *body_8a0 = 0;
    if *body_8a8 != 0 || b8a4 != 0 {
        h.body_release(*body_8a8);
        *body_8a8 = 0;
    }
    h.base_free();
}

/// Original: 0x00AA1D30 (weapon drop): hand over to the owner when `give` /
/// `take` are set; with a proxy +0x7B0 vfunc +0xD8(1); otherwise a drop body
/// with a random velocity in ±10 (x, y, z) and a random spin (±1, 1, ±1).
pub fn weapon_drop(v: u32, give: bool, take_: bool, has_proxy: bool, h: &mut dyn WeaponHost) {
    if give {
        h.owner_give(v);
    }
    if take_ {
        h.owner_take(v, give);
        return;
    }
    if has_proxy {
        h.vt_d8();
        return;
    }
    let vx = h.rand(-10.0, 10.0);
    let vy = h.rand(-10.0, 10.0);
    let vz = h.rand(-10.0, 10.0);
    let ax = h.rand(-1.0, 1.0);
    let az = h.rand(-1.0, 1.0);
    h.drop_body(Vec4::new(ax, 1.0, az, 1.0), Vec4::new(vx, vy, vz, 1.0), 180.0);
}

/// Engine calls of 0x00AA51D0.
pub trait WeaponLateHost {
    /// `0x00A9D3E0`.
    fn motion_hook(&mut self);
    /// `0x00A17A40`.
    fn pose(&mut self);
    /// `0x0091DF60` + `0x01005140`: the drop body's matrix.
    fn body_matrix(&mut self) -> Mat;
    /// `0x00A12210(0)`: bone 0 present.
    fn has_bone0(&mut self) -> bool;
    /// Store a matrix (+0x10) into bone 0 or the object and set its +0xA2
    /// bit 2.
    fn store(&mut self, bone0: bool, m: Mat);
    /// `0x009FDDE0`: delete the object.
    fn delete(&mut self);
}

/// Original: 0x00AA51D0 (`BehaviorWeapon` +0x54 late update).
pub fn weapon_late(id_4a0: u32, has_body_8a0: bool, delete_hidden_87c: bool, is_culled: bool, h: &mut dyn WeaponLateHost) {
    h.motion_hook();
    if id_4a0 == 100 {
        h.pose();
        return;
    }
    if !has_body_8a0 {
        return;
    }
    let m = h.body_matrix();
    let b = h.has_bone0();
    h.store(b, m);
    h.pose();
    if delete_hidden_87c && is_culled {
        h.delete();
    }
}

// ---------------------------------------------------------------------------
// 0x00AA2970 skill damage scale
// ---------------------------------------------------------------------------

/// Original: 0x00AA2970 (damage scale from the player's skill data): 1 unless
/// +0xE80 is set and the player (`0x00AC45B0`) is a `Pl0000`-family object
/// (class `DAT_01BE9C38`). Then: 0 without its class data; else `skill`
/// (`0x00A8FE70(0x96)`) when non-zero, otherwise the class data value
/// (vfunc +0x34(0x96)).
pub fn skill_damage_scale(e80: u32, player: Option<Option<(f32, f32)>>) -> f32 {
    if e80 == 0 {
        return 1.0;
    }
    match player {
        None => 1.0,
        Some(None) => 0.0,
        Some(Some((class_value, skill))) => {
            if skill == 0.0 {
                class_value
            } else {
                skill
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 0x00AA36F0 motion bookkeeping
// ---------------------------------------------------------------------------

/// One 0x1C-byte motion-bound entry of +0x7A0 (+0x10 its motion id).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoundEntry {
    pub handle: Handle,
    pub motion_10: i32,
}

/// Engine calls of 0x00AA36F0.
pub trait BookHost {
    /// Model present with +0x94 bit 0.
    fn model_on(&mut self) -> bool;
    /// `0x00E36970(key)` (`None` without a player).
    fn key_frame(&mut self, key: i32) -> Option<f32>;
    /// `0x00E33270(name)`.
    fn slot_of_name(&mut self, name: &str) -> i32;
    /// `0x00E3E620`, `0x00E22E40`, `0x00E3F050`: the motion player passes.
    fn player_passes(&mut self);
    /// `0x00A94DB0(id)`: motion of a map id finished.
    fn finished_id(&mut self, id: i32) -> bool;
    /// `0x00A9F760(id)` (motion-layer window, ported in `player/`).
    fn layer_window(&mut self, id: i32) -> bool;
    /// `0x00A8C9F0(entry)`: stop a bound entry.
    fn bound_stop(&mut self, e: Handle);
    /// `0x00D77270(0x00A95CA0(0), 0)`: effect attr done.
    fn attr_done(&mut self, e: Handle) -> bool;
    /// `0x00D7B0F0` / `0x00D773C0()` vfunc +0x10.
    fn attr_stop(&mut self, e: Handle);
    fn attr_unregister(&mut self, e: Handle);
    /// `0x00A96270`: refresh +0x790 / +0x794.
    fn read_790(&mut self);
}

/// Original: 0x00AA36F0 (`Behavior` +0x64 motion bookkeeping) and its thunk
/// 0x00AA4AC0 (`BehaviorAppBase` +0x64). Each map entry gets its key's frame
/// (+0x28, -1 without a player) and +0x2C = 1 when its name no longer plays
/// (the erase branch `0x00AA2A50` is unreachable in the exe: +0x2C is cleared
/// right before the test); the player passes run; bound entries whose motion
/// finished or left its layer window are stopped and erased; finished
/// effect attrs are stopped, erased and unregistered; then +0x790.
pub fn bookkeeping(
    map: &mut [NamedEntry],
    played_778: &mut u32,
    bound: Option<&mut Vec<BoundEntry>>,
    attrs: Option<&mut Vec<EffectAttr>>,
    h: &mut dyn BookHost,
) {
    if !h.model_on() {
        return;
    }
    *played_778 = 0;
    for e in map.iter_mut() {
        e.frame_28 = h.key_frame(e.key).unwrap_or(-1.0);
        e.missing_2c = h.slot_of_name(&e.name) == -1;
    }
    h.player_passes();
    if let Some(b) = bound {
        let mut i = 0;
        while i < b.len() {
            let id = b[i].motion_10;
            let keep = id == 0 || (!h.finished_id(id) && h.layer_window(id));
            if keep {
                i += 1;
            } else {
                h.bound_stop(b[i].handle);
                b.remove(i);
            }
        }
    }
    if let Some(a) = attrs {
        let mut i = 0;
        while i < a.len() {
            let e = a[i].handle;
            if h.attr_done(e) {
                h.attr_stop(e);
                h.attr_unregister(e);
                a.remove(i);
            } else {
                i += 1;
            }
        }
    }
    h.read_790();
}

// ---------------------------------------------------------------------------
// Hit volumes by name (0x00AA3A10 / 0x00AA3CE0)
// ---------------------------------------------------------------------------

/// Original: 0x00AA3A10 (+0x380 = id on every hit volume of a name;
/// `0x00A93660` collects at most 256).
pub fn set_volume_ids(vols: &mut [(String, u32)], name: &str, id: u32) {
    for v in vols.iter_mut().filter(|v| v.0 == name).take(256) {
        v.1 = id;
    }
}

/// Original: 0x00AA3CE0 (`0x00D771D0(value)` on every hit volume of a name).
pub fn volumes_named(vols: &[(String, Handle)], name: &str, mut f: impl FnMut(Handle)) {
    for v in vols.iter().filter(|v| v.0 == name).take(256) {
        if v.1 != 0 {
            f(v.1);
        }
    }
}

// ---------------------------------------------------------------------------
// 0x00AA5700 bullet init
// ---------------------------------------------------------------------------

/// Engine calls of the bullet init.
pub trait BulletHost {
    /// `0x00DE4550("_col.hkx", 0)`: the collision file.
    fn col_file(&mut self) -> Handle;
    /// `0x00DD3500(0x3C)` + `0x008F4670`: a proxy.
    fn proxy_new(&mut self) -> Handle;
    /// `0x008F6410(model, file, 0x00DE46D0("_col.hkx"))`, `0x008F2CD0(1)`,
    /// vfunc +0xDC(0), `0x008F40F0(self)`, vfunc +0x114(room), then
    /// `0x008F1600(0x100)` / `(0x80)`.
    fn proxy_setup(&mut self, p: Handle, room: u32);
    /// `0x004039A0(0, owner, 0)`.
    fn owner_link(&mut self);
    /// `0x00DFFB20(+0xDB0)`.
    fn dffb20(&mut self);
    /// `0x00A8C8B0(id, ..)`: effect 0 at the object.
    fn effect0(&mut self, id: u32);
    /// `0x00ACB220(+0x944, 4.0, 0.5)`.
    fn kind11_effect(&mut self, w944: u32, a: f32, b: f32);
    /// `0x00900480()` vfunc +4(pos, 0.7, 6, room, 0) → `0x008F9610(.., 0x100,
    /// 1)`, `0x00903ED0`, `0x00900BD0`: the phantom.
    fn phantom(&mut self, radius: f32, layer: u32, room: u32);
}

/// Original: 0x00AA5700 (bullet object init). Returns the proxy (+0x7B0)
/// and the new flag words (+0xFE0, +0xFDC).
pub fn bullet_init(id_4b0: u32, kind_930: u32, w944: u32, room_b9c: u32, flags: (u32, u32), h: &mut dyn BulletHost) -> (Handle, u32, u32) {
    let mut proxy = 0;
    if h.col_file() != 0 {
        proxy = h.proxy_new();
        if proxy != 0 {
            h.proxy_setup(proxy, room_b9c);
        }
    }
    h.owner_link();
    h.dffb20();
    h.effect0(id_4b0);
    let (mut fe0, mut fdc) = flags;
    if kind_930 == 0x11 {
        h.kind11_effect(w944, 4.0, 0.5);
        fe0 |= 0x800;
        fdc |= 0x1000_0000;
    }
    h.phantom(0.7, 6, room_b9c);
    (proxy, fe0, fdc)
}

// ---------------------------------------------------------------------------
// Member destructor bodies
// ---------------------------------------------------------------------------

/// One step of a destructor body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A callee run `n` times.
    Call(u32, u8),
    /// An inline pointer array at an offset: its count +8 cleared, its
    /// storage freed (`0x00DD48D0(.., 0)`) when owned (+0xC), base / size
    /// cleared.
    Array(u16),
    /// The vtable set to a class.
    Vtable(&'static str),
}

use Step::*;

const ARR: u32 = 0x00A6_0400;
const HND: u32 = 0x0090_5CE0;
const EFF: u32 = 0x00EA_A9B0;
const BASE: u32 = 0x004E_CE70;

/// Original: 0x00AA7000 (behaviour destructor body with nav / effect members).
pub const DTOR_AA7000: &[Step] = &[
    Call(0x009C_F300, 1),
    Call(HND, 2),
    Call(EFF, 2),
    Call(ARR, 1),
    Vtable("Behavior"),
    Call(0x00A8_7DC0, 1),
    Array(0x67C),
    Call(0x009F_88E0, 1),
];
/// Original: 0x00AABCC0 (`Em0010` destructor body).
pub const DTOR_EM0010: &[Step] = &[Call(ARR, 2), Call(HND, 8), Call(EFF, 3), Call(HND, 1), Call(EFF, 7), Call(BASE, 1)];
/// Original: 0x00AAC070 (`Em0020` destructor body).
pub const DTOR_EM0020: &[Step] = &[Call(ARR, 1), Call(HND, 4), Array(0x118C), Call(EFF, 1), Call(BASE, 1)];
/// Original: 0x00AAC700 (bullet class destructor body).
pub const DTOR_BULLET: &[Step] = &[Call(ARR, 1), Call(HND, 1), Call(ARR, 1), Call(HND, 6), Call(EFF, 9), Call(BASE, 1)];
/// Original: 0x00AAE1E0 (`Em0200` destructor body).
pub const DTOR_EM0200: &[Step] = &[Call(EFF, 1), Call(ARR, 1), Call(EFF, 18), Call(HND, 3), Call(EFF, 10), Call(BASE, 1)];
/// Original: 0x00AAE660 (`Em020a` destructor body).
pub const DTOR_EM020A: &[Step] = &[Call(EFF, 3), Call(HND, 3), Call(EFF, 11), Call(BASE, 1)];
/// Original: 0x00AB7D80 (`cPl0000SaiWeapon` deleting destructor; frees the
/// object with flag bit 0).
pub const DTOR_SAI_WEAPON: &[Step] = &[Call(HND, 1), Call(EFF, 1), Call(0x00AA_7180, 1)];
/// Original: 0x00AB8D90 (`Ba0012` deleting destructor).
pub const DTOR_BA0012: &[Step] = &[Call(EFF, 2), Call(0x0040_D3F0, 1)];
/// Original: 0x00AC35D0 (`Pl0000` deleting destructor).
pub const DTOR_PL0000: &[Step] = &[Call(0x00AC_13C0, 1)];
/// Original: 0x00AAFF30 (`Ba0012` constructor): base ctor, vtable, six
/// handle inits (`0x00A7C930`), an effect member (`0x00EAA060`).
pub const CTOR_BA0012: &[Step] = &[Call(0x00AC_3E80, 1), Vtable("Ba0012"), Call(0x00A7_C930, 6), Call(0x00EA_A060, 1)];

/// Run a destructor body; `free` runs last for deleting destructors with
/// flag bit 0.
pub fn run_steps(steps: &[Step], flags: u8, deleting: bool, mut f: impl FnMut(Step), free: impl FnOnce()) {
    for s in steps {
        match *s {
            Call(a, n) => (0..n).for_each(|_| f(Call(a, 1))),
            other => f(other),
        }
    }
    if deleting && flags & 1 != 0 {
        free();
    }
}

/// An inline pointer array (base, count, size, owned) as freed by the
/// [`Step::Array`] step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineArray {
    pub base: Handle,
    pub size: u32,
    pub count: u32,
    pub owned: u32,
}

impl InlineArray {
    pub fn release(&mut self, free: impl FnOnce(Handle)) {
        if self.base == 0 {
            return;
        }
        self.count = 0;
        if self.owned != 0 {
            free(self.base);
            self.owned = 0;
        }
        self.base = 0;
        self.size = 0;
    }
}

/// Original: 0x00AC3220 / 0x00AC3280 (array destructors): clear (`0x00ABC750`
/// / `0x00ABC7C0`), drop the allocator reference (+0x14: use count +4 → vfunc
/// +4, weak count +8 → vfunc +8), then base, count cleared (size only when
/// there was storage).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RcArray {
    pub base_4: Handle,
    pub size_8: u32,
    pub count_c: u32,
    pub alloc_14: Option<(i32, i32)>,
}

impl RcArray {
    /// Returns (destroy, delete) of the allocator.
    pub fn destroy(&mut self, clear: impl FnOnce(&mut Self)) -> (bool, bool) {
        clear(self);
        let mut out = (false, false);
        if let Some((uses, weak)) = self.alloc_14.as_mut() {
            *uses -= 1;
            if *uses == 0 {
                out.0 = true;
                *weak -= 1;
                out.1 = *weak == 0;
            }
        }
        let had = self.base_4 != 0;
        self.count_c = 0;
        self.base_4 = 0;
        if had {
            self.size_8 = 0;
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Attack work / hit pool / instruction list
// ---------------------------------------------------------------------------

/// The 0x3C-byte attack work +0x644 (after `0x00A7F290(0)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AttackWork {
    pub id_4: u16,
    pub b6: u8,
    pub w8_1c: [u32; 6],
    pub scale_20: [f32; 4],
    pub f30: f32,
    pub w34: i32,
    pub w38: u32,
}

impl Default for AttackWork {
    fn default() -> Self {
        Self { id_4: 0xFFFF, b6: 0xFF, w8_1c: [0; 6], scale_20: [1.0; 4], f30: 1.0, w34: -1, w38: 0 }
    }
}

/// The 0x1C-byte hit pool +0x648: 16 entries of 0x10 bytes in a 0x110-byte
/// block aligned to 0x20 (`0x00DD29B0`), +0x18 the block end - 0x10.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HitPool {
    pub base_0: u32,
    pub storage_4: Handle,
    pub cap_8: u32,
    pub count_c: u32,
    pub w10: u32,
    pub w14: u32,
    pub end_18: u32,
}

/// Original: 0x00ABAD90 (create the attack work and the hit pool). `alloc`
/// is `0x00DD29B0(0x110, 0x20, 0, 0)`; `init` is `0x00AA8F60`.
pub fn attack_works_new(alloc: impl FnOnce() -> Handle, init: impl FnOnce(&mut HitPool)) -> (AttackWork, HitPool) {
    let mut p = HitPool::default();
    let s = alloc();
    p.storage_4 = s;
    if s != 0 {
        p.cap_8 = 0x10;
        p.count_c = 0;
        p.end_18 = s + 0x100;
        init(&mut p);
    }
    (AttackWork::default(), p)
}

/// Original: 0x00AC1F70 (free the attack work and the hit pool): the pool's
/// block (`0x00DD48D0`) and its words reset to word 0, twice as in the exe.
pub fn attack_works_free(work: &mut Option<AttackWork>, pool: &mut Option<HitPool>, mut free_block: impl FnMut(Handle)) {
    *work = None;
    if let Some(p) = pool.as_mut() {
        for _ in 0..2 {
            if p.storage_4 != 0 {
                free_block(p.storage_4);
                p.storage_4 = 0;
                p.cap_8 = 0;
                p.count_c = 0;
                p.w10 = p.base_0;
                p.w14 = p.base_0;
                p.end_18 = p.base_0;
            }
        }
    }
    *pool = None;
}

/// The instruction list +0x63C and the signal work +0x638 of 0x00AC1EE0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InstrWorks {
    /// Reserved capacity (`0x00ABC930(0x20)`).
    pub instr_cap: u32,
    /// The signal work's +0x18 word (0); `None` when out of memory.
    pub signal: Option<u32>,
}

/// Original: 0x00AC1EE0 (create the instruction list (32) and the signal work
/// (0x20 bytes, `0x00DD7240` init)).
pub fn instr_works_new() -> InstrWorks {
    InstrWorks { instr_cap: 0x20, signal: Some(0) }
}

/// Original: 0x00AC2010 (create the collision list +0x7B8: the old one
/// deleted, a new pointer array reserving 0x80 entries).
pub fn collision_list_new(old: &mut Option<Vec<Handle>>, mut delete: impl FnMut(Vec<Handle>)) {
    if let Some(o) = old.take() {
        delete(o);
    }
    *old = Some(Vec::with_capacity(0x80));
}

/// Original: 0x00AC0A70 (`Pl0000` +4: the class info `DAT_01BE9DB8`).
pub const PL0000_CLASS: u32 = 0x01BE_9DB8;

// ---------------------------------------------------------------------------
// 0x00ABAEC0 / 0x00AC2080 attack collection
// ---------------------------------------------------------------------------

/// One active attack of a hit volume (`0x00D77EC0(i)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VolAttack {
    /// +0x20 point (w = +0x2C), +0x30 / +0x40 the two segment points, +0x50
    /// radius / power.
    pub point_20: Vec4,
    pub p30: Vec4,
    pub p40: Vec4,
    pub r50: f32,
    /// +0x14 secondary owner present.
    pub w14: u32,
    /// The direction carried in from the attack's +0x60 record
    /// (`0x0043E160`). Inferred: the decompile shows it only as stack words.
    pub dir: Vec3,
}

/// The collected record (the fields 0x00ABAEC0 sets of its 0x150 bytes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CollectedAttack {
    pub point: Vec4,
    pub p30: Vec4,
    pub p40: Vec4,
    pub radius: f32,
    pub id: u32,
    pub layer: u32,
    pub dir: Vec3,
    pub yaw: Option<f32>,
    pub flags: u32,
    pub damage: Option<i32>,
}

/// Original: 0x00ABAEC0 (collect the attacks of the hit volumes with an id;
/// 0x00AC2080 does it into the object's list +0x678). A weak direction
/// (|d|² <= 0.01) is replaced by the object position − the point; when that
/// is longer than 0.01 it is normalised and its yaw atan2(x, z) kept. Objects
/// of class `DAT_01BE9C3C` with +0xE80 add flag 0x40000 and the skill damage
/// (`0x00AA2970`, as an int). `layer` is `0x00D771E0` of the volume.
pub fn collect_attacks(
    vols: &[(Vec<VolAttack>, u32)],
    id: u32,
    pos: Vec4,
    skill: Option<f32>,
    out: &mut Vec<CollectedAttack>,
    cap: usize,
) {
    for (atks, layer) in vols {
        for a in atks {
            let mut r = CollectedAttack {
                point: a.point_20,
                p30: a.p30,
                p40: a.p40,
                radius: a.r50,
                id,
                layer: *layer,
                dir: a.dir,
                ..Default::default()
            };
            if r.dir.length_squared() <= 0.010_000_001 {
                let d = pos - a.point_20;
                let d3 = d.truncate();
                let l2 = d3.length_squared();
                if l2 > 0.0001 {
                    r.dir = d3 / l2.sqrt();
                    r.yaw = Some(r.dir.x.atan2(r.dir.z));
                }
            }
            if out.len() < cap {
                if let Some(s) = skill {
                    r.flags |= 0x4_0000;
                    r.damage = Some(crate::obj_base_a9c::ftol(s));
                }
                out.push(r);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtor_lists() {
        let mut n = 0;
        run_steps(DTOR_EM0200, 0, false, |s| {
            if s == Call(EFF, 1) {
                n += 1
            }
        }, || {});
        assert_eq!(n, 29);
        let mut freed = false;
        run_steps(DTOR_PL0000, 1, true, |_| {}, || freed = true);
        assert!(freed);
    }

    #[test]
    fn pools_and_works() {
        let (w, p) = attack_works_new(|| 0x1000, |_| {});
        assert_eq!(w.w34, -1);
        assert_eq!(w.scale_20, [1.0; 4]);
        assert_eq!((p.cap_8, p.end_18), (16, 0x1100));
        let mut wo = Some(w);
        let mut po = Some(p);
        let mut freed = vec![];
        attack_works_free(&mut wo, &mut po, |b| freed.push(b));
        assert_eq!(freed, [0x1000]);
        assert!(wo.is_none() && po.is_none());
    }

    #[test]
    fn scales_and_ground() {
        assert_eq!(skill_damage_scale(0, None), 1.0);
        assert_eq!(skill_damage_scale(1, Some(None)), 0.0);
        assert_eq!(skill_damage_scale(1, Some(Some((2.0, 0.0)))), 2.0);
        assert_eq!(skill_damage_scale(1, Some(Some((2.0, 3.0)))), 3.0);
        assert_eq!(ground_info(Some(Contact { material: Some(5), owner_id: None })), Some((5, STAGE_OWNER)));
        assert_eq!(ground_info(None), None);
        assert!(culled(1, 1, 0x80) && !culled(1, 0, 0x80));
    }

    #[test]
    fn hit_dispatch_moves_translation() {
        let h = HitIn {
            m_40: crate::camera_core::IDENTITY,
            point_100: Vec3::new(1.0, 2.0, 3.0),
            bone_84: -1,
            kind_144: 4,
            w12c: 0,
        };
        match hit_dispatch(&h) {
            HitCall::Effect { m, kind, .. } => {
                assert_eq!(kind, 4);
                assert_eq!(&m[12..15], &[1.0, 2.0, 3.0]);
            }
            _ => panic!(),
        }
        assert_eq!(hit_dispatch(&HitIn { bone_84: 3, ..h }), HitCall::Bone);
    }

    #[test]
    fn weak_direction_points_at_object() {
        let a = VolAttack { point_20: Vec4::new(0.0, 0.0, 0.0, 1.0), ..Default::default() };
        let mut out = vec![];
        collect_attacks(&[(vec![a], 0xB)], 7, Vec4::new(2.0, 0.0, 0.0, 1.0), Some(1.6), &mut out, 4);
        assert_eq!(out[0].dir, Vec3::X);
        assert!((out[0].yaw.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(out[0].flags, 0x4_0000);
    }
}
