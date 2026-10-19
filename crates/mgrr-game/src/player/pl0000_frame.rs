//! Raiden (`Pl0000`) per-frame wrappers and the Zangeki state's start-up / pre-update:
//! the QTE start (`0x00BEE830`), the partner push-apart capsule (`0x00BEE8D0`), the
//! Zangeki pre-update (`0x00BF0C10`), the Zangeki context defaults (`0x00BF1BA0`), the
//! instant death (`0x00BF26F0`, slot 190) and Raiden's pre / post update (`0x00BF2740` /
//! `0x00BF2CC0`).
//!
//! The fields each routine touches are plain structs named after their offsets; every
//! engine service (Havok queries, handles, sound, motion, camera, debug print) goes
//! through a trait whose methods are named after the called address where the callee
//! has no port yet. The physics lock `0x004066F0` / TLS unlock is `lock` / `unlock`.

use bevy::prelude::{Mat4, Vec3, Vec4, Vec4Swizzles};

// ---------------------------------------------------------------------------------
// 0x00BEE830: QTE start
// ---------------------------------------------------------------------------------

/// The sound `0x00BEE830` plays.
pub const SE_QTE_IN: &str = "core_se_btl_qte_in";

/// `DAT_01BEA060` bit the QTE start sets.
pub const FLAG_060_QTE: u32 = 0x0200_0000;

/// The fields `0x00BEE830` writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QteStartFields {
    pub speed_90: f32,
    pub flags_1bea060: u32,
    /// `+0x3E60..0x3E6C`: the QTE origin (Raiden's `+0x40`, four lanes).
    pub origin_3e60: Vec4,
    pub vec_3e70: Vec3,
    pub vec_890: Vec3,
    pub vec_1020: Vec3,
}

pub trait QteStartEngine {
    /// `0x00BE8AA0`.
    fn fn_be8aa0(&mut self);
    /// `0x00B7AA80`.
    fn fn_b7aa80(&mut self);
    /// `0x00E5E0C0(name, -1, 0)`: play a sound cue.
    fn play_se(&mut self, name: &'static str, a: i32, b: i32);
}

/// Original: 0x00BEE830 (Pl0000 QTE start)
#[allow(dead_code)] // tested pure port; the port's QTE flow starts through event_qte_exec
pub fn qte_start(f: &mut QteStartFields, pos_40: Vec4, e: &mut impl QteStartEngine) {
    f.speed_90 = 0.0;
    e.fn_be8aa0();
    e.fn_b7aa80();
    f.flags_1bea060 |= FLAG_060_QTE;
    f.origin_3e60 = pos_40;
    f.vec_3e70 = Vec3::ZERO;
    e.play_se(SE_QTE_IN, -1, 0);
    f.vec_890 = Vec3::ZERO;
    f.vec_1020 = Vec3::ZERO;
}

// ---------------------------------------------------------------------------------
// 0x00BEE8D0: partner push-apart
// ---------------------------------------------------------------------------------

/// Capsule layer `0x00BEE8D0` queries with.
pub const PUSH_APART_LAYER: u32 = 0xC;
/// Owner layer whose contacts are ignored.
pub const PUSH_APART_SKIP_LAYER: u8 = 0xB;
/// Height above the capsule centre that splits up / down pushes.
pub const PUSH_APART_TOP: f32 = 1.1;

/// The fields of `0x00BEE8D0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PushApart {
    /// `+0x110C`: the partner's reach.
    pub partner_reach_110c: f32,
    /// `+0x1110`: added to both reaches.
    pub shared_reach_1110: f32,
    /// `+0x1114`: Raiden's reach.
    pub self_reach_1114: f32,
    /// `+0x1118`: the radius has been stored.
    pub radius_set_1118: bool,
    /// `+0x111C`: the push-apart runs at all.
    pub enabled_111c: bool,
    /// `+0x10F8`: the capsule is active.
    pub active_10f8: bool,
    /// `+0x1120..0x112C`: centre offset from Raiden's `+0x40`.
    pub offset_1120: Vec4,
    /// `+0x1130`: stored (shrinking) radius.
    pub radius_1130: f32,
    /// `+0x1134`: keep the vertical push (filtered by [`push_y`]).
    pub keep_y_1134: bool,
    /// `+0x1184`: one-shot request, read then cleared.
    pub request_1184: bool,
}

/// One Havok contact (`hkpAllCdPointCollector`, stride 0x30) as `0x00BEE8D0` reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    /// `+0`: the contact point.
    pub pos: Vec4,
    /// `+0x10`: the normal.
    pub normal: Vec3,
    /// `+0x1C`: signed distance (negative = penetrating).
    pub dist: f32,
    /// Collidable `+0x18`: 1 = entity, 2 = phantom.
    pub kind: u8,
    /// The owner found through the collidable's `+0x10` offset (an id here).
    pub owner: Option<u32>,
    /// The owner's `+0x2C` byte (layer in the low 5 bits).
    pub owner_2c: u8,
}

/// The partner body as `0x00BEE8D0` reads / writes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PartnerBody {
    pub pos_40: Vec4,
    pub pos_50: Vec4,
}

/// The capsule centre and radius before [`remember_radius`].
///
/// `partner` is `None` when there is no partner or Raiden's `vtable +0x32C` returns
/// non-zero: the centre is then `+0x40 + offset` and the radius the stored one.
/// Otherwise the centre is the middle of the two reach points along the partner
/// direction (y kept at Raiden's), the radius half their distance. `degenerate` is
/// set when the direction has no length (the original logs `DAT_0163D0AC` and uses
/// (0, 1, 0), keeping the w lane).
pub fn center_radius(f: &PushApart, pos: Vec4, partner: Option<Vec4>) -> (Vec4, f32, bool) {
    let Some(p) = partner else {
        return (pos + f.offset_1120, f.radius_1130, false);
    };
    let mut d = pos - p;
    let len2 = d.xyz().length_squared();
    let degenerate = len2 <= 0.0;
    if degenerate {
        d = Vec4::new(0.0, 1.0, 0.0, d.w);
    } else {
        let n = d.xyz() / len2.sqrt();
        d = n.extend(d.w);
    }
    let a = f.self_reach_1114 + f.shared_reach_1110;
    let b = f.partner_reach_110c + f.shared_reach_1110;
    let p1 = pos + d * a;
    let p2 = p - d * b;
    let mid = (p1 + p2) * 0.5;
    let center = Vec4::new(mid.x, pos.y, mid.z, mid.w);
    let r = (p1 - p2).xyz().length() * 0.5;
    (center, r, degenerate)
}

/// The radius `+0x1130` only shrinks once stored (`+0x1118`); returns the radius used.
pub fn remember_radius(f: &mut PushApart, r: f32) -> f32 {
    if !f.radius_set_1118 {
        f.radius_set_1118 = true;
        f.radius_1130 = r;
        return r;
    }
    if r <= f.radius_1130 {
        f.radius_1130 = r;
    }
    f.radius_1130
}

/// The vertical push: dropped without `+0x1134`, and when it points away from the
/// contact relative to `top` (down while the contact is below, up while above).
pub fn push_y(y: f32, contact_y: f32, top: f32, keep_1134: bool) -> f32 {
    if !keep_1134 || (y < 0.0 && contact_y < top) || (y > 0.0 && contact_y > top) {
        0.0
    } else {
        y
    }
}

/// Whether `0x00BEE8D0` uses a contact: an entity (not a phantom) with an owner other
/// than the last one used and not on layer 0xB. Updates `last`.
pub fn accept_contact(c: &Contact, last: &mut Option<u32>) -> bool {
    if c.kind == 2 || c.kind != 1 {
        return false;
    }
    let Some(owner) = c.owner else { return false };
    if *last == Some(owner) || c.owner_2c & 0x1F == PUSH_APART_SKIP_LAYER {
        return false;
    }
    *last = Some(owner);
    true
}

pub trait PushApartEngine {
    /// `0x00A17A40`.
    fn fn_a17a40(&mut self);
    /// `0x00A8C760(id)`.
    fn fn_a8c760(&mut self, id: u32) -> bool;
    /// `0x004066F0`.
    fn lock(&mut self);
    /// The TLS unlock.
    fn unlock(&mut self);
    /// `0x00DD5650(DAT_0163D0AC)`: the degenerate-direction log.
    fn log_degenerate(&mut self);
    /// `0x00901900` / `0x0112C440` / `0x00901540`: transform, radius, layer.
    fn set_capsule(&mut self, xform: Mat4, radius: f32, layer: u32);
    /// `0x00900350` with an all-contacts collector.
    fn query_contacts(&mut self) -> Vec<Contact>;
    /// `0x0048AAF0`.
    fn fn_48aaf0(&mut self);
    /// `0x00B89800(&push)`.
    fn fn_b89800(&mut self, push: Vec4);
}

/// `RotY(yaw)` with `t` as the translation (`D3DXMatrixRotationY` then the
/// translation row written).
pub fn yaw_translation(yaw: f32, t: Vec3) -> Mat4 {
    let mut m = Mat4::from_rotation_y(yaw);
    m.w_axis = t.extend(1.0);
    m
}

/// Original: 0x00BEE8D0 (Pl0000 partner push-apart capsule)
///
/// `pos_40` / `pos_50` are Raiden's translation and the vector pushes move; `yaw_94`
/// the capsule's yaw; `partner` the resolved partner (`0x00A81330` / `0x00A7C8A0`);
/// `vcall_32c` Raiden's `vtable +0x32C` result.
#[allow(dead_code)] // tested pure port; the port has no Havok partner capsule
pub fn push_apart(
    f: &mut PushApart,
    pos_40: Vec4,
    pos_50: &mut Vec4,
    yaw_94: f32,
    mut partner: Option<&mut PartnerBody>,
    vcall_32c: bool,
    e: &mut impl PushApartEngine,
) {
    let request = std::mem::take(&mut f.request_1184);
    if !f.enabled_111c {
        return;
    }
    e.fn_a17a40();
    if !(e.fn_a8c760(0x1E) || request) {
        return;
    }
    e.lock();
    if f.active_10f8 {
        let centre_partner = match &partner {
            Some(p) if !vcall_32c => Some(p.pos_40),
            _ => None,
        };
        let (center, r, degenerate) = center_radius(f, pos_40, centre_partner);
        if degenerate {
            e.log_degenerate();
        }
        let r = remember_radius(f, r);
        f.offset_1120 = center - pos_40;
        e.set_capsule(yaw_translation(yaw_94, center.xyz()), r, PUSH_APART_LAYER);
        let top = center.y + PUSH_APART_TOP;
        let mut last = None;
        for c in e.query_contacts() {
            if !accept_contact(&c, &mut last) {
                continue;
            }
            e.fn_48aaf0();
            if c.dist < 0.0 {
                let n = c.normal * c.dist;
                // DEVIATION: the exe scales a stale stack lane by the distance for w;
                // the port pushes w by 0 (see 09-deviations.md).
                let push = Vec4::new(n.x, push_y(n.y, c.pos.y, top, f.keep_y_1134), n.z, 0.0);
                *pos_50 += push;
                if let Some(p) = partner.as_deref_mut() {
                    p.pos_50 += push;
                }
                e.fn_b89800(push);
            }
        }
    }
    e.unlock();
}

// ---------------------------------------------------------------------------------
// 0x00BF0C10: Zangeki pre-update
// ---------------------------------------------------------------------------------

/// The fields of the Zangeki state, its context and Raiden that `0x00BF0C10` touches.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZangekiPre {
    /// State `+0x1E0`: one-shot camera kick.
    pub state_1e0: bool,
    /// State `+0xCC`: the state clock.
    pub state_cc: f32,
    /// Raiden `+0x13F8`.
    pub raiden_13f8: u32,
    /// `DAT_01BEA9A0`.
    pub dat_1bea9a0: u32,
    pub ctx_2f4: bool,
    pub ctx_2f8: bool,
    pub ctx_32c: u32,
    /// Context `+0x3A0..0x3AC` (a quaternion, reset to identity).
    pub ctx_3a0: Vec4,
    pub ctx_3b0: Vec3,
    pub ctx_3bc: f32,
    /// Context `+0x3F8`: the stick angle in degrees.
    pub ctx_3f8: f32,
    pub ctx_500: u32,
    pub ctx_528: u32,
}

pub trait ZangekiPreEngine {
    /// Context `+0x190` object `vtable +8(10.0, 0, 0)`.
    fn ctx_190_vcall_8(&mut self, a: f32, b: i32, c: i32);
    /// `0x00BBC310`.
    fn fn_bbc310(&mut self);
    /// Raiden `vtable +0x84`: the rotation's y.
    fn rotation_y(&mut self) -> f32;
    /// Raiden `vtable +0x88`.
    fn set_rotation(&mut self, rot: Vec3);
    fn fn_b7aa80(&mut self);
    fn fn_8e6d00(&mut self);
    /// `0x008E5C50(layer)`.
    fn fn_8e5c50(&mut self, layer: u32);
    /// `0x008E0B70(arg)`.
    fn fn_8e0b70(&mut self, arg: u32);
    fn fn_d82510(&mut self, a: u32, b: u32);
    fn fn_a17a40(&mut self);
    /// The target resolves and casts to `Et0006`.
    fn target_is_et0006(&mut self) -> bool;
    fn fn_5ca330(&mut self, v: f32);
    fn fn_5ca1f0(&mut self, v: Vec3);
    fn fn_5ca220(&mut self, v: Vec3);
    fn fn_a92f90(&mut self);
    fn fn_e26e90(&mut self) -> bool;
    fn fn_e36ac0(&mut self, a: u32, b: u32);
    fn fn_bcf3e0(&mut self, a: u32, b: u32, c: f32, d: f32);
    fn fn_bb5830(&mut self);
    /// Raiden `vtable +0x220`.
    fn vcall_220(&mut self, v: f32);
    fn fn_be6620(&mut self, a: u32, b: u32, c: u32);
    fn fn_bd5f40(&mut self, a: f32, b: f32, c: u32, d: u32);
    /// Raiden `+2000` cast: its `+0x378` cleared.
    fn clear_2000_378(&mut self);
    fn fn_bbb050(&mut self);
    /// `0x00BBC9F0`: the stick pair.
    fn fn_bbc9f0(&mut self) -> (f32, f32);
    /// The target resolves and `0x00860B50` returns non-zero.
    fn target_860b50(&mut self) -> bool;
    fn fn_5ca1a0(&mut self, v: bool);
}

/// The stick angle step of `0x00BF0C10` (context `+0x3F8`, degrees).
///
/// The target angle is `|180 - atan2(s0, s1 - 1)|` in degrees (kept when the stick is
/// near rest, `|s1| + |s0| < 100`); the angle moves the short way round, wraps into
/// 0..=360, then 180..270 snaps to 270 and 90..=180 to 90.
pub fn stick_angle_step(cur: f32, s0: f32, s1: f32) -> f32 {
    let mut a = (180.0 - s0.atan2(s1 - 1.0) * 57.29578_f32).abs();
    if s1.abs() + s0.abs() < 100.0 {
        a = cur;
    }
    let mut d = a - cur;
    if d > 180.0 {
        d = a - (cur + 360.0);
    }
    if d < -180.0 {
        d = a - (cur - 360.0);
    }
    let mut v = d + cur;
    while v > 360.0 {
        v -= 360.0;
    }
    while v < 0.0 {
        v += 360.0;
    }
    if v < 270.0 && v > 180.0 {
        v = 270.0;
    }
    if v <= 180.0 && v > 90.0 {
        v = 90.0;
    }
    v
}

/// Original: 0x00BF0C10 (zangekiStatePl0010 pre-update)
///
/// `alive`: the target lookup succeeded, the state's target `+0x30` is set and its
/// `+0x87C` is 0. Without it the state winds down (rotation levelled, layer 6, the
/// context's quaternions reset); with it the state clock runs and the stick angle
/// updates (unless context `+0x2F8`).
#[allow(dead_code)] // tested pure port; the port's Zangeki state runs through blade_mode
pub fn zangeki_pre_update(z: &mut ZangekiPre, alive: bool, e: &mut impl ZangekiPreEngine) {
    if z.state_1e0 {
        z.state_1e0 = false;
        e.ctx_190_vcall_8(10.0, 0, 0);
    } else {
        z.raiden_13f8 = 0;
    }
    z.dat_1bea9a0 = 1;
    e.fn_bbc310();
    if !alive {
        z.ctx_500 = 0;
        z.dat_1bea9a0 = 0;
        let y = e.rotation_y();
        e.set_rotation(Vec3::new(0.0, y, 0.0));
        e.fn_b7aa80();
        e.fn_8e6d00();
        e.fn_8e5c50(6);
        e.fn_8e0b70(1);
        e.fn_d82510(0xB, 100);
        z.ctx_32c = 1;
        e.fn_a17a40();
        if e.target_is_et0006() {
            e.fn_5ca330(1.0);
            e.fn_5ca1f0(Vec3::ZERO);
            e.fn_5ca220(Vec3::ZERO);
        }
        z.ctx_3a0 = Vec4::W;
        z.ctx_3bc = 1.0;
        z.ctx_3b0 = Vec3::ZERO;
        return;
    }
    e.fn_a92f90();
    if e.fn_e26e90() {
        e.fn_e36ac0(0, 0);
    }
    e.fn_bcf3e0(1, 0, 20.0, 20.0);
    e.fn_bb5830();
    z.state_cc += 1.0;
    e.vcall_220(2.0);
    e.fn_be6620(100, 0, 0);
    e.fn_bd5f40(5.0, -5.0, 0, 0);
    e.clear_2000_378();
    if !z.ctx_2f4 {
        e.fn_bbb050();
    }
    let (s0, s1) = e.fn_bbc9f0();
    if z.ctx_2f8 {
        return;
    }
    if e.target_860b50() {
        e.fn_5ca1a0(z.ctx_528 == 0);
    }
    z.ctx_3f8 = stick_angle_step(z.ctx_3f8, s0, s1);
}

// ---------------------------------------------------------------------------------
// 0x00BF1BA0: Zangeki context defaults
// ---------------------------------------------------------------------------------

/// The scalar defaults `0x00BF1BA0` writes into `StateMachineContextPl0010`.
#[derive(Clone, Debug, PartialEq)]
pub struct ZangekiContextDefaults {
    pub f_184: f32,
    pub f_18c: f32,
    pub f_32c: u32,
    pub f_33c: f32,
    pub f_340: f32,
    pub f_408: u32,
    pub f_40c: u32,
    pub f_470: f32,
    pub f_474: f32,
    pub f_478: u32,
    pub f_560: f32,
    pub f_574: f32,
    pub f_5cc: f32,
    pub f_5d0: f32,
    /// `+0x3D0..0x3DC`: all four lanes 1.0.
    pub f_3d0: Vec4,
}

/// Context offsets whose quaternion w lane `0x00BF1BA0` sets to 1.0.
pub const ZANGEKI_QUAT_W_ONE: [u32; 12] =
    [0x36C, 0x3AC, 0x3BC, 0x41C, 0x42C, 0x43C, 0x49C, 0x4EC, 0x4FC, 0x51C, 0x58C, 0x3DC];

/// The context's arrays: (offset, element size, capacity); each starts empty with
/// fields (capacity, 0, 1).
pub const ZANGEKI_LISTS: [(u32, u32, u32); 4] =
    [(0x348, 0x20, 8), (0x594, 0xE00, 0x20), (0x5A8, 0xE00, 0x20), (0x5BC, 0x380, 8)];

/// The free-run array at `+0xC0`: `0x00BE6D80(0x1E)`, 30 `FreeRunActivity::Info`.
pub const ZANGEKI_FREE_RUN_INFOS: u32 = 0x1E;

/// The dummies the start-up spawns: (name, object id, context offset or 0).
pub const ZANGEKI_DUMMIES: [(&str, u32, u32); 4] = [
    ("Pl001c", 0x1001C, 0x38C),
    ("Pl001c", 0x1001C, 0x390),
    ("zangekiEffectDiskDummy", 0x40006, 0),
    ("zangekiCameraDummy", 0x4000D, 0),
];

/// Logged when a dummy fails to spawn.
pub const ZANGEKI_STARTUP_FAILED: &str = "zangekiStatePl0010::startup failed";

/// Original: 0x00BF1BA0 (StateMachineContextPl0010 defaults / zangeki start-up)
///
/// The scalar defaults. The array allocations ([`ZANGEKI_LISTS`],
/// [`ZANGEKI_FREE_RUN_INFOS`]), the dummy spawns ([`ZANGEKI_DUMMIES`], failure logs
/// [`ZANGEKI_STARTUP_FAILED`]) and the camera's `0x00A8CAF0(1, 0, 0, 0)` are engine
/// work left to the caller.
/// TODO 0x00BF1BA0: dummy spawning and the Info initialisation once the object
/// factory is ported.
#[allow(dead_code)] // tested pure port (partial); the port has no Zangeki context object
pub fn zangeki_context_defaults() -> ZangekiContextDefaults {
    ZangekiContextDefaults {
        f_184: 180.0,
        f_18c: 4.0,
        f_32c: 1,
        f_33c: 36.0,
        f_340: 185.0,
        f_408: u32::MAX,
        f_40c: u32::MAX,
        f_470: 0.523_598_8,
        f_474: 0.523_598_8,
        f_478: 1,
        f_560: 1.6,
        f_574: 2.6,
        f_5cc: -1.0,
        f_5d0: 0.3,
        f_3d0: Vec4::ONE,
    }
}

// ---------------------------------------------------------------------------------
// 0x00BF26F0: instant death (slot 190)
// ---------------------------------------------------------------------------------

pub trait InstantDeathEngine {
    fn fn_be86f0(&mut self);
    fn fn_a8caf0(&mut self, a: u32, b: u32, c: u32, d: u32);
    fn fn_b7c9c0(&mut self, a: u32);
    /// Raiden `vtable +0x220`.
    fn vcall_220(&mut self, v: f32);
}

/// Original: 0x00BF26F0 (Pl0000 slot 190: instant death)
///
/// Neutral (`0x00BE86F0`), action `0xDA` (`0x00A8CAF0`), `0x00B7C9C0(0)`, `vtable +0x220(10)`.
///
/// Skipped while `DAT_01BEA060 & 0x4A000400` or `+0x4E4` is set.
#[allow(dead_code)] // tested pure port; the port has no instant-death trigger
pub fn instant_death(flags_1bea060: u32, f_4e4: u32, e: &mut impl InstantDeathEngine) -> bool {
    if flags_1bea060 & 0x4A00_0400 != 0 || f_4e4 != 0 {
        return false;
    }
    e.fn_be86f0();
    e.fn_a8caf0(0xDA, 0, 0, 0);
    e.fn_b7c9c0(0);
    e.vcall_220(10.0);
    true
}

// ---------------------------------------------------------------------------------
// 0x00BF2740 / 0x00BF2CC0: Raiden pre / post update
// ---------------------------------------------------------------------------------

/// The ramp step of `0x00BF2740`: 0.05 per frame towards `target`; true once reached.
pub fn ramp_step(cur: f32, target: f32) -> (f32, bool) {
    if cur < target {
        let v = cur + 0.05;
        if v < target {
            (v, false)
        } else {
            (target, true)
        }
    } else {
        let v = cur - 0.05;
        if v > target {
            (v, false)
        } else {
            (target, true)
        }
    }
}

/// The countdown rule of `0x00BF2740`: a timer runs while it is not negative.
pub fn timer_step(t: &mut f32, dt: f32) {
    if *t >= 0.0 {
        *t -= dt;
    }
}

/// Raiden's fields read / written by the pre and post update.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameFields {
    pub world_10: Mat4,
    pub trans_40: Vec4,
    pub pos_50: Vec4,
    pub vec_90: Vec4,
    pub yaw_94: f32,
    pub f_4e4: u32,
    pub f_4f0: u32,
    pub f_7b0: u32,
    pub f_910: f32,
    pub f_b90: i32,
    pub f_bf0: bool,
    pub f_cf8: u32,
    pub f_d04: u32,
    pub f_d08: f32,
    pub f_d0c: f32,
    pub f_d28: f32,
    pub f_e48: u32,
    pub f_10d4: f32,
    pub f_10d8: f32,
    pub f_10e4: bool,
    pub f_10f4: bool,
    pub f_1188: u32,
    pub f_118c: u32,
    pub f_27c0: u32,
    pub f_27d4: u32,
    pub f_27e0: u32,
    pub f_27e4: f32,
    pub f_27e8: u32,
    pub f_2bf0: f32,
    pub f_2bf4: f32,
    pub f_2c10: f32,
    pub f_2c3c: f32,
    pub f_31a0: f32,
    pub f_31a4: f32,
    pub f_31a8: f32,
    pub f_31ac: f32,
    pub f_3418: f32,
    pub f_3854: f32,
    pub f_3858: u32,
    pub f_392c: u32,
    pub f_39e4: f32,
    pub f_3ba0: bool,
    pub f_3ba4: bool,
    pub f_3ba8: bool,
    pub f_3bac: f32,
    pub f_3bb0: f32,
    /// `+0x40E0..0x4150`: bone history pairs (previous, current).
    pub bone_40e0: Vec4,
    pub bone_40f0: Vec4,
    pub bone_4100: Vec4,
    pub bone_4110: Vec4,
    pub bone_4120: Vec4,
    pub bone_4130: Vec4,
    pub bone_4140: Vec4,
    pub bone_4150: Vec4,
    pub vec_41b0: Vec4,
    pub f_53e0: f32,
    pub f_53e4: f32,
}

/// The global flag words the two updates test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameFlags {
    pub f_1bea060: u32,
    pub f_1bea070: u32,
    pub f_1bea094: u32,
}

/// `DAT_01BEA070` bit that stops both updates early.
pub const FLAG_070_STOP: u32 = 0x4000_0000;

pub trait PreUpdateEngine {
    fn fn_b94b00(&mut self);
    fn fn_bc3690(&mut self);
    fn fn_b95720(&mut self);
    fn fn_bc3dc0(&mut self);
    fn fn_bc2bd0(&mut self);
    fn fn_b93680(&mut self);
    fn fn_b7a090(&mut self);
    /// Raiden `vtable +0x32C`.
    fn vcall_32c(&mut self) -> bool;
    /// The `+0x764` object's `+0xF8`, when the object exists.
    fn obj_764_f8(&mut self) -> Option<f32>;
    /// `0x008E0B70(arg)` on the `+0x764` object.
    fn obj_8e0b70(&mut self, arg: u32);
    /// `0x008E49E0(v)` on the `+0x764` object.
    fn obj_8e49e0(&mut self, v: f32);
    fn fn_aa0c90(&mut self);
    fn fn_a92f90(&mut self) -> u32;
    fn fn_a92fb0(&mut self);
    /// `0x00E049B0`: the frame step.
    fn fn_e049b0(&mut self) -> f32;
    fn vcall_3d0(&mut self);
    fn vcall_3d4(&mut self);
    fn fn_b8f340(&mut self);
    fn fn_416d50(&mut self, a: u32) -> bool;
    fn fn_b877b0(&mut self, a: u32, b: u32);
    fn fn_a8c760(&mut self, id: u32) -> bool;
    fn fn_a8d280(&mut self);
    fn fn_b7a600(&mut self) -> bool;
    fn fn_41cc40(&mut self, h: u32);
    fn fn_be7f50(&mut self);
    fn fn_57e970(&mut self) -> bool;
    fn vcall_3cc(&mut self);
    fn fn_5912b0(&mut self);
    fn fn_b7f530(&mut self);
    /// `0x00F96420`: the debug page.
    fn fn_f96420(&mut self) -> u32;
    /// Debug text at (x, y).
    fn debug_print(&mut self, x: f32, y: f32, text: String);
}

/// Original: 0x00BF2740 (Pl0000 pre-update, vtable slot 21)
#[allow(dead_code)] // tested pure port; the port's controller tick runs its own order
pub fn pre_update(f: &mut FrameFields, flags: FrameFlags, e: &mut impl PreUpdateEngine) {
    e.fn_b94b00();
    e.fn_bc3690();
    if flags.f_1bea094 & 0x2_0000 != 0 {
        return;
    }
    f.vec_41b0 = f.vec_90;
    f.f_d28 = f.f_d0c * f.f_d0c + f.f_d08 * f.f_d08;
    e.fn_b95720();
    e.fn_bc3dc0();
    f.f_27c0 = 0;
    f.f_27d4 = 0;
    e.fn_bc2bd0();
    if flags.f_1bea070 & FLAG_070_STOP != 0 {
        return;
    }
    e.fn_b93680();
    e.fn_b7a090();
    if e.vcall_32c() {
        f.f_3ba8 = false;
        f.f_3ba4 = true;
    }
    if let Some(cur) = e.obj_764_f8() {
        if f.f_3ba8 {
            f.f_3bac = cur;
            if f.f_3ba0 {
                e.obj_8e0b70(1);
                f.f_3ba4 = true;
            } else {
                e.obj_8e0b70(0);
                if f.f_3ba4 {
                    let (v, done) = ramp_step(cur, f.f_3bb0);
                    if done {
                        f.f_3ba4 = false;
                    }
                    e.obj_8e49e0(v);
                }
            }
        }
    }
    f.f_3ba0 = false;
    f.f_3ba8 = true;
    e.fn_aa0c90();
    f.f_1188 = f.f_4f0;
    if f.f_1188 == 0 {
        return;
    }
    f.f_118c = e.fn_a92f90();
    e.fn_a92fb0();
    let dt = e.fn_e049b0();
    f.f_910 = dt;
    e.vcall_3d0();
    e.vcall_3d4();
    for t in [
        &mut f.f_2bf0,
        &mut f.f_2bf4,
        &mut f.f_3418,
        &mut f.f_10d4,
        &mut f.f_10d8,
        &mut f.f_2c3c,
        &mut f.f_31a8,
        &mut f.f_39e4,
        &mut f.f_3854,
        &mut f.f_2c10,
    ] {
        timer_step(t, dt);
    }
    if f.f_b90 > 0 {
        f.f_b90 -= 1;
    }
    timer_step(&mut f.f_31a0, dt);
    timer_step(&mut f.f_31a4, dt);
    e.fn_b8f340();
    if f.f_27e4 >= 0.0 {
        f.f_27e4 -= dt;
        if f.f_27e4 < 0.0 {
            f.f_27e0 = 0;
        }
    }
    if f.f_3858 != 0 && f.f_cf8 & f.f_e48 == 0 {
        f.f_3858 = 0;
    }
    if e.fn_416d50(3) && f.f_31a8 < 0.0 {
        f.f_31ac -= dt;
        if f.f_31ac < 0.0 {
            f.f_31ac = 2.0;
            e.fn_b877b0(1, 1);
        }
    }
    if e.fn_a8c760(4) {
        e.fn_a8d280();
        f.f_392c = if e.fn_b7a600() { 3 } else { 0 };
        if f.f_118c != 0 {
            e.fn_41cc40(f.f_118c);
        }
    }
    e.fn_be7f50();
    f.f_27e8 = 0;
    if !e.fn_57e970() {
        e.vcall_3cc();
    } else {
        e.fn_5912b0();
    }
    e.fn_b7f530();
    if e.fn_f96420() == 0x25 {
        let step = if f.f_cf8 & 0x2000 != 0 { 0.1 } else { 0.01 };
        let b = f.f_d04;
        if b & 4 != 0 {
            f.f_53e0 -= step;
        } else if b & 8 != 0 {
            f.f_53e0 += step;
        }
        if b & 1 != 0 {
            f.f_53e4 -= step;
        } else if b & 2 != 0 {
            f.f_53e4 += step;
        }
        e.debug_print(400.0, 400.0, format!("ninjaRunSpeedRate : {:.6}", f.f_53e0));
        e.debug_print(400.0, 420.0, format!("wallRunSpeedRate  : {:.6}", f.f_53e4));
    }
}

/// A collidable's info words (`+0xC` → word 0, word `+8`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColInfo {
    pub word0: u32,
    pub word8: u32,
}

/// One contact as `0x00BF2CC0` reads it. `phantom` / `entity` are the results of
/// `0x00445CA0` / `0x00445CC0` (outer `None`: not that kind), each with its optional
/// info block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PostContact {
    pub pos: Vec3,
    pub normal: Vec3,
    pub dist: f32,
    pub phantom: Option<Option<ColInfo>>,
    pub entity: Option<Option<ColInfo>>,
}

/// Whether `0x00BF2CC0` pushes off a contact. A phantom with info bit 0x8000 is
/// refused; an entity calls `on_entity` (`0x00860DE0` + unlock), is refused without
/// info bit 0x100 in word 0, and skipped with bit 0x8000 in word 8.
pub fn post_contact_accepted(c: &PostContact, mut on_entity: impl FnMut()) -> bool {
    if c.phantom.is_none() && c.entity.is_none() {
        return false;
    }
    let mut accepted = true;
    if let Some(Some(info)) = c.phantom {
        if info.word8 & 0x8000 != 0 {
            accepted = false;
        }
    }
    if let Some(info) = c.entity {
        on_entity();
        if !info.is_some_and(|i| i.word0 & 0x100 != 0) {
            accepted = false;
        }
        if info.is_some_and(|i| i.word8 & 0x8000 != 0) {
            return false;
        }
    }
    accepted
}

/// The push of `0x00BF2CC0` from its contacts: `0.7 · normal · dist` of each accepted
/// penetrating contact in front of Raiden (local z ≥ 0), summed, then in local space
/// flattened (y = 0) and dropped entirely unless it points backwards (local z < 0).
pub fn post_push(world_10: Mat4, pushes: impl IntoIterator<Item = (Vec3, Vec3)>) -> Vec3 {
    let inv = world_10.inverse();
    let mut acc = Vec3::ZERO;
    for (pos, push) in pushes {
        if inv.transform_point3(pos).z >= 0.0 {
            acc += push;
        }
    }
    let mut local = inv.transform_vector3(acc);
    local.y = 0.0;
    if local.z >= 0.0 {
        local.x = 0.0;
        local.z = 0.0;
    }
    world_10.transform_vector3(local)
}

/// Bones whose positions `0x00BF2CC0` records (`0x00860F40(self, id)`), in call order.
pub const HISTORY_BONES: [u32; 4] = [0x12, 0x16, 9, 0xD];

/// The bone history shift: previous ← current, then current ← `bone(id)`.
pub fn bone_history_shift(f: &mut FrameFields, mut bone: impl FnMut(u32) -> Vec4) {
    f.bone_4100 = f.bone_4110;
    f.bone_40e0 = f.bone_40f0;
    f.bone_4140 = f.bone_4150;
    f.bone_4120 = f.bone_4130;
    f.bone_4110 = bone(0x12);
    f.bone_40f0 = bone(0x16);
    f.bone_4150 = bone(9);
    f.bone_4130 = bone(0xD);
}

pub trait PostUpdateEngine {
    fn fn_b88e20(&mut self);
    fn lock(&mut self);
    fn unlock(&mut self);
    /// `0x00A12210(5)`: the bone's `+0x40` when it exists.
    fn bone_a12210(&mut self, id: u32) -> Option<Vec3>;
    /// `0x00901900`: the body capsule's transform.
    fn set_capsule_xform(&mut self, m: Mat4);
    /// The `+0x764` object's `+0x114` is non-zero.
    fn obj_764_114(&mut self) -> bool;
    fn fn_438860(&mut self);
    fn query_900350(&mut self) -> Vec<PostContact>;
    fn fn_860de0(&mut self);
    fn fn_48aaf0(&mut self);
    /// `0x008EAF70(dir, from, 1, 0, 0.01)`: a sweep; may move `from`, true on a hit.
    fn sweep_8eaf70(&mut self, dir: Vec3, from: &mut Vec4, a: u32, b: u32, r: f32) -> bool;
    fn fn_4388c0(&mut self);
    fn fn_b93330(&mut self);
    fn fn_b7ac20(&mut self);
    fn fn_aa0cb0(&mut self);
    fn fn_a8c760(&mut self, id: u32) -> bool;
    /// `0x00A8B590`'s object `+0x870 = 1`, when there is one.
    fn fn_a8b590_set_870(&mut self);
    fn fn_b954d0(&mut self);
    fn fn_be9130(&mut self);
    /// `0x00860F40(self, id)`: a bone position.
    fn bone_860f40(&mut self, id: u32) -> Vec4;
    fn fn_a92f90(&mut self) -> u32;
    /// Raiden `vtable +0x128`.
    fn vcall_128(&mut self);
    fn fn_8f3cb0(&mut self);
}

/// Original: 0x00BF2CC0 (Pl0000 post-update, vtable slot 22)
#[allow(dead_code)] // tested pure port; the port's controller tick runs its own order
pub fn post_update(f: &mut FrameFields, flags: FrameFlags, e: &mut impl PostUpdateEngine) {
    e.fn_b88e20();
    e.lock();
    if f.f_10e4 {
        let t = e.bone_a12210(5).unwrap_or(f.pos_50.xyz());
        e.set_capsule_xform(yaw_translation(f.yaw_94, t));
    }
    if f.f_10f4 && flags.f_1bea060 & 0x4A00_0000 == 0 && f.f_10e4 && e.obj_764_114() {
        e.fn_438860();
        let mut pushes = Vec::new();
        for c in e.query_900350() {
            let mut entity_hits = 0;
            if !post_contact_accepted(&c, || entity_hits += 1) {
                for _ in 0..entity_hits {
                    e.fn_860de0();
                }
                continue;
            }
            for _ in 0..entity_hits {
                e.fn_860de0();
            }
            e.fn_48aaf0();
            if c.dist < 0.0 {
                pushes.push((c.pos, c.normal * c.dist * 0.7));
            }
        }
        // DEVIATION: the exe also adds a stale stack lane (scaled by the last
        // distance) to `+0x5C`; the port leaves w alone (see 09-deviations.md).
        f.pos_50 += post_push(f.world_10, pushes).extend(0.0);
        if f.f_bf0 {
            let mut from = f.trans_40;
            if e.sweep_8eaf70(Vec3::new(0.0, -0.5, 0.0), &mut from, 1, 0, 0.01) {
                f.pos_50.y = from.y;
            }
        }
        e.fn_4388c0();
    }
    e.unlock();
    f.f_bf0 = false;
    e.fn_b93330();
    e.fn_b7ac20();
    e.fn_aa0cb0();
    if flags.f_1bea060 & 0x4800_0000 != 0 {
        if flags.f_1bea070 & FLAG_070_STOP != 0 {
            return;
        }
        if e.fn_a8c760(0x38) {
            e.fn_a8b590_set_870();
        }
        e.fn_b954d0();
        e.fn_be9130();
    }
    if flags.f_1bea070 & FLAG_070_STOP == 0 {
        bone_history_shift(f, |id| e.bone_860f40(id));
        f.f_1188 = f.f_4f0;
        if f.f_4f0 != 0 {
            f.f_118c = e.fn_a92f90();
            e.vcall_128();
            if f.f_7b0 != 0 {
                e.fn_8f3cb0();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Log(Vec<String>);
    impl Log {
        fn p(&mut self, s: &str) {
            self.0.push(s.to_string());
        }
    }

    impl QteStartEngine for Log {
        fn fn_be8aa0(&mut self) {
            self.p("be8aa0");
        }
        fn fn_b7aa80(&mut self) {
            self.p("b7aa80");
        }
        fn play_se(&mut self, name: &'static str, a: i32, b: i32) {
            self.p(&format!("se {name} {a} {b}"));
        }
    }

    #[test]
    fn qte_start_sets_origin_and_plays_the_cue() {
        let mut f = QteStartFields { speed_90: 3.0, vec_890: Vec3::ONE, ..Default::default() };
        let mut e = Log::default();
        qte_start(&mut f, Vec4::new(1.0, 2.0, 3.0, 4.0), &mut e);
        assert_eq!(f.flags_1bea060, FLAG_060_QTE);
        assert_eq!((f.speed_90, f.vec_890, f.origin_3e60.w), (0.0, Vec3::ZERO, 4.0));
        assert_eq!(e.0, ["be8aa0", "b7aa80", "se core_se_btl_qte_in -1 0"]);
    }

    #[test]
    fn push_apart_centre_radius_and_filters() {
        let f = PushApart {
            partner_reach_110c: 1.0,
            shared_reach_1110: 0.5,
            self_reach_1114: 0.5,
            offset_1120: Vec4::new(1.0, 0.0, 0.0, 0.0),
            radius_1130: 3.0,
            ..Default::default()
        };
        let pos = Vec4::new(0.0, 2.0, 0.0, 1.0);
        assert_eq!(center_radius(&f, pos, None), (Vec4::new(1.0, 2.0, 0.0, 1.0), 3.0, false));
        // Partner 4 along +x: p1 = pos - x·1 = -1, p2 = partner + x·1.5 = 5.5 → mid x = 2.25.
        let (c, r, d) = center_radius(&f, pos, Some(Vec4::new(4.0, 2.0, 0.0, 1.0)));
        assert!(!d && (c.x - 2.25).abs() < 1e-6 && c.y == 2.0);
        assert!((r - 3.25).abs() < 1e-6);
        let (_, _, d) = center_radius(&f, pos, Some(pos));
        assert!(d);

        let mut g = PushApart::default();
        assert_eq!(remember_radius(&mut g, 2.0), 2.0);
        assert_eq!(remember_radius(&mut g, 3.0), 2.0);
        assert_eq!(remember_radius(&mut g, 1.0), 1.0);

        assert_eq!(push_y(1.0, 0.0, 1.0, false), 0.0);
        assert_eq!(push_y(-1.0, 0.0, 1.0, true), 0.0);
        assert_eq!(push_y(-1.0, 2.0, 1.0, true), -1.0);
        assert_eq!(push_y(1.0, 2.0, 1.0, true), 0.0);
        assert_eq!(push_y(1.0, 0.0, 1.0, true), 1.0);

        let mut last = None;
        let c = Contact { kind: 1, owner: Some(7), ..Default::default() };
        assert!(accept_contact(&c, &mut last));
        assert!(!accept_contact(&c, &mut last));
        assert!(!accept_contact(&Contact { kind: 2, owner: Some(8), ..c }, &mut last));
        assert!(!accept_contact(&Contact { owner: Some(8), owner_2c: 0xEB, ..c }, &mut last));
        assert!(accept_contact(&Contact { owner: Some(8), ..c }, &mut last));
    }

    #[derive(Default)]
    struct Push {
        log: Log,
        contacts: Vec<Contact>,
        a8c760: bool,
        capsule: Option<(Mat4, f32, u32)>,
    }
    impl PushApartEngine for Push {
        fn fn_a17a40(&mut self) {
            self.log.p("a17a40");
        }
        fn fn_a8c760(&mut self, _id: u32) -> bool {
            self.a8c760
        }
        fn lock(&mut self) {
            self.log.p("lock");
        }
        fn unlock(&mut self) {
            self.log.p("unlock");
        }
        fn log_degenerate(&mut self) {
            self.log.p("degenerate");
        }
        fn set_capsule(&mut self, xform: Mat4, radius: f32, layer: u32) {
            self.capsule = Some((xform, radius, layer));
        }
        fn query_contacts(&mut self) -> Vec<Contact> {
            std::mem::take(&mut self.contacts)
        }
        fn fn_48aaf0(&mut self) {}
        fn fn_b89800(&mut self, push: Vec4) {
            self.log.p(&format!("b89800 {:?}", push.to_array()));
        }
    }

    #[test]
    fn push_apart_moves_both_bodies() {
        let mut f = PushApart {
            enabled_111c: true,
            active_10f8: true,
            request_1184: true,
            radius_1130: 0.5,
            ..Default::default()
        };
        let mut e = Push {
            contacts: vec![Contact {
                pos: Vec4::ZERO,
                normal: Vec3::new(1.0, 1.0, 0.0),
                dist: -0.5,
                kind: 1,
                owner: Some(1),
                owner_2c: 0,
            }],
            ..Default::default()
        };
        let mut p50 = Vec4::ZERO;
        let mut partner = PartnerBody::default();
        push_apart(&mut f, Vec4::ZERO, &mut p50, 0.0, Some(&mut partner), true, &mut e);
        assert!(!f.request_1184 && f.radius_set_1118);
        assert_eq!(p50, Vec4::new(-0.5, 0.0, 0.0, 0.0));
        assert_eq!(partner.pos_50, p50);
        assert_eq!(e.capsule.map(|c| (c.1, c.2)), Some((0.5, PUSH_APART_LAYER)));
        assert_eq!(e.log.0[0], "a17a40");
        assert_eq!(e.log.0.last().map(String::as_str), Some("unlock"));
        // No request and A8C760 refusing: nothing past A17A40.
        let mut e = Push::default();
        push_apart(&mut f, Vec4::ZERO, &mut p50, 0.0, None, false, &mut e);
        assert_eq!(e.log.0, ["a17a40"]);
    }

    #[test]
    fn stick_angle_short_way_wrap_and_clamp() {
        // Stick at rest keeps the angle.
        assert_eq!(stick_angle_step(45.0, 0.0, 0.0), 45.0);
        assert_eq!(stick_angle_step(200.0, 0.0, 0.0), 270.0);
        assert_eq!(stick_angle_step(120.0, 0.0, 0.0), 90.0);
        // Full deflection along -s1: atan2(0, -101) = π → |180 - 180| = 0.
        assert!(stick_angle_step(10.0, 0.0, -100.0).abs() < 1e-3);
        // Along +s1: atan2(0, 99) = 0 → 180, which snaps to 90.
        assert_eq!(stick_angle_step(10.0, 0.0, 100.0), 90.0);
        // Short way round from 350 to 10 wraps past 360.
        let a = stick_angle_step(350.0, 100.0 * (170f32).to_radians().sin(), 1.0 + 100.0 * (170f32).to_radians().cos());
        assert!((a - 10.0).abs() < 1e-2, "{a}");
    }

    #[test]
    fn context_defaults_and_ramp() {
        let d = zangeki_context_defaults();
        assert_eq!((d.f_18c, d.f_184, d.f_33c, d.f_340), (4.0, 180.0, 36.0, 185.0));
        assert_eq!((d.f_408, d.f_5cc, d.f_3d0), (u32::MAX, -1.0, Vec4::ONE));
        assert_eq!(ZANGEKI_LISTS[1], (0x594, 0xE00, 0x20));
        assert_eq!(ramp_step(0.0, 1.0), (0.05, false));
        assert_eq!(ramp_step(0.98, 1.0), (1.0, true));
        assert_eq!(ramp_step(1.0, 0.0), (0.95, false));
        assert_eq!(ramp_step(0.5, 0.5), (0.5, true));
        let mut t = 0.0;
        timer_step(&mut t, 0.5);
        timer_step(&mut t, 0.5);
        assert_eq!(t, -0.5);
    }

    #[test]
    fn post_contacts_and_push() {
        let info = |w0, w8| Some(ColInfo { word0: w0, word8: w8 });
        let mut n = 0;
        let base = PostContact::default();
        assert!(!post_contact_accepted(&base, || n += 1));
        assert!(post_contact_accepted(&PostContact { phantom: Some(None), ..base }, || n += 1));
        assert!(!post_contact_accepted(&PostContact { phantom: Some(info(0, 0x8000)), ..base }, || n += 1));
        assert!(post_contact_accepted(&PostContact { entity: Some(info(0x100, 0)), ..base }, || n += 1));
        assert!(!post_contact_accepted(&PostContact { entity: Some(info(0, 0)), ..base }, || n += 1));
        assert!(!post_contact_accepted(&PostContact { entity: Some(info(0x100, 0x8000)), ..base }, || n += 1));
        assert_eq!(n, 3);

        // A contact in front pushing back is kept; one pushing forward is dropped.
        let back = post_push(Mat4::IDENTITY, [(Vec3::Z, Vec3::new(0.3, 1.0, -1.0))]);
        assert_eq!(back, Vec3::new(0.3, 0.0, -1.0));
        assert_eq!(post_push(Mat4::IDENTITY, [(Vec3::Z, Vec3::Z)]), Vec3::ZERO);
        assert_eq!(post_push(Mat4::IDENTITY, [(-Vec3::Z, -Vec3::Z)]), Vec3::ZERO);

        let mut f = FrameFields { bone_4110: Vec4::ONE, ..Default::default() };
        bone_history_shift(&mut f, |id| Vec4::splat(id as f32));
        assert_eq!((f.bone_4100, f.bone_4110, f.bone_4130), (Vec4::ONE, Vec4::splat(18.0), Vec4::splat(13.0)));
    }

    #[test]
    fn exit_is_gated() {
        struct E(u32);
        impl InstantDeathEngine for E {
            fn fn_be86f0(&mut self) {
                self.0 += 1;
            }
            fn fn_a8caf0(&mut self, a: u32, _: u32, _: u32, _: u32) {
                assert_eq!(a, 0xDA);
            }
            fn fn_b7c9c0(&mut self, _: u32) {}
            fn vcall_220(&mut self, v: f32) {
                assert_eq!(v, 10.0);
            }
        }
        let mut e = E(0);
        assert!(!instant_death(0x400, 0, &mut e));
        assert!(!instant_death(0, 1, &mut e));
        assert!(instant_death(0x1, 0, &mut e));
        assert_eq!(e.0, 1);
    }
}
