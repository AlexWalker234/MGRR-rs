//! Object base members in 0x00ACB3A0..0x00AE4B80 (`Blade engine: Object
//! base`): the `BehaviorBulletBase` kind setups (hit capsules, effect-attr
//! volumes, effects, markers, `_col.hkx` proxies, phantoms), the contact
//! steps (pending hit or the "Bullet" ray result → hit record), the second
//! steps of the bullet kinds and the explosion attack volume.
//!
//! The flight updates of the same kinds are in `obj_base_ad2`, the
//! remaining members of the range in `obj_base_ad3`.
//!
//! The bullet fields are kept in [`Shot`] (named by exe offset); every exe
//! callee that is not ported goes through [`ShotHost`], one method per
//! callee (named in its doc comment).

use crate::camera_core::{Mat, IDENTITY};
use crate::obj_base_a9b::Handle;

/// -90° written to the effect-attr volumes' rotation (`-1.5707964`).
pub const MINUS_QUARTER: f32 = -std::f32::consts::FRAC_PI_2;
/// Sound id "none" (`+0x8E4`).
pub const NO_SOUND: u32 = 0xFFFF;
/// Effect played by every contact (`0x009E85D0(0x65, 1.0)`).
pub const CONTACT_EFFECT: u32 = 0x65;
/// `DAT_018B9174` phase that changes the kind 0x2A setup and update.
pub const PHASE_610: u32 = 0x610;
/// Class id of the carrier that gets the kind 0x23 effect-attr volume.
pub const CARRIER_20120: u32 = 0x20120;
/// Bit of `+0xA2` set by every flight step 0 (matrix owned by the bullet).
pub const A2_OWN_MATRIX: u16 = 4;

/// The `BehaviorBulletBase` fields used by this module and `obj_base_ad2`.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// World matrix `+0x10` (row 3 is `+0x40`).
    pub mat_10: Mat,
    /// Position `+0x50`.
    pub pos_50: [f32; 4],
    /// Scale `+0x70`.
    pub scale_70: [f32; 3],
    /// Rotation `+0x90` (x, y = yaw, z, w).
    pub rot_90: [f32; 4],
    pub flags_a2: u16,
    pub class_4b0: u32,
    pub deleted_4e4: u32,
    pub model_4f0: Handle,
    /// Cut control `+0x370` (0 = none).
    pub cut_370: Handle,
    /// Step `+0x618` and sub-step `+0x61C`.
    pub step_618: i32,
    pub sub_61c: i32,
    pub flag_6ec: u32,
    pub list_760: u32,
    pub proxy_7b0: Handle,
    pub body_7b4: Handle,
    pub sound_id_8e4: u32,
    /// Carrier object `+0x8E8` (0 = none).
    pub carrier_8e8: Handle,
    /// Previous position `+0x910`.
    pub prev_910: [f32; 4],
    /// Velocity `+0x920`.
    pub vel_920: [f32; 4],
    pub kind_930: i32,
    pub w940: u32,
    /// Attack id `+0x944`.
    pub attack_944: u32,
    /// `+0x954` attack owner word copied to `+0xF64`.
    pub w954: u32,
    pub a34: i32,
    /// Target point `+0xB50`, last one `+0xB60`, raw `+0xB70`.
    pub target_b50: [f32; 4],
    pub target_b60: [f32; 4],
    pub target_b70: [f32; 4],
    /// Stored point `+0xB80` (`+0xD8C` set) with its bone short `+0xBD6`.
    pub point_b80: [f32; 4],
    pub speed_b90: f32,
    pub gravity_b94: f32,
    pub room_b9c: u32,
    /// Random offset ranges `+0xBA0..+0xBBC` (lo x, hi x / lo z, hi z at
    /// `+0xBA0` / `+0xBB0` and `+0xBA8` / `+0xBB8`).
    pub range_ba0: [f32; 8],
    /// Random target offset `+0xBC0`.
    pub offset_bc0: [f32; 4],
    /// Target bone `+0xBD4` (short; < 0 = the object's position).
    pub bone_bd4: i16,
    pub bone_bd6: i16,
    /// Fixed target offset `+0xBE0`.
    pub offset_be0: [f32; 4],
    /// Life frames `+0xBF0`.
    pub life_bf0: f32,
    /// Pending hit `+0xC00` and deflected `+0xC04`.
    pub pending_c00: u32,
    pub deflected_c04: u32,
    /// Hit point `+0xC10` and normal `+0xC20` (from the hit-by hook).
    pub hit_c10: [f32; 4],
    pub normal_c20: [f32; 4],
    /// Step frame counter `+0xD80`.
    pub frames_d80: f32,
    pub stored_d8c: u32,
    /// Homing done `+0xD94` (short).
    pub homed_d94: i16,
    pub ended_f10: u32,
    pub volume_f14: Handle,
    /// `+0xF20`: the object speed (frame scale).
    pub speed_f20: f32,
    pub f24: u32,
    pub marker_f30: Handle,
    /// Attack block `+0xF40` (explode on / off) and its fields.
    pub f40: u32,
    pub attack_f50: u32,
    pub f54: [u32; 3],
    pub half_f60: u16,
    pub owner_f64: u32,
    pub flags_fdc: u32,
    pub flags_fe0: u32,
    pub hit_1050: [f32; 4],
    pub power_1060: f32,
    pub scale_1064: f32,
    pub scale_1068: f32,
    pub w106c: u32,
    pub scale_1070: f32,
    pub w1074: u32,
    pub room_1078: u32,
    /// Homing angle `+0x1100` (degrees / 10).
    pub angle_1100: f32,
    /// Kind flags `+0x1110` (0x10 fixed target, 0x20 / 0x40 / 0x80 random offsets).
    pub flags_1110: u32,
    pub w1114: u32,
    pub w1118: u32,
    /// Ray velocity `+0x1170` and ray flags `+0x1198`.
    pub vel_1170: [f32; 4],
    pub flags_1198: u32,
    /// Drift `+0x10C0` (x, y, z).
    pub drift_10c0: [f32; 3],
    /// `+0x120C`: 0x32 at the kind 0x1F setup.
    pub w120c: u32,
}

impl Default for Shot {
    fn default() -> Self {
        Shot {
            mat_10: IDENTITY,
            pos_50: [0.0, 0.0, 0.0, 1.0],
            scale_70: [1.0; 3],
            rot_90: [0.0; 4],
            flags_a2: 0,
            class_4b0: 0,
            deleted_4e4: 0,
            model_4f0: 0,
            cut_370: 0,
            step_618: 0,
            sub_61c: 0,
            flag_6ec: 0,
            list_760: 0,
            proxy_7b0: 0,
            body_7b4: 0,
            sound_id_8e4: NO_SOUND,
            carrier_8e8: 0,
            prev_910: [0.0; 4],
            vel_920: [0.0; 4],
            kind_930: -1,
            w940: 0,
            attack_944: 0,
            w954: 0,
            a34: 0,
            target_b50: [0.0; 4],
            target_b60: [0.0; 4],
            target_b70: [0.0; 4],
            point_b80: [0.0; 4],
            speed_b90: 0.0,
            gravity_b94: 0.0,
            room_b9c: 0,
            range_ba0: [0.0; 8],
            offset_bc0: [0.0; 4],
            bone_bd4: -1,
            bone_bd6: -1,
            offset_be0: [0.0; 4],
            life_bf0: 0.0,
            pending_c00: 0,
            deflected_c04: 0,
            hit_c10: [0.0; 4],
            normal_c20: [0.0; 4],
            frames_d80: 0.0,
            stored_d8c: 0,
            homed_d94: 0,
            ended_f10: 0,
            volume_f14: 0,
            speed_f20: 1.0,
            f24: 0,
            marker_f30: 0,
            f40: 0,
            attack_f50: 0,
            f54: [0; 3],
            half_f60: 0,
            owner_f64: 0,
            flags_fdc: 0,
            flags_fe0: 0,
            hit_1050: [0.0; 4],
            power_1060: 0.0,
            scale_1064: 0.0,
            scale_1068: 0.0,
            w106c: 0,
            scale_1070: 0.0,
            w1074: 0,
            room_1078: 0,
            angle_1100: 0.0,
            flags_1110: 0,
            w1114: 0,
            w1118: 0,
            vel_1170: [0.0; 4],
            flags_1198: 0,
            drift_10c0: [0.0; 3],
            w120c: 0,
        }
    }
}

/// A "Bullet" ray hit (0x00907560 outputs).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RayHit {
    pub pos: [f32; 4],
    pub normal: [f32; 4],
    pub obj: Handle,
}

/// The `EffectAttr` hit record handed to vfunc +0x318 (0x00C76F00 init).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HitRecord {
    pub pos: [f32; 4],
    /// Normal, or (pitch, yaw, 0, w) when the bullet has no sound id.
    pub dir: [f32; 4],
    pub sound_id: u32,
}

/// Engine calls made by the functions in this module and `obj_base_ad2`.
pub trait ShotHost {
    /// 0x00D73BD0(+0x940): matrix id for a volume.
    fn matrix_id(&mut self) -> u32;
    /// 0x00D7DEA0(kind, room, matrix) (`sphere` false) / 0x00D7DF90 (`sphere` true).
    fn volume(&mut self, sphere: bool, kind: u32, room: u32, matrix: u32) -> Handle;
    /// 0x00AA9080(a, b): hit-volume mode.
    fn hit_mode(&mut self, a: u32, b: u32);
    /// 0x00ACB020(vol, length, radius, bone).
    fn capsule(&mut self, vol: Handle, length: f32, radius: f32, bone: i32);
    /// 0x00ACB110(vol, radius, bone).
    fn sphere(&mut self, vol: Handle, radius: f32, bone: i32);
    /// Volume word / float write at a byte offset.
    fn vol_u32(&mut self, vol: Handle, off: u32, v: u32);
    fn vol_f32(&mut self, vol: Handle, off: u32, v: f32);
    /// Volume vfunc +0x20(0x1E, room, 0).
    fn vol_attach_room(&mut self, vol: Handle, room: u32);
    /// 0x00D77C50(model, -1).
    fn vol_bind(&mut self, vol: Handle, model: Handle);
    /// 0x00D77C90(axis).
    fn vol_axis(&mut self, vol: Handle, axis: [f32; 3]);
    /// 0x00A8C370(vol, list).
    fn vol_add_list(&mut self, vol: Handle, list: u32);
    /// 0x00A93A00(vol, attr).
    fn vol_effect_attr(&mut self, vol: Handle, attr: u32);
    /// 0x00D7B0F0: build the volume.
    fn vol_commit(&mut self, vol: Handle);
    /// 0x00D7B890 alone.
    fn vol_enable(&mut self, vol: Handle);
    /// 0x00A8D2A0: the effect attribute.
    fn effect_attr(&mut self) -> u32;
    /// 0x00ACB190(a, b, -1): sound / tracking marker.
    fn marker(&mut self, a: f32, b: f32);
    /// 0x00ACB220(id, power, scale): the attack block.
    fn attack(&mut self, id: u32, power: f32, scale: f32);
    /// 0x004039A0(n, obj, 0): a new effect record on `obj` (0 = this model's object).
    fn effect_new(&mut self, n: u32, obj: Handle);
    /// 0x00DFFB20(+0xDB0): the effect colour.
    fn effect_colour(&mut self);
    /// 0x00A8C8B0(id, rec): start the effect owned by `id`.
    fn effect_owned(&mut self, id: u32);
    /// 0x00A963E0(rec): start the effect (kind 0x3C).
    fn effect_plain(&mut self);
    /// Effect controller vfunc +8 at `off` (`+0xDB0`, `+0xE60`, `+0x1130`) with (a, 0, 0).
    fn fx_ctrl(&mut self, off: u32, a: f32);
    /// 0x00EAA840: effects stop.
    fn effects_stop(&mut self);
    /// 0x00EAA7B0(1, pos, 0): effect controller position.
    fn effects_at(&mut self, pos: [f32; 3]);
    /// 0x009E85D0(id, 1.0).
    fn play_effect(&mut self, id: u32);
    /// 0x00ACC0A0: bullet end.
    fn end(&mut self);
    /// 0x00ACC2F0(frames, keep): fade out.
    fn fade_out(&mut self, frames: f32, keep: u32);
    /// 0x00AD1E00(0, 0): the ray step hit.
    fn ray_hit(&mut self) -> bool;
    /// 0x00907560(+0x1124, ..): the "Bullet" ray result.
    fn ray_result(&mut self) -> Option<RayHit>;
    /// 0x00C76F30(obj) + vfunc +0x318(record).
    fn on_hit(&mut self, rec: &HitRecord, obj: Handle);
    /// The pending-hit record (0x00C76F00 with the parent's bone `+0xD5C`); Ghidra
    /// shows no consumer of it.
    fn pending_record(&mut self, rec: &HitRecord);
    /// Vfunc +0x318(record) without an object.
    fn hit_record(&mut self, rec: &HitRecord);
    /// 0x00A94010(+0xF40): explode the attack block.
    fn explode(&mut self);
    /// 0x00410710 + 0x00A94010: the explosion attack volume of [`explosion`].
    fn explosion_volume(&mut self, v: &Explosion);
    /// 0x00A9F0E0 / 0x00A9E290(name, 0, 0.2, 1, 0, -1, 1): play a motion
    /// (`0x00A826C0(0x20040)` model when `of_20040`).
    fn play_motion(&mut self, of_20040: bool);
    /// 0x00A95FB0(0).
    fn motion_commit(&mut self);
    /// 0x00DE4550("_col.hkx") / 0x00DE3850: the collision data (0 = none).
    fn col_data(&mut self) -> Handle;
    /// 0x00DD3500(0x3C) + 0x008F4670: a new physics proxy (0 = none).
    fn proxy_new(&mut self) -> Handle;
    /// 0x008F6410(model, data, size): bind the proxy.
    fn proxy_bind(&mut self, proxy: Handle, model: Handle, data: Handle);
    /// 0x008F2CD0(mode).
    fn proxy_mode(&mut self, proxy: Handle, mode: u32);
    /// Proxy vfunc +0xDC(on).
    fn proxy_active(&mut self, proxy: Handle, on: u32);
    /// 0x008F40F0(this).
    fn proxy_sync(&mut self, proxy: Handle);
    /// Proxy vfunc +0x108(layer).
    fn proxy_layer(&mut self, proxy: Handle, layer: u32);
    /// Proxy vfunc +0x114(room).
    fn proxy_room(&mut self, proxy: Handle, room: u32);
    /// 0x008F1600(bits).
    fn proxy_filter(&mut self, proxy: Handle, bits: u32);
    /// 0x00900480 world vfunc (+0 with a segment, +4 with a point) → 0x008F9610(.., 0x100, 1)
    /// when `filter`, 0x00903ED0, 0x00900BD0: a phantom.
    fn phantom(&mut self, at: [f32; 4], seg: Option<([f32; 3], [f32; 3])>, radius: f32, layer: u32, room: u32, filter: bool);
    /// 0x009F8B60 / 0x009F8B40: the current room.
    fn room(&mut self) -> u32;
    /// Mesh names (`+0x320` entries, name at +0x60 → +0x40) containing `pat` are shown
    /// (bit 0 of +0x38 cleared).
    fn show_meshes(&mut self, pat: &str);
    /// 0x00DDE2D0(lo, hi).
    fn rand_int(&mut self, lo: i32, hi: i32) -> i32;
    /// 0x00DDE300(lo, hi).
    fn rand_float(&mut self, lo: f32, hi: f32) -> f32;
    /// 0x00FDBC60: the raw random word.
    fn rand_word(&mut self) -> u32;
    /// 0x00A7C8A0 on the carrier `+0x8E8`: its object (0 = none).
    fn carrier_object(&mut self) -> Handle;
    /// An object's `+0x4B0` id / `+0x94` yaw.
    fn obj_id(&mut self, obj: Handle) -> u32;
    fn obj_yaw(&mut self, obj: Handle) -> f32;
    /// 0x00E030A0(this, 0).
    fn effect_follow(&mut self);
    /// 0x00E01EB0(+0xE60) + 0x00E02D70(this, 1, +0xB50, rec): the light.
    fn light(&mut self);
    /// 0x00A93530(0): the first hit volume (0 = none) and its `+0x378` hit flag 0x100.
    fn first_volume(&mut self) -> Handle;
    fn volume_hit_flag(&mut self, vol: Handle);
    /// `DAT_018B9174`.
    fn phase(&mut self) -> u32;
    /// 0x009F8D30 + 0x00DD3500(0x3080) + 0x0047ACA0 + 0x009FDD80 + 0x00923FF0 +
    /// 0x00917420 + 0x0091C6C0(0x1E) + 0x0091C760(room) + 0x00912890: the keyframed body.
    fn keyframed_body(&mut self) -> Handle;
    /// Vfunc +0x308(1, 0): ended by the owner.
    fn owner_ended(&mut self) -> bool;
    /// Vfunc +0x128 / +0x64.
    fn vf_128(&mut self);
    fn vf_64(&mut self);
    /// 0x00A17A40: pose update.
    fn pose(&mut self);
}

/// The explosion attack volume (0x00ACCF70 locals).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Explosion {
    pub pos: [f32; 4],
    pub size: [f32; 3],
    pub radius: f32,
    pub room: u32,
    pub flags_b0: u32,
    pub flags_b4: u32,
    pub id: u32,
    pub power: [u32; 2],
    pub w134: u32,
    pub w130: u32,
}

/// 0x00D7B0F0 + 0x00D7B890: build and enable a volume.
fn commit(h: &mut impl ShotHost, vol: Handle) {
    h.vol_commit(vol);
    h.vol_enable(vol);
}

/// `0x00DDBA30`: wrap into [-pi, pi].
pub fn wrap_pi(mut a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    while a < -PI {
        a += TAU;
    }
    while a > PI {
        a -= TAU;
    }
    a
}

/// Original: 0x00ACCF70 (bullet explosion attack volume)
pub fn explosion(s: &Shot, h: &mut impl ShotHost) {
    let v = Explosion {
        pos: s.mat_10_row3(),
        size: [1.25, 1.25, 0.0],
        radius: 0.5,
        room: h.room(),
        flags_b0: 0x40_0000,
        flags_b4: 0x10_00C0,
        id: 0x141,
        power: [100, 100],
        w134: 0x14,
        w130: 0x500,
    };
    h.explosion_volume(&v);
}

/// Pitch / yaw of a contact normal (`-atan2(y, |xz|)`, `atan2(x, z)`).
pub fn normal_angles(n: [f32; 4]) -> (f32, f32) {
    let pitch = -n[1].atan2((n[0] * n[0] + n[2] * n[2]).sqrt());
    let yaw = n[0].atan2(n[2]);
    (pitch, yaw)
}

/// The hit record of a contact: the normal when the bullet has a sound id,
/// else (pitch, yaw, 0, `w`) where `w` is an uninitialised stack word in the exe.
pub fn contact_record(pos: [f32; 4], normal: [f32; 4], sound_id: u32) -> HitRecord {
    let (pitch, yaw) = normal_angles(normal);
    // DEVIATION: the exe's fourth word is an uninitialised stack word; 0 here.
    let dir = if sound_id != NO_SOUND { normal } else { [pitch, yaw, 0.0, 0.0] };
    HitRecord { pos, dir, sound_id }
}

impl Shot {
    /// Row 3 of the world matrix (`+0x40`).
    pub fn mat_10_row3(&self) -> [f32; 4] {
        [self.mat_10[12], self.mat_10[13], self.mat_10[14], self.mat_10[15]]
    }

    /// Sets row 3 xyz of the world matrix from the position.
    pub fn sync_row3(&mut self) {
        self.mat_10[12] = self.pos_50[0];
        self.mat_10[13] = self.pos_50[1];
        self.mat_10[14] = self.pos_50[2];
    }

    fn finish(&mut self) {
        self.ended_f10 = 1;
        self.deleted_4e4 = 1;
    }

    /// The common effect start: effect `n` on this model's object, the colour
    /// `+0xDB0` when `colour`, owned by `+0x4B0`.
    pub fn effect(&self, h: &mut impl ShotHost, n: u32, colour: bool) {
        h.effect_new(n, 0);
        if colour {
            h.effect_colour();
        }
        h.effect_owned(self.class_4b0);
    }

    /// The effect-attr volume (kind 2, model-bound, -90° about x, axis
    /// (0, 0, `fwd`)) shared by the setups. The attribute is read first.
    fn attr_capsule(&self, h: &mut impl ShotHost, kind: u32, length: f32, radius: f32, fwd: f32) {
        let attr = h.effect_attr();
        let vol = h.volume(false, kind, self.room_b9c, 0);
        if vol == 0 {
            return;
        }
        h.vol_u32(vol, 0x380, 0);
        h.vol_bind(vol, self.model_4f0);
        h.vol_f32(vol, 0x594, length);
        h.vol_f32(vol, 0x590, radius);
        h.vol_f32(vol, 0x580, MINUS_QUARTER);
        h.vol_f32(vol, 0x584, 0.0);
        h.vol_f32(vol, 0x588, 0.0);
        // DEVIATION: +0x58C gets an uninitialised stack word in the exe; left unwritten.
        h.vol_axis(vol, [0.0, 0.0, fwd]);
        h.vol_effect_attr(vol, attr);
        commit(h, vol);
    }

    /// The hit capsule kind 0xC with a mode, shared by most setups; `None` when
    /// the volume could not be made.
    fn hit_capsule(&self, h: &mut impl ShotHost, kind: u32, mode: (u32, u32), length: f32, radius: f32) -> Option<Handle> {
        let m = h.matrix_id();
        let vol = h.volume(false, kind, self.room_b9c, m);
        if vol == 0 {
            return None;
        }
        h.hit_mode(mode.0, mode.1);
        h.capsule(vol, length, radius, -1);
        Some(vol)
    }

    /// A model-bound hit volume written directly (`+0x380` = `+0x940`, `+0x38C` = 1,
    /// room attach); the caller fills the shape, then [`Self::direct_commit`].
    fn direct_volume(&self, h: &mut impl ShotHost, vol: Handle) {
        h.vol_u32(vol, 0x380, self.w940);
        h.vol_u32(vol, 0x38C, 1);
        h.vol_attach_room(vol, self.room_b9c);
        h.vol_bind(vol, self.model_4f0);
    }

    fn direct_commit(&self, h: &mut impl ShotHost, vol: Handle) {
        h.vol_add_list(vol, self.list_760);
        commit(h, vol);
    }

    /// The `_col.hkx` proxy with `mode`, optionally inactive, then synced.
    fn col_proxy(&mut self, h: &mut impl ShotHost, mode: u32, inactive: bool) -> Option<Handle> {
        let data = h.col_data();
        if data == 0 {
            return None;
        }
        self.proxy_7b0 = h.proxy_new();
        if self.proxy_7b0 == 0 {
            return None;
        }
        let p = self.proxy_7b0;
        h.proxy_bind(p, self.model_4f0, data);
        h.proxy_mode(p, mode);
        if inactive {
            h.proxy_active(p, 0);
        }
        Some(p)
    }

    /// Original: 0x00ACB3A0 (bullet kind setup: sphere hit 0.5, effect-attr sphere, motion 0x20040)
    pub fn setup_sphere_motion(&mut self, h: &mut impl ShotHost) {
        let m = h.matrix_id();
        let vol = h.volume(true, 0xC, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        h.hit_mode(2, 1);
        h.sphere(vol, 0.5, -1);
        let attr = h.effect_attr();
        let v = h.volume(true, 2, self.room_b9c, 0);
        if v != 0 {
            h.vol_u32(v, 0x380, 0);
            h.vol_bind(v, self.model_4f0);
            h.vol_f32(v, 0x510, 1.0);
            h.vol_effect_attr(v, attr);
            commit(h, v);
        }
        h.play_motion(true);
        h.motion_commit();
        h.marker(400.0, 1.0);
    }

    /// Original: 0x00ACB910 (rocket setup: capsule, effect-attr volume, keyframed proxy, phantom)
    pub fn setup_rocket(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 2.0, 0.3).is_none() {
            return;
        }
        self.attr_capsule(h, 2, 2.0, 0.5, 1.0);
        if let Some(p) = self.col_proxy(h, 1, false) {
            h.proxy_sync(p);
            h.proxy_layer(p, 7);
            h.proxy_room(p, self.room_b9c);
            h.proxy_filter(p, 0x20);
            h.proxy_filter(p, 8);
        }
        h.marker(400.0, 1.0);
        h.attack(self.attack_944, 2.0, 0.1);
        self.f40 = 0;
        let room = h.room();
        h.phantom(self.pos_50, Some(([0.0, 0.0, 2.3], [0.0, 0.0, -2.3])), 0.7, 5, room, true);
    }

    /// Original: 0x00AD4130 (homing bullet setup, kinds 0x1D / 0x1E)
    pub fn setup_homing(&mut self, h: &mut impl ShotHost) {
        self.a34 = h.rand_int(0, 0x7FFF) as i16 as i32;
        if self.hit_capsule(h, 0xC, (2, 0), self.speed_b90, 0.1).is_none() {
            return;
        }
        if self.kind_930 == 0x1E || self.class_4b0 == 0x30321 {
            self.effect(h, 0, false);
            h.attack(10, 0.5, 0.1);
            self.scale_1064 = 0.1;
            self.scale_1068 = 0.2;
        }
        if self.cut_370 != 0 {
            self.attr_capsule(h, 2, 1.1, 0.5, 0.0);
            h.marker(400.0, 1.0);
        }
    }

    /// Original: 0x00AD4930 (missile setup, kinds 1 / 0xD / 0x25 / 0x26 / 0x28)
    pub fn setup_missile(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 2.0, 0.3).is_none() {
            return;
        }
        self.attr_capsule(h, 2, 4.0, 0.8, 1.0);
        if matches!(self.kind_930, 0xD | 0x26 | 0x25) {
            self.effect(h, 0, true);
        }
        if self.kind_930 == 0x26 {
            h.marker(400.0, 1.0);
        }
    }

    /// Original: 0x00AD5290 (bomb setup, kinds 0x34..0x36)
    pub fn setup_bomb(&mut self, h: &mut impl ShotHost) {
        h.hit_mode(2, 1);
        if self.class_4b0 == 0x20046 {
            let m = h.matrix_id();
            let vol = h.volume(true, 0xC, self.room_b9c, m);
            if vol == 0 {
                return;
            }
            // inferred: the radius is the first word of the string at 0x0163CD88
            // ("ff  Bm0423_GroundCheck"), read as a float by the exe.
            h.sphere(vol, f32::from_le_bytes(*b"ff  "), -1);
            h.vol_u32(vol, 0x380, 0);
            let attr = h.effect_attr();
            let v = h.volume(true, 2, self.room_b9c, 0);
            if v != 0 {
                h.vol_u32(v, 0x380, 0);
                h.vol_bind(v, self.model_4f0);
                h.vol_f32(v, 0x510, 0.2);
                h.vol_axis(v, [0.0, 0.0, 1.0]);
                h.vol_effect_attr(v, attr);
                commit(h, v);
            }
            self.effect(h, 2, true);
        } else {
            let m = h.matrix_id();
            let vol = h.volume(false, 0xC, self.room_b9c, m);
            if vol == 0 {
                return;
            }
            self.direct_volume(h, vol);
            h.vol_f32(vol, 0x594, 0.8);
            h.vol_f32(vol, 0x590, 0.3);
            h.vol_f32(vol, 0x580, MINUS_QUARTER);
            h.vol_f32(vol, 0x584, 0.0);
            h.vol_f32(vol, 0x588, 0.0);
            h.vol_axis(vol, [0.0, 0.0, 0.6]);
            self.direct_commit(h, vol);
            self.attr_capsule(h, 2, 0.8, 0.3, 0.6);
        }
        h.marker(400.0, 1.0);
    }

    /// Original: 0x00AD61E0 (kind 0x1B effect 0 with the colour)
    pub fn effect_kind_1b(&self, h: &mut impl ShotHost) {
        self.effect(h, 0, true);
    }

    /// Original: 0x00AD6A90 (missile setup, kind 0x1A)
    pub fn setup_kind_1a(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 2.0, 0.3).is_none() {
            return;
        }
        self.attr_capsule(h, 2, 2.0, 0.5, 1.0);
        self.effect(h, 0, false);
    }

    /// Original: 0x00AD7700 (kinds 0x11 / 0x29 setup)
    pub fn setup_kind_11(&mut self, h: &mut impl ShotHost) {
        if let Some(p) = self.col_proxy(h, 1, true) {
            h.proxy_sync(p);
            h.proxy_room(p, self.room_b9c);
            h.proxy_filter(p, 0x100);
            h.proxy_filter(p, 0x80);
        }
        self.effect(h, 0, true);
        if self.kind_930 == 0x11 {
            if self.sound_id_8e4 == 0x51 {
                h.attack(1, 8.0, 1.0);
                self.flags_fdc |= 0x2_0000;
                self.flags_fdc &= !0x10_0000;
                self.flags_fe0 &= !0x200_0000;
                self.flags_fe0 |= 0x800;
                self.flags_fdc |= 0x1000_0000;
            } else {
                h.attack(0x3C, 4.0, 0.5);
                self.flags_fe0 |= 0x800;
                self.flags_fdc |= 0x1000_0000;
            }
        } else if self.kind_930 == 0x29 {
            self.f40 = 1;
            self.hit_1050 = self.pos_50;
            self.attack_f50 = 0x188;
            self.f54 = [0; 3];
            self.half_f60 = 0;
            self.flags_fdc &= !0x20;
            self.flags_fdc |= 0x1000_0000;
            self.flags_fe0 |= 0x800;
            self.power_1060 = 4.5;
            self.scale_1070 = 1.0 / 12.0;
            self.w106c = 1;
            self.owner_f64 = self.w954;
            self.w1074 = 5;
            self.room_1078 = self.room_b9c;
        }
        h.phantom(self.pos_50, None, 0.7, 6, self.room_b9c, true);
    }

    /// Original: 0x00AD79E0 (kind 0x10 setup: proxy, effect, `hologram_` meshes shown)
    pub fn setup_kind_10(&mut self, h: &mut impl ShotHost) {
        if let Some(p) = self.col_proxy(h, 1, true) {
            h.proxy_sync(p);
            h.proxy_room(p, self.room_b9c);
        }
        self.effect(h, 0, true);
        h.show_meshes("hologram_");
    }

    /// Original: 0x00AD80D0 (kinds 0x12 / 0x13 setup)
    pub fn setup_kind_12(&self, h: &mut impl ShotHost) {
        self.effect(h, 0, true);
        h.attack(0x96, 5.0, 2.0);
    }

    /// Original: 0x00ADB1F0 (kind 0x1F setup)
    pub fn setup_kind_1f(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 0.1, 0.03).is_none() {
            return;
        }
        self.attr_capsule(h, 2, 0.2, 0.08, 0.08);
        self.effect(h, 0, true);
        h.marker(400.0, 1.0);
    }

    /// Original: 0x00ADB990 (kind 0x20 setup)
    pub fn setup_kind_20(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 0.5, 0.2).is_none() {
            return;
        }
        self.attr_capsule(h, 0, 0.5, 0.2, 0.25);
        self.effect(h, 1, true);
        h.marker(400.0, 1.0);
    }

    /// Original: 0x00ADBB90 (kind 0x2A setup: effect-attr capsule 3.8, carrier effect)
    pub fn setup_kind_2a(&mut self, h: &mut impl ShotHost) {
        let m = h.matrix_id();
        let vol = h.volume(false, 2, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        h.hit_mode(2, 0);
        self.direct_volume(h, vol);
        h.vol_f32(vol, 0x594, 3.8);
        let p610 = h.phase() == PHASE_610;
        // DEVIATION: the w words at +0x57C / +0x58C are uninitialised stack words; left unwritten.
        if p610 {
            for (i, v) in [0.0, 0.0, 1.6].iter().enumerate() {
                h.vol_f32(vol, 0x570 + 4 * i as u32, *v);
            }
            h.vol_f32(vol, 0x590, 0.6);
        } else {
            h.vol_f32(vol, 0x590, 0.4);
            for (i, v) in [0.0, 0.0, MINUS_QUARTER].iter().enumerate() {
                h.vol_f32(vol, 0x580 + 4 * i as u32, *v);
            }
            for (i, v) in [-2.0, 0.0, -0.5].iter().enumerate() {
                h.vol_f32(vol, 0x570 + 4 * i as u32, *v);
            }
        }
        self.direct_commit(h, vol);
        if self.carrier_8e8 != 0 {
            let c = h.carrier_object();
            if c != 0 {
                h.effect_new(if p610 { 0x14 } else { 5 }, 0);
                h.effect_colour();
                h.effect_follow();
                let id = h.obj_id(c);
                h.effect_owned(id);
                self.rot_90[1] = h.obj_yaw(c);
                if p610 {
                    self.rot_90[2] = wrap_pi(self.rot_90[2] + std::f32::consts::FRAC_PI_2);
                }
            }
        }
        h.play_motion(false);
    }

    /// Original: 0x00ADC230 (kind 0x2C setup)
    pub fn setup_kind_2c(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (1, 0), 2.0, 0.3).is_none() {
            return;
        }
        self.effect(h, 0, true);
        h.attack(100, 0.4, 0.05);
    }

    /// Original: 0x00ADC970 (bullet setup: capsule 0.3 / 0.6, volume, phantoms, meshes)
    pub fn setup_capsule_phantoms(&mut self, h: &mut impl ShotHost, mesh_pat: &str) {
        let m = h.matrix_id();
        let vol = h.volume(false, 0xC, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        h.hit_mode(1, 0);
        self.direct_volume(h, vol);
        h.vol_f32(vol, 0x594, 0.3);
        h.vol_f32(vol, 0x590, 0.6);
        for i in 0..3 {
            h.vol_f32(vol, 0x580 + 4 * i, 0.0);
            h.vol_f32(vol, 0x570 + 4 * i, 0.0);
        }
        h.vol_add_list(vol, self.list_760);
        h.vol_commit(vol);
        h.vol_u32(vol, 0x38C, 1);
        h.vol_enable(vol);
        // inferred: the axis words of this volume come from an unwritten stack area.
        self.attr_capsule(h, 2, 1.0, 0.5, 0.0);
        self.effect(h, 0, true);
        h.marker(400.0, 1.0);
        h.phantom(self.pos_50, None, 2.3, 0x1D, self.room_b9c, false);
        let room = h.room();
        h.phantom(self.pos_50, None, 1.0, 0xE, room, false);
        h.show_meshes(mesh_pat);
    }

    /// Original: 0x00ADCC30 (kind 0x3B setup: sphere 2.5, effect, light, attack)
    pub fn setup_kind_3b(&mut self, h: &mut impl ShotHost) {
        let m = h.matrix_id();
        let vol = h.volume(true, 2, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        h.hit_mode(2, 1);
        self.direct_volume(h, vol);
        h.vol_f32(vol, 0x510, 2.5);
        self.direct_commit(h, vol);
        self.effect(h, 0, true);
        h.light();
        h.attack(self.attack_944, 4.0, 0.05);
    }

    /// Original: 0x00ADD0A0 (kind 0x40 setup)
    pub fn setup_kind_40(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 5, (1, 1), 2.5, 0.3).is_none() {
            return;
        }
        self.effect(h, 0, true);
        self.attr_capsule(h, 2, 10.0, 0.4, 9.0);
    }

    /// Original: 0x00ADED90 (kind 0x23 setup: capsule, carrier volume, random offsets)
    pub fn setup_kind_23(&mut self, h: &mut impl ShotHost, carrier_class_24: u32) {
        if self.hit_capsule(h, 0xC, (2, 1), 0.8, 0.3).is_none() {
            return;
        }
        if self.carrier_8e8 != 0 && carrier_class_24 == CARRIER_20120 {
            self.attr_capsule(h, 2, 0.5, 0.2, 0.25);
        }
        self.effect(h, 0, true);
        if self.flags_1110 & 0x20 != 0 {
            // Each axis: hi = rand & 0xFFFF, lo = rand, value = rand_int(lo, hi).
            for i in 0..3 {
                let hi = h.rand_word() & 0xFFFF;
                let lo = h.rand_word();
                self.offset_bc0[i] = h.rand_int(lo as i32, hi as i32) as i16 as f32;
            }
            self.w1118 = 0;
            return;
        }
        if self.flags_1110 & 0x80 != 0 {
            let a = h.rand_int(0, 0x168) as i16 as f32 * 0.017453292;
            let rx = h.rand_float(0.0, self.range_ba0[4]);
            self.offset_bc0[0] = a.cos() * (rx + 5.0);
            self.offset_bc0[1] = 0.0;
            let rz = h.rand_float(0.0, self.range_ba0[6]);
            self.w1118 = 0;
            self.offset_bc0[2] = -a.sin() * (rz + 5.0);
            return;
        }
        // DEVIATION: +0xBCC gets an uninitialised stack word in the exe; 0 here.
        self.offset_bc0 = [0.0; 4];
        self.w1118 = 0;
    }

    /// Original: 0x00ADF0A0 (kinds 0x21 / 0x22 setup)
    pub fn setup_kind_21(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 0.8, 0.3).is_none() {
            return;
        }
        self.effect(h, 0, true);
        h.marker(400.0, 1.0);
    }

    /// Original: 0x00ADFB70 (kind 0x24 setup)
    pub fn setup_kind_24(&mut self, h: &mut impl ShotHost) {
        if self.hit_capsule(h, 0xC, (2, 1), 0.8, 0.3).is_none() {
            return;
        }
        self.effect(h, 0, true);
        self.speed_b90 *= 1.3;
    }

    /// Original: 0x00ADFEE0 (kind 0x3C setup: capsule, volume, effect, scale 1.5 turned 90° about z)
    pub fn setup_kind_3c(&mut self, h: &mut impl ShotHost) {
        h.hit_mode(2, 1);
        let m = h.matrix_id();
        let vol = h.volume(false, 0xC, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        self.direct_volume(h, vol);
        h.vol_f32(vol, 0x594, 0.8);
        h.vol_f32(vol, 0x590, 0.3);
        h.vol_f32(vol, 0x580, MINUS_QUARTER);
        h.vol_f32(vol, 0x584, 0.0);
        h.vol_f32(vol, 0x588, 0.0);
        // inferred: the axis words come from an unwritten stack area.
        h.vol_axis(vol, [0.0; 3]);
        self.direct_commit(h, vol);
        self.attr_capsule(h, 2, 0.8, 0.3, 0.0);
        h.effect_new(0, 0);
        h.effect_plain();
        h.marker(400.0, 1.0);
        self.scale_70 = [1.5; 3];
        // The world matrix becomes S(1.5) · Rz(90°) with the translation zeroed, then
        // multiplied by the old matrix (rotation part).
        let mut s = IDENTITY;
        s[0] = self.scale_70[0];
        s[5] = self.scale_70[1];
        s[10] = self.scale_70[2];
        let r = crate::camera_core::rot_z(std::f32::consts::FRAC_PI_2);
        self.mat_10[12] = 0.0;
        self.mat_10[13] = 0.0;
        self.mat_10[14] = 0.0;
        let sr = crate::camera_core::mul(&s, &r);
        self.mat_10 = crate::camera_core::mul(&sr, &self.mat_10);
        self.scale_70[2] = 1.0 / self.scale_70[2];
    }

    /// Original: 0x00AE4B80 (kinds 0x2F / 0x30 setup)
    pub fn setup_kind_2f(&mut self, h: &mut impl ShotHost, mesh_pat: &str) {
        h.hit_mode(0, 1);
        self.attr_capsule(h, 2, 1.1, 0.5, 0.0);
        self.effect(h, 4, true);
        self.effect(h, 6, true);
        h.marker(400.0, 1.0);
        let room = h.room();
        h.phantom(self.pos_50, None, 1.0, 0xE, room, false);
        h.phantom(self.pos_50, None, 1.5, 0x1D, self.room_b9c, false);
        let b = h.keyframed_body();
        if b != 0 {
            self.body_7b4 = b;
        }
        h.show_meshes(mesh_pat);
    }

    /// The contact of 0x00ACD0D0 / 0x00AD0B70 / 0x00AD15E0: the pending hit, or the
    /// ray result from the last to the current position. Returns the contact point
    /// when one was handled.
    fn contact(&mut self, h: &mut impl ShotHost) -> Option<[f32; 4]> {
        if self.deleted_4e4 != 0 || self.ended_f10 != 0 {
            return None;
        }
        if self.pending_c00 != 0 {
            h.effects_at([self.hit_c10[0], self.hit_c10[1], self.hit_c10[2]]);
            let rec = contact_record(self.hit_c10, self.normal_c20, self.sound_id_8e4);
            h.pending_record(&rec);
            h.play_effect(CONTACT_EFFECT);
            h.effects_stop();
            h.end();
            self.finish();
            return Some(self.hit_c10);
        }
        let hit = h.ray_result()?;
        h.effects_at([hit.pos[0], hit.pos[1], hit.pos[2]]);
        let rec = contact_record(hit.pos, hit.normal, self.sound_id_8e4);
        h.on_hit(&rec, hit.obj);
        h.play_effect(CONTACT_EFFECT);
        h.effects_stop();
        h.end();
        Some(hit.pos)
    }

    /// Original: 0x00ACD0D0 (kind 0x3D second step: contact)
    pub fn second_3d(&mut self, h: &mut impl ShotHost) {
        self.contact(h);
    }

    /// Original: 0x00AD15E0 (kind 0x1C second step: contact)
    pub fn second_1c(&mut self, h: &mut impl ShotHost) {
        self.contact(h);
    }

    /// Original: 0x00AD0B70 (kinds 0 / 8 / 0x1D / 0x1E / 0x3E second step: contact,
    /// kind 0x1E explodes at the point)
    pub fn second_contact(&mut self, h: &mut impl ShotHost) {
        if let Some(p) = self.contact(h) {
            if self.kind_930 == 0x1E {
                // The ray branch stores the ray's first output word at +0x1050
                // (an uninitialised slot before the point in the exe's locals).
                self.hit_1050 = p;
                h.explode();
            }
        }
    }

    /// Original: 0x00AD1AD0 (kind 0xC second step: pending hit only)
    pub fn second_c(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 == 0 && self.ended_f10 == 0 && self.pending_c00 != 0 {
            h.effects_at([self.hit_c10[0], self.hit_c10[1], self.hit_c10[2]]);
            h.play_effect(CONTACT_EFFECT);
            h.effects_stop();
            h.end();
            self.finish();
        }
    }

    /// Original: 0x00AD1C80 (kind 0x2A second step)
    pub fn second_2a(&mut self, h: &mut impl ShotHost) {
        h.vf_128();
        if self.pending_c00 != 0 {
            h.end();
        }
    }

    /// Original: 0x00AD1CE0 (`Wpc001` .. +0x1A4 hit by)
    ///
    /// `hit_100` / `hit_110` are the hit's point and normal; `on_324` is vfunc
    /// +0x324(hit, flags), `cut` is 0x00A8E640(+0x10), `stop_fx` the kind 0x27
    /// effect controller (+0xE60) vfunc +8(1, 0, 0), `release` 0x00448F50(hit).
    pub fn hit_by(
        &mut self,
        hit_100: [f32; 4],
        hit_110: [f32; 4],
        flags: u32,
        release: impl FnOnce(),
        stop_fx: impl FnOnce(),
        cut: impl FnOnce(&Mat),
        on_324: impl FnOnce(u32),
    ) {
        let deflect = flags & 0x2000 != 0;
        if deflect && self.kind_930 == 0x1D {
            return;
        }
        self.hit_c10 = hit_100;
        self.normal_c20 = hit_110;
        self.pending_c00 = 1;
        release();
        if self.kind_930 == 0x27 {
            stop_fx();
        }
        if deflect {
            self.pending_c00 = 0;
            self.deflected_c04 = 1;
            self.mat_10[12] = self.hit_c10[0];
            self.mat_10[13] = self.hit_c10[1];
            self.mat_10[14] = self.hit_c10[2];
            cut(&self.mat_10);
            return;
        }
        on_324(flags);
    }

    /// The fade on a ray hit (or pending hit) of 0x00AD22A0 / 0x00AD2300 / 0x00AD2360;
    /// a ray hit also explodes.
    fn fade_on_hit(&mut self, h: &mut impl ShotHost) {
        let hit = h.ray_hit();
        if hit || self.pending_c00 != 0 {
            h.fade_out(180.0, 0);
            self.finish();
            if hit {
                explosion(self, h);
            }
        }
    }

    /// Original: 0x00AD22A0 (kind 0x23 second step)
    pub fn second_23(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 == 0 {
            self.fade_on_hit(h);
        }
    }

    /// Original: 0x00AD2300 (kinds 0x21 / 0x22 second step)
    pub fn second_21(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 == 0 {
            self.fade_on_hit(h);
        }
    }

    /// Original: 0x00AD2360 (kind 0x24 second step)
    pub fn second_24(&mut self, h: &mut impl ShotHost) {
        self.fade_on_hit(h);
    }

    /// Original: 0x00AD23B0 (kind 0x3C second step) and 0x00AD5A30 (kinds 0x34 / 0x35)
    pub fn second_to_step4(&mut self, h: &mut impl ShotHost) {
        let hit = h.ray_hit();
        if (hit || self.pending_c00 != 0) && self.step_618 < 3 {
            self.step_618 = 4;
        }
    }

    /// Original: 0x00AD5210 (missile second step)
    pub fn second_missile(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 == 0 {
            let hit = h.ray_hit();
            if hit || self.pending_c00 != 0 {
                h.fade_out(180.0, 0);
                self.finish();
            }
        }
    }

    /// Original: 0x00AD5260 (kind 0x33 second step)
    pub fn second_33(&mut self, h: &mut impl ShotHost) {
        h.vf_64();
        h.pose();
        if h.ray_hit() {
            h.end();
        }
    }

    /// Original: 0x00AD6730 (kind 0x1B second step) and 0x00AD70E0 (kind 0x1A)
    pub fn second_end_on_ray(h: &mut impl ShotHost) {
        if h.ray_hit() {
            h.end();
        }
    }

    /// Original: 0x00AD9760 (kinds 2..5 / 0xA / 0xB / 0x27 second step)
    ///
    /// `volume_live` reads `+0x35C` of the `+0xF14` volume being 0.
    pub fn second_27(&mut self, h: &mut impl ShotHost, volume_live: bool) {
        if self.kind_930 == 0x27 && (self.step_618 as u32).wrapping_sub(4) < 2 && h.ray_hit() && self.volume_f14 != 0 && volume_live {
            h.vol_enable(self.volume_f14);
            return;
        }
        if h.ray_hit() {
            h.fade_out(180.0, 0);
            self.finish();
        }
    }

    /// Original: 0x00ADB940 (kind 0x1F second step)
    pub fn second_1f(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 != 0 {
            return;
        }
        if h.ray_hit() || self.pending_c00 != 0 {
            h.end();
        }
        if h.owner_ended() {
            h.end();
        }
    }

    /// Original: 0x00ADBB10 (kind 0x20 second step)
    pub fn second_20(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 != 0 {
            return;
        }
        if h.ray_hit() || self.pending_c00 != 0 {
            h.fade_out(180.0, 0);
            self.finish();
        }
        if h.owner_ended() {
            h.fade_out(180.0, 0);
            self.finish();
        }
    }

    /// Original: 0x00ADC900 (kind 0x2C second step)
    pub fn second_2c(&mut self, h: &mut impl ShotHost) {
        if self.deleted_4e4 == 0 {
            let hit = h.ray_hit();
            if hit || self.pending_c00 != 0 {
                h.fx_ctrl(0xDB0, 0.0);
                h.fade_out(180.0, 0);
                self.finish();
            }
        }
    }

    /// Original: 0x00ADD050 (kind 0x3B second step)
    pub fn second_3b(&mut self, h: &mut impl ShotHost) {
        let near = (self.mat_10[13] - self.target_b50[1]).abs() < 5.0;
        if !((near && h.ray_hit()) || self.pending_c00 != 0) {
            return;
        }
        if self.step_618 < 2 {
            self.step_618 = 3;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A recording host: every call is logged by name.
    #[derive(Default)]
    pub struct Rec {
        pub log: Vec<String>,
        pub vol: Handle,
        pub ray: bool,
        pub hit: Option<RayHit>,
        pub owner_end: bool,
        pub dt: f32,
        pub decay: f32,
        pub phase: u32,
        pub rnd: i32,
    }

    impl ShotHost for Rec {
        fn matrix_id(&mut self) -> u32 { 7 }
        fn volume(&mut self, s: bool, k: u32, _r: u32, _m: u32) -> Handle { self.log.push(format!("vol {s} {k:#x}")); self.vol }
        fn hit_mode(&mut self, a: u32, b: u32) { self.log.push(format!("mode {a} {b}")); }
        fn capsule(&mut self, _v: Handle, l: f32, r: f32, _b: i32) { self.log.push(format!("capsule {l} {r}")); }
        fn sphere(&mut self, _v: Handle, r: f32, _b: i32) { self.log.push(format!("sphere {r}")); }
        fn vol_u32(&mut self, _v: Handle, o: u32, x: u32) { self.log.push(format!("u32 {o:#x} {x}")); }
        fn vol_f32(&mut self, _v: Handle, o: u32, x: f32) { self.log.push(format!("f32 {o:#x} {x}")); }
        fn vol_attach_room(&mut self, _v: Handle, _r: u32) {}
        fn vol_bind(&mut self, _v: Handle, _m: Handle) {}
        fn vol_axis(&mut self, _v: Handle, a: [f32; 3]) { self.log.push(format!("axis {:?}", a)); }
        fn vol_add_list(&mut self, _v: Handle, _l: u32) {}
        fn vol_effect_attr(&mut self, _v: Handle, _a: u32) {}
        fn vol_commit(&mut self, _v: Handle) {}
        fn vol_enable(&mut self, _v: Handle) { self.log.push("enable".into()); }
        fn effect_attr(&mut self) -> u32 { 1 }
        fn marker(&mut self, a: f32, _b: f32) { self.log.push(format!("marker {a}")); }
        fn attack(&mut self, i: u32, p: f32, s: f32) { self.log.push(format!("attack {i:#x} {p} {s}")); }
        fn effect_new(&mut self, n: u32, _o: Handle) { self.log.push(format!("effect {n}")); }
        fn effect_colour(&mut self) { self.log.push("colour".into()); }
        fn effect_owned(&mut self, _i: u32) {}
        fn effect_plain(&mut self) {}
        fn fx_ctrl(&mut self, o: u32, a: f32) { self.log.push(format!("fx {o:#x} {a}")); }
        fn effects_stop(&mut self) {}
        fn effects_at(&mut self, _p: [f32; 3]) {}
        fn play_effect(&mut self, i: u32) { self.log.push(format!("play {i:#x}")); }
        fn end(&mut self) { self.log.push("end".into()); }
        fn fade_out(&mut self, f: f32, _k: u32) { self.log.push(format!("fade {f}")); }
        fn ray_hit(&mut self) -> bool { self.ray }
        fn ray_result(&mut self) -> Option<RayHit> { self.hit }
        fn on_hit(&mut self, _r: &HitRecord, _o: Handle) { self.log.push("on_hit".into()); }
        fn pending_record(&mut self, _r: &HitRecord) { self.log.push("pending".into()); }
        fn hit_record(&mut self, _r: &HitRecord) { self.log.push("record".into()); }
        fn explode(&mut self) { self.log.push("explode".into()); }
        fn explosion_volume(&mut self, v: &Explosion) { self.log.push(format!("explosion {:#x}", v.id)); }
        fn play_motion(&mut self, a: bool) { self.log.push(format!("motion {a}")); }
        fn motion_commit(&mut self) {}
        fn col_data(&mut self) -> Handle { 0 }
        fn proxy_new(&mut self) -> Handle { 0 }
        fn proxy_bind(&mut self, _p: Handle, _m: Handle, _d: Handle) {}
        fn proxy_mode(&mut self, _p: Handle, _m: u32) {}
        fn proxy_active(&mut self, _p: Handle, _o: u32) {}
        fn proxy_sync(&mut self, _p: Handle) {}
        fn proxy_layer(&mut self, _p: Handle, _l: u32) {}
        fn proxy_room(&mut self, _p: Handle, _r: u32) {}
        fn proxy_filter(&mut self, _p: Handle, _b: u32) {}
        fn phantom(&mut self, _a: [f32; 4], _s: Option<([f32; 3], [f32; 3])>, r: f32, l: u32, _rm: u32, _f: bool) { self.log.push(format!("phantom {r} {l:#x}")); }
        fn room(&mut self) -> u32 { 3 }
        fn show_meshes(&mut self, p: &str) { self.log.push(format!("meshes {p}")); }
        fn rand_int(&mut self, _l: i32, _h: i32) -> i32 { self.rnd }
        fn rand_float(&mut self, _l: f32, _h: f32) -> f32 { 1.0 }
        fn rand_word(&mut self) -> u32 { 0 }
        fn carrier_object(&mut self) -> Handle { 0 }
        fn obj_id(&mut self, _o: Handle) -> u32 { 0 }
        fn obj_yaw(&mut self, _o: Handle) -> f32 { 0.0 }
        fn effect_follow(&mut self) {}
        fn light(&mut self) {}
        fn first_volume(&mut self) -> Handle { self.vol }
        fn volume_hit_flag(&mut self, _v: Handle) { self.log.push("hitflag".into()); }
        fn phase(&mut self) -> u32 { self.phase }
        fn keyframed_body(&mut self) -> Handle { 0 }
        fn owner_ended(&mut self) -> bool { self.owner_end }
        fn vf_128(&mut self) {}
        fn vf_64(&mut self) {}
        fn pose(&mut self) {}
    }

    #[test]
    fn normal_angles_of_up_and_forward() {
        let (p, y) = normal_angles([0.0, 1.0, 0.0, 0.0]);
        assert!((p + std::f32::consts::FRAC_PI_2).abs() < 1e-6 && y == 0.0);
        let (p, y) = normal_angles([1.0, 0.0, 0.0, 0.0]);
        assert!(p == 0.0 && (y - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let r = contact_record([0.0; 4], [1.0, 0.0, 0.0, 0.0], 5);
        assert_eq!(r.dir, [1.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn missile_setup_effect_only_for_three_kinds() {
        let mut h = Rec { vol: 1, ..Default::default() };
        let mut s = Shot { kind_930: 0x26, ..Default::default() };
        s.setup_missile(&mut h);
        assert!(h.log.contains(&"capsule 2 0.3".to_string()));
        assert!(h.log.contains(&"colour".to_string()));
        assert!(h.log.contains(&"marker 400".to_string()));
        let mut h = Rec { vol: 1, ..Default::default() };
        s.kind_930 = 1;
        s.setup_missile(&mut h);
        assert!(!h.log.contains(&"colour".to_string()));
        assert!(!h.log.iter().any(|l| l.starts_with("marker")));
    }

    #[test]
    fn kind_11_sound_51_sets_attack_flags() {
        let mut h = Rec::default();
        let mut s = Shot { kind_930: 0x11, sound_id_8e4: 0x51, flags_fdc: 0x10_0000, flags_fe0: 0x200_0000, ..Default::default() };
        s.setup_kind_11(&mut h);
        assert_eq!(s.flags_fdc, 0x1002_0000);
        assert_eq!(s.flags_fe0, 0x800);
        assert!(h.log.contains(&"attack 0x1 8 1".to_string()));
        let mut s = Shot { kind_930: 0x29, room_b9c: 9, ..Default::default() };
        s.setup_kind_11(&mut h);
        assert_eq!((s.attack_f50, s.w1074, s.room_1078, s.f40), (0x188, 5, 9, 1));
        assert!((s.scale_1070 - 0.083333336).abs() < 1e-9);
    }

    #[test]
    fn pending_contact_ends_and_marks() {
        let mut h = Rec::default();
        let mut s = Shot { pending_c00: 1, kind_930: 0x1E, ..Default::default() };
        s.second_contact(&mut h);
        assert_eq!(h.log, ["pending", "play 0x65", "end", "explode"]);
        assert_eq!((s.ended_f10, s.deleted_4e4), (1, 1));
        // Already ended: nothing.
        let mut h = Rec::default();
        s.second_contact(&mut h);
        assert!(h.log.is_empty());
    }

    #[test]
    fn ray_contact_does_not_mark_ended() {
        let mut h = Rec { hit: Some(RayHit::default()), ..Default::default() };
        let mut s = Shot::default();
        s.second_3d(&mut h);
        assert_eq!(h.log, ["on_hit", "play 0x65", "end"]);
        assert_eq!(s.ended_f10, 0);
    }

    #[test]
    fn fade_steps() {
        let mut h = Rec { ray: true, ..Default::default() };
        let mut s = Shot::default();
        s.second_23(&mut h);
        assert_eq!(h.log, ["fade 180", "explosion 0x141"]);
        let mut h = Rec::default();
        let mut s = Shot { pending_c00: 1, step_618: 2, ..Default::default() };
        s.second_to_step4(&mut h);
        assert_eq!(s.step_618, 4);
        s.step_618 = 3;
        s.second_to_step4(&mut h);
        assert_eq!(s.step_618, 3);
    }

    #[test]
    fn second_3b_needs_height_or_pending() {
        let mut h = Rec { ray: true, ..Default::default() };
        let mut s = Shot::default();
        s.mat_10[13] = 10.0;
        s.target_b50[1] = 4.0;
        s.second_3b(&mut h);
        assert_eq!(s.step_618, 0);
        s.target_b50[1] = 6.0;
        s.second_3b(&mut h);
        assert_eq!(s.step_618, 3);
    }

    #[test]
    fn hit_by_deflect_warps_and_cuts() {
        let mut s = Shot { kind_930: 0x23, ..Default::default() };
        let mut cut = false;
        s.hit_by([1.0, 2.0, 3.0, 1.0], [0.0; 4], 0x2000, || {}, || {}, |_| cut = true, |_| panic!());
        assert!(cut);
        assert_eq!((s.pending_c00, s.deflected_c04), (0, 1));
        assert_eq!(s.mat_10_row3()[..3], [1.0, 2.0, 3.0]);
        let mut s = Shot { kind_930: 0x1D, ..Default::default() };
        s.hit_by([1.0; 4], [0.0; 4], 0x2000, || panic!(), || {}, |_| {}, |_| {});
        assert_eq!(s.pending_c00, 0);
    }

    #[test]
    fn kind_23_ring_offset() {
        let mut h = Rec { vol: 1, rnd: 0, ..Default::default() };
        let mut s = Shot { flags_1110: 0x80, ..Default::default() };
        s.setup_kind_23(&mut h, 0);
        // angle 0: x = cos 0 · (1 + 5), z = -sin 0 · 6.
        assert_eq!(s.offset_bc0[0], 6.0);
        assert!(s.offset_bc0[2].abs() < 1e-6);
    }

    #[test]
    fn kind_3c_scale_inverts_z() {
        let mut h = Rec { vol: 1, ..Default::default() };
        let mut s = Shot::default();
        s.setup_kind_3c(&mut h);
        assert!((s.scale_70[2] - 1.0 / 1.5).abs() < 1e-6);
        assert_eq!(s.mat_10_row3()[..3], [0.0, 0.0, 0.0]);
    }
}
