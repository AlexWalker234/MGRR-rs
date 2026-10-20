//! Blade engine object base, exe range 0x00ACA650..0x00ACFE20:
//! `BehaviorBulletBase` (init, fade, end, update), `BehaviorEmBase` /
//! `BehaviorEmBody` (show / hide, update, split, delete-once) and the
//! `BehaviorPartsModel` cleanup.
//!
//! The objects keep their exe field offsets in the field names. Every call
//! into a subsystem that is not ported yet (effects, sound, hit volumes,
//! physics proxies, the process table) goes through [`Ac2Engine`], one
//! method per exe callee, named in its doc comment.
#![allow(dead_code)]

/// Opaque engine handle (a pointer in the exe; 0 = none).
pub type Handle = u32;

pub use crate::enemy::em0010::magazine::Frame;

/// Class info returned by `BehaviorBulletBase` +4.
pub const BULLET_CLASS_INFO: u32 = 0x01BE_9C94;
/// Class info `BehaviorEmBody` (checked by 0x00ACDC90).
pub const EM_BODY_CLASS: u32 = 0x01BE_9CA0;
/// Class info `BehaviorEmBase` (checked by 0x00ACDEA0).
pub const EM_BASE_CLASS: u32 = 0x01BE_9C78;

/// Warning strings of the four delete-once copies (0x00ACE300..0x00ACE3F0).
pub const DELETE_ONCE_WARNINGS: [u32; 4] = [0x016A_012C, 0x016A_0164, 0x016A_01A0, 0x016A_01E0];

/// Sound fade time handed to the loop-sound queries (`3.0`, DAT_0163b75c).
const SOUND_FADE: f32 = 3.0;
/// Lowest fade step per frame (DAT_0163cce0).
const FADE_STEP_MIN: f32 = 0.01;
/// Quarter turn written to effect-attr volumes (1.5707964).
const QUARTER_TURN: f32 = 1.570_796_4;

/// Engine calls made by the functions in this module.
pub trait Ac2Engine {
    /// 0x0091F210 + 0x00DD4920: destroy and free a rigid body.
    fn free_body(&mut self, body: Handle);
    /// Proxy vfunc +4(1): destroy the physics proxy.
    fn destroy_proxy(&mut self, proxy: Handle);
    /// Proxy vfunc +8: proxy is in the world.
    fn proxy_in_world(&mut self, proxy: Handle) -> bool;
    /// 0x008F1F80: remove the proxy from the world.
    fn proxy_remove(&mut self, proxy: Handle);
    /// 0x00A8C820: base parts cleanup.
    fn base_parts_cleanup(&mut self);
    /// 0x00A9D130: base cleanup tail.
    fn base_cleanup(&mut self);
    /// 0x00A81330: the parent process (0 = none).
    fn parent_process(&mut self) -> Handle;
    /// 0x00A7C8A0: a process's object (0 = none).
    fn process_object(&mut self, process: Handle) -> Handle;
    /// 0x00A7C7E0: a process's live flag.
    fn process_alive(&mut self, process: Handle) -> bool;
    /// Object vfunc +4 + 0x00DD6D80: the object is of `class`.
    fn is_class(&mut self, obj: Handle, class: u32) -> bool;
    /// Parent vfunc +0x1B4(kind, 0).
    fn parent_pose(&mut self, parent: Handle, kind: u32);
    /// 0x00A91E90: base bullet init.
    fn base_init(&mut self) -> bool;
    /// 0x009FD240: register the object.
    fn register(&mut self);
    /// 0x00A7C950: refresh the process ids.
    fn refresh_ids(&mut self);
    /// 0x00410540(4, &DAT_01b7bd48): caution work.
    fn caution_init(&mut self);
    /// 0x00A8D280: reset the motion state.
    fn motion_reset(&mut self);
    /// 0x00A92FB0(n) / 0x00E08640(n): the two update lists.
    fn set_update_lists(&mut self, n: u32);
    /// 0x00AA4980({1, 0, 0}): attack record init.
    fn attack_init(&mut self) -> bool;
    /// 0x00C3D2A0(model): Raiden-knife extra for classes 0x310A1 / 0x31011 / 0x31013.
    fn knife_extra(&mut self, model: Handle);
    /// 0x00A8B7F0 + the default call: base update.
    fn base_update(&mut self);
    /// Kind vfunc +0x304: bullet step.
    fn kind_step(&mut self);
    /// Kind vfunc +0x300: bullet first step.
    fn kind_first_step(&mut self);
    /// 0x0043E160(this + 0x940): copy the hit volume's matrix.
    fn copy_volume_matrix(&mut self, vol: Handle);
    /// Volume +0x378: the volume moved.
    fn volume_moved(&mut self, vol: Handle) -> bool;
    /// 0x009F8B60: current room.
    fn room(&mut self) -> u32;
    /// 0x00D73BD0(+0x940): matrix id for a volume.
    fn matrix_id(&mut self) -> u32;
    /// 0x00D7DEA0(kind, room, matrix): create a hit volume.
    fn create_volume(&mut self, kind: u32, room: u32, matrix: u32) -> Handle;
    /// 0x00D7DF90(kind, room, matrix): create a hit volume (sphere family).
    fn create_volume_b(&mut self, kind: u32, room: u32, matrix: u32) -> Handle;
    /// Volume word write at a byte offset.
    fn vol_u32(&mut self, vol: Handle, off: u32, v: u32);
    /// Volume float write at a byte offset.
    fn vol_f32(&mut self, vol: Handle, off: u32, v: f32);
    /// Volume vfunc +0x20(0x1E, room, 0).
    fn vol_attach_room(&mut self, vol: Handle, room: u32);
    /// 0x00AA9080(a, b): hit-volume mode.
    fn hit_mode(&mut self, a: u32, b: u32);
    /// 0x00D77C50(model, bone).
    fn vol_bind(&mut self, vol: Handle, model: Handle, bone: i32);
    /// 0x00D77C90(axis).
    fn vol_axis(&mut self, vol: Handle, axis: [f32; 3]);
    /// 0x00A8C370(vol, list).
    fn vol_add_list(&mut self, vol: Handle, list: u32);
    /// 0x00A93A00(vol, attr).
    fn vol_effect_attr(&mut self, vol: Handle, attr: u32);
    /// 0x00D7B0F0: build the volume.
    fn vol_commit(&mut self, vol: Handle);
    /// 0x00D7B890.
    fn vol_enable(&mut self, vol: Handle);
    /// 0x00A8D2A0: the effect attribute.
    fn effect_attr(&mut self) -> u32;
    /// 0x00ACB020(vol, length, radius, bone): capsule hit volume.
    fn capsule_volume(&mut self, vol: Handle, length: f32, radius: f32, bone: i32);
    /// 0x00405230 + 0x00C151F0(1, model, bone, &0, 0, a, b, 0, 4) + 0x00C57830 + 0x00C4D470.
    fn create_marker(&mut self, model: Handle, bone: i32, a: f32, b: f32) -> Handle;
    /// Marker byte +0x4C write.
    fn marker_mode(&mut self, marker: Handle, mode: u8);
    /// Marker +0x34 = 0.
    fn marker_clear(&mut self, marker: Handle);
    /// 0x0090FA30(ray, 1, a, b, c, flags, "BulletOutscreen").
    fn outscreen_ray(&mut self, a: u32, b: u32, c: u32, flags: u32);
    /// 0x00DDE2D0(lo, hi): random int.
    fn rand_range(&mut self, lo: i32, hi: i32) -> i32;
    /// 0x00C4D1A0(model, 0): HUD marker off.
    fn hud_off(&mut self, model: Handle);
    /// 0x00905E50(ray slot at byte offset).
    fn release_ray(&mut self, slot_off: u32);
    /// 0x00EAA6E0(rate, 0) + 0x00EAA840: effects fade and stop.
    fn effects_stop(&mut self, rate: f32);
    /// 0x00C76330(id, &t): first loop sound's fade time.
    fn sound_fade_a(&mut self, id: u32, t: &mut f32) -> bool;
    /// 0x00C76390(id, &t): second loop sound's fade time.
    fn sound_fade_b(&mut self, id: u32, t: &mut f32) -> bool;
    /// 0x00E5CA30(sound, t): stop a sound over `t`.
    fn sound_stop(&mut self, sound: Handle, t: f32);
    /// 0x00A9D8A0: hit lists freed.
    fn free_hit_lists(&mut self);
    /// 0x00910DA0 vfunc +0x28 (`release`) / +0x2C (`fade`) on the body handle.
    fn physics_handle(&mut self, handle: Handle, release: bool);
    /// 0x00910AC0(0).
    fn physics_flush(&mut self);
    /// 0x00A805F0.
    fn detach(&mut self);
    /// Object vfunc +0x20: hide.
    fn hide(&mut self);
    /// Object vfunc +0x24: frame time.
    fn frame_time(&mut self) -> f32;
    /// 0x00A92FB0 + 0x00E049B0: object speed.
    fn object_speed(&mut self) -> f32;
    /// 0x00A9D2F0: base pre-update.
    fn pre_update(&mut self);
    /// Lock, 0x00916660(&+0x8DC), unlock.
    fn physics_sync(&mut self, handle: Handle);
    /// 0x009FDDE0: delete the object.
    fn delete(&mut self);
    /// 0x00A81410(process): unlink from the locked list.
    fn unlink(&mut self, process: Handle) -> bool;
    /// 0x00DD5650: debug warning.
    fn warn(&mut self, msg: u32);
    /// 0x00AC89D0: the body object (0 = none).
    fn body_object(&mut self) -> Handle;
    /// 0x00A92550 / 0x00A92520: base hide / show.
    fn base_visible(&mut self, on: bool);
    /// Vfuncs +0xC8 / +0xD0 (`on`).
    fn draw_flags(&mut self, on: bool);
    /// Body vfunc +0x20 (hide) / +0x1C (show).
    fn body_visible(&mut self, body: Handle, on: bool);
    /// 0x00A96C00 hit effect.
    fn hit_effect(&mut self, a: u32, b: u32, c: u32, d: u32, target: Handle);
    /// 0x00AA07C0 hit effect by attribute.
    fn hit_effect_attr(&mut self, a: u32, b: u32, target: Handle);
    /// 0x00AC4490.
    fn em_pre(&mut self);
    /// 0x00FDC1F0: pow, the push decay.
    fn push_decay(&mut self) -> f32;
    /// Vfunc +0x31C.
    fn sync_matrix(&mut self);
    /// 0x00A8C760(flag).
    fn motion_flag(&mut self, flag: u32) -> bool;
    /// 0x00C1B9A0 vfunc +0x34(0).
    fn camera_reset(&mut self);
    /// 0x00A82090(c, a, b) .. 0x00A7C8A0: create a process and its object.
    fn spawn(&mut self, a: u32, b: u32, c: u32) -> Handle;
    /// Owner handle, ids, room (0x00A7C7F0 / 0x00A7C940 / 0x00A7C960 / 0x009F8AE0 / 0x009F8A10).
    fn adopt(&mut self, obj: Handle, owner: Handle);
    /// 0x0040B190: name buffer init.
    fn name_init(&mut self);
    /// 0x00A12210(bone) on the parent object: that bone's frame (`None` = null).
    fn bone_frame(&mut self, parent: Handle, bone: i32) -> Option<Frame>;
    /// An object's transform block (its `+0x10` matrix and the `+0xA0` / `+0xA2` shorts).
    fn object_frame(&mut self, obj: Handle) -> Frame;
    /// 0x00A17A40(this): update after the pose copy.
    fn pose_post(&mut self);
    /// 0x008F40F0(this) on the `+0x7B0` physics proxy.
    fn proxy_sync(&mut self, proxy: Handle);
    /// 0x0091EA00(this) on a rigid body.
    fn body_sync(&mut self, body: Handle);
    /// 0x00A7C7F0 on an object: its process handle.
    fn object_process(&mut self, obj: Handle) -> u32;
    /// 0x00A7C960(handle) on `this+0xA00`: set the parent process.
    fn set_parent_process(&mut self, process: u32);
    /// Word store through a pointer.
    fn write_u32(&mut self, ptr: Handle, v: u32);
    /// Word load at a byte offset of an object.
    fn obj_u32(&mut self, obj: Handle, off: u32) -> u32;
    /// 0x0090FA30(this+0x1124, 0, a, b, c, flags, "Bullet").
    fn bullet_ray(&mut self, a: u32, b: u32, c: u32, flags: u32);
    /// 0x00EA9EC0 / 0x00EA9F00: the effect controller's beam start / end (`None` = unset).
    fn beam_start(&mut self) -> Option<[f32; 4]>;
    fn beam_end(&mut self) -> Option<[f32; 4]>;
    /// 0x00445D40(start, end, flags, 0, 2, 0, "esp103", 0) + 0x0090B130: the beam ray.
    /// A hit gives its position, normal and the object hit (0 = none).
    fn beam_ray(&mut self, start: [f32; 4], end: [f32; 4], flags: u32) -> Option<BeamHit>;
    /// 0x00EA9FC0: clear the beam end.
    fn beam_clear(&mut self);
    /// 0x00EA9E60(pos): beam end at the hit.
    fn beam_hit(&mut self, pos: [f32; 4]);
    /// EffectAttr record (0x00C76F00 init, +0x54 = `sound_id`, pos, normal,
    /// 0x00C76F30(obj)) handed to vfunc +0x318.
    fn beam_attr(&mut self, hit: &BeamHit, sound_id: u32);
    /// 0x00A6B620(start, end) on the `+0x870` volume.
    fn beam_volume(&mut self, vol: Handle, start: [f32; 4], end: [f32; 4]);
}

/// A beam ray hit (0x0090B130 outputs).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BeamHit {
    pub pos: [f32; 4],
    pub normal: [f32; 4],
    pub obj: Handle,
}

/// Bullet fields of `BehaviorBulletBase` touched here.
#[derive(Debug, Clone, PartialEq)]
pub struct Bullet {
    pub class_4b0: u32,
    pub deleted_4e4: u32,
    pub model_4f0: Handle,
    pub action_618: u32,
    pub flag_6ec: u32,
    pub list_760: u32,
    pub proxy_7b0: Handle,
    pub body_7b4: Handle,
    pub physics_8dc: Handle,
    pub sound_id_8e4: u32,
    pub word_8e8: u32,
    pub vec_8f0: [f32; 3],
    pub half_900: u16,
    pub word_904: u32,
    pub sound_908: Handle,
    pub sound_90c: Handle,
    pub kind_930: i32,
    pub room_b9c: u32,
    pub size_b90: f32,
    pub b80: [f32; 4],
    pub pending_c00: u32,
    pub stepped_c04: u32,
    pub second_c08: u32,
    pub a34: i32,
    pub d88: u32,
    pub d8c: u32,
    pub d90: u32,
    /// Fade frames left.
    pub fade_frames_d98: f32,
    /// Fade alpha.
    pub alpha_d9c: f32,
    /// Fade step per frame.
    pub step_da0: f32,
    /// Fading.
    pub fading_da4: u32,
    /// Keep the model while fading (alpha written to the meshes).
    pub keep_da8: u32,
    pub ended_f10: u32,
    pub volume_f14: Handle,
    /// Carried-laser volume (`+0x870`, 0x00ACB780).
    pub volume_870: Handle,
    pub f18: u32,
    pub speed_f20: f32,
    pub sounding_f24: u32,
    pub marker_f30: Handle,
    pub f40: u32,
    pub w1108: u32,
    pub w1114: u32,
    pub w111c: u32,
    pub w1120: i32,
    pub w1200: u32,
    pub w120c: u32,
    /// Hit-effect cooldown (`+0xD80`, 0x00ACC6E0).
    pub d80: f32,
    /// Carry bone of the parent (`+0x1208`).
    pub bone_1208: i32,
    /// Object matrix words (`+0x10`, 0x40 bytes).
    pub matrix_10: [u32; 16],
    /// Beam direction (`+0x960`).
    pub dir_960: [f32; 4],
    /// Beam yaw (`+0x970`).
    pub yaw_970: f32,
    pub f1c: u32,
    /// Mesh entries at `+0x320` (0x70 bytes, alpha at +0x1C), count `+0x324`.
    pub mesh_alpha: Vec<f32>,
}

impl Default for Bullet {
    fn default() -> Self {
        Bullet {
            class_4b0: 0,
            deleted_4e4: 0,
            model_4f0: 0,
            action_618: 0,
            flag_6ec: 0,
            list_760: 0,
            proxy_7b0: 0,
            body_7b4: 0,
            physics_8dc: 0,
            sound_id_8e4: 0xFFFF,
            word_8e8: 0,
            vec_8f0: [0.0; 3],
            half_900: 0,
            word_904: 0,
            sound_908: 0,
            sound_90c: 0,
            kind_930: -1,
            room_b9c: 0,
            size_b90: 0.0,
            b80: [0.0; 4],
            pending_c00: 0,
            stepped_c04: 0,
            second_c08: 0,
            a34: 0,
            d88: 0,
            d8c: 0,
            d90: 0,
            fade_frames_d98: 0.0,
            alpha_d9c: 0.0,
            step_da0: 0.0,
            fading_da4: 0,
            keep_da8: 0,
            ended_f10: 0,
            volume_f14: 0,
            volume_870: 0,
            f18: 0,
            speed_f20: 0.0,
            sounding_f24: 0,
            marker_f30: 0,
            f40: 0,
            w1108: 0,
            w1114: 0,
            w111c: 0,
            w1120: 0,
            w1200: 0,
            w120c: 0,
            d80: 0.0,
            bone_1208: 0,
            matrix_10: [0; 16],
            dir_960: [0.0; 4],
            yaw_970: 0.0,
            f1c: 0,
            mesh_alpha: Vec::new(),
        }
    }
}

/// `DAT_0163b75c`: beam hit-effect cooldown (0x00ACC6E0).
const BEAM_HIT_COOLDOWN: f32 = 3.0;
/// `DAT_0163b740`: shortest beam span, also the raise when shorter (0x00ACC6E0).
const BEAM_MIN_SPAN: f32 = 2.0;
/// `DAT_0163b568`: beam volume reach past the end (0x00ACC6E0).
const BEAM_REACH: f32 = 1.2;
/// `DAT_0163d0ac`: the degenerate-direction warning passed to 0x00DD5650.
const WARN_DEGENERATE: u32 = 0x0163_D0AC;

/// Squared xyz distance in extended precision.
fn sq3(a: [f32; 4], b: [f32; 4]) -> f64 {
    let d = |i: usize| a[i] as f64 - b[i] as f64;
    d(1) * d(1) + d(0) * d(0) + d(2) * d(2)
}

/// 0x00DDF460 on xyz; w is carried through.
fn normalise_xyz(v: [f32; 4]) -> [f32; 4] {
    let n = crate::engine_math::normalize_or_copy(bevy::prelude::Vec3::new(v[0], v[1], v[2]));
    [n.x, n.y, n.z, v[3]]
}

/// `+0x940` kind of the long carried laser (0x00ACB780).
const LASER_LONG_KIND: u32 = 0xBD;
/// Class at `+0x24` of the `+0x8E8` owner that widens the carried laser (0x00ACB780).
const LASER_WIDE_CLASS: u32 = 0x20600;

/// Byte offset of the off-screen ray slot (`+0x1124`).
const RAY_1124: u32 = 0x1124;

/// Original: 0x00ACA650 (BehaviorPartsModel +0x44 cleanup)
pub fn parts_model_cleanup(e: &mut impl Ac2Engine, bodies_a0c: &mut [Handle; 16], proxy_7b0: &mut Handle) {
    for slot in bodies_a0c.iter_mut() {
        if *slot != 0 {
            e.free_body(*slot);
            *slot = 0;
        }
    }
    if *proxy_7b0 != 0 {
        e.destroy_proxy(*proxy_7b0);
        *proxy_7b0 = 0;
    }
    e.base_parts_cleanup();
    e.base_cleanup();
}

/// Bone lanes copied by the parts-model pose copies when `+0xA54` is set, as word indices
/// (byte offsets 0x60..0x6C, 0x90..0x9C, 0x70..0x7C, 0x50..0x5C, 0x80..0x8C in copy order).
const BONE_LANES: [usize; 20] = [
    0x18, 0x19, 0x1A, 0x1B, 0x24, 0x25, 0x26, 0x27, 0x1C, 0x1D, 0x1E, 0x1F, 0x14, 0x15, 0x16,
    0x17, 0x20, 0x21, 0x22, 0x23,
];
/// `+0x364` bit cleared by a non-zero attach state (0x00ACA990).
const HIDE_400000: u32 = 0x40_0000;

/// The `BehaviorPartsModel` fields used by the pose follow and the attach.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartsModel {
    /// The object's own transform block (`+0x10` matrix, `+0xA2` flags).
    pub frame: Frame,
    /// Bone frames at `+0x350` (stride 0xB0, count short `+0x358`) of the `+0x360` model,
    /// or of the object itself when `+0x360` is null.
    pub bones: Vec<Frame>,
    pub w364: u32,
    /// Pointer at `+0x370` (receives the attach state).
    pub ptr_370: Handle,
    pub process_a04: Handle,
    pub parent_a08: Handle,
    /// Bit 0: follow with the bones; bit 1: skip the bones.
    pub a4c: u8,
    /// Parent bone followed (`-1` = the parent object).
    pub a50: i32,
    /// Copy the bone lanes too.
    pub a54: u32,
    pub proxy_7b0: Handle,
    pub body_7b4: Handle,
    pub bodies_a0c: [Handle; 16],
}

/// The 0x40-byte matrix copy at `+0x10`.
fn copy_matrix(dst: &mut Frame, src: &Frame) {
    dst.w[4..20].copy_from_slice(&src.w[4..20]);
}

impl PartsModel {
    /// Matrix source: the `+0xA50` bone of the parent when set and found, else the parent.
    fn source(&self, e: &mut impl Ac2Engine) -> Frame {
        if self.a50 != -1 {
            if let Some(b) = e.bone_frame(self.parent_a08, self.a50) {
                return b;
            }
        }
        e.object_frame(self.parent_a08)
    }

    /// Each bone takes the matrix (flag 4) of the parent bone with its `+0xA0` index, and
    /// with `+0xA54` set also flag 2 and the [`BONE_LANES`].
    fn copy_bones(&mut self, e: &mut impl Ac2Engine) {
        for i in 0..self.bones.len() {
            let Some(src) = e.bone_frame(self.parent_a08, self.bones[i].bone as i32) else {
                // DEVIATION: 0x00ACA6B0 still copies the lanes from the null frame when
                // `+0xA54` is set; a bone that does not resolve is skipped here.
                continue;
            };
            let b = &mut self.bones[i];
            b.flags |= 4;
            copy_matrix(b, &src);
            if self.a54 != 0 {
                b.flags |= 2;
                for &w in &BONE_LANES {
                    b.w[w] = src.w[w];
                }
            }
        }
    }

    /// Original: 0x00ACA6B0 (BehaviorPartsModel pose follow)
    pub fn pose_follow(&mut self, e: &mut impl Ac2Engine) {
        if self.parent_a08 != 0 {
            self.frame.flags |= 4;
            let src = self.source(e);
            copy_matrix(&mut self.frame, &src);
            if self.a4c & 1 != 0 && self.a4c & 2 == 0 {
                self.copy_bones(e);
            }
        }
        e.pose_post();
        if self.proxy_7b0 != 0 {
            e.proxy_sync(self.proxy_7b0);
        }
        if self.body_7b4 != 0 {
            e.body_sync(self.body_7b4);
        }
        for &b in &self.bodies_a0c {
            if b != 0 {
                e.body_sync(b);
            }
        }
    }

    /// Original: 0x00ACA990 (BehaviorPartsModel attach to `follow` with `state`)
    pub fn attach(&mut self, e: &mut impl Ac2Engine, follow: Handle, state: u32) {
        if follow != 0 {
            let process = e.object_process(follow);
            e.set_parent_process(process);
        }
        if self.ptr_370 != 0 {
            if state != 0 {
                self.w364 &= !HIDE_400000;
            } else {
                self.w364 |= HIDE_400000;
            }
            e.write_u32(self.ptr_370, state);
        }
        self.parent_a08 = 0;
        self.process_a04 = e.parent_process();
        if self.process_a04 != 0 {
            self.parent_a08 = e.process_object(self.process_a04);
        }
        if follow != 0 {
            self.frame.flags |= 4;
            let src = self.source(e);
            copy_matrix(&mut self.frame, &src);
            self.copy_bones(e);
        }
        if self.proxy_7b0 != 0 {
            e.proxy_sync(self.proxy_7b0);
        }
    }
}

/// Original: 0x00ACA930 (BehaviorPartsModel +0x1B4: parent pose)
/// Returns `(+0xA04, +0xA08)`.
pub fn parts_model_parent_pose(e: &mut impl Ac2Engine, class_4b0: u32) -> (Handle, Handle) {
    let process = e.parent_process();
    let parent = if process != 0 { e.process_object(process) } else { 0 };
    if parent != 0 {
        e.parent_pose(parent, class_4b0);
    }
    (process, parent)
}

impl Bullet {
    /// Original: 0x00ACABD0 (BehaviorBulletBase +0x40 bullet init)
    pub fn init(&mut self, e: &mut impl Ac2Engine) -> bool {
        if !e.base_init() {
            return false;
        }
        e.register();
        self.sound_id_8e4 = 0xFFFF;
        self.word_8e8 = 0;
        e.refresh_ids();
        self.sound_908 = 0;
        self.sound_90c = 0;
        self.w1200 = 0;
        self.d90 = 1;
        self.d88 = 0;
        self.d8c = 0;
        e.caution_init();
        self.kind_930 = -1;
        e.motion_reset();
        self.fading_da4 = 0;
        self.ended_f10 = 0;
        self.volume_f14 = 0;
        e.set_update_lists(3);
        self.sounding_f24 = 1;
        self.f18 = 0;
        self.marker_f30 = 0;
        self.b80 = [0.0; 4];
        if !e.attack_init() {
            return false;
        }
        self.w1120 = -1;
        self.w1108 = 0;
        self.word_904 = 0;
        self.vec_8f0 = [0.0; 3];
        self.kind_930 = 0x3A;
        self.half_900 = 0xFFFF;
        e.refresh_ids();
        self.w1114 = 0;
        self.w111c = 0;
        self.w120c = 100;
        if matches!(self.class_4b0, 0x310A1 | 0x31011 | 0x31013) {
            e.knife_extra(self.model_4f0);
        }
        true
    }

    /// Original: 0x00ACAD60 (BehaviorBulletBase +0x4C update)
    pub fn update_4c(&mut self, e: &mut impl Ac2Engine) {
        e.base_update();
        if self.kind_930 != -1 {
            e.kind_step();
            if self.volume_f14 != 0 && e.volume_moved(self.volume_f14) {
                e.copy_volume_matrix(self.volume_f14);
            }
        }
    }

    /// Original: 0x00ACADB0 (hit volume kind 8, radius 0.1)
    pub fn hit_volume_kind8(&mut self, e: &mut impl Ac2Engine) {
        let room = e.room();
        let vol = e.create_volume(8, room, 0);
        if vol == 0 {
            return;
        }
        e.hit_mode(2, 0);
        e.vol_u32(vol, 0x380, 0);
        e.vol_bind(vol, self.model_4f0, -1);
        e.vol_f32(vol, 0x590, 0.1);
        e.vol_f32(vol, 0x580, QUARTER_TURN);
        e.vol_f32(vol, 0x584, 0.0);
        e.vol_f32(vol, 0x588, 0.0);
        // DEVIATION: the exe stores an uninitialised stack word to +0x58C;
        // it is left unwritten here.
        e.vol_add_list(vol, self.list_760);
        e.vol_commit(vol);
        e.vol_enable(vol);
        e.vol_u32(vol, 0x38C, 1);
    }

    /// Original: 0x00ACAE60 (bullet ended)
    pub fn ended(&self) -> u32 {
        if self.deleted_4e4 != 0 {
            1
        } else {
            self.ended_f10
        }
    }

    /// Original: 0x00ACB110 (sphere hit volume with a radius)
    pub fn sphere_volume(&mut self, e: &mut impl Ac2Engine, vol: Handle, matrix_940: u32, radius: f32, bone: i32) {
        e.vol_u32(vol, 0x380, matrix_940);
        e.vol_u32(vol, 0x38C, 1);
        e.vol_attach_room(vol, self.room_b9c);
        e.vol_bind(vol, self.model_4f0, bone);
        e.vol_f32(vol, 0x510, radius);
        e.vol_add_list(vol, self.list_760);
        e.vol_commit(vol);
        e.vol_u32(vol, 0x38C, 1);
        e.vol_enable(vol);
    }

    /// Original: 0x00ACB190 (sound / tracking marker)
    pub fn marker(&mut self, e: &mut impl Ac2Engine, a: f32, b: f32, bone: i32) {
        self.flag_6ec = 1;
        self.marker_f30 = e.create_marker(self.model_4f0, bone, a, b);
        if self.marker_f30 != 0 {
            e.marker_mode(self.marker_f30, 2);
        }
    }

    /// Original: 0x00ACB320 (bullet ray "Bullet")
    pub fn sweep(&mut self, e: &mut impl Ac2Engine, a: u32, b: u32, c: u32, group: u32) {
        e.bullet_ray(a, b, c, (group << 16) | 5);
    }

    /// Original: 0x00ACB780 (carried laser: attack volume kind 0xE)
    ///
    /// `w940` is the word at `+0x940` (kind 0xBD is the long beam), `pos_40` the four words
    /// at `+0x40`.
    pub fn setup_carried_laser(&mut self, e: &mut impl Ac2Engine, w940: u32, pos_40: [f32; 4]) {
        self.a34 = e.rand_range(0, 0x7FFF) as i16 as i32;
        let m = e.matrix_id();
        let vol = e.create_volume(0xE, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        e.hit_mode(2, 0);
        self.volume_f14 = vol;
        self.volume_870 = vol;
        e.vol_u32(vol, 0x380, w940);
        e.vol_u32(vol, 0x38C, 1);
        e.vol_attach_room(vol, self.room_b9c);
        e.vol_bind(vol, self.model_4f0, -1);
        let axis = if w940 == LASER_LONG_KIND {
            e.vol_f32(vol, 0x594, 20.0);
            self.w111c = 1;
            [0.0, 0.0, 10.0]
        } else {
            e.vol_f32(vol, 0x594, 2.2);
            [0.0; 3]
        };
        e.vol_axis(vol, axis);
        let wide = self.word_8e8 != 0 && e.obj_u32(self.word_8e8, 0x24) == LASER_WIDE_CLASS;
        e.vol_f32(vol, 0x590, if wide { 3.0 } else { 1.0 });
        for (i, v) in pos_40.iter().enumerate() {
            e.vol_f32(vol, 0x460 + 4 * i as u32, *v);
        }
        e.vol_f32(vol, 0x580, -QUARTER_TURN);
        e.vol_f32(vol, 0x584, 0.0);
        e.vol_f32(vol, 0x588, 0.0);
        // DEVIATION: 0x00ACB780 stores an uninitialised stack word at +0x58C; left unwritten.
        e.vol_add_list(vol, self.list_760);
        e.vol_commit(vol);
        e.vol_enable(vol);
    }

    /// Original: 0x00ACB360 (off-screen ray "BulletOutscreen")
    pub fn outscreen(&mut self, e: &mut impl Ac2Engine, a: u32, b: u32, c: u32, group: u32) {
        e.outscreen_ray(a, b, c, (group << 16) | 0x1F);
    }

    /// Original: 0x00ACB750 (kinds 0x11 / 0x29 second step)
    pub fn second_step_11(&mut self) {
        if self.deleted_4e4 == 0 && self.ended_f10 == 0 && self.pending_c00 != 0 {
            self.action_618 = 2;
        }
    }

    /// Effect-attr volume kind 2 (2.0, 0.5, -quarter turn, axis +Z) shared by
    /// 0x00ACBC40 and 0x00ACBD90.
    fn effect_attr_volume(&mut self, e: &mut impl Ac2Engine, attr: u32) {
        let vol = e.create_volume(2, self.room_b9c, 0);
        if vol == 0 {
            return;
        }
        e.vol_u32(vol, 0x380, 0);
        e.vol_bind(vol, self.model_4f0, -1);
        e.vol_f32(vol, 0x594, 2.0);
        e.vol_f32(vol, 0x590, 0.5);
        e.vol_f32(vol, 0x580, -QUARTER_TURN);
        e.vol_f32(vol, 0x584, 0.0);
        e.vol_f32(vol, 0x588, 0.0);
        // DEVIATION: +0x58C gets an uninitialised stack word in the exe; left unwritten.
        e.vol_axis(vol, [0.0, 0.0, 1.0]);
        e.vol_effect_attr(vol, attr);
        e.vol_commit(vol);
        e.vol_enable(vol);
    }

    /// Original: 0x00ACBBE0 (bullet setup: hit capsule kind 0xC, 1.0 x 0.1)
    pub fn setup_capsule_1(&mut self, e: &mut impl Ac2Engine) {
        let m = e.matrix_id();
        let vol = e.create_volume(0xC, self.room_b9c, m);
        if vol != 0 {
            e.hit_mode(2, 1);
            e.capsule_volume(vol, 1.0, 0.1, -1);
        }
    }

    /// Original: 0x00ACBE80 (RAY pod setup: hit capsule, effect-attr volume, marker 400)
    pub fn setup_pod(&mut self, e: &mut impl Ac2Engine) {
        e.hit_mode(0, 1);
        self.capsule_attr(e);
    }

    /// The kind-0xC 2.0 x 0.3 capsule, effect-attr volume and marker 400 shared
    /// by 0x00ACBC40 and 0x00ACBE80.
    fn capsule_attr(&mut self, e: &mut impl Ac2Engine) {
        let m = e.matrix_id();
        let vol = e.create_volume(0xC, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        self.volume_f14 = vol;
        e.hit_mode(2, 1);
        e.capsule_volume(vol, 2.0, 0.3, -1);
        let attr = e.effect_attr();
        self.effect_attr_volume(e, attr);
        self.marker(e, 400.0, 1.0, -1);
    }

    /// Original: 0x00ACBC40 (bullet setup unless kind 3)
    pub fn setup_capsule_attr(&mut self, e: &mut impl Ac2Engine) {
        if self.kind_930 == 3 {
            return;
        }
        self.capsule_attr(e);
    }

    /// Original: 0x00ACBD90 (bullet setup: effect-attr volume, marker 400)
    pub fn setup_attr(&mut self, e: &mut impl Ac2Engine) {
        e.hit_mode(0, 1);
        let attr = e.effect_attr();
        self.effect_attr_volume(e, attr);
        self.marker(e, 400.0, 1.0, -1);
    }

    /// Original: 0x00ACBFC0 (bullet setup: hit volume kind 1 with 0.1)
    pub fn setup_kind1(&mut self, e: &mut impl Ac2Engine, matrix_940: u32) {
        let m = e.matrix_id();
        let vol = e.create_volume_b(1, self.room_b9c, m);
        if vol == 0 {
            return;
        }
        self.volume_f14 = vol;
        e.hit_mode(2, 0);
        self.sphere_volume(e, vol, matrix_940, 0.1, -1);
    }

    /// Original: 0x00ACC070 (kinds 0x2D / 0x2E / 0x31 / 0x32 second step)
    pub fn second_step_2d(&mut self) {
        if self.pending_c00 != 0 && self.deleted_4e4 == 0 && self.ended_f10 == 0 {
            self.action_618 = 2;
        }
    }

    /// The two loop sounds stopped over their fade time (shared by
    /// 0x00ACC0A0 and 0x00ACC200).
    fn stop_loop_sounds(&mut self, e: &mut impl Ac2Engine) {
        let mut t = SOUND_FADE;
        if e.sound_fade_a(self.sound_id_8e4, &mut t) {
            e.sound_stop(self.sound_908, t);
        }
        let mut t = SOUND_FADE;
        if e.sound_fade_b(self.sound_id_8e4, &mut t) {
            e.sound_stop(self.sound_90c, t);
        }
        self.sound_908 = 0;
        self.sound_90c = 0;
    }

    fn clear_marker(&mut self, e: &mut impl Ac2Engine) {
        if self.marker_f30 != 0 {
            e.marker_clear(self.marker_f30);
        }
        self.marker_f30 = 0;
    }

    /// Original: 0x00ACC0A0 (bullet end)
    pub fn end(&mut self, e: &mut impl Ac2Engine) {
        e.hud_off(self.model_4f0);
        e.release_ray(RAY_1124);
        e.effects_stop(1.0);
        self.stop_loop_sounds(e);
        self.volume_f14 = 0;
        e.free_hit_lists();
        if self.proxy_7b0 != 0 {
            e.destroy_proxy(self.proxy_7b0);
            self.proxy_7b0 = 0;
        }
        if self.body_7b4 != 0 {
            e.free_body(self.body_7b4);
            self.body_7b4 = 0;
        }
        e.physics_handle(self.physics_8dc, true);
        self.physics_8dc = 0;
        e.physics_flush();
        self.clear_marker(e);
        e.detach();
    }

    /// Original: 0x00ACC200 (bullet silence)
    pub fn silence(&mut self, e: &mut impl Ac2Engine) {
        self.sounding_f24 = 0;
        e.hud_off(self.model_4f0);
        e.release_ray(RAY_1124);
        e.effects_stop(1.0);
        self.stop_loop_sounds(e);
        self.clear_marker(e);
    }

    /// Original: 0x00ACC2F0 (bullet fade out over `frames`)
    pub fn fade_out(&mut self, e: &mut impl Ac2Engine, frames: f32, keep: u32) {
        e.effects_stop(1.0);
        e.sound_stop(self.sound_90c, SOUND_FADE);
        e.hud_off(self.model_4f0);
        self.volume_f14 = 0;
        e.free_hit_lists();
        e.release_ray(RAY_1124);
        self.fade_frames_d98 = frames;
        self.fading_da4 = 1;
        self.alpha_d9c = 1.0;
        self.keep_da8 = keep;
        if keep == 0 {
            e.hide();
        }
        // x87: the step is 1/frames, replaced by 0.01 only when 0.01 > step
        // (a NaN step is kept).
        let step = 1.0 / self.fade_frames_d98;
        self.step_da0 = if FADE_STEP_MIN > step { FADE_STEP_MIN } else { step };
        if self.proxy_7b0 != 0 && e.proxy_in_world(self.proxy_7b0) {
            e.proxy_remove(self.proxy_7b0);
        }
        if self.proxy_7b0 != 0 {
            e.destroy_proxy(self.proxy_7b0);
            self.proxy_7b0 = 0;
        }
        if self.body_7b4 != 0 {
            e.free_body(self.body_7b4);
            self.body_7b4 = 0;
        }
        e.physics_handle(self.physics_8dc, false);
        e.physics_flush();
        self.clear_marker(e);
    }

    /// Original: 0x00ACD060 (bullet kind setup: random `+0xA34`, effect-attr kind 0xE)
    pub fn setup_kind_e(&mut self, e: &mut impl Ac2Engine) {
        // The exe stores the result as a short and reads it back sign-extended.
        self.a34 = e.rand_range(0, 0x7FFF) as i16 as i32;
        let m = e.matrix_id();
        let vol = e.create_volume(0xE, self.room_b9c, m);
        if vol != 0 {
            e.hit_mode(2, 0);
            e.capsule_volume(vol, self.size_b90, 0.1, -1);
        }
    }

    /// Original: 0x00ACC6E0 (carried beam follow: ray to the beam end, hit effect,
    /// carrier bone matrix, `+0x870` volume ends, yaw and direction)
    pub fn follow_carrier(&mut self, e: &mut impl Ac2Engine) {
        if self.w1200 == 0 {
            return;
        }
        let Some(start) = e.beam_start() else { return };
        let Some(mut end) = e.beam_end() else { return };
        match e.beam_ray(start, end, (self.room_b9c << 16) | 3) {
            None => e.beam_clear(),
            Some(hit) => {
                e.beam_hit(hit.pos);
                end = hit.pos;
                if self.d80 <= 0.0 {
                    e.beam_attr(&hit, self.sound_id_8e4);
                    self.d80 = BEAM_HIT_COOLDOWN;
                }
            }
        }
        let parent = e.parent_process();
        if parent != 0 {
            let obj = e.process_object(parent);
            if let Some(f) = e.bone_frame(obj, self.bone_1208) {
                self.matrix_10.copy_from_slice(&f.w[4..20]);
            }
        }
        if self.volume_870 != 0 {
            let span = sq3(start, end).sqrt();
            if span < BEAM_MIN_SPAN as f64 {
                end[1] += BEAM_MIN_SPAN;
            }
            let mut d = [end[0] - start[0], end[1] - start[1], end[2] - start[2], end[3] - start[3]];
            let l2 = d[2] * d[2] + d[0] * d[0] + d[1] * d[1];
            // x87: normalised only when l2 > 0 (also on NaN); else warn and (0,1,0).
            if !(l2 < 0.0 || l2 == 0.0) {
                d = normalise_xyz(d);
            } else {
                e.warn(WARN_DEGENERATE);
                d[0] = 0.0;
                d[1] = 1.0;
                d[2] = 0.0;
            }
            let p = [
                d[0] * BEAM_REACH + end[0],
                d[1] * BEAM_REACH + end[1],
                d[2] * BEAM_REACH + end[2],
                d[3] * BEAM_REACH + end[3],
            ];
            if self.w111c == 0 {
                e.beam_volume(self.volume_870, start, p);
            }
        }
        let dx = end[0] as f64 - start[0] as f64;
        let dy = end[1] as f64 - start[1] as f64;
        let dz = end[2] as f64 - start[2] as f64;
        self.yaw_970 = dx.atan2(dz) as f32;
        let v = [dx as f32, dy as f32, dz as f32, end[3] - start[3]];
        let l2 = dz * dz + dy * dy + dx * dx;
        if !(l2 < 0.0 || l2 == 0.0) {
            self.dir_960 = normalise_xyz(v);
        } else {
            e.warn(WARN_DEGENERATE);
            // +0x96C is left as it was.
            self.dir_960[0] = 0.0;
            self.dir_960[1] = 1.0;
            self.dir_960[2] = 0.0;
        }
        self.f1c = 1;
        let dt = e.frame_time();
        if self.d80 > 0.0 {
            self.d80 = (self.d80 as f64 - dt as f64) as f32;
        }
    }

    /// Original: 0x00ACFCB0 (BehaviorBulletBase +0x48 update)
    pub fn update_48(&mut self, e: &mut impl Ac2Engine) {
        self.speed_f20 = e.object_speed();
        e.pre_update();
        if self.fading_da4 == 0 {
            if self.kind_930 != -1 {
                if self.stepped_c04 == 0 {
                    e.kind_first_step();
                    return;
                }
                if self.second_c08 != 0 {
                    self.silence(e);
                }
                self.second_c08 = 1;
            }
        } else {
            // x87: `0 > frames` (or NaN) skips the countdown.
            if self.fade_frames_d98 >= 0.0 {
                self.fade_frames_d98 -= e.frame_time();
            }
            if self.keep_da8 != 0 {
                self.alpha_d9c -= self.step_da0;
                if self.alpha_d9c <= 0.0 {
                    self.alpha_d9c = 0.0;
                }
                let a = self.alpha_d9c;
                for m in self.mesh_alpha.iter_mut() {
                    *m = a;
                }
            }
            if self.fade_frames_d98 < 0.0 {
                self.end(e);
                self.fading_da4 = 0;
            }
            if self.physics_8dc != 0 {
                e.physics_sync(self.physics_8dc);
            }
        }
    }

    /// Original: 0x00ACFB40 (BehaviorBulletBase / Pl1500Knife +0x44 cleanup)
    pub fn cleanup(&mut self, e: &mut impl Ac2Engine, ops: &mut impl BulletCleanupOps, buf: &mut Buffer67c) {
        ops.effect_controller_fade();
        e.release_ray(RAY_1124);
        e.release_ray(0x1128);
        self.sound_908 = 0;
        self.sound_90c = 0;
        ops.sound_set_release();
        buf.clear(|p| ops.free_buffer(p));
        ops.hit_record_release();
        self.volume_f14 = 0;
        e.free_hit_lists();
        if self.proxy_7b0 != 0 {
            e.proxy_remove(self.proxy_7b0);
        }
        if self.proxy_7b0 != 0 {
            e.destroy_proxy(self.proxy_7b0);
            self.proxy_7b0 = 0;
        }
        if self.body_7b4 != 0 {
            e.free_body(self.body_7b4);
            self.body_7b4 = 0;
        }
        e.physics_handle(self.physics_8dc, true);
        self.physics_8dc = 0;
        e.physics_flush();
        self.marker_f30 = 0;
        ops.phantoms_release();
        e.base_parts_cleanup();
        if self.w1114 != 0 {
            e.detach();
        }
        self.w1114 = 0;
        ops.caution_release();
        e.base_cleanup();
    }
}

/// Calls of 0x00ACFB40 beyond [`Ac2Engine`].
pub trait BulletCleanupOps {
    /// `+0xDB0` vfunc +8(1.0, 0, 0).
    fn effect_controller_fade(&mut self);
    /// `+0x1130` vfunc +4.
    fn sound_set_release(&mut self);
    /// 0x00DD48D0(ptr, 0).
    fn free_buffer(&mut self, ptr: Handle);
    /// `+0xE60` vfunc +4.
    fn hit_record_release(&mut self);
    /// 0x00900CA0 twice.
    fn phantoms_release(&mut self);
    /// 0x00CD4630(this).
    fn caution_release(&mut self);
}

/// The buffer at `+0x67C..+0x688` (data, capacity, length, owned).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Buffer67c {
    pub data: Handle,
    pub cap_680: u32,
    pub len_684: u32,
    pub owned_688: u32,
}

impl Buffer67c {
    /// Clear shared by 0x00ACEC90 and 0x00ACFB40.
    pub fn clear(&mut self, mut free: impl FnMut(Handle)) {
        if self.data != 0 {
            self.len_684 = 0;
            if self.owned_688 != 0 {
                free(self.data);
                self.owned_688 = 0;
            }
            self.data = 0;
            self.cap_680 = 0;
        }
    }
}

/// Original: 0x00ACCEF0 (BehaviorBulletBase +4 class info)
pub fn bullet_class_info() -> u32 {
    BULLET_CLASS_INFO
}

/// Original: 0x00ACCF00 (BehaviorBulletBase destructor)
/// `parts` runs 0x009CF300, 0x00905CE0 ×2, 0x00EAA9B0 ×2, 0x00A60400 and
/// 0x00AA3690 in order; `free` is 0x00DD4920 when bit 0 of `flags` is set.
pub fn bullet_destroy(flags: u8, mut parts: impl FnMut(u32), free: impl FnOnce()) {
    for addr in [0x009C_F300, 0x0090_5CE0, 0x0090_5CE0, 0x00EA_A9B0, 0x00EA_A9B0, 0x00A6_0400, 0x00AA_3690] {
        parts(addr);
    }
    if flags & 1 != 0 {
        free();
    }
}

/// Words of the attack description record copied by 0x00ACAE80.
pub type AttackRecord = [u32; 0x50];
/// Words of the launch record copied by 0x00ACD520.
pub type LaunchRecord = [u32; 0xC5];

/// Original: 0x00ACAE80 (copy a bullet description record)
/// Words 1..3 are not copied; words 4..0x43 are the 0x0043E160 block.
pub fn copy_attack_record(dst: &mut AttackRecord, src: &AttackRecord) {
    dst[0] = src[0];
    dst[4..0x44].copy_from_slice(&src[4..0x44]);
    dst[0x44..0x50].copy_from_slice(&src[0x44..0x50]);
}

/// Original: 0x00ACD520 (copy a bullet launch record)
/// Words 2, 3, 0x46, 0x47, 0x66, 0x67 and 0xB9..0xBB are not copied; word
/// 0x5E is copied only in its low three bytes.
pub fn copy_launch_record(dst: &mut LaunchRecord, src: &LaunchRecord) {
    dst[0] = src[0];
    dst[1] = src[1];
    dst[4..0x44].copy_from_slice(&src[4..0x44]);
    dst[0x44] = src[0x44];
    dst[0x45] = src[0x45];
    dst[0x48..0x5E].copy_from_slice(&src[0x48..0x5E]);
    // u16 at byte 0x178 and the byte at 0x17A; byte 0x17B is left alone.
    dst[0x5E] = (dst[0x5E] & 0xFF00_0000) | (src[0x5E] & 0x00FF_FFFF);
    dst[0x60..0x66].copy_from_slice(&src[0x60..0x66]);
    let mut sub = [0u32; 0x50];
    sub.copy_from_slice(&dst[0x68..0xB8]);
    let mut from = [0u32; 0x50];
    from.copy_from_slice(&src[0x68..0xB8]);
    copy_attack_record(&mut sub, &from);
    dst[0x68..0xB8].copy_from_slice(&sub);
    dst[0xB8] = src[0xB8];
    dst[0xBC..0xC5].copy_from_slice(&src[0xBC..0xC5]);
}

/// Original: 0x00ACDC90 (create a BehaviorEmBody for a process)
/// `parent_840_844` reads `+0x840 / +0x844` of the current object (0x00A7C8A0)
/// after the spawn; `set_840_844` writes them to the new body.
pub fn create_em_body(
    e: &mut impl Ac2Engine,
    owner: Handle,
    a: u32,
    b: u32,
    c: u32,
    parent_840_844: impl FnOnce() -> Option<(u32, u32)>,
    set_840_844: impl FnOnce(Handle, u32, u32),
) -> Handle {
    if owner == 0 {
        return 0;
    }
    let obj = e.spawn(a, b, c);
    if obj == 0 || !e.is_class(obj, EM_BODY_CLASS) {
        return 0;
    }
    e.adopt(obj, owner);
    if let Some((w840, w844)) = parent_840_844() {
        set_840_844(obj, w840, w844);
    }
    obj
}

/// Process name the bullet spawn uses (`DAT_016A0274`).
pub const BULLET_PROCESS_NAME: u32 = 0x016A_0274;

/// Spawn a bullet for `owner` from a description: the process
/// `0x00A82090(DAT_016A0274, desc +4, record)` with the record's position
/// words from the description's `+0x120..+0x128` (`create(key)`); its object
/// (`0x00A7C8A0`) must be a `BehaviorBulletBase` (`bullet`, class
/// [`BULLET_CLASS_INFO`]); then the bullet's `+0x8E8` = `owner` and
/// `0x00ACAF30(owner, bone, desc)` (`init`). A process whose object is
/// missing or of another class is released (`0x00A805F0`, `release`).
///
/// Original: 0x00AD09E0
pub fn spawn_bullet(
    owner: Handle,
    desc_key: u32,
    create: impl FnOnce(u32) -> bool,
    bullet: impl FnOnce() -> Option<Handle>,
    mut set_owner_8e8: impl FnMut(Handle, Handle),
    init: impl FnOnce(Handle),
    release: impl FnOnce(),
) -> Handle {
    if !create(desc_key) {
        return 0;
    }
    match bullet() {
        Some(obj) if obj != 0 => {
            set_owner_8e8(obj, owner);
            init(obj);
            obj
        }
        _ => {
            release();
            0
        }
    }
}

/// Bullet kind `0x37` update (the carried laser): on the first frame
/// (`+0x618` 0) bit 2 of `+0xA2` is set, `+0x618` = 1 and the setup
/// `0x00ACB780` runs (`setup`); every frame then `0x00ACC6E0` (`tick`).
///
/// Original: 0x00AD1950
pub fn laser_bullet_update(state_618: &mut u32, flags_a2: &mut u16, setup: impl FnOnce(), tick: impl FnOnce()) {
    if *state_618 == 0 {
        *flags_a2 |= 4;
        *state_618 = 1;
        setup();
    }
    tick();
}

/// Original: 0x00ACDEA0 (the parent as BehaviorEmBase, or 0)
pub fn parent_em_base(e: &mut impl Ac2Engine) -> Handle {
    let process = e.parent_process();
    if process == 0 || e.process_object(process) == 0 || !e.process_alive(process) {
        return 0;
    }
    let obj = e.process_object(process);
    if obj != 0 && e.is_class(obj, EM_BASE_CLASS) {
        obj
    } else {
        0
    }
}

/// Original: 0x00ACE300 / 0x00ACE350 / 0x00ACE3A0 / 0x00ACE3F0 (delete once)
/// `copy` picks the warning string (0..=3).
pub fn delete_once(e: &mut impl Ac2Engine, deleting_61c: &mut u32, process_4f0: Handle, copy: usize) {
    if *deleting_61c != 0 {
        return;
    }
    *deleting_61c = 1;
    if !e.unlink(process_4f0) {
        e.warn(DELETE_ONCE_WARNINGS[copy]);
    }
    e.delete();
}

/// Original: 0x00ACE6C0 (BehaviorEmBase +0x20 hide)
pub fn em_hide(e: &mut impl Ac2Engine) {
    e.base_visible(false);
    e.draw_flags(false);
    let body = e.body_object();
    if body != 0 {
        e.body_visible(body, false);
    }
}

/// Original: 0x00ACE700 (BehaviorEmBase +0x1C show)
pub fn em_show(e: &mut impl Ac2Engine) {
    e.base_visible(true);
    e.draw_flags(true);
    let body = e.body_object();
    if body != 0 {
        e.body_visible(body, true);
    }
}

/// `BehaviorEmBase` fields touched here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmBase {
    /// Position (`+0x50..+0x5C`, w included).
    pub pos_50: [f32; 4],
    pub speed_910: f32,
    /// Split into a body (`+0xA50`).
    pub split_a50: u32,
    /// Owns a body object (`+0xA58`).
    pub has_body_a58: u32,
    /// Push velocity (`+0x980..+0x98C`).
    pub push_980: [f32; 4],
    pub flags_4c0: u32,
    pub word_51c: u32,
    pub process_4f0: Handle,
    pub buffer_67c: Buffer67c,
    /// Debris owner id (`+0x83C`, copied from `+0x51C`).
    pub owner_83c: u32,
    /// Debris kind words taken from the parent `BehaviorEmBase`
    /// (`+0xBFC`, `+0xC00`, `+0xC04`).
    pub debris_bfc: [u32; 3],
}

/// Global pause bit of DAT_01BEA070 tested by 0x00ACED80.
pub const PAUSE_BIT: u32 = 0x2000_0000;

impl EmBase {
    /// Original: 0x00ACED80 (BehaviorEmBase +0x4C update)
    pub fn update(&mut self, e: &mut impl Ac2Engine, global_01bea070: u32) {
        if self.has_body_a58 != 0 && e.body_object() == 0 {
            e.delete();
            return;
        }
        if global_01bea070 & PAUSE_BIT != 0 {
            return;
        }
        self.speed_910 = e.object_speed();
        e.em_pre();
        e.base_update();
        for i in 0..4 {
            self.pos_50[i] += self.push_980[i];
        }
        let k = e.push_decay();
        for p in self.push_980.iter_mut() {
            *p *= k;
        }
        e.sync_matrix();
        if e.motion_flag(7) {
            e.motion_reset();
        }
        if e.motion_flag(0x27) {
            e.camera_reset();
        }
    }

    /// Original: 0x00ACEC90 (BehaviorEmBase +0x44 cleanup)
    /// `ops` runs the calls in exe order by address.
    pub fn cleanup(&mut self, e: &mut impl Ac2Engine, mut ops: impl FnMut(u32), has_764: bool, d80: &mut Handle) {
        ops(0x00DD_7270);
        ops(0x00A9_2A90);
        if e.parent_process() != 0 {
            e.detach();
            e.refresh_ids();
        }
        self.buffer_67c.clear(|_| ops(0x00DD_48D0));
        e.free_hit_lists();
        ops(0x00A9_44D0);
        if has_764 {
            ops(0x008E_3C10);
            ops(0x008E_1C60);
        }
        e.base_parts_cleanup();
        e.release_ray(0xA5C);
        e.release_ray(0xA60);
        if *d80 != 0 {
            ops(0x00DD_4940);
            *d80 = 0;
        }
        e.base_cleanup();
    }

    /// Debris child init (`BehaviorEmBase` vfunc +0x334): the owner pair
    /// (`0x00A7C7F0` → `0x00A7C960`) and the room (`0x009F8B40` →
    /// `0x009F8AE0`) through `ops`, the child's `+0x51C` and this object's
    /// `+0x83C` from `+0x51C`, the debris add `0x00942E00` with `+0xA50`
    /// (`add`), then the parent `BehaviorEmBase` (`0x00ACDEA0`, looked up
    /// twice; `parent` gives its `+0xBFC`, `+0xC00`, `+0xC04`): the first two
    /// words, then the third; `+0xC04` ≠ 0 runs `0x0093E3F0(+0x83C)`
    /// (`kind_c04`).
    ///
    /// Original: 0x00ACEB90
    pub fn debris_child_init(
        &mut self,
        mut ops: impl FnMut(u32),
        child_51c: &mut u32,
        mut add: impl FnMut(u32),
        mut parent: impl FnMut() -> Option<[u32; 3]>,
        mut kind_c04: impl FnMut(u32),
    ) {
        ops(0x00A7_C960);
        ops(0x009F_8AE0);
        *child_51c = self.word_51c;
        self.owner_83c = self.word_51c;
        add(self.split_a50);
        if let Some(p) = parent() {
            self.debris_bfc[0] = p[0];
            self.debris_bfc[1] = p[1];
        }
        if let Some(p) = parent() {
            self.debris_bfc[2] = p[2];
        }
        if self.debris_bfc[2] != 0 {
            kind_c04(self.owner_83c);
        }
    }

    /// Original: 0x00ACF600 (split into a BehaviorEmBody)
    /// `no_shadow` is `+0x330 == 0 || (+0x330)+0xCC == 0`; `create` is 0x00ACDC90.
    pub fn split(
        &mut self,
        e: &mut impl Ac2Engine,
        no_shadow: bool,
        create: impl FnOnce(&mut Self) -> Handle,
        mut set_body_51c_83c: impl FnMut(Handle, u32),
    ) -> Handle {
        e.refresh_ids();
        if self.flags_4c0 & 2 == 0 || !no_shadow {
            return 0;
        }
        e.name_init();
        let obj = create(self);
        if obj != 0 {
            self.has_body_a58 = 1;
            e.register();
            e.adopt(obj, self.process_4f0);
            self.split_a50 = 1;
            set_body_51c_83c(obj, self.word_51c);
        }
        obj
    }
}

/// Original: 0x00ACF0B0 (bit 4 of `+0x4C0` of a process)
pub fn process_flag_bit4(process: Handle, flags_4c0: impl FnOnce(Handle) -> Option<u32>) -> u32 {
    if process == 0 {
        return 0;
    }
    match flags_4c0(process) {
        Some(f) => (f as u8 >> 4) as u32 & 1,
        None => 0,
    }
}

/// Original: 0x00ACF150 (BehaviorEmBase +0x1AC hit effect on the body or this)
pub fn em_hit_effect(e: &mut impl Ac2Engine, a: u32, b: u32, c: u32, d: u32, target: Handle) {
    let body = e.body_object();
    let target = if body != 0 { e.body_object() } else { target };
    e.hit_effect(a, b, c, d, target);
}

/// Original: 0x00ACF190 (BehaviorEmBase +0x1A8 hit effect by attribute)
pub fn em_hit_effect_attr(e: &mut impl Ac2Engine, a: u32, b: u32, target: Handle) {
    let body = e.body_object();
    let target = if body != 0 { e.body_object() } else { target };
    e.hit_effect_attr(a, b, target);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Rec {
        log: Vec<String>,
        frame: f32,
        body: Handle,
        unlink_ok: bool,
        bone: Option<Frame>,
        parent: Frame,
        class24: u32,
        vol: Handle,
        vols: Vec<(u32, u32)>,
        beam_s: Option<[f32; 4]>,
        beam_e: Option<[f32; 4]>,
        hit: Option<BeamHit>,
        parent_p: Handle,
    }

    impl Ac2Engine for Rec {
        fn free_body(&mut self, b: Handle) { self.log.push(format!("free_body {b}")); }
        fn destroy_proxy(&mut self, p: Handle) { self.log.push(format!("destroy_proxy {p}")); }
        fn proxy_in_world(&mut self, _: Handle) -> bool { true }
        fn proxy_remove(&mut self, _: Handle) { self.log.push("proxy_remove".into()); }
        fn base_parts_cleanup(&mut self) { self.log.push("parts".into()); }
        fn base_cleanup(&mut self) { self.log.push("base".into()); }
        fn parent_process(&mut self) -> Handle { self.parent_p }
        fn process_object(&mut self, _: Handle) -> Handle { 0 }
        fn process_alive(&mut self, _: Handle) -> bool { false }
        fn is_class(&mut self, _: Handle, _: u32) -> bool { false }
        fn parent_pose(&mut self, _: Handle, _: u32) {}
        fn base_init(&mut self) -> bool { true }
        fn register(&mut self) {}
        fn refresh_ids(&mut self) {}
        fn caution_init(&mut self) {}
        fn motion_reset(&mut self) {}
        fn set_update_lists(&mut self, _: u32) {}
        fn attack_init(&mut self) -> bool { true }
        fn knife_extra(&mut self, _: Handle) { self.log.push("knife".into()); }
        fn base_update(&mut self) {}
        fn kind_step(&mut self) {}
        fn kind_first_step(&mut self) { self.log.push("first".into()); }
        fn copy_volume_matrix(&mut self, _: Handle) {}
        fn volume_moved(&mut self, _: Handle) -> bool { false }
        fn room(&mut self) -> u32 { 0 }
        fn matrix_id(&mut self) -> u32 { 0 }
        fn create_volume(&mut self, _: u32, _: u32, _: u32) -> Handle { self.vol }
        fn create_volume_b(&mut self, _: u32, _: u32, _: u32) -> Handle { 0 }
        fn vol_u32(&mut self, _: Handle, _: u32, _: u32) {}
        fn vol_f32(&mut self, v: Handle, off: u32, x: f32) {
            if v != 0 {
                self.vols.push((off, x.to_bits()));
            }
        }
        fn vol_attach_room(&mut self, _: Handle, _: u32) {}
        fn hit_mode(&mut self, _: u32, _: u32) {}
        fn vol_bind(&mut self, _: Handle, _: Handle, _: i32) {}
        fn vol_axis(&mut self, _: Handle, _: [f32; 3]) {}
        fn vol_add_list(&mut self, _: Handle, _: u32) {}
        fn vol_effect_attr(&mut self, _: Handle, _: u32) {}
        fn vol_commit(&mut self, _: Handle) {}
        fn vol_enable(&mut self, _: Handle) {}
        fn effect_attr(&mut self) -> u32 { 0 }
        fn capsule_volume(&mut self, _: Handle, _: f32, _: f32, _: i32) {}
        fn create_marker(&mut self, _: Handle, _: i32, _: f32, _: f32) -> Handle { 0 }
        fn marker_mode(&mut self, _: Handle, _: u8) {}
        fn marker_clear(&mut self, _: Handle) {}
        fn outscreen_ray(&mut self, _: u32, _: u32, _: u32, f: u32) { self.log.push(format!("ray {f:#x}")); }
        fn rand_range(&mut self, _: i32, _: i32) -> i32 { 0 }
        fn hud_off(&mut self, _: Handle) {}
        fn release_ray(&mut self, _: u32) {}
        fn effects_stop(&mut self, _: f32) {}
        fn sound_fade_a(&mut self, _: u32, t: &mut f32) -> bool { *t = 1.5; true }
        fn sound_fade_b(&mut self, _: u32, _: &mut f32) -> bool { false }
        fn sound_stop(&mut self, s: Handle, t: f32) { self.log.push(format!("stop {s} {t}")); }
        fn free_hit_lists(&mut self) {}
        fn physics_handle(&mut self, _: Handle, _: bool) {}
        fn physics_flush(&mut self) {}
        fn detach(&mut self) { self.log.push("detach".into()); }
        fn hide(&mut self) { self.log.push("hide".into()); }
        fn frame_time(&mut self) -> f32 { self.frame }
        fn object_speed(&mut self) -> f32 { 1.0 }
        fn pre_update(&mut self) {}
        fn physics_sync(&mut self, _: Handle) {}
        fn delete(&mut self) { self.log.push("delete".into()); }
        fn unlink(&mut self, _: Handle) -> bool { self.unlink_ok }
        fn warn(&mut self, m: u32) { self.log.push(format!("warn {m:#x}")); }
        fn body_object(&mut self) -> Handle { self.body }
        fn base_visible(&mut self, _: bool) {}
        fn draw_flags(&mut self, _: bool) {}
        fn body_visible(&mut self, b: Handle, on: bool) { self.log.push(format!("body {b} {on}")); }
        fn hit_effect(&mut self, _: u32, _: u32, _: u32, _: u32, t: Handle) { self.log.push(format!("hit {t}")); }
        fn hit_effect_attr(&mut self, _: u32, _: u32, t: Handle) { self.log.push(format!("hita {t}")); }
        fn em_pre(&mut self) {}
        fn push_decay(&mut self) -> f32 { 0.5 }
        fn sync_matrix(&mut self) {}
        fn motion_flag(&mut self, _: u32) -> bool { false }
        fn camera_reset(&mut self) {}
        fn spawn(&mut self, _: u32, _: u32, _: u32) -> Handle { 0 }
        fn adopt(&mut self, _: Handle, _: Handle) {}
        fn name_init(&mut self) {}
        fn bone_frame(&mut self, _: Handle, bone: i32) -> Option<Frame> {
            self.log.push(format!("bone {bone}"));
            self.bone.clone().filter(|_| bone != 9)
        }
        fn object_frame(&mut self, _: Handle) -> Frame { self.parent.clone() }
        fn pose_post(&mut self) { self.log.push("post".into()); }
        fn proxy_sync(&mut self, p: Handle) { self.log.push(format!("proxy {p}")); }
        fn body_sync(&mut self, b: Handle) { self.log.push(format!("sync {b}")); }
        fn object_process(&mut self, o: Handle) -> u32 { o + 100 }
        fn set_parent_process(&mut self, p: u32) { self.log.push(format!("setp {p}")); }
        fn write_u32(&mut self, p: Handle, v: u32) { self.log.push(format!("w {p} {v}")); }
        fn obj_u32(&mut self, _: Handle, _: u32) -> u32 { self.class24 }
        fn bullet_ray(&mut self, _: u32, _: u32, _: u32, f: u32) {
            self.log.push(format!("bray {f:#x}"));
        }
        fn beam_start(&mut self) -> Option<[f32; 4]> { self.beam_s }
        fn beam_end(&mut self) -> Option<[f32; 4]> { self.beam_e }
        fn beam_ray(&mut self, _: [f32; 4], _: [f32; 4], f: u32) -> Option<BeamHit> {
            self.log.push(format!("bmray {f:#x}"));
            self.hit
        }
        fn beam_clear(&mut self) { self.log.push("bmclear".into()); }
        fn beam_hit(&mut self, p: [f32; 4]) { self.log.push(format!("bmhit {:?}", p)); }
        fn beam_attr(&mut self, h: &BeamHit, id: u32) {
            self.log.push(format!("bmattr {} {id:#x}", h.obj));
        }
        fn beam_volume(&mut self, v: Handle, _: [f32; 4], p: [f32; 4]) {
            self.log.push(format!("bmvol {v} {:?}", p));
        }
    }

    #[test]
    fn capsule_1_and_pod_setup() {
        let mut e = Rec { vol: 7, ..Default::default() };
        let mut b = Bullet::default();
        b.setup_capsule_1(&mut e);
        assert_eq!(b.volume_f14, 0);
        let mut e = Rec { vol: 7, ..Default::default() };
        b.setup_pod(&mut e);
        assert_eq!(b.volume_f14, 7);
        let mut e = Rec { vol: 0, ..Default::default() };
        let mut b = Bullet::default();
        b.setup_pod(&mut e);
        assert_eq!(b.volume_f14, 0);
        assert_eq!(b.marker_f30, 0);
    }

    #[test]
    fn kind_e_sign_extends() {
        let mut e = Rec::default();
        let mut b = Bullet::default();
        b.setup_kind_e(&mut e);
        assert!(b.a34 >= -0x8000 && b.a34 <= 0x7FFF);
    }

    #[test]
    fn follow_carrier_hit_and_miss() {
        let mut b = Bullet { w1200: 1, volume_870: 5, room_b9c: 2, sound_id_8e4: 0x12, ..Default::default() };
        let mut e = Rec { beam_s: Some([0.0; 4]), beam_e: Some([0.0, 0.0, 10.0, 0.0]), frame: 1.0, ..Default::default() };
        b.follow_carrier(&mut e);
        assert!(e.log.contains(&"bmray 0x20003".to_string()));
        assert!(e.log.contains(&"bmclear".to_string()));
        assert!(e.log.iter().any(|l| l.starts_with("bmvol 5 [0.0, 0.0, 11.2")));
        assert_eq!(b.dir_960[..3], [0.0, 0.0, 1.0]);
        assert_eq!(b.yaw_970, 0.0);
        assert_eq!(b.f1c, 1);
        // A short hit span is raised by 2 and gets the hit effect once.
        let hit = BeamHit { pos: [1.0, 0.0, 0.0, 0.0], normal: [0.0; 4], obj: 9 };
        let mut e = Rec { beam_s: Some([0.0; 4]), beam_e: Some([0.0, 0.0, 10.0, 0.0]), hit: Some(hit), frame: 1.0, ..Default::default() };
        b.follow_carrier(&mut e);
        assert!(e.log.contains(&"bmattr 9 0x12".to_string()));
        assert_eq!(b.d80, 2.0);
        assert!((b.yaw_970 - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let mut e2 = Rec { beam_s: Some([0.0; 4]), beam_e: Some([0.0; 4]), hit: Some(hit), frame: 1.0, ..Default::default() };
        b.follow_carrier(&mut e2);
        assert!(!e2.log.iter().any(|l| l.starts_with("bmattr")));
        assert_eq!(b.d80, 1.0);
        // Missing end: nothing happens.
        let mut b = Bullet { w1200: 1, ..Default::default() };
        let mut e = Rec { beam_s: Some([0.0; 4]), ..Default::default() };
        b.follow_carrier(&mut e);
        assert_eq!(b.f1c, 0);
    }

    #[test]
    fn ended_and_second_steps() {
        let mut b = Bullet { ended_f10: 0, pending_c00: 1, ..Default::default() };
        assert_eq!(b.ended(), 0);
        b.second_step_11();
        assert_eq!(b.action_618, 2);
        b.action_618 = 0;
        b.deleted_4e4 = 1;
        assert_eq!(b.ended(), 1);
        b.second_step_2d();
        assert_eq!(b.action_618, 0);
    }

    #[test]
    fn fade_step_floor_and_countdown() {
        let mut e = Rec { frame: 1.0, ..Default::default() };
        let mut b = Bullet { mesh_alpha: vec![1.0; 3], ..Default::default() };
        b.fade_out(&mut e, 400.0, 1);
        assert_eq!(b.step_da0, FADE_STEP_MIN);
        b.fade_out(&mut e, 4.0, 1);
        assert_eq!(b.step_da0, 0.25);
        for _ in 0..4 {
            b.update_48(&mut e);
        }
        assert_eq!(b.alpha_d9c, 0.0);
        assert!(b.mesh_alpha.iter().all(|&a| a == 0.0));
        assert_eq!(b.fading_da4, 1);
        b.update_48(&mut e);
        assert_eq!(b.fading_da4, 0, "frames went below zero: ended");
    }

    #[test]
    fn loop_sounds_use_fade_time() {
        let mut e = Rec::default();
        let mut b = Bullet { sound_908: 7, sound_90c: 8, ..Default::default() };
        b.silence(&mut e);
        assert_eq!(e.log, vec!["stop 7 1.5".to_string()]);
        assert_eq!((b.sound_908, b.sound_90c), (0, 0));
    }

    #[test]
    fn init_knife_classes() {
        let mut e = Rec::default();
        let mut b = Bullet { class_4b0: 0x31011, ..Default::default() };
        assert!(b.init(&mut e));
        assert_eq!(b.kind_930, 0x3A);
        assert_eq!(b.half_900, 0xFFFF);
        assert_eq!(b.w120c, 100);
        assert_eq!(e.log, vec!["knife".to_string()]);
    }

    #[test]
    fn delete_once_warns_when_unlinked_fails() {
        let mut e = Rec::default();
        let mut flag = 0;
        delete_once(&mut e, &mut flag, 1, 2);
        delete_once(&mut e, &mut flag, 1, 2);
        assert_eq!(e.log, vec!["warn 0x16a01a0".to_string(), "delete".to_string()]);
    }

    #[test]
    fn outscreen_flags() {
        let mut e = Rec::default();
        Bullet::default().outscreen(&mut e, 0, 0, 0, 3);
        assert_eq!(e.log, vec!["ray 0x3001f".to_string()]);
    }

    #[test]
    fn hit_effect_prefers_body() {
        let mut e = Rec { body: 9, ..Default::default() };
        em_hit_effect(&mut e, 0, 0, 0, 0, 5);
        e.body = 0;
        em_hit_effect_attr(&mut e, 0, 0, 5);
        assert_eq!(e.log, vec!["hit 9".to_string(), "hita 5".to_string()]);
    }

    #[test]
    fn em_update_push_and_body_gone() {
        let mut e = Rec::default();
        let (mut st, mut fl, mut n) = (0u32, 1u16, 0);
        laser_bullet_update(&mut st, &mut fl, || n += 10, || {});
        laser_bullet_update(&mut st, &mut fl, || n += 10, || {});
        assert_eq!((st, fl, n), (1, 5, 10));
        let mut own = (0, 0);
        assert_eq!(spawn_bullet(9, 0x37, |k| k == 0x37, || Some(4), |o, w| own = (o, w), |_| {}, || panic!()), 4);
        assert_eq!(own, (4, 9));
        let mut rel = false;
        assert_eq!(spawn_bullet(9, 0x37, |_| true, || None, |_, _| {}, |_| {}, || rel = true), 0);
        assert!(rel);
        let mut d = EmBase { word_51c: 7, split_a50: 1, debris_bfc: [9, 9, 0], ..Default::default() };
        let mut child = 0;
        let log = std::cell::RefCell::new(Vec::new());
        d.debris_child_init(|a| log.borrow_mut().push(a), &mut child, |a| log.borrow_mut().push(0x100 + a), || Some([1, 2, 3]), |o| log.borrow_mut().push(0x200 + o));
        let log = log.into_inner();
        assert_eq!((child, d.owner_83c, d.debris_bfc), (7, 7, [1, 2, 3]));
        assert_eq!(log, [0x00A7_C960, 0x009F_8AE0, 0x101, 0x207]);
        let mut d = EmBase { debris_bfc: [5, 6, 0], ..Default::default() };
        let mut hit = false;
        d.debris_child_init(|_| {}, &mut child, |_| {}, || None, |_| hit = true);
        assert_eq!((d.debris_bfc, hit), ([5, 6, 0], false));
        let mut m = EmBase { push_980: [2.0, 4.0, 6.0, 0.0], ..Default::default() };
        m.update(&mut e, 0);
        assert_eq!(m.pos_50, [2.0, 4.0, 6.0, 0.0]);
        assert_eq!(m.push_980, [1.0, 2.0, 3.0, 0.0]);
        m.update(&mut e, PAUSE_BIT);
        assert_eq!(m.pos_50, [2.0, 4.0, 6.0, 0.0]);
        m.has_body_a58 = 1;
        m.update(&mut e, 0);
        assert_eq!(e.log, vec!["delete".to_string()]);
    }

    #[test]
    fn record_copies_skip_padding() {
        let src: LaunchRecord = core::array::from_fn(|i| i as u32 + 1);
        let mut dst: LaunchRecord = [0; 0xC5];
        copy_launch_record(&mut dst, &src);
        for i in [2usize, 3, 0x46, 0x47, 0x5F, 0x66, 0x67, 0x69, 0x6A, 0x6B, 0xB9, 0xBA, 0xBB] {
            assert_eq!(dst[i], 0, "word {i:#x}");
        }
        assert_eq!(dst[0x68], src[0x68]);
        assert_eq!(dst[0x6C], src[0x6C]);
        assert_eq!(dst[0xC4], src[0xC4]);
        let mut s2 = src;
        s2[0x5E] = 0xAABB_CCDD;
        let mut d2: LaunchRecord = [0x1100_0000; 0xC5];
        copy_launch_record(&mut d2, &s2);
        assert_eq!(d2[0x5E], 0x11BB_CCDD);
    }

    #[test]
    fn process_bit4() {
        assert_eq!(process_flag_bit4(0, |_| Some(0x10)), 0);
        assert_eq!(process_flag_bit4(1, |_| Some(0x10)), 1);
        assert_eq!(process_flag_bit4(1, |_| Some(0x100)), 0);
        assert_eq!(process_flag_bit4(1, |_| None), 0);
    }

    fn frame(v: u32, bone: i16) -> Frame {
        Frame { w: [v; 0x28], bone, flags: 0 }
    }

    fn parts(a4c: u8) -> PartsModel {
        PartsModel {
            bones: vec![frame(0, 1), frame(0, 9)],
            parent_a08: 5,
            a4c,
            a50: -1,
            a54: 1,
            proxy_7b0: 7,
            body_7b4: 8,
            bodies_a0c: {
                let mut b = [0; 16];
                b[3] = 11;
                b
            },
            ..Default::default()
        }
    }

    #[test]
    fn pose_follow_copies_parent_and_bones() {
        let mut e = Rec { bone: Some(frame(2, 0)), parent: frame(3, 0), ..Default::default() };
        let mut m = parts(1);
        m.pose_follow(&mut e);
        assert_eq!(m.frame.flags, 4);
        assert_eq!(m.frame.w[4], 3);
        assert_eq!(m.frame.w[0], 0);
        assert_eq!(m.bones[0].flags, 6);
        assert_eq!((m.bones[0].w[4], m.bones[0].w[0x18], m.bones[0].w[0x24]), (2, 2, 2));
        assert_eq!(m.bones[0].w[0x27], 2);
        assert_eq!(m.bones[1], frame(0, 9));
        assert_eq!(e.log, ["bone 1", "bone 9", "post", "proxy 7", "sync 8", "sync 11"]);
    }

    #[test]
    fn pose_follow_bit1_and_no_parent() {
        let mut e = Rec { bone: Some(frame(2, 0)), parent: frame(3, 0), ..Default::default() };
        let mut m = PartsModel { a50: 4, ..parts(3) };
        m.pose_follow(&mut e);
        assert_eq!(m.frame.w[4], 2);
        assert_eq!(m.bones[0].flags, 0);
        let mut m = PartsModel { parent_a08: 0, ..parts(1) };
        let mut e = Rec::default();
        m.pose_follow(&mut e);
        assert_eq!(m.frame.flags, 0);
        assert_eq!(e.log, ["post", "proxy 7", "sync 8", "sync 11"]);
    }

    #[test]
    fn attach_state_and_follow() {
        let mut e = Rec { bone: Some(frame(2, 0)), parent: frame(3, 0), ..Default::default() };
        let mut m = PartsModel { ptr_370: 40, w364: 1, a4c: 0, ..parts(0) };
        m.attach(&mut e, 0, 0);
        assert_eq!(m.w364, 1 | HIDE_400000);
        assert_eq!(m.frame.flags, 0);
        assert_eq!(e.log, ["w 40 0", "proxy 7"]);
        e.log.clear();
        m.attach(&mut e, 6, 2);
        assert_eq!(m.w364, 1);
        // Rec's parent process is 0, so the source falls back to the (null) parent frame.
        assert_eq!(m.frame.flags, 4);
        assert_eq!(m.frame.w[4], 3);
        assert_eq!(m.bones[0].flags, 6);
        assert_eq!(e.log, ["setp 106", "w 40 2", "bone 1", "bone 9", "proxy 7"]);
    }

    #[test]
    fn sweep_flags() {
        let mut e = Rec::default();
        Bullet::default().sweep(&mut e, 0, 0, 0, 3);
        assert_eq!(e.log, vec!["bray 0x30005".to_string()]);
    }

    #[test]
    fn carried_laser_kinds() {
        let mut e = Rec::default();
        let mut b = Bullet::default();
        b.setup_carried_laser(&mut e, 0xBD, [1.0; 4]);
        assert_eq!(b.volume_870, 0);
        let mut e = Rec { vol: 3, class24: LASER_WIDE_CLASS, ..Default::default() };
        let mut b = Bullet { word_8e8: 1, ..Default::default() };
        b.setup_carried_laser(&mut e, 0xBD, [1.0, 2.0, 3.0, 4.0]);
        assert_eq!((b.volume_f14, b.volume_870, b.w111c), (3, 3, 1));
        let f = |o: u32, v: f32| (o, v.to_bits());
        assert_eq!(
            e.vols,
            [
                f(0x594, 20.0),
                f(0x590, 3.0),
                f(0x460, 1.0),
                f(0x464, 2.0),
                f(0x468, 3.0),
                f(0x46C, 4.0),
                f(0x580, -QUARTER_TURN),
                f(0x584, 0.0),
                f(0x588, 0.0),
            ]
        );
        let mut e = Rec { vol: 3, ..Default::default() };
        let mut b = Bullet::default();
        b.setup_carried_laser(&mut e, 0x10, [0.0; 4]);
        assert_eq!(b.w111c, 0);
        assert_eq!(&e.vols[..2], [f(0x594, 2.2), f(0x590, 1.0)]);
    }
}
