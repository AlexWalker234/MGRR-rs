//! Object base members in 0x00AC9720..0x00ADE4B0 (`Blade engine: Object
//! base`) that are not bullet flight code: the set route, the event motion
//! player, the `BridgeRun` blend, the parts-model init, the bullet carrier
//! attach and spawn, the bullet physics switches, the cut-piece copy of
//! `BehaviorEmBase`, its late update, the loop-sound starts, the effect
//! helpers (+0x354 / +0x358 / +0x35C), the attack-touch test, the arc path,
//! the `Wpc001` cut and the kind 0x2A attack volumes.
//!
//! Exe callees that are not ported go through [`MiscHost`] (one method per
//! callee, named in its doc comment).

use bevy::prelude::Vec3;

use crate::camera_core::{mul, rot_x, rot_y, rot_z, Mat, IDENTITY};
use crate::obj_base_a9b::Handle;

/// Class info `BehaviorBulletBase` (spawn check of 0x00AD0020).
pub const BULLET_CLASS: u32 = 0x01BE_9C94;
/// Class info `BehaviorEmBody` / `BehaviorEmBase` (0x00ACE740).
pub const EM_BODY_CLASS: u32 = 0x01BE_9CA0;
pub const EM_BASE_CLASS: u32 = 0x01BE_9C78;
/// Class info of Raiden (`pl0010`) checked by 0x00ADE250.
pub const RAIDEN_CLASS: u32 = 0x01BE_9DB8;
/// Event motion ids from this one up warn when their file is missing.
pub const EVENT_WARN_ID: u32 = 0xD00;
/// Kind written by the carrier attach (0x00ACAF30) / the spawn (0x00AD0020).
pub const KIND_ATTACHED: i32 = 0x37;
pub const KIND_SPAWNED: i32 = 0x3A;
/// Attack kinds the touch test (0x00ADD8D0) skips.
pub const TOUCH_SKIP: [u32; 5] = [0, 1, 2, 0x1B0, 0x147];

/// Engine calls made by this module.
pub trait MiscHost {
    /// 0x00A01170(slot, route, 0): bind a route handle at `+0xA6C` / `+0xA74`.
    fn route_bind(&mut self, slot: u32, route: i32);
    /// 0x009F8EA0: the object-id name (e.g. "em0010") of an id.
    fn id_name(&mut self, id: u32) -> String;
    /// 0x00DD5650: debug warning with a text.
    fn warn(&mut self, msg: &str);
    /// 0x009FDDE0: delete the object.
    fn delete(&mut self);
    /// 0x00A92F90: the motion work (0 = none).
    fn motion_work(&mut self) -> Handle;
    /// 0x00E26E50(1) on the motion work, then its `+0x94` |= 2.
    fn motion_work_reset(&mut self);
    /// 0x00A9F4C0(name, 0, 0x8000000, 0): a blend node.
    fn blend(&mut self, name: &str);
    /// 0x00A94640(-1, 0, 0, 0, pos, motion, 0, 0x8000000): a blend child.
    fn blend_child(&mut self, pos: i32, motion: u32);
    /// 0x0095C6A0(&DAT_0165BFBC, id): the sequence key of an event motion.
    fn seq_key(&mut self, id: u32) -> u32;
    /// 0x00DE4500(name): a motion file (0 = none).
    fn find_motion(&mut self, name: &str) -> Handle;
    /// 0x00E3FD90(file, key, 0, 0, 1, a18, -1, 1) / 0x00E3FF90 without a file:
    /// play; -1 = failed.
    fn play(&mut self, file: Handle, key: u32, a18: u32) -> i32;
    /// 0x00A81330: the parent process (0 = none).
    fn parent_process(&mut self) -> Handle;
    /// 0x00A7C890 + 0x00E3FD90 on the parent's object.
    fn parent_play(&mut self, file: Handle, key: u32, a18: u32);
    /// 0x00E26E90: the motion work is live.
    fn motion_live(&mut self) -> bool;
    /// 0x00E368B0(m, t): set the motion time (seconds).
    fn motion_seek(&mut self, m: i32, t: f32);
    /// 0x00A98340: base init.
    fn base_init(&mut self) -> bool;
    /// 0x00AA4980({1, 1, 1}).
    fn attack_init(&mut self) -> bool;
    /// 0x00DE3850 / 0x00DE4550("_col.hkx"): collision data (0 = none).
    fn col_data(&mut self) -> Handle;
    /// 0x00DD3500(0x3C) + 0x008F4670 (0 = none).
    fn proxy_new(&mut self) -> Handle;
    /// 0x008F6410(model, data, size) → bound.
    fn proxy_bind(&mut self, proxy: Handle, model: Handle, data: Handle) -> bool;
    /// 0x008F2CD0(mode).
    fn proxy_mode(&mut self, proxy: Handle, mode: u32);
    /// 0x00E355E0(&DAT_0163B5F4): the default motion exists.
    fn has_default_motion(&mut self) -> bool;
    /// 0x00E3FF90(&DAT_0163B5F4, 0, 0.2, 1, 0, -1, 1) then vfunc +0x64.
    fn play_default_motion(&mut self);
    /// 0x00A17A40: pose update.
    fn pose(&mut self);
    /// 0x008F40F0(this).
    fn proxy_sync(&mut self, proxy: Handle);
    /// 0x00A7C7F0 + 0x00A7C960: adopt the carrier's process as parent.
    fn adopt_parent(&mut self, carrier: Handle);
    /// 0x00A7C8A0 + 0x00A12210(bone): the carrier bone's matrix.
    fn carrier_bone(&mut self, carrier: Handle, bone: i32) -> Option<Mat>;
    /// Vfunc +0x31C.
    fn sync_matrix(&mut self);
    /// 0x0043E160(rec + 0x10): the volume matrix at `+0x940`.
    fn copy_volume_matrix(&mut self, rec: Handle);
    /// 0x00A8C060(on): base physics switch.
    fn base_physics(&mut self, on: bool);
    /// Proxy vfunc +0xDC(on).
    fn proxy_active(&mut self, on: u32);
    /// 0x008F3CB0(this) / 0x008F3C70.
    fn proxy_place(&mut self);
    fn proxy_commit(&mut self);
    /// 0x008F1600(bits).
    fn proxy_filter(&mut self, bits: u32);
    /// 0x008F2B20(name, on).
    fn proxy_body_mode(&mut self, name: &str, on: u32);
    /// Proxy vfunc +0x10C(layer).
    fn proxy_layer(&mut self, layer: u32);
    /// 0x004066F0 lock, proxy vfunc +0x14 (`None`) / +0x10(name) → 0x00910AB0, 0x009277E0, unlock.
    fn physics_register(&mut self, bodies: &[Option<&str>]);
    /// 0x00A82090("bullet", name, buf) + 0x00A7C8A0: spawn (0 = failed) and its class check.
    fn spawn_bullet(&mut self, name: u32) -> Handle;
    fn is_class(&mut self, obj: Handle, class: u32) -> bool;
    /// 0x00AC5700(a, b, c) on the new bullet.
    fn bullet_set(&mut self, obj: Handle, a: u32, b: u32, c: u32);
    /// 0x00A805F0.
    fn detach(&mut self);
    /// 0x00AC8410 / 0x00AC82F0 tests, 0x00A8C760(flag).
    fn test_ac8410(&mut self) -> bool;
    fn test_ac82f0(&mut self) -> bool;
    fn motion_flag(&mut self, flag: u32) -> bool;
    /// 0x00A81330 + 0x00A7C8A0: the parent object (0 = none) and its matrix.
    fn parent_object(&mut self) -> Handle;
    fn obj_matrix(&mut self, obj: Handle) -> Mat;
    /// 0x00A12210(-1) on the parent: the root bone's matrix.
    fn root_bone(&mut self) -> Option<Mat>;
    /// Vfunc +0x84 then +0x7C(pos, it): warp.
    fn warp(&mut self, pos: [f32; 4]);
    /// 0x00A8CE90: the root-motion step (local).
    fn root_motion(&mut self) -> Vec3;
    /// 0x00A12310(delta): move through the proxy.
    fn proxy_move(&mut self, d: [f32; 4]);
    /// 0x00A9D3E0: base late update.
    fn base_late(&mut self);
    /// 0x00C76EA0 .. 0x00C76620 + 0x00C771B0(rec, &sound): start a loop sound.
    fn loop_sound(&mut self, rec: &LoopSound) -> (u32, Handle);
    /// 0x004039A0(n, this, 0): a new effect record.
    fn effect_new(&mut self, n: u32);
    /// Vfunc +0x360(rec): the room into the record.
    fn effect_room(&mut self);
    /// 0x00DFFB20(colour).
    fn effect_colour(&mut self, colour: Handle);
    /// Record position words.
    fn effect_pos(&mut self, pos: [f32; 4]);
    /// 0x00A8C8B0(id, rec) / 0x00A8C930(0, rec).
    fn effect_owned(&mut self, id: u32);
    fn effect_unowned(&mut self);
    /// 0x00AC2080(0): collect the touching attacks.
    fn collect_attacks(&mut self);
    /// 0x00C13920 → 0x00A7C8A0 → 0x00B8C050: the player is busy.
    fn player_busy(&mut self) -> bool;
    /// 0x00A7C8A0 on the player process: its object if it is of `class`.
    fn player_of(&mut self, class: u32) -> Handle;
    /// 0x00CD4630(this).
    fn hud_off(&mut self);
    /// 0x00ACC2F0(frames, 0).
    fn fade_out(&mut self, frames: f32);
    /// 0x004AB4B0(cut) + 0x00A8E680(req, 0, 0.5) + 0x00A8E5D0(this, req, 0).
    fn cut_request(&mut self);
    /// 0x00DDBAA0 (asin-like) of the cut normal.
    fn asin(&mut self, v: f32) -> f32;
    /// 0x0051C090(pos, angles) on the effect record.
    fn effect_place(&mut self, pos: [f32; 4], angles: [f32; 3]);
}

/// The set position and route handles (0x00AC9720 fields).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetRoute {
    pub set_494: [u32; 2],
    pub a64: [u32; 2],
    pub a7c: u32,
    pub a80: u32,
}

/// Original: 0x00AC9720 (store the set position and up to two route handles)
pub fn set_route(r: &mut SetRoute, h: &mut impl MiscHost, a: i32, b: i32) {
    r.a64 = r.set_494;
    h.route_bind(0xA6C, a);
    r.a7c = 1;
    if b != -1 {
        h.route_bind(0xA74, b);
    }
    r.a80 = 1;
}

/// Original: 0x00AC9900 (BehaviorEmBase +0x2F8: print the id, `+0x6BC` = 1, delete)
pub fn debug_delete(class_4b0: u32, w6bc: &mut u32, h: &mut impl MiscHost) {
    let n = h.id_name(class_4b0);
    h.warn(&n);
    *w6bc = 1;
    h.delete();
}

/// Original: 0x00AC9CF0 (`BridgeRun` blend node with three motions at -1 / 0 / +1)
///
/// The children are added in the exe's order: `a` at 0, `b` at 1, `c` at -1.
pub fn bridge_run(h: &mut impl MiscHost, a: u32, b: u32, c: u32) {
    h.motion_work();
    h.motion_work_reset();
    h.blend("BridgeRun");
    h.blend_child(0, a);
    h.blend_child(1, b);
    h.blend_child(-1, c);
}

/// The event motion fields `+0xA00..+0xA2C` (0x00AC9D90).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EventMotion {
    pub work_a00: Handle,
    pub id_a08: u32,
    pub busy_a10: u32,
    pub a18: u32,
    pub a1c: u32,
    pub a2c: u32,
}

/// The event motion file names: the object's own `<name>_%04x.mot` and the
/// player's event object `ET0002_%04x.mot`.
pub fn event_motion_names(obj_name: &str, id: u32) -> (String, String) {
    (format!("{}_{:04x}.mot", obj_name, id), format!("ET0002_{:04x}.mot", id))
}

/// Original: 0x00AC9D90 (play an event motion at a start frame)
pub fn play_event_motion(m: &mut EventMotion, h: &mut impl MiscHost, class_4b0: u32, model_4f0: Handle, id: u32, start_frame: f32, a18: u32) -> bool {
    m.a2c = 0;
    m.a1c = 0;
    m.id_a08 = id;
    m.a18 = a18;
    m.busy_a10 = 1;
    if model_4f0 == 0 {
        h.warn("event motion: no model");
        return false;
    }
    m.work_a00 = h.motion_work();
    if m.work_a00 == 0 {
        h.warn("event motion: no motion work");
        return false;
    }
    h.motion_work_reset();
    let key = h.seq_key(m.id_a08);
    let name = h.id_name(class_4b0 & 0xFF_FFFF);
    let (own, et) = event_motion_names(&name, m.id_a08);
    let file = h.find_motion(&own);
    if file == 0 && m.id_a08 >= EVENT_WARN_ID {
        h.warn(&format!("event motion {:#x} not found", m.id_a08));
    }
    let r = h.play(file, key, m.a18);
    if h.parent_process() != 0 {
        let f2 = h.find_motion(&et);
        h.parent_play(f2, key, m.a18);
    }
    if r == -1 {
        return false;
    }
    if h.motion_live() {
        h.motion_seek(r, start_frame * 0.016666668);
    }
    m.busy_a10 = 0;
    true
}

/// The `BehaviorPartsModel` fields of its init (0x00ACA490).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PartsInit {
    pub model_4f0: Handle,
    pub proxy_7b0: Handle,
    pub body_7b4: Handle,
    pub bodies_a0c: [Handle; 16],
    pub a4c: u32,
    pub a50: i32,
    pub a54: u32,
}

/// Original: 0x00ACA490 (BehaviorPartsModel +0x40 init)
pub fn parts_model_init(p: &mut PartsInit, h: &mut impl MiscHost) -> bool {
    if !h.base_init() || !h.attack_init() {
        return false;
    }
    p.body_7b4 = 0;
    p.bodies_a0c = [0; 16];
    let data = h.col_data();
    p.proxy_7b0 = h.proxy_new();
    if p.proxy_7b0 != 0 && h.proxy_bind(p.proxy_7b0, p.model_4f0, data) {
        h.proxy_mode(p.proxy_7b0, 0);
    }
    if h.motion_work() != 0 && h.has_default_motion() {
        h.play_default_motion();
    }
    p.a4c = 0;
    p.a50 = -1;
    p.a54 = 0;
    h.pose();
    if p.proxy_7b0 != 0 {
        h.proxy_sync(p.proxy_7b0);
    }
    true
}

/// The bullet fields written by the carrier attach (0x00ACAF30).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attached {
    pub mat_10: Mat,
    pub pos_50: [f32; 4],
    pub flags_a2: u16,
    pub step_618: i32,
    pub sound_id_8e4: u32,
    pub kind_930: i32,
    pub room_b9c: u32,
    pub pending_c00: u32,
    pub deflected_c04: u32,
    pub frames_d80: f32,
    pub attached_1200: u32,
    pub bone_1208: i32,
}

impl Default for Attached {
    fn default() -> Self {
        Attached {
            mat_10: IDENTITY,
            pos_50: [0.0; 4],
            flags_a2: 0,
            step_618: 0,
            sound_id_8e4: 0xFFFF,
            kind_930: -1,
            room_b9c: 0,
            pending_c00: 0,
            deflected_c04: 0,
            frames_d80: 0.0,
            attached_1200: 0,
            bone_1208: 0,
        }
    }
}

/// Original: 0x00ACAF30 (bullet attach to a bone of a carrier)
///
/// `rec_sound` / `rec_room` are the launch record's `+0x110` / `+0x170`.
pub fn attach_to_carrier(b: &mut Attached, h: &mut impl MiscHost, carrier: Handle, bone: i32, rec: Handle, rec_sound: u32, rec_room: u32) {
    if carrier == 0 {
        return;
    }
    b.attached_1200 = 1;
    b.sound_id_8e4 = rec_sound;
    h.adopt_parent(carrier);
    b.bone_1208 = bone;
    if let Some(m) = h.carrier_bone(carrier, bone) {
        b.mat_10 = m;
    }
    b.pos_50 = [b.mat_10[12], b.mat_10[13], b.mat_10[14], b.mat_10[15]];
    b.flags_a2 |= 4;
    h.sync_matrix();
    b.kind_930 = KIND_ATTACHED;
    h.copy_volume_matrix(rec);
    b.frames_d80 = 0.0;
    b.room_b9c = rec_room;
    b.step_618 = 0;
    b.pending_c00 = 0;
    b.deflected_c04 = 0;
}

/// Original: 0x00ACCBC0 (bullet +0xD8: physics on / off)
///
/// `has_physics` is `+0x7B4 || +0x7B0`; the result is `this + 0x8DC`.
pub fn bullet_physics(h: &mut impl MiscHost, on: bool, has_physics: bool) {
    h.base_physics(on);
    if !has_physics {
        return;
    }
    if !on {
        h.proxy_active(0);
        return;
    }
    h.proxy_place();
    h.proxy_active(1);
    h.proxy_commit();
    h.proxy_filter(0x20);
    h.physics_register(&[None]);
}

/// Original: 0x00ACCCC0 (bullet physics on / off with the `_hvk_hontai` / `_hvk_smoke` bodies)
pub fn bullet_physics_bodies(h: &mut impl MiscHost, on: bool, has_physics: bool) {
    h.base_physics(on);
    if !has_physics {
        return;
    }
    if !on {
        h.proxy_active(0);
        return;
    }
    h.proxy_place();
    h.proxy_active(1);
    h.proxy_body_mode("_hvk_hontai", 1);
    // inferred: the "hvk_smoke" / 0 pair pushed before vfunc +0x10C(0x18) belongs to it.
    h.proxy_layer(0x18);
    h.proxy_filter(0x20);
    h.physics_register(&[Some("_hvk_hontai"), Some("_hvk_smoke")]);
}

/// Original: 0x00AD0020 (create a "bullet" object attached with an offset, kind 0x3A)
pub fn spawn_bullet(h: &mut impl MiscHost, name: u32, a: u32, b: u32, c: u32) -> Handle {
    let obj = h.spawn_bullet(name);
    if obj == 0 {
        return 0;
    }
    if h.is_class(obj, BULLET_CLASS) {
        h.bullet_set(obj, a, b, c);
        return obj;
    }
    h.detach();
    0
}

/// The motion parent links of a cut piece (0x00ACE740): `(child, parent)` pairs
/// for 0x00E272B0 and the optional 0x00E27330 `(id, 0x20010)` id.
pub fn cut_piece_motion_links(class: u32, w4b4: u32) -> (Option<(u32, u32)>, Option<u32>) {
    match class {
        0x20010 | 0x20050 | 0x20140 | 0x20142 | 0x20144 | 0x20160 => (Some((0x20012, 0x20010)), Some(0x2014F)),
        0x20150 | 0x20152 => (Some((0x20012, 0x20010)), Some(0x2015F)),
        0x20170 => (Some((0x20012, 0x20010)), Some(0x20170)),
        0x20030 | 0x20033 | 0x20035 => (Some((0x2003F, 0x20030)), None),
        0x20071 => (Some((w4b4, 0x20070)), None),
        0x20081 => (Some((w4b4, 0x20080)), None),
        _ => (None, None),
    }
}

/// The source enemy's fields copied by a cut piece (0x00ACE740).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CutCopy {
    pub deleted_4e4: u32,
    pub w4a8: u32,
    pub a30: [u32; 4],
    pub b_a40: u32,
    pub b_a44: u8,
    pub a48: u32,
    pub a58: u32,
    pub s_dac: u16,
    pub db0: u32,
    pub b_db4: u8,
}

/// Original: 0x00ACE740 (BehaviorEmBase +0x1C0 cut piece from a source)
///
/// Per class the parent motion data are linked ([`cut_piece_motion_links`]),
/// `+0xA54` is the model work flag of the body (or this) object, and with a
/// source enemy its fields are copied ([`CutCopy`]). The process-id moves,
/// the vfunc +0x1D8 / +0x1D4 pair, the flag-31 detach and the `+0xAB0`
/// copy stay on the host side.
pub fn cut_piece(class: u32, w4b4: u32, src: Option<&CutCopy>, dst: &mut CutCopy, mut link: impl FnMut(u32, u32, bool)) {
    let (a, b) = cut_piece_motion_links(class, w4b4);
    if let Some((c, p)) = a {
        link(c, p, false);
    }
    if let Some(id) = b {
        link(id, 0x20010, true);
    }
    if let Some(s) = src {
        dst.deleted_4e4 = s.deleted_4e4;
        dst.s_dac = s.s_dac;
        dst.db0 = s.db0;
        dst.b_db4 = s.b_db4;
        dst.a30 = s.a30;
        dst.b_a40 = s.b_a40;
        dst.b_a44 = s.b_a44;
        dst.a48 = s.a48;
        dst.w4a8 = s.w4a8;
        dst.a58 = s.a58;
    }
}

/// Original: 0x00ACEE90 (BehaviorEmBase +0x54 late update)
///
/// `off_860` is the root-bone offset, `row3` this object's matrix row 3.
pub fn em_late_update(h: &mut impl MiscHost, off_860: [f32; 4], row3: [f32; 4]) {
    if !h.test_ac8410() {
        let mut moved = false;
        if h.motion_flag(0x25) && h.parent_process() != 0 && h.parent_object() != 0 && (off_860[0] != 0.0 || off_860[1] != 0.0 || off_860[2] != 0.0) {
            if let Some(b) = h.root_bone() {
                let m = row3;
                let p = [
                    m[0] + ((off_860[0] + b[12]) - m[0]),
                    ((b[13] + off_860[1]) - m[1]) + m[1],
                    ((b[14] + off_860[2]) - m[2]) + m[2],
                    ((off_860[3] + b[15]) - m[3]) + m[3],
                ];
                h.warp(p);
                moved = true;
            }
        }
        if h.motion_flag(0x24) && !h.test_ac82f0() && !moved && h.parent_process() != 0 {
            let obj = h.parent_object();
            if obj != 0 {
                let pm = h.obj_matrix(obj);
                let v = crate::camera_core::transform_normal(h.root_motion(), &pm);
                let t = [pm[12] + v.x, pm[13] + v.y, pm[14] + v.z];
                // DEVIATION: the w lane is an uninitialised stack word minus row3.w; 0 here.
                h.proxy_move([t[0] - row3[0], t[1] - row3[1], t[2] - row3[2], 0.0]);
            }
        }
    }
    h.base_late();
}

/// A loop-sound request (0x00C76EA0 record).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopSound {
    pub id: u32,
    pub model: Handle,
    /// The emitter `+0x1130` / record `+0x380`.
    pub emitter: u32,
    /// The object matrix, or a stored point with its bone.
    pub matrix: Option<Mat>,
    pub point: Option<([f32; 4], i16)>,
}

/// The sound fields of a bullet / launch record touched by the loop-sound starts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LoopSlot {
    pub sound_id: u32,
    pub stored: u32,
    pub point: [f32; 4],
    pub bone: i16,
    pub sound: Handle,
    pub flags: u32,
    pub vel: [f32; 4],
    pub vel_src: [f32; 4],
}

fn loop_start(s: &mut LoopSlot, h: &mut impl MiscHost, model: Handle, emitter: u32, matrix: Option<Mat>) -> u32 {
    let rec = LoopSound {
        id: s.sound_id,
        model,
        emitter,
        matrix: if s.stored == 0 { matrix } else { None },
        point: if s.stored != 0 { Some((s.point, s.bone)) } else { None },
    };
    let (r, snd) = h.loop_sound(&rec);
    s.sound = snd;
    s.flags |= 0x40;
    s.vel = s.vel_src;
    r
}

/// Original: 0x00ACFE20 (`Wpc001` .. +0x314: start the bullet's loop sound)
///
/// `obj_matrix` is the model's object matrix (`None` without model / object).
pub fn bullet_loop_sound(s: &mut LoopSlot, h: &mut impl MiscHost, model: Handle, obj_matrix: Option<Mat>) -> u32 {
    if s.sound_id == 0xFFFF {
        return 0;
    }
    loop_start(s, h, model, 0x1130, if model != 0 { obj_matrix } else { None })
}

/// Original: 0x00AD2980 (start a launch record's loop sound)
///
/// `obj_live` is the model's object; `rec_obj_matrix` the matrix of the record's
/// `+0x364` object (`None` = no object, which returns 0 when the model's object exists).
pub fn record_loop_sound(s: &mut LoopSlot, h: &mut impl MiscHost, model: Handle, obj_live: bool, rec_obj_matrix: Option<Mat>) -> u32 {
    if s.sound_id == 0xFFFF {
        return 0;
    }
    let mut m = None;
    if s.stored == 0 && model != 0 && obj_live {
        match rec_obj_matrix {
            None => return 0,
            Some(x) => m = Some(x),
        }
    }
    loop_start(s, h, model, 0x380, m)
}

/// Original: 0x00AD3A20 (BehaviorEmBase +0x358: effect at the room with a colour, owned)
pub fn effect_room_owned(h: &mut impl MiscHost, n: u32, colour: Handle, class_4b0: u32) {
    h.effect_new(n);
    h.effect_room();
    if colour != 0 {
        h.effect_colour(colour);
    }
    h.effect_owned(class_4b0);
}

/// Original: 0x00AD3A80 (BehaviorEmBase +0x354: effect at a point with a colour, owned)
pub fn effect_at_owned(h: &mut impl MiscHost, n: u32, pos: [f32; 4], colour: Handle, class_4b0: u32) {
    h.effect_new(n);
    if colour != 0 {
        h.effect_colour(colour);
    }
    h.effect_pos(pos);
    h.effect_owned(class_4b0);
}

/// Original: 0x00AD3B00 (BehaviorEmBase +0x35C: effect at the room with a colour, no owner)
pub fn effect_room_unowned(h: &mut impl MiscHost, n: u32, colour: Handle) {
    h.effect_new(n);
    h.effect_room();
    if colour != 0 {
        h.effect_colour(colour);
    }
    h.effect_unowned();
}

/// One collected attack (0x150-byte record: kind word 0, point at word 0x40).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Touch {
    pub kind: u32,
    pub point: [f32; 4],
}

/// Original: 0x00ADD8D0 (`Wpc001` .. +0x30C: touched by an attack, optionally warping to it)
///
/// `touches` are the attacks 0x00AC2080 collected; `warp` is the hidden flag
/// argument (Ghidra's `unaff_retaddr`). Returns the touch and the warp point.
pub fn touched(h: &mut impl MiscHost, f24: u32, warp: bool, touches: &[Touch], pos: &mut [f32; 4], row3: &mut [f32; 3]) -> bool {
    h.collect_attacks();
    if f24 == 0 || h.player_busy() {
        return false;
    }
    let Some(t) = touches.iter().find(|t| !TOUCH_SKIP.contains(&t.kind)) else {
        return false;
    };
    if warp {
        *pos = t.point;
        *row3 = [pos[0], pos[1], pos[2]];
    }
    // The parent object is fetched and not used.
    if h.parent_process() != 0 {
        h.parent_object();
    }
    true
}

/// The arc path's peak height: a third of the span clamped to `[min, max]`.
pub fn arc_height(a: Vec3, b: Vec3, max: f32, min: f32) -> f32 {
    let mut h = 0.33333334 * (b - a).length();
    if max < h {
        h = max;
    }
    if h < min {
        h = min;
    }
    h
}

/// Original: 0x00ADDD40 (arc path between two points)
///
/// Returns the 7 points of the two Bézier segments (start, its control, the
/// peak's in-control, the peak, its out-control, the end's control, end).
pub fn arc_path(a: Vec3, b: Vec3, max: f32, min: f32) -> [Vec3; 7] {
    let h = arc_height(a, b, max, min);
    let mid = (a + b) * 0.5;
    let peak_y = if b.y <= a.y {
        a.y + h
    } else {
        // As Ghidra shows it, the halving test (b.y + 5 < a.y) cannot hold here.
        let k = if b.y + 5.0 < a.y { h * 0.5 } else { h };
        k + b.y
    };
    let peak = Vec3::new(mid.x, peak_y, mid.z);
    let t = (b - a) * 0.16666667;
    let c_in = peak - t;
    let c_out = peak + t;
    // inferred: the start / end controls lie `h` along the normalised legs
    // (the stores of these points are garbled in Ghidra's view).
    let leg = |v: Vec3| if v.length_squared() > 0.0 { v.normalize() } else { Vec3::Y };
    let u = leg(c_in - a);
    let w = leg(b - c_out);
    [a, a + u * h, c_in, peak, c_out, b - w * h, b]
}

/// The cut-plane block of the cut (0x00ADE250): rows at +0xA0 / +0xB0 / +0xC0
/// and the point at +0xD0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CutPlane {
    pub m: [f32; 16],
    pub pos: [f32; 4],
}

/// The effect angles of the 0x30314 cut (0x00ADE250).
pub fn cut_effect_angles(c: &CutPlane, asin: impl FnOnce(f32) -> f32) -> [f32; 3] {
    let (a, b, n) = (&c.m[0..4], &c.m[4..8], &c.m[8..12]);
    let ln = (n[2] * n[2] + n[1] * n[1] + n[0] * n[0]).sqrt();
    let x = (b[2] / ln).atan2(n[2] / ln);
    let y = asin(-(a[2] / ln));
    let lb = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
    let la = (a[1] * a[1] + a[0] * a[0] + a[2] * a[2]).sqrt();
    let z = (a[1] / lb).atan2(a[0] / la);
    [x, y, z]
}

/// Original: 0x00ADE250 (`Wpc001` .. +0x1D0 cut)
///
/// `work_f0` is the model work's `+0xF0` block (None without a work). Returns
/// the new step (3 for the knife 0x31013).
pub fn wpc_cut(h: &mut impl MiscHost, class_4b0: u32, cut: &CutPlane, work_f0: Option<&mut [f32; 16]>, step_618: &mut i32) {
    if let Some(w) = work_f0 {
        *w = cut.m;
    }
    if class_4b0 == 0x31013 {
        h.effect_new(1);
        h.effect_owned(class_4b0);
        *step_618 = 3;
        h.fade_out(300.0);
        h.hud_off();
        return;
    }
    h.cut_request();
    if class_4b0 == 0x30314 && h.player_of(RAIDEN_CLASS) != 0 {
        h.effect_new(0xC5);
        let ang = cut_effect_angles(cut, |v| h.asin(v));
        h.effect_place(cut.pos, ang);
        h.effect_unowned();
    }
}

/// One attack record of the motion (0x00A96130 output, the fields 0x00ADE4B0 reads).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AttackRec {
    pub kind: u16,
    pub ty: u8,
    pub group: u16,
    pub bone: u16,
    pub id: u16,
    pub offset: [f32; 3],
    pub rot_x: f32,
    pub rot_y: f32,
    pub rot_z: f32,
    pub reach: f32,
}

/// The local matrix of an attack record: `Rz · Ry · Rx` then the offset, x of the
/// offset and the y rotation negated when the motion is mirrored.
pub fn attack_rec_matrix(r: &AttackRec, mirrored: bool) -> Mat {
    let mut off = r.offset;
    let mut ry = r.rot_y;
    if mirrored {
        ry *= -1.0;
        off[0] *= -1.0;
    }
    let mut m = IDENTITY;
    if r.rot_z != 0.0 {
        m = mul(&m, &rot_z(r.rot_z));
    }
    if ry != 0.0 {
        m = mul(&m, &rot_y(ry));
    }
    if r.rot_x != 0.0 {
        m = mul(&m, &rot_x(r.rot_x));
    }
    m[12] = off[0];
    m[13] = off[1];
    m[14] = off[2];
    m
}

/// The cone a type-3 record gives each collision's owner (0x00ADE4B0): 5 m,
/// 30°, 3, 1, and the group `+0x760` + the record kind (clamped to 3).
pub fn attack_cone(list_760: u32, kind: u16) -> (f32, f32, u32, u32, u32) {
    let k = if kind > 3 { 4 } else { kind as u32 };
    (5.0, 0.5235988, 3, 1, list_760 + k)
}

/// Original: 0x00ADE4B0 (`Wpc001` .. +0x128 kind 0x2A attack volumes)
///
/// Per record: the bone frame (mirrored bone when the sequence is mirrored)
/// times [`attack_rec_matrix`]; the host makes the volume (vfunc +0x130) and
/// receives the matrix, and type-3 records hand [`attack_cone`] to the owners.
pub fn kind_2a_volumes(
    kind_930: i32,
    recs: &[AttackRec],
    mirrored: bool,
    list_760: u32,
    mut bone_frame: impl FnMut(&AttackRec, bool) -> Mat,
    mut make: impl FnMut(&AttackRec, Mat, Option<(f32, f32, u32, u32, u32)>),
) {
    if kind_930 != 0x2A {
        return;
    }
    for r in recs {
        let f = bone_frame(r, mirrored);
        let m = mul(&attack_rec_matrix(r, mirrored), &f);
        let cone = if r.ty == 3 { Some(attack_cone(list_760, r.kind)) } else { None };
        make(r, m, cone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names() {
        let (a, b) = event_motion_names("em0010", 0x12);
        assert_eq!(a, "em0010_0012.mot");
        assert_eq!(b, "ET0002_0012.mot");
    }

    #[test]
    fn cut_links_per_class() {
        assert_eq!(cut_piece_motion_links(0x20144, 0), (Some((0x20012, 0x20010)), Some(0x2014F)));
        assert_eq!(cut_piece_motion_links(0x20152, 0), (Some((0x20012, 0x20010)), Some(0x2015F)));
        assert_eq!(cut_piece_motion_links(0x20170, 0).1, Some(0x20170));
        assert_eq!(cut_piece_motion_links(0x20035, 0), (Some((0x2003F, 0x20030)), None));
        assert_eq!(cut_piece_motion_links(0x20081, 7), (Some((7, 0x20080)), None));
        assert_eq!(cut_piece_motion_links(0x20011, 0), (None, None));
    }

    #[test]
    fn arc_clamps_and_peaks() {
        let a = Vec3::ZERO;
        let b = Vec3::new(30.0, 0.0, 0.0);
        assert_eq!(arc_height(a, b, 4.0, 1.0), 4.0);
        assert_eq!(arc_height(a, Vec3::new(1.5, 0.0, 0.0), 4.0, 1.0), 1.0);
        let p = arc_path(a, b, 4.0, 1.0);
        assert_eq!(p[3], Vec3::new(15.0, 4.0, 0.0));
        assert_eq!(p[2], Vec3::new(10.0, 4.0, 0.0));
        assert_eq!(p[0], a);
        assert_eq!(p[6], b);
    }

    #[test]
    fn mirrored_record_matrix() {
        let r = AttackRec { offset: [1.0, 2.0, 3.0], rot_y: 0.5, ..Default::default() };
        let m = attack_rec_matrix(&r, true);
        assert_eq!(m[12], -1.0);
        let n = rot_y(-0.5);
        assert!((m[0] - n[0]).abs() < 1e-6 && (m[2] - n[2]).abs() < 1e-6);
        assert_eq!(attack_cone(0x100, 9).4, 0x104);
        assert_eq!(attack_cone(0x100, 2).4, 0x102);
    }

    #[test]
    fn touch_skips_basic_kinds() {
        struct H(bool);
        impl MiscHost for H {
            fn route_bind(&mut self, _s: u32, _r: i32) {}
            fn id_name(&mut self, _i: u32) -> String { String::new() }
            fn warn(&mut self, _m: &str) {}
            fn delete(&mut self) {}
            fn motion_work(&mut self) -> Handle { 0 }
            fn motion_work_reset(&mut self) {}
            fn blend(&mut self, _n: &str) {}
            fn blend_child(&mut self, _p: i32, _m: u32) {}
            fn seq_key(&mut self, _i: u32) -> u32 { 0 }
            fn find_motion(&mut self, _n: &str) -> Handle { 0 }
            fn play(&mut self, _f: Handle, _k: u32, _a: u32) -> i32 { 0 }
            fn parent_process(&mut self) -> Handle { 0 }
            fn parent_play(&mut self, _f: Handle, _k: u32, _a: u32) {}
            fn motion_live(&mut self) -> bool { false }
            fn motion_seek(&mut self, _m: i32, _t: f32) {}
            fn base_init(&mut self) -> bool { true }
            fn attack_init(&mut self) -> bool { true }
            fn col_data(&mut self) -> Handle { 0 }
            fn proxy_new(&mut self) -> Handle { 0 }
            fn proxy_bind(&mut self, _p: Handle, _m: Handle, _d: Handle) -> bool { false }
            fn proxy_mode(&mut self, _p: Handle, _m: u32) {}
            fn has_default_motion(&mut self) -> bool { false }
            fn play_default_motion(&mut self) {}
            fn pose(&mut self) {}
            fn proxy_sync(&mut self, _p: Handle) {}
            fn adopt_parent(&mut self, _c: Handle) {}
            fn carrier_bone(&mut self, _c: Handle, _b: i32) -> Option<Mat> { None }
            fn sync_matrix(&mut self) {}
            fn copy_volume_matrix(&mut self, _r: Handle) {}
            fn base_physics(&mut self, _o: bool) {}
            fn proxy_active(&mut self, _o: u32) {}
            fn proxy_place(&mut self) {}
            fn proxy_commit(&mut self) {}
            fn proxy_filter(&mut self, _b: u32) {}
            fn proxy_body_mode(&mut self, _n: &str, _o: u32) {}
            fn proxy_layer(&mut self, _l: u32) {}
            fn physics_register(&mut self, _b: &[Option<&str>]) {}
            fn spawn_bullet(&mut self, _n: u32) -> Handle { 0 }
            fn is_class(&mut self, _o: Handle, _c: u32) -> bool { false }
            fn bullet_set(&mut self, _o: Handle, _a: u32, _b: u32, _c: u32) {}
            fn detach(&mut self) {}
            fn test_ac8410(&mut self) -> bool { false }
            fn test_ac82f0(&mut self) -> bool { false }
            fn motion_flag(&mut self, _f: u32) -> bool { false }
            fn parent_object(&mut self) -> Handle { 0 }
            fn obj_matrix(&mut self, _o: Handle) -> Mat { IDENTITY }
            fn root_bone(&mut self) -> Option<Mat> { None }
            fn warp(&mut self, _p: [f32; 4]) {}
            fn root_motion(&mut self) -> Vec3 { Vec3::ZERO }
            fn proxy_move(&mut self, _d: [f32; 4]) {}
            fn base_late(&mut self) {}
            fn loop_sound(&mut self, _r: &LoopSound) -> (u32, Handle) { (1, 9) }
            fn effect_new(&mut self, _n: u32) {}
            fn effect_room(&mut self) {}
            fn effect_colour(&mut self, _c: Handle) {}
            fn effect_pos(&mut self, _p: [f32; 4]) {}
            fn effect_owned(&mut self, _i: u32) {}
            fn effect_unowned(&mut self) {}
            fn collect_attacks(&mut self) {}
            fn player_busy(&mut self) -> bool { self.0 }
            fn player_of(&mut self, _c: u32) -> Handle { 0 }
            fn hud_off(&mut self) {}
            fn fade_out(&mut self, _f: f32) {}
            fn cut_request(&mut self) {}
            fn asin(&mut self, v: f32) -> f32 { v.asin() }
            fn effect_place(&mut self, _p: [f32; 4], _a: [f32; 3]) {}
        }
        let mut h = H(false);
        let t = [Touch { kind: 1, point: [9.0; 4] }, Touch { kind: 0x147, ..Default::default() }, Touch { kind: 5, point: [1.0, 2.0, 3.0, 1.0] }];
        let (mut p, mut r) = ([0.0; 4], [0.0; 3]);
        assert!(touched(&mut h, 1, true, &t, &mut p, &mut r));
        assert_eq!(r, [1.0, 2.0, 3.0]);
        assert!(!touched(&mut h, 1, true, &t[..2], &mut p, &mut r));
        assert!(!touched(&mut H(true), 1, true, &t, &mut p, &mut r));
        let mut s = LoopSlot { sound_id: 3, stored: 1, vel_src: [1.0; 4], ..Default::default() };
        assert_eq!(bullet_loop_sound(&mut s, &mut h, 0, None), 1);
        assert_eq!((s.sound, s.flags, s.vel), (9, 0x40, [1.0; 4]));
        let mut s = LoopSlot { sound_id: 3, ..Default::default() };
        assert_eq!(record_loop_sound(&mut s, &mut h, 1, true, None), 0);
    }
}
