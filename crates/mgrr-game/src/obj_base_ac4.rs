//! Object base members in 0x00AC4140..0x00AC8DD0 (`Blade engine: Object
//! base`): `BehaviorEmBase` hooks (init, pre / post update, shadow work),
//! the player queries, the difficulty-scaled class data reads, parts models
//! and owner-bone followers, the path rays, and the body-object delegators.
//!
//! Engine calls that are not ported go through host traits (one method per
//! exe callee, named in its doc comment).
#![allow(dead_code)]

use bevy::prelude::{Vec3, Vec4};

use crate::camera_core::{mul, Mat};
use crate::obj_base_a9b::Handle;

// ---------------------------------------------------------------------------
// Player queries
// ---------------------------------------------------------------------------

/// `DAT_01BE9DB8`: the `Pl0000` class info.
pub const CLASS_PL0000: u32 = 0x01BE_9DB8;
/// `DAT_01BE9C24`: the `BehaviorAppBase` class info.
pub const CLASS_APP_BASE: u32 = 0x01BE_9C24;
/// `DAT_01DC526C`: the class 0x00AC7150 tests.
pub const CLASS_AC7150: u32 = 0x01DC_526C;

/// The player lookups of the queries.
pub trait PlayerWorld {
    /// `0x00C13920()` non-null, then its vfunc +0x28(0): the player process.
    fn player_process(&mut self) -> Handle;
    /// `0x00A7C8A0` on a process: its object (0 none).
    fn object_of(&mut self, proc_: Handle) -> Handle;
    /// Vfunc +4(class) + `0x00DD6D80`: the RTTI test.
    fn is_class(&mut self, obj: Handle, class: u32) -> bool;
}

/// Original: 0x00AC45B0 (the player process; 0 without a manager).
pub fn player_process(w: &mut dyn PlayerWorld) -> Handle {
    w.player_process()
}

/// Original: 0x00AC5C40 (the player object; 0 without a process).
pub fn player_object(w: &mut dyn PlayerWorld) -> Handle {
    let p = w.player_process();
    if p == 0 {
        return 0;
    }
    w.object_of(p)
}

/// Original: 0x00AC8120 (the player as `Pl0000`, or 0).
pub fn player_pl0000(w: &mut dyn PlayerWorld) -> Handle {
    let o = player_object(w);
    if o != 0 && w.is_class(o, CLASS_PL0000) {
        o
    } else {
        0
    }
}

/// A test on the `Pl0000` player: false when there is none.
pub fn player_test(w: &mut dyn PlayerWorld, test: impl FnOnce(Handle) -> bool) -> bool {
    let o = player_pl0000(w);
    o != 0 && test(o)
}

/// Original: 0x00AC8190 (player vfunc +0x354), 0x00AC82F0 (vfunc +0x32C,
/// busy), 0x00AC8350 (`0x00B8C050`), 0x00AC8410 (`0x00B8BB10`): the named
/// test through [`player_test`].
pub fn player_flag(w: &mut dyn PlayerWorld, test: impl FnOnce(Handle) -> bool) -> bool {
    player_test(w, test)
}

/// Original: 0x00AC5E20 (`0x00B7E570` on the player object; no class test).
pub fn player_b7e570(w: &mut dyn PlayerWorld, test: impl FnOnce(Handle) -> bool) -> bool {
    let o = player_object(w);
    o != 0 && test(o)
}

/// Original: 0x00AC81F0 (offset 0) and 0x00AC8270 (offset 2.0): the screen
/// position of a point through the player's `0x00BC3C20`; (0, 0) without a
/// `Pl0000` player.
pub fn player_screen_pos(w: &mut dyn PlayerWorld, far: bool, project: impl FnOnce(Handle, f32) -> (f32, f32)) -> (f32, f32) {
    let o = player_pl0000(w);
    if o == 0 {
        return (0.0, 0.0);
    }
    project(o, if far { 2.0 } else { 0.0 })
}

/// Original: 0x00AC7150 (the object when it is of class `DAT_01DC526C`).
pub fn cast_ac7150(w: &mut dyn PlayerWorld, obj: Handle) -> Handle {
    if obj != 0 && w.is_class(obj, CLASS_AC7150) {
        obj
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Difficulty-scaled class data
// ---------------------------------------------------------------------------

/// The class data work +0x754 (vfuncs by byte offset).
pub trait ClassData {
    fn int(&mut self, vf: u32, arg: u32) -> i32;
    fn float(&mut self, vf: u32, arg: u32) -> f32;
}

/// Vfunc of the first difficulty set (0x00AC4790) by difficulty
/// (`0x009C4BF0`, 0x00AC4780); difficulty 1 and others have none.
pub fn diff_vf_a(diff: u32) -> Option<u32> {
    match diff {
        0 => Some(0x5C),
        2 => Some(0x64),
        3 => Some(0x6C),
        4 => Some(0x74),
        _ => None,
    }
}

/// Vfunc of the second set (0x00AC4820).
pub fn diff_vf_b(diff: u32) -> Option<u32> {
    diff_vf_a(diff).map(|v| v + 4)
}

/// Original: 0x00AC4790 / 0x00AC4820 (difficulty value; 0 without class
/// data or for difficulty 1).
pub fn diff_value(cd: Option<&mut dyn ClassData>, diff: u32, second: bool) -> f32 {
    let vf = if second { diff_vf_b(diff) } else { diff_vf_a(diff) };
    match (cd, vf) {
        (Some(c), Some(v)) => c.float(v, 0),
        _ => 0.0,
    }
}

/// Original: 0x00AC84D0 (vfunc +4) / 0x00AC8520 (vfunc +8, second set): the
/// int, replaced by the difficulty value (as an int) when that is > 0.
pub fn diff_int(cd: Option<&mut dyn ClassData>, arg: u32, diff: u32, second: bool) -> i32 {
    let Some(c) = cd else { return 0 };
    let v = c.int(if second { 8 } else { 4 }, arg);
    let d = crate::obj_base_a9c::ftol(diff_value(Some(c), diff, second));
    if d > 0 {
        d
    } else {
        v
    }
}

/// Original: 0x00AC8570 (float vfunc +0x34, replaced when the difficulty
/// value is > 0).
pub fn diff_float(cd: Option<&mut dyn ClassData>, arg: u32, diff: u32) -> f32 {
    let Some(c) = cd else { return 0.0 };
    let v = c.float(0x34, arg);
    let d = diff_value(Some(c), diff, false);
    if d <= 0.0 {
        v
    } else {
        d
    }
}

/// Original: 0x00AC85C0 (float by kind 5..8: vfuncs +0x34 / +0x3C / +0x44 /
/// +0x4C, other kinds 0; replaced when the difficulty value is non-zero).
pub fn diff_float_kind(cd: Option<&mut dyn ClassData>, kind: u32, arg: u32, diff: u32) -> f32 {
    let Some(c) = cd else { return 0.0 };
    let v = match kind {
        5..=8 => c.float(0x34 + (kind - 5) * 8, arg),
        _ => 0.0,
    };
    let d = diff_value(Some(c), diff, false);
    if d == 0.0 {
        v
    } else {
        d
    }
}

/// Original: 0x00AC8660 (int by kind 0..4: vfuncs +0x24 / +0x2C / +0x7C /
/// +0x84 / +0x8C, other kinds 0; replaced when the difficulty value as an
/// int is non-zero).
pub fn diff_int_kind(cd: Option<&mut dyn ClassData>, kind: u32, arg: u32, diff: u32) -> i32 {
    let Some(c) = cd else { return 0 };
    let vf = match kind {
        0 => Some(0x24),
        1 => Some(0x2C),
        2 => Some(0x7C),
        3 => Some(0x84),
        4 => Some(0x8C),
        _ => None,
    };
    let v = vf.map_or(0, |f| c.int(f, arg));
    let d = crate::obj_base_a9c::ftol(diff_value(Some(c), diff, false));
    if d != 0 {
        d
    } else {
        v
    }
}

// ---------------------------------------------------------------------------
// Screen / misc
// ---------------------------------------------------------------------------

/// Original: 0x00AC48F0 (bone on screen): the projected point (`0x00D9FA80`:
/// x, y and its 4th word) lies in (0, width) × (0, height) of the viewport
/// (`0x00F98A90` / `0x00F98AA0`, each tested as half ± half) and its 4th
/// word is above 1.0. False when the bone is missing.
pub fn on_screen(proj: Option<Vec4>, width: i32, height: i32) -> bool {
    let Some(p) = proj else { return false };
    let (hw, hh) = (width as f32 * 0.5, height as f32 * 0.5);
    p.w > 1.0 && hw - hw < p.x && p.x < hw + hw && hh - hh < p.y && p.y < hh + hh
}

/// Original: 0x00AC4C70 (material-swap texture): mode 0 / 1 / 2 take the
/// texture set at +0xA64 / +0xA6C / +0xA74 (`0x00DE3550` → `0x00DE3560`,
/// `0x009F8930`); +0xA80 = 1 for mode 0, else 0. False without +0xA7C or for
/// other modes.
pub fn swap_texture_set(has_a7c: bool, mode: u32, a80: &mut u32, mut apply: impl FnMut(u32)) -> bool {
    if !has_a7c {
        return false;
    }
    let set = match mode {
        0 => 0xA64,
        1 => 0xA6C,
        2 => 0xA74,
        _ => return false,
    };
    apply(set);
    *a80 = (mode == 0) as u32;
    true
}

/// Original: 0x00AC5C10 (`Wpc001` / `Wpb004` +0x324) and 0x00AC66D0
/// (`BehaviorDatsu` +0x48): empty.
pub fn nop() {}

/// Original: 0x00AC5790 (`Wpc001` / `Wpb004` +0x118: `0x00A91E10(x)` non-null).
pub fn has_model_work(x: Handle) -> bool {
    x != 0
}

/// Original: 0x00AC5C60 (`Wpc001` / `Wpb004` +0xC8): `0x00A8BFA0(on)` then
/// the proxy's vfunc +0xDC(on as 1 / 0).
pub fn set_visible(on: bool, has_proxy: bool, mut base: impl FnMut(bool), mut proxy: impl FnMut(u32)) {
    base(on);
    if has_proxy {
        proxy(on as u32);
    }
}

/// Original: 0x00AC6F30 (request action 1, `0x00A8CAF0(1, 0, 0, 0)`; without
/// +0x870 the +0x76C object's +0xBAC is cleared).
pub fn request_action1(w870: u32, mut request: impl FnMut(), mut clear_bac: impl FnMut()) {
    request();
    if w870 == 0 {
        clear_bac();
    }
}

// ---------------------------------------------------------------------------
// BehaviorEmBase
// ---------------------------------------------------------------------------

/// Engine calls of the `BehaviorEmBase` hooks.
pub trait EmHost {
    /// `0x00A982F0`: base +0x30.
    fn base_30(&mut self);
    /// `0x00C1B9A0()` vfunc +0x34(0): HUD report.
    fn hud_report(&mut self);
    /// `0x00AA0CB0`: `BehaviorAppBase` post-update.
    fn app_post(&mut self);
    /// Vfunc +0x128 / +0x32C / +0x360 / +0x314.
    fn vt_128(&mut self);
    fn vt_32c(&mut self);
    fn vt_360(&mut self, v: u32);
    fn vt_314(&mut self);
    /// `0x00A8C760(bit)`: object flag.
    fn flag(&mut self, bit: u32) -> bool;
    /// `0x00A92F90` / `0x00A92FB0`: time group.
    fn time_group(&mut self) -> u32;
    /// `0x00A9F960`: shadow work update.
    fn shadow_update(&mut self);
    /// Parent process (`0x00A81330`) present; `0x00E08600(group)` on it.
    fn has_parent(&mut self) -> bool;
    fn parent_time_group(&mut self, g: u32);
    /// `0x00E049B0`: time scale.
    fn time_scale(&mut self) -> f32;
    /// `0x00A8D280`: hit pool reset.
    fn hit_pool_reset(&mut self);
    /// `0x00A8EEA0`: the value stored into the hit work +0x44.
    fn hit_time(&mut self) -> u32;
    /// `0x00A92B10(..)` for slot 0 / 1 (the two look targets).
    fn look(&mut self, slot: u32);
    /// `0x00C3DAC0(+0x40, +0xD94)`.
    fn c3dac0(&mut self);
    /// `0x00AA0C90`: `BehaviorAppBase` pre-update.
    fn app_pre(&mut self);
    /// `0x00A99040` / `0x00AA36F0` / `0x00A93170` / `0x00AA15C0`.
    fn a99040(&mut self);
    fn bookkeeping(&mut self);
    fn a93170(&mut self);
    fn aa15c0(&mut self);
    /// `0x00D773C0()` vfunc +0x10(e).
    fn unregister(&mut self, e: Handle);
    /// `0x009FD880`.
    fn fd880(&mut self) -> bool;
}

/// Original: 0x00AC4140 (`BehaviorEmBase` +0x30: base, then the model work's
/// id +0xB0 = +0xAB8).
pub fn em_30(model_work_588: Option<&mut u32>, id_ab8: u32, h: &mut dyn EmHost) {
    h.base_30();
    if let Some(w) = model_work_588 {
        *w = id_ab8;
    }
}

/// Original: 0x00AC4160 (HUD report).
pub fn hud_report(h: &mut dyn EmHost) {
    h.hud_report();
}

/// Original: 0x00AC4190 (`BehaviorEmBase` +0x50: app post-update, vfunc
/// +0x128).
pub fn em_post(h: &mut dyn EmHost) {
    h.app_post();
    h.vt_128();
}

/// Original: 0x00AC4B50 (`BehaviorEmBase` +0x248: vfunc +0x360(v)).
pub fn em_248(v: u32, h: &mut dyn EmHost) {
    h.vt_360(v);
}

/// Original: 0x00AC4B90 (`BehaviorEmBase` +0x228: flag 0x1D clear).
pub fn em_228(h: &mut dyn EmHost) -> bool {
    !h.flag(0x1D)
}

/// Original: 0x00AC4BD0 (end the child process: `0x00A81330` →
/// `0x00A805F0`, `0x00A7C950`).
pub fn end_child(child: Handle, mut end: impl FnMut(Handle)) {
    if child != 0 {
        end(child);
    }
}

/// The shadow work fields (+0x900..+0x918).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadowWork {
    pub pos_900: Vec4,
    pub group_918: u32,
}

/// Original: 0x00AC8050 (`BehaviorEmBase` +0x128): with a model, the time
/// group and position +0x50 go into the shadow work, then its update.
pub fn shadow_sync(has_model: bool, pos_50: Vec4, s: &mut ShadowWork, h: &mut dyn EmHost) {
    if !has_model {
        return;
    }
    s.group_918 = h.time_group();
    s.pos_900 = pos_50;
    h.shadow_update();
}

/// The words of 0x00AC7E90.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmPre {
    /// +0xA88 player process, +0xA84 its object as `BehaviorAppBase`.
    pub player_a88: Handle,
    pub player_obj_a84: Handle,
    /// +0x910 time scale, +0xD84.
    pub scale_910: f32,
    pub wd84: u32,
    /// +0xBF0 hit work present, +0x878 look enabled.
    pub hit_work_bf0: Option<u32>,
    pub look_878: u32,
}

/// Original: 0x00AC7E90 (`BehaviorEmBase` +0x48 pre-update).
pub fn em_pre(s: &mut EmPre, w: &mut dyn PlayerWorld, h: &mut dyn EmHost) {
    s.player_a88 = w.player_process();
    s.player_obj_a84 = 0;
    if s.player_a88 != 0 {
        let o = w.object_of(s.player_a88);
        if o != 0 && w.is_class(o, CLASS_APP_BASE) {
            s.player_obj_a84 = o;
        }
    }
    if h.has_parent() {
        let g = h.time_group();
        h.parent_time_group(g);
    }
    h.time_group();
    s.scale_910 = h.time_scale();
    s.wd84 = 0;
    if h.flag(0x15) {
        h.hit_pool_reset();
    }
    h.vt_32c();
    if let Some(t) = s.hit_work_bf0.as_mut() {
        *t = h.hit_time();
    }
    if !h.flag(0x18) && s.look_878 != 0 {
        h.look(0);
        h.look(1);
    }
    h.c3dac0();
    h.app_pre();
}

/// Original: 0x00AC7700 (`BehaviorEmBase` +0x64): `0x00A99040`, then the
/// motion bookkeeping unless culled with +0xB28.
pub fn em_64(is_culled: bool, wb28: u32, h: &mut dyn EmHost) {
    h.a99040();
    if is_culled && wb28 != 0 {
        return;
    }
    h.bookkeeping();
}

/// The words of 0x00AC7740.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmB24 {
    pub wb24: u32,
    pub wb08: u32,
    pub attr_b20: Handle,
    /// The model's +0x54.
    pub model_54: u32,
}

/// Original: 0x00AC7740: with +0xB24 and no +0xB08 the +0xB20 attr is
/// unregistered and, unless `0x009FD880`, the model's +0x54 is set to 1;
/// then `0x00A93170`, `0x00AA15C0`.
pub fn em_b24(s: &mut EmB24, h: &mut dyn EmHost) {
    if s.wb24 != 0 && s.wb08 == 0 {
        s.wb24 = 0;
        if s.attr_b20 != 0 {
            h.unregister(s.attr_b20);
        }
        s.attr_b20 = 0;
        if !h.fd880() && s.model_54 == 0 {
            s.model_54 = 1;
        }
    }
    h.a93170();
    h.aa15c0();
}

/// The fields 0x00AC7C10 sets (named by exe offset).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EmInit {
    pub wa2c: u32,
    pub flags_364: u32,
    pub cut_370: Option<u32>,
    pub w640: u32,
    pub flags_4c0: u32,
    pub w8a4: u32,
    pub w8a0: u32,
    pub w890: u32,
    pub f894: f32,
    pub w898: u32,
    pub f8a8: f32,
    pub fa28: f32,
    pub w8ac: u32,
    pub w8b0: u32,
    pub w68c: u32,
    pub wa20: u32,
    pub w980: [u32; 3],
    pub wa30: [i32; 4],
    pub wa40: u32,
    pub ba44: u8,
    pub wa48: u32,
    pub wbf0: u32,
    pub wbd4: u32,
    pub wbe8: u32,
    pub wbec: u32,
    pub wbf4: u32,
    pub wbd0: u32,
    pub wa50: [u32; 3],
    pub wbf8: u32,
    pub wd88: u32,
    pub wd8c: u32,
    pub wd90: u32,
    pub wa7c: u32,
    pub wd80: u32,
    pub w840: u32,
    pub w844: u32,
    pub wbfc: [u32; 3],
    pub wda8: i32,
    pub wdb0: i32,
    pub bdb4: u8,
    pub hdac: u16,
}

/// Engine calls of the enemy init.
pub trait EmInitHost {
    /// `0x00A98340`: base init.
    fn base_init(&mut self) -> bool;
    /// `0x00410540(0x40, ..)`: the effect-attr list; `0x00AC2010`: the
    /// collision list; `0x00DD7240`.
    fn lists(&mut self);
    /// `0x00C5E220(model)`.
    fn c5e220(&mut self);
    /// Bone 0xF00 (`0x00A12210`) +0xA2 |= 0x1000.
    fn locator_f00(&mut self);
    /// `0x00A8EDF0(100)`: hit points; `0x00AA3920(8)`.
    fn hit_points(&mut self, hp: u32);
    fn aa3920(&mut self, v: u32);
    /// `0x00A92FB0(2)` + `0x00E08640(2)`: time group.
    fn time_group(&mut self, g: u32);
    fn vt_314(&mut self);
    /// `0x00AA4980(&(1, 1, 1))`.
    fn aa4980(&mut self) -> bool;
    /// `0x00A8D280`, `0x00A7C950`, `0x009FD240`, `0x00A92A30(-1)`.
    fn a8d280(&mut self);
    fn a7c950(&mut self);
    fn fd240(&mut self);
    fn a92a30(&mut self, v: i32);
}

/// Original: 0x00AC7C10 (`BehaviorEmBase` +0x40 enemy init). The +0x89C word
/// is stored from an uninitialised stack word in the decompile and is left
/// unset here.
pub fn em_init(s: &mut EmInit, h: &mut dyn EmInitHost) -> bool {
    if !h.base_init() {
        return false;
    }
    s.wa2c = 0;
    if let Some(c) = s.cut_370.as_mut() {
        s.flags_364 &= !0x40_0000;
        *c = 1;
    }
    s.flags_364 |= 0x10_0000;
    h.lists();
    s.w640 = 2;
    s.flags_4c0 |= 0x20;
    h.c5e220();
    h.locator_f00();
    h.hit_points(100);
    h.aa3920(8);
    s.w8a4 = 0;
    s.w8a0 = 1;
    s.w890 = 0;
    s.f894 = -0.01;
    s.w898 = 0;
    s.f8a8 = 0.01;
    h.time_group(2);
    h.vt_314();
    s.fa28 = -1.0;
    s.w8ac = 0;
    s.w8b0 = 0;
    s.w68c = 0;
    s.wa20 = 0;
    s.w980 = [0; 3];
    if !h.aa4980() {
        return false;
    }
    s.wa30 = [-1; 4];
    s.wa40 = 0;
    s.ba44 = 0;
    s.wa48 = 0;
    h.a8d280();
    s.wbf0 = 0;
    s.wbd4 = 0;
    s.wbe8 = 0;
    s.wbec = 0;
    h.a7c950();
    s.wbf4 = 0;
    s.wbd0 = 0;
    s.wa50 = [0; 3];
    s.wbf8 = 0;
    s.wd88 = 0;
    if s.flags_4c0 & 2 == 0 {
        h.fd240();
        s.wa50[0] = 1;
    }
    s.wd8c = 0;
    s.wd90 = 0;
    s.wa7c = 0;
    s.wd80 = 0;
    s.w840 = 0;
    s.w844 = 0;
    s.wbfc = [0; 3];
    s.wda8 = -1;
    s.wdb0 = -1;
    s.bdb4 = 0;
    s.hdac = 0;
    h.a92a30(-1);
    true
}

/// Original: 0x00AC4710 (set a route on the set work by the object's route
/// set +0xB9C, or the default `DAT_01D5BAD4` when negative): +0xB08 = route,
/// `0x00C9DA40(rec)`. False without a set work, for route < 0 or no record.
pub fn set_route(
    has_set_808: bool,
    route: i32,
    set_b9c: i32,
    default_set: i32,
    wb08: &mut i32,
    record: impl FnOnce(i32, i32) -> Handle,
    bind: impl FnOnce(Handle),
) -> bool {
    if route < 0 || !has_set_808 {
        return false;
    }
    let set = if set_b9c < 0 { default_set } else { set_b9c };
    let rec = record(set, route);
    if rec == 0 {
        return false;
    }
    *wb08 = route;
    bind(rec);
    true
}

// ---------------------------------------------------------------------------
// Parts models / owner-bone followers
// ---------------------------------------------------------------------------

/// The parent link +0xA04 (process) / +0xA08 (its object).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParentLink {
    pub proc_a04: Handle,
    pub obj_a08: Handle,
}

/// Original: the parent resolve of 0x00AC5490 / 0x00AC54E0.
pub fn resolve_parent(parent: Handle, object_of: impl FnOnce(Handle) -> Handle) -> ParentLink {
    let obj = if parent != 0 { object_of(parent) } else { 0 };
    ParentLink { proc_a04: parent, obj_a08: obj }
}

/// Engine calls of the parts-model hooks.
pub trait PartsHost {
    /// `0x00A81330`: the parent process; `0x00A7C8A0`: its object.
    fn parent(&mut self) -> Handle;
    fn object_of(&mut self, p: Handle) -> Handle;
    /// `0x00A8B7F0`.
    fn a8b7f0(&mut self);
    /// Vfunc +0x64 / +0x32C.
    fn vt_64(&mut self);
    fn vt_32c(&mut self);
    /// `0x00A17A40`: pose update.
    fn pose(&mut self);
    /// `0x00AA0CB0` / `0x00A9D3E0` / `0x00A9D380`.
    fn app_post(&mut self);
    fn motion_hook(&mut self);
    fn post_update(&mut self);
    /// `0x0091E980(self)`: sync a body to the model.
    fn body_sync(&mut self);
    /// `0x0091EA00(self)`.
    fn body_ea00(&mut self);
    /// `0x00A93170`.
    fn a93170(&mut self);
    /// The owner's bone matrix (`0x00A12210`); `None` when missing.
    fn owner_bone(&mut self, bone: i16) -> Option<Mat>;
    /// Store the object's matrix +0x10 and set its +0xA2 bit 2.
    fn set_matrix(&mut self, m: Option<Mat>);
}

/// Original: 0x00AC5490 (`BehaviorPartsModel` +0x4C: resolve the parent,
/// `0x00A8B7F0`).
pub fn parts_4c(link: &mut ParentLink, h: &mut dyn PartsHost) {
    let p = h.parent();
    *link = resolve_parent(p, |p| h.object_of(p));
    h.a8b7f0();
}

/// Original: 0x00AC54E0 (`BehaviorPartsModel` / `cRayLeftHand` +0x50).
pub fn parts_50(link: &mut ParentLink, h: &mut dyn PartsHost) {
    h.vt_64();
    h.pose();
    let p = h.parent();
    *link = resolve_parent(p, |p| h.object_of(p));
    h.vt_32c();
    h.app_post();
}

/// Original: 0x00AC5540 (`BehaviorPartsModel` +0x54: sync the bodies): the
/// main body +0x7B4 then each of the 16 slots +0xA0C (each sync calls
/// `0x0091E980` on the object), a pose update after each group that synced.
pub fn parts_54(body_7b4: bool, slots_a0c: &[Handle; 16], h: &mut dyn PartsHost) {
    h.motion_hook();
    if body_7b4 {
        h.body_sync();
        h.pose();
    }
    let mut any = false;
    for _ in slots_a0c.iter().filter(|s| **s != 0) {
        h.body_sync();
        any = true;
    }
    if any {
        h.pose();
    }
}

/// Original: 0x00AC55A0 (proxy vfunc +0x114) and 0x00AC55C0 (thunk of
/// 0x00A8C480: proxy enable `0x008F3C70`), both only with a proxy +0x7B0.
pub fn with_proxy(proxy_7b0: Handle, f: impl FnOnce(Handle)) {
    if proxy_7b0 != 0 {
        f(proxy_7b0);
    }
}

/// A row-major translation matrix.
fn translate(v: Vec3) -> Mat {
    let mut m = crate::camera_core::IDENTITY;
    m[12] = v.x;
    m[13] = v.y;
    m[14] = v.z;
    m
}

/// The follower fields of `BehaviorBalkan` / `Pl1500Knife`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Follower {
    /// +0x904 follow on, +0x900 the owner's bone, +0x8F0 offset.
    pub follow_904: u32,
    pub bone_900: i16,
    pub offset_8f0: Vec3,
    /// +0x7B4 body, +0x930 (-1 none).
    pub body_7b4: u32,
    pub w930: i32,
}

/// Original: 0x00AC57B0 (`BehaviorBalkan` / `Pl1500Knife` +0x50): with the
/// owner present, the object's matrix = translate(offset) × the owner's
/// bone; the post-update, vfunc +0x64, the pose update (or `0x00A93170`
/// without a body), `0x0091EA00` with a body and +0x930.
pub fn follower_50(f: &Follower, owner_alive: bool, h: &mut dyn PartsHost) {
    if f.follow_904 != 0 && owner_alive {
        let m = h.owner_bone(f.bone_900).map(|b| mul(&translate(f.offset_8f0), &b));
        h.set_matrix(m);
    }
    h.post_update();
    h.vt_64();
    if f.body_7b4 == 0 {
        h.a93170();
    } else {
        h.pose();
    }
    if f.w930 != -1 && f.body_7b4 != 0 {
        h.body_ea00();
    }
}

/// Original: 0x00AC5880 (`BehaviorBalkan` / `Pl1500Knife` +0x54).
pub fn follower_54(f: &Follower, h: &mut dyn PartsHost) {
    h.motion_hook();
    if f.w930 != -1 && f.body_7b4 != 0 {
        h.body_sync();
    }
}

// ---------------------------------------------------------------------------
// Path rays
// ---------------------------------------------------------------------------

/// A path-ray request (`0x00C76E60` init, `0x00C765B0` finish).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathRay {
    pub from: Vec4,
    pub route: u32,
    pub w2c: u32,
    /// The optional target point and its word (+0xB80 / +0xBD6, flag 1).
    pub target: Option<(Vec4, u16)>,
    /// The extra pointer (`Wpc001` +0x31C: +0x1130).
    pub ext: Option<u32>,
}

/// Original: 0x00AC58F0 (`Wpc001` / `Wpb004` +0x310), 0x00AC59F0 (+0x31C,
/// with the +0x1130 extension and no target) and 0x00AC5EA0 (for a path
/// user: route +0x150, its parent, the +0x364 object's position, target
/// +0x190 / +0x1BA with +0x36C): none (0) when the route is 0xFFFF; else
/// `0x00C770C0(req, &out)` and `out` is stored by the caller (+0x908 /
/// +0x378).
pub fn path_ray(route: u32, req: impl FnOnce() -> PathRay, cast: impl FnOnce(&PathRay) -> (u32, u32)) -> Option<(u32, u32)> {
    if route == 0xFFFF {
        return None;
    }
    let r = req();
    Some(cast(&r))
}

// ---------------------------------------------------------------------------
// Room and the body-object delegators
// ---------------------------------------------------------------------------

/// Original: 0x00AC8930 (`BehaviorEmBase` +0x360): `0x00E00900`, then the
/// room (`0x00E020F0`) of the parent process, or of the model +0x4F0.
pub fn room_source(parent: Handle, model_4f0: Handle) -> Handle {
    if parent != 0 {
        parent
    } else {
        model_4f0
    }
}

/// The `BehaviorEmBody` (`0x00AC89D0`) or this object.
pub fn body_or_self<'a, T: ?Sized>(body: Option<&'a mut T>, this: &'a mut T) -> &'a mut T {
    match body {
        Some(b) => b,
        None => this,
    }
}

/// Original: 0x00AC8A30 (model work +0x330 of the body object or this one).
pub fn model_work(body_330: Option<Handle>, own_330: Handle) -> Handle {
    body_330.unwrap_or(own_330)
}

/// Original: 0x00AC8A50 (that model work's +0xCC; 0 without one).
pub fn model_work_cc(work: Handle, cc: impl FnOnce(Handle) -> u32) -> u32 {
    if work != 0 {
        cc(work)
    } else {
        0
    }
}

/// Original: 0x00AC8A80 (`0x009F8AE0(v)`) and 0x00AC8AB0 (`0x009F8B10`): on
/// this object, then also on its body object.
pub fn both(has_body: bool, mut f: impl FnMut(bool)) {
    f(false);
    if has_body {
        f(true);
    }
}

/// Original: 0x00AC8AD0 (effect start `0x00A8C640`), 0x00AC8B20 (attach
/// helper 0x00A9E060), 0x00AC8B80 (detach 0x00A9E0D0), 0x00AC8BB0 (attached
/// object by id 0x00A94480), 0x00AC8BE0 (record word 0x00A9E140), 0x00AC8C70
/// (record 0x00A9E160): on the body object when there is one, else on this
/// object (`true` = body).
pub fn delegate<R>(has_body: bool, f: impl FnOnce(bool) -> R) -> R {
    f(has_body)
}

/// Original: 0x00AC8D40 (`0x00A1ABE0`) and 0x00AC8DD0 (`0x00A1BD80`): the
/// shadow work +0x370 value of the body object or this one; 0 without one.
pub fn shadow_value(shadow_370: Handle, read: impl FnOnce(Handle) -> u32) -> u32 {
    if shadow_370 != 0 {
        read(shadow_370)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cd;
    impl ClassData for Cd {
        fn int(&mut self, vf: u32, _: u32) -> i32 {
            vf as i32
        }
        fn float(&mut self, vf: u32, _: u32) -> f32 {
            vf as f32
        }
    }

    #[test]
    fn difficulty_tables() {
        assert_eq!(diff_vf_a(1), None);
        assert_eq!(diff_vf_b(4), Some(0x78));
        assert_eq!(diff_value(Some(&mut Cd), 2, false), 100.0);
        assert_eq!(diff_value(None, 2, false), 0.0);
        // difficulty 1: no override
        assert_eq!(diff_int(Some(&mut Cd), 0, 1, false), 4);
        assert_eq!(diff_int(Some(&mut Cd), 0, 0, true), 0x60);
        assert_eq!(diff_float(Some(&mut Cd), 0, 1), 52.0);
        assert_eq!(diff_float_kind(Some(&mut Cd), 7, 0, 1), 0x44 as f32);
        assert_eq!(diff_float_kind(Some(&mut Cd), 9, 0, 1), 0.0);
        assert_eq!(diff_int_kind(Some(&mut Cd), 2, 0, 1), 0x7C);
        assert_eq!(diff_int_kind(Some(&mut Cd), 2, 0, 3), 0x6C);
    }

    #[test]
    fn screen_and_swap() {
        assert!(on_screen(Some(Vec4::new(10.0, 10.0, 0.0, 2.0)), 640, 480));
        assert!(!on_screen(Some(Vec4::new(10.0, 10.0, 0.0, 0.5)), 640, 480));
        assert!(!on_screen(Some(Vec4::new(700.0, 10.0, 0.0, 2.0)), 640, 480));
        let mut a80 = 5;
        let mut got = 0;
        assert!(swap_texture_set(true, 1, &mut a80, |s| got = s));
        assert_eq!((got, a80), (0xA6C, 0));
        assert!(swap_texture_set(true, 0, &mut a80, |_| {}));
        assert_eq!(a80, 1);
        assert!(!swap_texture_set(true, 3, &mut a80, |_| {}));
        assert!(!swap_texture_set(false, 0, &mut a80, |_| {}));
    }

    #[test]
    fn route_and_rays() {
        let mut b08 = 0;
        assert!(set_route(true, 3, -1, 9, &mut b08, |s, r| (s * 10 + r) as u32, |_| {}));
        assert_eq!(b08, 3);
        assert!(!set_route(false, 3, -1, 9, &mut b08, |_, _| 1, |_| {}));
        assert_eq!(path_ray(0xFFFF, PathRay::default, |_| (1, 2)), None);
        assert_eq!(path_ray(4, PathRay::default, |_| (1, 2)), Some((1, 2)));
        let mut a = 1;
        let mut b = 2;
        *body_or_self(None, &mut a) += 1;
        *body_or_self(Some(&mut b), &mut a) += 1;
        assert_eq!((a, b), (2, 3));
    }
}
