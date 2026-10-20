//! Flight updates of the `BehaviorBulletBase` kinds in 0x00AD0F70..0x00AE0150
//! (`Blade engine: Object base`): missiles, homing bullets, bombs, the
//! bouncing bomb, ballistic shots, the falling kind 0x3B and the climbing
//! kind 0x40. Setups and second steps are in `obj_base_ad`.
//!
//! The common pattern (steps in `+0x618`): step 0 sets bit 2 of `+0xA2`, a
//! frame counter `+0xD80` and calls the kind setup; the launch step moves
//! along local +Z at `+0xB90` · dt (speed decayed by 0x00FDC1F0 and raised by
//! a per-kind rate), counts `+0xBF0` (life) and `+0xD80` down and casts the
//! "Bullet" ray from the last position; the cruise step adds a small local
//! +Y, rolls 3° · dt about local Z, homes toward `+0xB50` (0x00ACC460) and
//! sweeps (0x00ACB320); at life out the bullet ends.
//!
//! Where Ghidra's x87 stack tracking lost an operand the Rust picks the
//! reading the surrounding code supports and marks it `// inferred:`.

use bevy::prelude::Vec3;

use crate::camera_core::{inverse, mul, rot_y, rot_z, transform_normal, translation};
use crate::obj_base_a9b::Handle;
use crate::obj_base_ad::{HitRecord, RayHit, Shot, ShotHost, A2_OWN_MATRIX};

/// 1° in radians as the exe writes it (0.017453292).
pub const DEG: f32 = 0.017453292;
/// The cruise roll per frame (3°, 0.05235988).
pub const ROLL_3: f32 = 0.05235988;
/// The 8° roll of kinds 0x21 / 0x22 / 0x24 (0.13962634).
pub const ROLL_8: f32 = 0.13962634;
/// `PTR_0163B564` (0.0): a direction is normalised only when its squared length is above it.
pub const NORM_EPS: f32 = 0.0;
/// Spot effect of the missiles / bombs: 2 m ahead, turned -90° about x, (0.6, 3.0).
pub const SPOT_OFFSET: [f32; 3] = [0.0, 0.0, 2.0];
pub const SPOT_ROT: [f32; 3] = [-std::f32::consts::FRAC_PI_2, 0.0, 0.0];

/// Engine calls of the flight updates beyond [`ShotHost`].
pub trait FlightHost: ShotHost {
    /// Vfunc +0x24: frame time.
    fn frame_time(&mut self) -> f32;
    /// 0x00FDC1F0: the speed decay factor of this frame.
    fn decay(&mut self) -> f32;
    /// 0x00FDC1F0(a, 1): the homing rate of kinds 0x1D / 0x1F / 0x3F (operands
    /// partly lost in Ghidra's x87 view).
    fn homing_rate(&mut self, a: f32) -> f32;
    /// 0x00A81330 + 0x00A7C8A0: the parent (target) object (0 = none).
    fn parent_object(&mut self) -> Handle;
    /// An object's position `+0x50` / matrix row `+0x40`.
    fn obj_pos(&mut self, obj: Handle) -> [f32; 4];
    fn obj_row3(&mut self, obj: Handle) -> [f32; 4];
    /// 0x00A12210(bone) on `obj`: the bone's `+0x40` point (`None` = null).
    fn bone_pos(&mut self, obj: Handle, bone: i16) -> Option<[f32; 4]>;
    /// 0x00A7C950: refresh the process ids.
    fn refresh_ids(&mut self);
    /// 0x00ACC460(target, out, rate, max_angle, 1): turn toward the target.
    fn homing(&mut self, target: [f32; 4], rate: f32, max_angle: f32);
    /// 0x00ACB320(prev, radius, delta, room): the trail sweep.
    fn sweep(&mut self, prev: [f32; 4], radius: f32, delta: [f32; 4], room: u32);
    /// 0x00ACB360(prev, radius, delta, room): the off-screen sweep.
    fn sweep_outscreen(&mut self, prev: [f32; 4], radius: f32, delta: [f32; 4], room: u32);
    /// 0x0090FA30(+0x1124, 0, prev, radius, delta, flags, "Bullet").
    fn ray(&mut self, prev: [f32; 4], radius: f32, delta: [f32; 4], flags: u32);
    /// 0x0090F3B0 with a "Bullet" segment record (prev → pos, flags, modes a / b).
    fn ray_segment(&mut self, prev: [f32; 4], pos: [f32; 4], flags: u32, a: u32, b: u32);
    /// 0x00468970("kogecko_pinball") + 0x0090F3B0: the bouncing bomb's ray.
    fn pinball_ray(&mut self, prev: [f32; 4], pos: [f32; 4], flags: u32);
    /// 0x00410130(n, room): ray flags.
    fn ray_flags(&mut self, n: u32) -> u32;
    /// 0x00A7C7F0 + 0x00A7C940 + 0x00C630C0(-1, offset, rot, a, b, 1): a spot effect.
    fn spot_effect(&mut self, offset: [f32; 3], rot: [f32; 3], a: f32, b: f32);
    /// 0x00C62FE0(-1, .., r, 1): the kind 0x3B spot effect.
    fn spot_effect_b(&mut self, r: f32);
    /// 0x00C13920 vfunc +0x28 → 0x00A7C8A0 → 0x00B8C050: the player is busy.
    fn player_busy(&mut self) -> bool;
    /// .. → 0x00B7E570.
    fn player_b7e570(&mut self) -> bool;
    /// 0x00AC5E20.
    fn player_ac5e20(&mut self) -> bool;
    /// .. → player vfunc +0x32C.
    fn player_vf_32c(&mut self) -> bool;
    /// 0x00C15090 on the marker `+0xF30`.
    fn marker_visible(&mut self) -> bool;
    /// Marker `+0x34` = 0.
    fn marker_clear(&mut self, marker: Handle);
    /// A bit of a global flag word (`DAT_01BEA060`, `DAT_01BEA090`).
    fn global_bit(&mut self, addr: u32, bit: u32) -> bool;
    /// 0x00A8CF30(target, target velocity, pos, speed, 1.0): the lead point.
    fn lead_point(&mut self, target: [f32; 4], vel: [f32; 2], pos: [f32; 4], speed: f32) -> [f32; 4];
    /// 0x00445D40(pos, target, flags, .., "Em0080 Main") + 0x0090B130: blocked.
    fn los_blocked(&mut self, pos: [f32; 4], target: [f32; 4], flags: u32) -> bool;
    /// 0x00A94CE0(0): the motion finished.
    fn motion_done(&mut self) -> bool;
    /// 0x00ACD060: kind 0x3D setup (`obj_base_ac2::Bullet::setup_kind_e`).
    fn setup_kind_e(&mut self);
    /// 0x00DDE430(v, n): reflect.
    fn reflect(&mut self, v: [f32; 3], n: [f32; 4]) -> [f32; 3];
    /// 0x00DD5650(&DAT_0163d0ac): degenerate-direction warning.
    fn warn_degenerate(&mut self);
    /// 0x00A9F960.
    fn follow_parent(&mut self);
    /// 0x00A7C8A0(carrier) → 0x00A8CA50(5): stop the carrier's effect 5.
    fn carrier_effect_stop(&mut self);
    /// 0x00A805F0: delete.
    fn delete(&mut self);
    /// 0x00A84000(this, -1): on screen.
    fn on_screen(&mut self) -> bool;
    /// 0x00A925A0: the side vector of the random offset 0x40.
    fn side_vector(&mut self) -> [f32; 4];
    /// The target object's yaw (vfunc +0x84 → +4).
    fn obj_turn(&mut self, obj: Handle) -> f32;
    /// 0x00A7CF90(scale).
    fn set_scale(&mut self, s: [f32; 3]);
    /// 0x00416910(n).
    fn check_416910(&mut self, n: u32) -> bool;
}

fn sub4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]
}

/// The target at the parent object (its position, or the bone `+0xBD4` when
/// non-negative and found), plus `+0xBE0` when `offset`. No parent refreshes the ids.
pub fn track(s: &mut Shot, h: &mut impl FlightHost, offset: bool) -> Handle {
    let obj = h.parent_object();
    if obj == 0 {
        h.refresh_ids();
        return 0;
    }
    s.target_b50 = h.obj_pos(obj);
    let bone = h.bone_pos(obj, s.bone_bd4);
    if s.bone_bd4 >= 0 {
        if let Some(p) = bone {
            s.target_b50 = p;
        }
    }
    if offset {
        for i in 0..4 {
            s.target_b50[i] += s.offset_be0[i];
        }
    }
    obj
}

/// A point in the bullet's local frame (inverse matrix).
pub fn local_of(s: &Shot, p: [f32; 4]) -> Vec3 {
    let inv = inverse(&s.mat_10);
    transform_normal(Vec3::new(p[0], p[1], p[2]), &inv) + translation(&inv)
}

/// Moves by the local vector `v` (rotated by the matrix): `+0x910` = the old
/// position. Returns the world step.
pub fn advance(s: &mut Shot, v: Vec3) -> Vec3 {
    let w = transform_normal(v, &s.mat_10);
    s.prev_910 = s.pos_50;
    s.pos_50[0] += w.x;
    s.pos_50[1] += w.y;
    s.pos_50[2] += w.z;
    w
}

/// Rolls the matrix about its local Z: `M = Rz(a) · M`.
pub fn roll(s: &mut Shot, a: f32) {
    s.mat_10 = mul(&rot_z(a), &s.mat_10);
}

fn delta(s: &Shot) -> [f32; 4] {
    sub4(s.pos_50, s.prev_910)
}

fn launch_step0(s: &mut Shot, frames: f32) {
    s.flags_a2 |= A2_OWN_MATRIX;
    s.frames_d80 = frames;
    s.step_618 = 1;
}

fn finish(s: &mut Shot) {
    s.ended_f10 = 1;
    s.deleted_4e4 = 1;
}

/// The launch move shared by the missile family: forward at the speed, speed
/// decayed + `rate` · dt, life and `+0xD80` counted down.
fn launch_move(s: &mut Shot, h: &mut impl FlightHost, dt: f32, rate: f32) -> f32 {
    advance(s, Vec3::new(0.0, 0.0, s.speed_b90 * dt));
    let d = h.decay();
    s.speed_b90 = d * s.speed_b90 + dt * rate;
    s.sync_row3();
    s.life_bf0 -= dt;
    s.frames_d80 -= dt;
    s.frames_d80
}

/// The cruise move: forward + 0.02 · dt local up, speed decayed + 0.03 · dt.
fn cruise_move(s: &mut Shot, h: &mut impl FlightHost, dt: f32) {
    advance(s, Vec3::new(0.0, 0.02 * dt, s.speed_b90 * dt));
    let d = h.decay();
    s.speed_b90 = 0.03 * dt + d * s.speed_b90;
}

fn bullet_ray(s: &Shot, h: &mut impl FlightHost) {
    let room = h.room();
    h.ray(s.prev_910, 0.5, delta(s), (room << 16) | 5);
}

fn trail(s: &Shot, h: &mut impl FlightHost) {
    let room = h.room();
    h.sweep(s.prev_910, 0.5, delta(s), room);
}

/// The hit record of the bombs: the position with the rotation `+0x90`.
fn record_rot(s: &Shot) -> HitRecord {
    HitRecord { pos: s.pos_50, dir: s.rot_90, sound_id: s.sound_id_8e4 }
}

/// The hit record with an up direction (w an uninitialised stack word, 0 here).
fn record_up(s: &Shot, pos: [f32; 4]) -> HitRecord {
    HitRecord { pos, dir: [0.0, 1.0, 0.0, 0.0], sound_id: s.sound_id_8e4 }
}

/// Original: 0x00AD0F70 (kind 0x33 update)
pub fn update_33(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    track(s, h, true);
    let local = local_of(s, s.target_b50);
    let dt = h.frame_time();
    match s.step_618 {
        0 => {
            launch_step0(s, 10.0);
            s.setup_sphere_motion(h);
        }
        1 => {}
        2 => {
            if !h.motion_done() {
                return;
            }
            h.play_motion(true);
            h.motion_commit();
            s.sub_61c += 1;
            return;
        }
        3 => {
            let f = launch_move(s, h, dt, 0.01);
            if f < 0.0 {
                s.sub_61c += 1;
            }
            if s.kind_930 != 0x1A && f < 15.0 {
                h.homing(s.target_b50, (15.0 - f) * 0.01, dt * 0.17453292);
            }
            trail(s, h);
            return;
        }
        4 => {
            cruise_move(s, h, dt);
            roll(s, dt * ROLL_3);
            s.sync_row3();
            // inferred: the compared word is the target's local z (the listing of the
            // same template in 0x00ADC300 compares 5.0 to the local target; homes at >= 5).
            if local.z >= 5.0 {
                // inferred: the angle of the other kinds is the roll angle (dt · 3°).
                let a = if s.kind_930 == 0x1A { dt * DEG } else { dt * ROLL_3 };
                h.homing(s.target_b50, 0.1, a);
            }
            s.life_bf0 -= dt;
            if s.life_bf0 >= 0.0 {
                trail(s, h);
                return;
            }
            s.sub_61c += 1;
            return;
        }
        5 => {
            if s.marker_f30 != 0 {
                h.marker_clear(s.marker_f30);
            }
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    // Steps 0 / 1: wait for the launch motion, then the 0x20040 motion.
    if h.motion_done() {
        h.play_motion(true);
        h.motion_commit();
        s.sub_61c += 1;
    }
}

/// The ballistic update shared by 0x00AD23E0 (kind 0x3D) and 0x00AD67A0 (kind 0x1C).
fn ballistic(s: &mut Shot, h: &mut impl FlightHost, flags_lo: u32, b: u32) {
    let dt = h.frame_time();
    let v = s.vel_920;
    s.vel_920[1] += s.gravity_b94;
    let d = h.decay();
    for c in s.vel_920.iter_mut() {
        *c *= d;
    }
    s.prev_910 = s.pos_50;
    for i in 0..4 {
        s.pos_50[i] += v[i] * dt;
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        s.flags_1198 |= 0x40;
        s.vel_1170 = s.vel_920;
        let room = h.room();
        h.ray_segment(s.prev_910, s.pos_50, (room << 16) | flags_lo, 2, b);
        return;
    }
    s.step_618 = 2;
}

fn ballistic_end(s: &mut Shot, h: &mut impl FlightHost) {
    h.fx_ctrl(0x1130, 1.0);
    h.effects_stop();
    h.end();
    finish(s);
}

/// Original: 0x00AD23E0 (kind 0x3D update)
pub fn update_3d(s: &mut Shot, h: &mut impl FlightHost) {
    match s.step_618 {
        0 => {
            h.setup_kind_e();
            s.step_618 = 1;
        }
        1 => {}
        2 => return ballistic_end(s, h),
        _ => return,
    }
    ballistic(s, h, 0x15, 5);
}

/// Original: 0x00AD67A0 (kind 0x1C update)
pub fn update_1c(s: &mut Shot, h: &mut impl FlightHost) {
    match s.step_618 {
        0 => {
            if s.kind_930 == 0x1E {
                s.effect(h, 0, false);
            }
            s.step_618 = 1;
        }
        1 => {}
        2 => return ballistic_end(s, h),
        _ => return,
    }
    ballistic(s, h, 5, 0);
}

/// Original: 0x00AD4300 (kinds 0x1D / 0x1E update)
pub fn update_1d(s: &mut Shot, h: &mut impl FlightHost) {
    let mut dt = h.frame_time();
    if h.player_busy() {
        dt *= 0.3;
        if h.player_b7e570() {
            dt *= 0.1;
        }
    }
    let obj = h.parent_object();
    s.target_b60 = s.target_b70;
    if obj == 0 {
        h.refresh_ids();
    } else {
        s.target_b70 = h.obj_pos(obj);
        let bone = h.bone_pos(obj, s.bone_bd4);
        if s.bone_bd4 >= 0 {
            if let Some(p) = bone {
                s.target_b70 = p;
            }
        }
    }
    let local = local_of(s, s.target_b50);
    match s.step_618 {
        0 => {
            s.setup_homing(h);
            s.flags_a2 |= A2_OWN_MATRIX;
            s.angle_1100 = 30.0;
            s.step_618 = 1;
            s.homed_d94 = 0;
        }
        1 => {}
        2 => return ballistic_end(s, h),
        _ => return,
    }
    let w = advance(s, Vec3::new(0.0, 0.0, s.speed_b90 * dt));
    s.vel_920 = [w.x, w.y, w.z, 0.0];
    s.sync_row3();
    if obj != 0 {
        s.target_b50 = s.target_b70;
        // inferred: the compared word is the target's local z.
        let f = local.z;
        if s.kind_930 == 0x1D {
            let vel = [(s.target_b70[0] - s.target_b60[0]) / dt, (s.target_b70[1] - s.target_b60[1]) / dt];
            s.target_b50 = h.lead_point(s.target_b70, vel, s.pos_50, s.speed_b90);
            if f.is_nan() || f < 1.0 {
                s.homed_d94 = 1;
            } else {
                if s.homed_d94 == 0 {
                    let a = s.angle_1100 * 0.0017453292;
                    let rate = h.homing_rate(a);
                    h.homing(s.target_b50, rate, a);
                }
                s.angle_1100 += s.speed_f20;
                if s.angle_1100 > 30.0 {
                    s.angle_1100 = 30.0;
                }
            }
        } else if f < 5.0 {
            s.homed_d94 = 1;
        } else {
            let room = h.room();
            let blocked = h.los_blocked(s.pos_50, s.target_b50, (room << 16) | 6);
            if !blocked && s.homed_d94 == 0 {
                let a = 0.02094395 * dt;
                let rate = h.homing_rate(a);
                h.homing(s.target_b50, rate, a);
            } else {
                s.homed_d94 = 1;
            }
        }
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        s.flags_1198 |= 0x40;
        s.vel_1170 = s.vel_920;
        let room = h.room();
        h.ray_segment(s.prev_910, s.pos_50, (room << 16) | 0x15, 2, 5);
        return;
    }
    s.step_618 = 2;
}

/// The missile template of 0x00AD4AD0 (kinds 1 / 0xD / 0x25 / 0x26 / 0x28) and
/// 0x00ADC300 (kind 0x2C): `frames` launch frames, `rate` the cruise homing rate.
fn missile(s: &mut Shot, h: &mut impl FlightHost, kind_2c: bool) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let obj = track(s, h, false);
    let local = local_of(s, s.target_b50);
    let mut dt = h.frame_time();
    if !kind_2c {
        if s.kind_930 == 0xD && h.player_busy() {
            dt *= 0.3;
            if h.player_ac5e20() {
                dt *= 0.1;
            }
        }
        if s.kind_930 == 0x26 && h.global_bit(0x01BE_A090, 0x200_0000) {
            s.flag_6ec = 0;
        }
    }
    if (s.marker_f30 != 0 && h.marker_visible()) || obj == 0 {
        s.sub_61c = 1;
    }
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, if kind_2c { 5.0 } else { 10.0 });
                if kind_2c {
                    s.setup_kind_2c(h);
                } else {
                    s.setup_missile(h);
                }
            }
            let f = launch_move(s, h, dt, 0.01);
            if f < 0.0 {
                s.frames_d80 = 0.0;
                s.step_618 = 2;
            }
            if s.kind_930 != 0x1A && s.kind_930 != 0x26 && s.frames_d80 < 15.0 {
                h.homing(s.target_b50, (15.0 - s.frames_d80) * 0.01, dt * 0.17453292);
            }
            if s.kind_930 == 0x26 {
                s.pos_50[1] -= dt * 0.025;
            }
            bullet_ray(s, h);
            return;
        }
        2 => {}
        3 => {
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    cruise_move(s, h, dt);
    if s.kind_930 == 0x26 && s.speed_b90 > 0.5 {
        s.speed_b90 = 0.5;
    }
    let roll_a = dt * ROLL_3;
    roll(s, roll_a);
    s.sync_row3();
    // Listing 0x00ADC78x: homes while 5.0 <= the local target word and `+0x61C` > 0.
    if local.z >= 5.0 && s.sub_61c > 0 {
        if kind_2c {
            h.homing(s.target_b50, 0.01, roll_a);
        } else if s.kind_930 == 0x1A {
            h.homing(s.target_b50, 0.1, dt * DEG);
        } else if s.kind_930 == 0x26 {
            let f = s.frames_d80 + dt;
            s.frames_d80 = f;
            let d = sub4(s.pos_50, s.target_b50);
            if f > 25.0 && d[1] * d[1] + d[0] * d[0] + d[2] * d[2] > 42.25 {
                h.homing(s.target_b50, 0.1, dt * 0.03926991);
            }
        } else {
            // inferred: the angle is the roll angle (dt · 3°), as in 0x00ADC300.
            h.homing(s.target_b50, 0.1, roll_a);
        }
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        trail(s, h);
        h.spot_effect(SPOT_OFFSET, SPOT_ROT, 0.6, 3.0);
        return;
    }
    s.step_618 = 3;
}

/// Original: 0x00AD4AD0 (missile update, kinds 1 / 0xD / 0x25 / 0x26 / 0x28)
pub fn update_missile(s: &mut Shot, h: &mut impl FlightHost) {
    missile(s, h, false);
}

/// Original: 0x00ADC300 (kind 0x2C update)
pub fn update_2c(s: &mut Shot, h: &mut impl FlightHost) {
    missile(s, h, true);
}

/// The homing-missile template of 0x00AD6230 (kind 0x1B) and 0x00AD6BE0 (kind 0x1A).
fn homing_missile(s: &mut Shot, h: &mut impl FlightHost, kind_1a: bool) {
    if h.owner_ended() {
        h.end();
        return;
    }
    track(s, h, false);
    let local = local_of(s, s.target_b50);
    let dt = h.frame_time();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, if kind_1a { 60.0 } else { 10.0 });
                if kind_1a {
                    s.setup_kind_1a(h);
                } else {
                    s.effect_kind_1b(h);
                }
            }
            let f = launch_move(s, h, dt, 0.01);
            if kind_1a {
                if f < 0.0 {
                    s.step_618 = 2;
                }
                if f < 10.0 {
                    h.homing(s.target_b50, (10.0 - f) * 0.01, dt * 0.17453292);
                }
            } else {
                if f < 0.0 {
                    s.frames_d80 = 0.0;
                    s.step_618 = 2;
                }
                h.homing(s.target_b50, 0.05, dt * 1.0471976);
                if s.kind_930 == 0x26 {
                    s.pos_50[1] -= dt * 0.025;
                }
            }
            bullet_ray(s, h);
            return;
        }
        2 => {}
        3 => {
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    cruise_move(s, h, dt);
    roll(s, dt * ROLL_3);
    s.sync_row3();
    if kind_1a {
        // inferred: local target z, angle = the roll angle (as 0x00ADC300).
        if local.z >= 5.0 {
            h.homing(s.target_b50, 0.1, dt * ROLL_3);
        }
    } else {
        h.homing(s.target_b50, 0.3, dt * 0.5235988);
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        trail(s, h);
        return;
    }
    s.step_618 = 3;
}

/// Original: 0x00AD6230 (kind 0x1B update)
pub fn update_1b(s: &mut Shot, h: &mut impl FlightHost) {
    homing_missile(s, h, false);
}

/// Original: 0x00AD6BE0 (kind 0x1A update)
pub fn update_1a(s: &mut Shot, h: &mut impl FlightHost) {
    homing_missile(s, h, true);
}

/// Original: 0x00AD5570 (bomb update, kinds 0x34 / 0x35)
pub fn update_bomb(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let dt = h.frame_time();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, 10.0);
                s.setup_bomb(h);
            }
            advance(s, Vec3::new(0.0, 0.0, dt * s.speed_b90));
            s.speed_b90 *= h.decay();
            s.sync_row3();
            s.life_bf0 -= dt;
            s.frames_d80 -= dt;
            if s.frames_d80 < 0.0 {
                s.step_618 = 2;
                let vol = h.first_volume();
                if vol != 0 {
                    h.vol_f32(vol, 0x510, 0.2);
                    h.volume_hit_flag(vol);
                }
            }
            trail(s, h);
            h.spot_effect(SPOT_OFFSET, SPOT_ROT, 0.6, 3.0);
        }
        2 => {
            // The exe's word is +0.005 · dt on local y (the doc calls it the down-pull).
            advance(s, Vec3::new(0.0, 0.005 * dt, dt * s.speed_b90));
            s.speed_b90 *= h.decay();
            s.sync_row3();
            // inferred: the life is counted by dt (Ghidra shows a lost x87 operand).
            s.life_bf0 -= dt;
            if s.life_bf0 < 0.0 {
                s.step_618 = 3;
                return;
            }
            trail(s, h);
            // inferred: offset / rotation slots swapped in Ghidra's view of step 2.
            h.spot_effect(SPOT_OFFSET, SPOT_ROT, 0.6, 3.0);
        }
        3 | 4 => {
            if s.step_618 == 3 {
                h.hit_record(&record_rot(s));
                s.step_618 += 1;
            }
            s.life_bf0 = 1.0;
            h.fade_out(1.0, 0);
            finish(s);
        }
        _ => {}
    }
}

/// Original: 0x00AD5A60 (bouncing bomb update, kind 0x36)
pub fn update_pinball(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let dt = h.frame_time();
    let room = h.room();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, 10.0);
                s.setup_bomb(h);
            }
            advance(s, Vec3::new(0.0, 0.0, dt * s.speed_b90));
            s.speed_b90 *= h.decay();
            s.sync_row3();
            s.life_bf0 -= dt;
            s.frames_d80 -= dt;
            if s.frames_d80 < 0.0 {
                s.step_618 = 2;
            }
            h.pinball_ray(s.prev_910, s.pos_50, (room << 16) | 5);
            return;
        }
        2 => {
            let w = advance(s, Vec3::new(0.0, 0.005 * dt, dt * s.speed_b90));
            s.speed_b90 *= h.decay();
            s.sync_row3();
            s.life_bf0 -= dt;
            if s.life_bf0 >= 0.0 {
                if let Some(hit) = h.ray_result() {
                    if (hit.normal[1] - 1.0).abs() < 0.001 {
                        bounce(s, h, &hit, w);
                        return;
                    }
                    s.step_618 = 99;
                }
                let f = h.ray_flags(5);
                h.pinball_ray(s.prev_910, s.pos_50, f);
                return;
            }
        }
        3 | 4 => {
            let w = transform_normal(Vec3::new(0.0, 0.005 * dt, dt * s.speed_b90), &s.mat_10);
            s.prev_910 = s.pos_50;
            s.pos_50[0] += w.x;
            s.pos_50[2] += w.z;
            if s.step_618 == 3 {
                s.step_618 = 4;
            } else if s.frames_d80 > 5.0 {
                if let Some(hit) = h.ray_result() {
                    if s.frames_d80 >= 15.0 && hit.normal[1].abs() < 0.01 {
                        s.frames_d80 = 0.0;
                        let r = h.reflect([w.x, w.y, w.z], hit.normal);
                        let n2 = r[2] * r[2] + r[0] * r[0] + r[1] * r[1];
                        let r = if n2 > NORM_EPS {
                            let l = n2.sqrt();
                            [r[0] / l, r[1] / l, r[2] / l]
                        } else {
                            h.warn_degenerate();
                            [0.0, 1.0, 0.0]
                        };
                        face_yaw(s, r[0].atan2(r[2]));
                        return;
                    }
                    if s.frames_d80 < 15.0 {
                        s.step_618 = 99;
                        return;
                    }
                }
            }
            s.frames_d80 += dt;
            let f = h.ray_flags(3);
            h.pinball_ray(s.prev_910, s.pos_50, f);
            s.sync_row3();
            s.life_bf0 -= dt;
            if s.life_bf0 >= 0.0 {
                return;
            }
        }
        99 | 100 => {
            if s.step_618 == 99 {
                h.hit_record(&record_up(s, s.pos_50));
                s.step_618 += 1;
            }
            s.life_bf0 = 1.0;
            h.fade_out(1.0, 0);
            finish(s);
            return;
        }
        _ => return,
    }
    s.step_618 = 99;
}

/// The yaw of the bouncing bomb: `+0x94` and the matrix rebuilt as Ry with the position.
fn face_yaw(s: &mut Shot, yaw: f32) {
    s.rot_90[1] = yaw;
    s.mat_10 = rot_y(yaw);
    s.sync_row3();
}

/// The ground bounce of 0x00AD5A60 step 2.
fn bounce(s: &mut Shot, h: &mut impl FlightHost, hit: &RayHit, w: Vec3) {
    s.step_618 = 3;
    s.sub_61c = 0;
    s.pos_50[1] = hit.pos[1] + 0.2;
    s.life_bf0 = 300.0;
    s.frames_d80 = 0.0;
    s.speed_b90 *= 0.7;
    face_yaw(s, w.x.atan2(w.z));
    s.effect(h, 3, true);
}

/// Original: 0x00ADB360 (kind 0x1F update)
pub fn update_1f(s: &mut Shot, h: &mut impl FlightHost) {
    track(s, h, false);
    let local = local_of(s, s.target_b50);
    let mut dt = h.frame_time();
    if h.player_busy() {
        dt *= 0.5;
        if h.player_b7e570() {
            dt *= 0.1;
        }
    }
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                s.flags_a2 |= A2_OWN_MATRIX;
                s.step_618 = 1;
                s.frames_d80 = 10.0;
                s.setup_kind_1f(h);
                s.drift_10c0 = [0.0; 3];
                s.w120c = 0x32;
            }
            let f = launch_move(s, h, dt, 0.01);
            if f < 0.0 {
                s.step_618 = 2;
            }
            h.ray(s.prev_910, 0.5, delta(s), (s.room_b9c << 16) | 5);
            return;
        }
        2 => {}
        3 => {
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    let v = Vec3::new(s.drift_10c0[0] * dt, s.drift_10c0[1] * dt, dt * s.speed_b90);
    let w = transform_normal(v, &s.mat_10);
    let d = h.decay();
    s.drift_10c0[0] *= d;
    s.drift_10c0[1] *= d;
    s.drift_10c0[0] += h.rand_float(-0.0375, 0.0375) * s.speed_f20;
    s.drift_10c0[1] += h.rand_float(-0.0375, 0.0375) * s.speed_f20;
    s.prev_910 = s.pos_50;
    s.pos_50[0] += w.x;
    s.pos_50[1] += w.y;
    s.pos_50[2] += w.z;
    let d = h.decay();
    s.speed_b90 = 0.025999999 * dt + d * s.speed_b90;
    roll(s, dt * ROLL_3);
    s.sync_row3();
    // inferred: the compared word is the target's local z; the rate operand is lost.
    if !local.z.is_nan() && local.z > 1.0 {
        let rate = h.homing_rate(0.055850536);
        h.homing(s.target_b50, rate, 0.055850536);
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        h.sweep(s.prev_910, 0.5, delta(s), s.room_b9c);
        return;
    }
    s.step_618 = 3;
}

/// Original: 0x00ADBDC0 (kind 0x2A update)
pub fn update_2a(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        if s.carrier_8e8 != 0 && h.carrier_object() != 0 {
            h.carrier_effect_stop();
        }
        h.end();
        return;
    }
    h.follow_parent();
    track(s, h, false);
    let dt = h.frame_time();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, 10.0);
                s.setup_kind_2a(h);
                s.speed_b90 = if h.phase() == crate::obj_base_ad::PHASE_610 { 0.2 } else { 1.0 };
            }
            advance(s, Vec3::new(0.0, 0.0, s.speed_b90 * dt));
            s.sync_row3();
            s.life_bf0 -= dt;
            s.frames_d80 -= dt;
            if s.life_bf0 < 0.0 {
                s.step_618 = 2;
            }
            bullet_ray(s, h);
        }
        2 => {
            advance(s, Vec3::new(0.0, 0.0, dt * s.speed_b90));
            s.sync_row3();
            s.life_bf0 -= dt;
            if s.life_bf0 >= 0.0 {
                trail(s, h);
                return;
            }
            s.step_618 = 3;
        }
        3 => {
            h.end();
            finish(s);
        }
        _ => {}
    }
}

/// Original: 0x00ADCD60 (kind 0x3B update: falling)
pub fn update_3b(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let dt = h.frame_time();
    match s.step_618 {
        0 => {
            s.setup_kind_3b(h);
            s.flags_a2 |= A2_OWN_MATRIX;
            s.frames_d80 = 0.0;
            s.step_618 += 1;
        }
        1 => {
            s.prev_910 = s.pos_50;
            let v = 0.0016333333 * dt * 0.01 + s.speed_b90;
            s.speed_b90 = if v > 0.45 { 0.45 } else { v };
            s.pos_50[1] -= s.speed_b90;
            s.sync_row3();
            s.life_bf0 -= dt;
            if s.life_bf0 < 0.0 || s.mat_10[13] <= s.target_b50[1] {
                s.step_618 = 2;
            }
            let room = h.room();
            // inferred: the delta argument is the move (pos - prev).
            h.sweep(s.prev_910, 0.6, delta(s), room);
            h.spot_effect_b(1.5);
        }
        2 | 3 => {
            if s.step_618 == 2 {
                h.hit_record(&record_up(s, s.pos_50));
                s.step_618 += 1;
            }
            h.fx_ctrl(0xE60, 0.0);
            h.effects_stop();
            h.fx_ctrl(0xDB0, 0.0);
            h.effects_stop();
            s.life_bf0 = 120.0;
            h.fade_out(120.0, 0);
            s.step_618 += 1;
            finish(s);
        }
        _ => {}
    }
    s.frames_d80 += dt;
}

/// Original: 0x00ADD200 (kind 0x40 update: climb away)
pub fn update_40(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let dt = h.frame_time();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, 10.0);
                s.sub_61c = 0;
                s.setup_kind_40(h);
            }
            let f = launch_move(s, h, dt, 0.01);
            if f < 0.0 {
                s.frames_d80 = 0.0;
                s.step_618 = 2;
            }
            if s.frames_d80 < 15.0 {
                h.homing(s.target_b50, (15.0 - s.frames_d80) * 0.01, dt * 0.17453292);
            }
            if s.kind_930 == 0x26 {
                s.pos_50[1] -= dt * 0.025;
            }
            bullet_ray(s, h);
            return;
        }
        2 => {}
        3 => {
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    cruise_move(s, h, dt);
    s.sync_row3();
    if s.sub_61c == 0 {
        let dx = s.pos_50[0] - s.target_b50[0];
        let dz = s.pos_50[2] - s.target_b50[2];
        h.homing(s.target_b50, 0.1, dt * ROLL_3);
        if dx * dx + dz * dz <= 25.0 {
            s.target_b50 = s.pos_50;
            s.sub_61c += 1;
            s.target_b50[1] += 1000.0;
        }
    } else if s.sub_61c == 1 {
        h.homing(s.target_b50, 0.5, dt * 0.2617994);
    }
    s.life_bf0 -= dt;
    if s.life_bf0 >= 0.0 {
        trail(s, h);
        return;
    }
    s.step_618 = 3;
}

/// Original: 0x00ADFC30 (kind 0x24 update)
pub fn update_24(s: &mut Shot, h: &mut impl FlightHost) {
    let mut dt = h.frame_time();
    if h.player_vf_32c() {
        dt *= 0.5;
    }
    if h.player_b7e570() {
        dt *= 0.1;
    }
    match s.step_618 {
        0 => {
            launch_step0(s, 3.0);
            s.setup_kind_24(h);
        }
        1 => {}
        3 => {
            h.end();
            finish(s);
            return;
        }
        _ => return,
    }
    // inferred: the local step is (0, 0, speed · dt) taken before the speed update.
    let w = transform_normal(Vec3::new(0.0, 0.0, s.speed_b90 * dt), &s.mat_10);
    let v = 0.015 * dt + s.speed_b90;
    s.speed_b90 = if v > 0.4 { 0.4 } else { v };
    s.prev_910 = s.pos_50;
    s.pos_50[0] += w.x;
    s.pos_50[1] += w.y;
    s.pos_50[2] += w.z;
    roll(s, dt * ROLL_8);
    s.sync_row3();
    s.life_bf0 -= dt;
    s.frames_d80 -= dt;
    if s.frames_d80 < 0.0 {
        s.frames_d80 = 0.0;
    }
    let room = h.room();
    h.ray(s.prev_910, 0.15, delta(s), (room << 16) | 5);
}

/// Original: 0x00AE0150 (kind 0x3C update)
pub fn update_3c(s: &mut Shot, h: &mut impl FlightHost) {
    if h.owner_ended() {
        h.end();
        return;
    }
    let dt = h.frame_time();
    match s.step_618 {
        0 | 1 | 2 => {
            if s.step_618 == 0 {
                launch_step0(s, 10.0);
                s.setup_kind_3c(h);
            }
            let first = s.step_618 == 1;
            let w = transform_normal(Vec3::new(0.0, 0.0, dt * s.speed_b90), &s.mat_10);
            // Step 1 scales the move by the inverted z scale `+0x78`.
            let k = if first { s.scale_70[2] } else { 1.0 };
            s.prev_910 = s.pos_50;
            s.pos_50[0] += w.x * k;
            s.pos_50[1] += w.y * k;
            s.pos_50[2] += w.z * k;
            s.speed_b90 *= h.decay();
            roll(s, s.speed_f20 * 0.5235988);
            s.sync_row3();
            s.life_bf0 -= dt;
            if first {
                s.frames_d80 -= dt;
                if s.frames_d80 < 0.0 {
                    s.step_618 = 2;
                    let vol = h.first_volume();
                    if vol != 0 {
                        h.vol_f32(vol, 0x510, 0.2);
                    }
                }
            } else if s.life_bf0 < 0.0 {
                s.step_618 = 3;
                return;
            }
            trail(s, h);
            h.spot_effect(SPOT_OFFSET, SPOT_ROT, 0.6, 3.0);
        }
        3 | 4 => {
            if s.step_618 == 3 {
                h.hit_record(&record_rot(s));
                s.step_618 += 1;
            }
            s.life_bf0 = 1.0;
            h.fade_out(1.0, 0);
            finish(s);
        }
        _ => {}
    }
}

/// Original: 0x00ADF160 (kinds 0x21 / 0x22 update)
pub fn update_21(s: &mut Shot, h: &mut impl FlightHost) {
    if h.global_bit(0x01BE_A060, 0x1_0000) {
        h.delete();
        return;
    }
    let obj = h.parent_object();
    if obj == 0 {
        h.refresh_ids();
    } else if s.flags_1110 & 0x10 == 0 || s.step_618 == 0 {
        let bone = h.bone_pos(obj, s.bone_bd4);
        s.target_b50 = match bone {
            Some(p) if s.bone_bd4 >= 0 => p,
            _ => h.obj_row3(obj),
        };
        for i in 0..4 {
            s.target_b50[i] += s.offset_be0[i];
        }
        if s.flags_1110 & 0x40 != 0 {
            // inferred: the random range arguments are not visible.
            let r = h.rand_int(0, 0) as i16 as f32;
            let side = h.side_vector();
            s.target_b50[0] += side[0] * r;
            s.target_b50[2] += side[2] * r;
            s.target_b50[3] += side[3] * r;
        }
        if s.flags_1110 & 0x20 != 0 {
            let x = h.rand_float(s.range_ba0[0], s.range_ba0[4]);
            let z = h.rand_float(s.range_ba0[2], s.range_ba0[6]);
            let yaw = h.obj_turn(obj);
            let o = transform_normal(Vec3::new(x, 0.0, z), &rot_y(yaw));
            s.target_b50[0] += o.x;
            s.target_b50[1] += o.y;
            s.target_b50[2] += o.z;
        } else if s.flags_1110 & 0x80 != 0 {
            let a = h.rand_int(0, 0x168) as i16 as f32 * DEG;
            let rx = h.rand_float(0.0, s.range_ba0[4]);
            s.target_b50[0] += a.cos() * (rx + 5.0);
            let rz = h.rand_float(0.0, s.range_ba0[6]);
            s.target_b50[2] += -a.sin() * (rz + 5.0);
        }
    }
    let local = local_of(s, s.target_b50);
    let mut dt = h.frame_time();
    if h.player_vf_32c() {
        dt *= 0.5;
    }
    if h.player_b7e570() {
        dt *= 0.1;
    }
    // inferred: Ghidra drops the result of 0x00A84000 / bit 17 of DAT_01BEA060; the
    // flag that picks the ×1.5 and the off-screen sweep is taken as "off screen".
    let off = !h.on_screen() && h.global_bit(0x01BE_A060, 0x2_0000);
    let room = h.room();
    match s.step_618 {
        0 | 1 => {
            if s.step_618 == 0 {
                launch_step0(s, 7.0);
                s.setup_kind_21(h);
            }
            let sp = s.speed_b90 * dt;
            let w = transform_normal(Vec3::new(0.0, 0.01 * sp, sp), &s.mat_10);
            let v = 0.02 * dt + s.speed_b90;
            s.speed_b90 = if v > 0.3 { 0.3 } else { v };
            if off {
                s.speed_b90 *= 1.5;
            }
            s.prev_910 = s.pos_50;
            s.pos_50[0] += w.x;
            s.pos_50[1] += w.y;
            s.pos_50[2] += w.z;
            roll(s, dt * ROLL_8);
            s.sync_row3();
            s.life_bf0 -= dt;
            s.frames_d80 -= dt;
            if s.frames_d80 < 0.0 {
                s.step_618 = 2;
            }
            if off {
                h.sweep_outscreen(s.prev_910, 0.15, delta(s), room);
            } else {
                h.sweep(s.prev_910, 0.15, delta(s), room);
            }
        }
        2 => {
            let sp = dt * s.speed_b90;
            let w = transform_normal(Vec3::new(0.0, 0.01 * sp, sp), &s.mat_10);
            let d = h.decay();
            let v = (0.04 * dt + s.speed_b90) * d;
            s.speed_b90 = if off { v * 1.5 } else { v };
            s.prev_910 = s.pos_50;
            s.pos_50[0] += w.x;
            s.pos_50[1] += w.y;
            s.pos_50[2] += w.z;
            roll(s, dt * ROLL_8);
            s.sync_row3();
            if s.w1114 != 0 {
                let k = (w.length() + 1.0) * 0.14285715;
                let sc = if k < 2.0 { if k <= 0.2 { 0.2 } else { k } } else { 2.0 };
                h.set_scale([sc; 3]);
            }
            if local.length_squared() >= 4.0 || local.x > 1.0 || local.x < -1.0 {
                h.homing(s.target_b50, 0.1, dt * 0.027925268);
            }
            s.life_bf0 -= dt;
            if s.life_bf0 < 0.0 {
                s.step_618 = 3;
                return;
            }
            if off {
                h.sweep_outscreen(s.prev_910, 0.15, delta(s), room);
            } else {
                h.sweep(s.prev_910, 0.15, delta(s), room);
            }
            if !h.check_416910(0xE) {
                return;
            }
            let d = sub4(s.target_b50, s.pos_50);
            if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() >= 0.5 && s.target_b50[1] <= s.pos_50[1] {
                return;
            }
            s.pos_50 = s.target_b50;
            h.fade_out(180.0, 0);
            h.hit_record(&record_up(s, s.target_b50));
            crate::obj_base_ad::explosion(s, h);
            s.step_618 = 3;
            h.end();
            finish(s);
        }
        3 => {
            h.end();
            finish(s);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obj_base_ad::tests::Rec;

    impl FlightHost for Rec {
        fn frame_time(&mut self) -> f32 { self.dt }
        fn decay(&mut self) -> f32 { self.decay }
        fn homing_rate(&mut self, a: f32) -> f32 { a }
        fn parent_object(&mut self) -> Handle { 0 }
        fn obj_pos(&mut self, _o: Handle) -> [f32; 4] { [0.0; 4] }
        fn obj_row3(&mut self, _o: Handle) -> [f32; 4] { [0.0; 4] }
        fn bone_pos(&mut self, _o: Handle, _b: i16) -> Option<[f32; 4]> { None }
        fn refresh_ids(&mut self) { self.log.push("ids".into()); }
        fn homing(&mut self, _t: [f32; 4], r: f32, a: f32) { self.log.push(format!("homing {r:.3} {a:.4}")); }
        fn sweep(&mut self, _p: [f32; 4], r: f32, _d: [f32; 4], _rm: u32) { self.log.push(format!("sweep {r}")); }
        fn sweep_outscreen(&mut self, _p: [f32; 4], _r: f32, _d: [f32; 4], _rm: u32) { self.log.push("outscreen".into()); }
        fn ray(&mut self, _p: [f32; 4], r: f32, _d: [f32; 4], f: u32) { self.log.push(format!("ray {r} {f:#x}")); }
        fn ray_segment(&mut self, _p: [f32; 4], _q: [f32; 4], f: u32, a: u32, b: u32) { self.log.push(format!("segment {f:#x} {a} {b}")); }
        fn pinball_ray(&mut self, _p: [f32; 4], _q: [f32; 4], _f: u32) { self.log.push("pinball".into()); }
        fn ray_flags(&mut self, n: u32) -> u32 { n }
        fn spot_effect(&mut self, _o: [f32; 3], _r: [f32; 3], _a: f32, _b: f32) { self.log.push("spot".into()); }
        fn spot_effect_b(&mut self, _r: f32) {}
        fn player_busy(&mut self) -> bool { false }
        fn player_b7e570(&mut self) -> bool { false }
        fn player_ac5e20(&mut self) -> bool { false }
        fn player_vf_32c(&mut self) -> bool { false }
        fn marker_visible(&mut self) -> bool { false }
        fn marker_clear(&mut self, _m: Handle) {}
        fn global_bit(&mut self, _a: u32, _b: u32) -> bool { false }
        fn lead_point(&mut self, t: [f32; 4], _v: [f32; 2], _p: [f32; 4], _s: f32) -> [f32; 4] { t }
        fn los_blocked(&mut self, _p: [f32; 4], _t: [f32; 4], _f: u32) -> bool { false }
        fn motion_done(&mut self) -> bool { true }
        fn setup_kind_e(&mut self) { self.log.push("setup_e".into()); }
        fn reflect(&mut self, v: [f32; 3], _n: [f32; 4]) -> [f32; 3] { [-v[0], v[1], -v[2]] }
        fn warn_degenerate(&mut self) {}
        fn follow_parent(&mut self) {}
        fn carrier_effect_stop(&mut self) {}
        fn delete(&mut self) { self.log.push("delete".into()); }
        fn on_screen(&mut self) -> bool { true }
        fn side_vector(&mut self) -> [f32; 4] { [1.0, 0.0, 0.0, 0.0] }
        fn obj_turn(&mut self, _o: Handle) -> f32 { 0.0 }
        fn set_scale(&mut self, _s: [f32; 3]) {}
        fn check_416910(&mut self, _n: u32) -> bool { false }
    }

    fn host() -> Rec {
        Rec { dt: 1.0, decay: 1.0, vol: 1, ..Default::default() }
    }

    #[test]
    fn ballistic_applies_gravity_after_the_move() {
        let mut h = host();
        let mut s = Shot { step_618: 1, vel_920: [1.0, 0.0, 0.0, 0.0], gravity_b94: -0.5, life_bf0: 2.0, ..Default::default() };
        update_3d(&mut s, &mut h);
        assert_eq!(s.pos_50[..3], [1.0, 0.0, 0.0]);
        assert_eq!(s.vel_920[1], -0.5);
        assert_eq!(s.vel_1170, s.vel_920);
        assert_eq!(h.log, ["segment 0x30015 2 5"]);
        s.life_bf0 = 0.5;
        update_3d(&mut s, &mut h);
        assert_eq!(s.step_618, 2);
        update_3d(&mut s, &mut h);
        assert_eq!((s.ended_f10, s.deleted_4e4), (1, 1));
    }

    #[test]
    fn missile_launch_then_cruise() {
        let mut h = host();
        let mut s = Shot { kind_930: 1, speed_b90: 0.5, life_bf0: 100.0, ..Default::default() };
        update_missile(&mut s, &mut h);
        // Step 0 → 1 in the same frame, moved 0.5 along +Z, speed + 0.01.
        assert_eq!(s.step_618, 1);
        assert!((s.pos_50[2] - 0.5).abs() < 1e-6);
        assert!((s.speed_b90 - 0.51).abs() < 1e-6);
        assert!(h.log.iter().any(|l| l.starts_with("homing 0.060")));
        assert!(h.log.contains(&"ray 0.5 0x30005".to_string()));
        for _ in 0..10 {
            update_missile(&mut s, &mut h);
        }
        assert_eq!(s.step_618, 2);
        assert_eq!(s.frames_d80, 0.0);
        h.log.clear();
        update_missile(&mut s, &mut h);
        assert!(h.log.contains(&"spot".to_string()));
    }

    #[test]
    fn kind_26_sinks_and_caps() {
        let mut h = host();
        let mut s = Shot { kind_930: 0x26, step_618: 1, frames_d80: 5.0, speed_b90: 0.0, life_bf0: 9.0, ..Default::default() };
        update_missile(&mut s, &mut h);
        assert!((s.pos_50[1] + 0.025).abs() < 1e-6);
        assert!(!h.log.iter().any(|l| l.starts_with("homing")));
        s.step_618 = 2;
        s.speed_b90 = 0.6;
        update_missile(&mut s, &mut h);
        assert_eq!(s.speed_b90, 0.5);
    }

    #[test]
    fn kind_40_climbs_away_within_5m() {
        let mut h = host();
        let mut s = Shot { step_618: 2, life_bf0: 10.0, target_b50: [0.0, 0.0, 3.0, 0.0], ..Default::default() };
        update_40(&mut s, &mut h);
        assert_eq!(s.sub_61c, 1);
        assert_eq!(s.target_b50[1], 1000.0 + s.pos_50[1]);
        h.log.clear();
        update_40(&mut s, &mut h);
        assert!(h.log[0].starts_with("homing 0.500"));
    }

    #[test]
    fn bomb_record_then_fade() {
        let mut h = host();
        let mut s = Shot { step_618: 3, ..Default::default() };
        update_bomb(&mut s, &mut h);
        assert_eq!(h.log, ["record", "fade 1"]);
        assert_eq!((s.step_618, s.life_bf0, s.ended_f10), (4, 1.0, 1));
    }

    #[test]
    fn pinball_bounces_on_flat_ground() {
        let mut h = host();
        h.hit = Some(RayHit { pos: [0.0, 2.0, 0.0, 1.0], normal: [0.0, 1.0, 0.0, 0.0], obj: 0 });
        let mut s = Shot { step_618: 2, speed_b90: 1.0, life_bf0: 5.0, ..Default::default() };
        update_pinball(&mut s, &mut h);
        assert_eq!((s.step_618, s.life_bf0), (3, 300.0));
        assert!((s.pos_50[1] - 2.2).abs() < 1e-6);
        assert!((s.speed_b90 - 0.7).abs() < 1e-6);
        assert_eq!(h.log.last().unwrap(), "colour");
        // A wall contact (not flat) ends it.
        h.hit = Some(RayHit { normal: [1.0, 0.0, 0.0, 0.0], ..Default::default() });
        let mut s = Shot { step_618: 2, life_bf0: 5.0, ..Default::default() };
        update_pinball(&mut s, &mut h);
        assert_eq!(s.step_618, 99);
    }

    #[test]
    fn falling_kind_3b_stops_at_target_height() {
        let mut h = host();
        let mut s = Shot { step_618: 1, life_bf0: 100.0, target_b50: [0.0, -0.4, 0.0, 0.0], ..Default::default() };
        update_3b(&mut s, &mut h);
        assert!(s.speed_b90 > 0.0 && s.speed_b90 < 0.001);
        for _ in 0..10000 {
            update_3b(&mut s, &mut h);
            if s.step_618 != 1 {
                break;
            }
        }
        assert_eq!(s.step_618, 2);
        assert!(s.speed_b90 <= 0.45);
    }

    #[test]
    fn kind_24_speed_cap_and_roll() {
        let mut h = host();
        let mut s = Shot { step_618: 1, speed_b90: 0.399, ..Default::default() };
        update_24(&mut s, &mut h);
        assert_eq!(s.speed_b90, 0.4);
        assert!((s.mat_10[0] - ROLL_8.cos()).abs() < 1e-6);
        assert_eq!(h.log, ["ray 0.15 0x30005"]);
    }

    #[test]
    fn kind_33_counts_substeps() {
        let mut h = host();
        let mut s = Shot { step_618: 1, ..Default::default() };
        update_33(&mut s, &mut h);
        assert_eq!(s.sub_61c, 1);
        assert!(h.log.contains(&"ids".to_string()));
    }
}
