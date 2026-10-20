//! The lock-on camera, `Camera::StateLockOn` (vtable `0x016C3F34`: enter
//! `0x00DC6ED0`, update `0x00DD1CF0`), translated *(exe)*.
//!
//! The state keeps three views of the Raiden → enemy line (`+0x10` the
//! main one, `+0x370` its mirror across the line, `+0x1C0` the "escape"
//! view used while the main one is blocked) and a work block (`+0x520`)
//! with both characters' smoothed velocities. Each view is a frame for
//! screen projection (eye / target / up, `0x00DB6E20` / `0x00DB6FD0`) plus
//! its angles, distance, height and two eases; `0x00DD0900` steps one
//! view: the yaw (`0x00DC3EA0`, or the escape search `0x00DCBF70`), the
//! pitch from the look limits (`0x00DC4030`), the screen framing of both
//! characters (`0x00DC3A00`, `0x00DBF6E0`), the look-at along the view
//! (`0x00DBBD10`), the distance (`0x00DC3B10`), the height (`0x00DBBE30`),
//! Raiden's own framing, then the output pose (`0x00DB28B0`). The update
//! flips to the mirror or to the escape view when sphere casts from
//! Raiden's chest to the eye hit a wall (`0x00DCC340` ±10°, `0x00DCC620`
//! ±30°), and blends the camera toward the chosen pose (`0x00DC6F70`:
//! a spherical blend at an eased 0..0.08 a frame, then Raiden's framing).
//!
//! `CameraFactorEnemy.bxm` (`crate::follow_cam::LockOnParams`) gives the
//! per-enemy values by group.

use crate::collision::CollisionWorld;
use crate::follow_cam::{wrap, Ease, LockOnParams};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// `DAT_01F206DC` / `DAT_01F206E0`: the back buffer the screen tests use
/// (*inferred* 1280×720: only ratios matter).
const SCREEN_W: f32 = 1280.0;
const SCREEN_H: f32 = 720.0;
/// The screen-fit helpers' fixed half field of view (doubles `0x016C42E8`
/// / `0x01640330`: 25° and 50°).
const HALF_FOV: f32 = 0.436_332_3;
/// `DAT_0163D304`: 50°, the lock-on field of view.
pub const LOCK_FOVY: f32 = 0.872_664_6;
/// Projection planes (*inferred*; project and unproject use the same).
const ZN: f32 = 0.1;
const ZF: f32 = 10000.0;
const EPS: f32 = 1.192_092_9e-7;

/// One object of the line: position (feet), extent (`+0x160`, half sizes,
/// y scaled by `BoundRateY`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Body {
    pub pos: Vec3,
    pub ext: Vec3,
}

/// The locked target as the caller sees it.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// `+0x40`: the enemy's position (its feet).
    pub pos: Vec3,
    /// Half width / half height of its body (`+0x160`, *inferred* from
    /// its capsule).
    pub ext: Vec3,
    /// The point `0x00DB5A00` aims at (Gekko: 1 m behind its root).
    pub aim: Vec3,
    pub params: LockOnParams,
    pub default: LockOnParams,
    /// A new target (the work's object changed, `0x00DB2B80`).
    pub id: u64,
}

/// The view as a projection frame (`+0x10` of a view; the `this` of
/// `0x00DB6E20` & co.).
#[derive(Debug, Clone, Copy)]
struct Frame {
    eye: Vec3,
    target: Vec3,
    up: Vec3,
    fovy: f32,
}

impl Frame {
    fn view(&self) -> Mat4 {
        Transform::from_translation(self.eye).looking_at(self.target, self.up).to_matrix().inverse()
    }

    fn scales(&self) -> (f32, f32, f32, f32) {
        let ys = 1.0 / (self.fovy * 0.5).tan();
        let xs = ys / (SCREEN_W / SCREEN_H);
        (xs, ys, ZF / (ZN - ZF), ZN * ZF / (ZN - ZF))
    }

    /// `0x00DA70F0`: screen x, y (pixels, y down) and depth (NDC z).
    fn project_front(&self, p: Vec3) -> Vec3 {
        let v = self.view().transform_point3(p);
        let w = -v.z;
        if w.abs() < 1e-6 {
            return Vec3::new(SCREEN_W * 0.5, SCREEN_H * 0.5, 0.0);
        }
        let (xs, ys, p10, p14) = self.scales();
        let nx = xs * v.x / w;
        let ny = ys * v.y / w;
        let nz = (p10 * v.z + p14) / w;
        Vec3::new(SCREEN_W * (nx + 1.0) * 0.5, SCREEN_H * (1.0 - ny) * 0.5, nz)
    }

    /// `0x00DB6E20`: a point behind the eye is turned π about the up axis
    /// and mirrored (x from the right edge, depth negated).
    fn project(&self, p: Vec3) -> Vec3 {
        let dir = (self.target - self.eye).normalize_or(Vec3::Z);
        let rel = p - self.eye;
        if rel.dot(dir) >= 0.0 {
            return self.project_front(p);
        }
        let r = Quat::from_axis_angle(self.up.normalize_or(Vec3::Y), PI) * rel;
        let s = self.project_front(self.eye + r);
        Vec3::new(SCREEN_W - s.x, s.y, -s.z)
    }

    /// `0x00DB6C80`: the world point under a screen point.
    fn unproject_front(&self, s: Vec3) -> Vec3 {
        let (xs, ys, p10, p14) = self.scales();
        let d = p14 / (s.z + p10);
        let xv = ((s.x * 2.0) / SCREEN_W - 1.0) * d / xs;
        let yv = -(((s.y * 2.0) / SCREEN_H - 1.0) * d) / ys;
        self.view().inverse().transform_point3(Vec3::new(xv, yv, -d))
    }

    /// `0x00DB6FD0`: the inverse of `project` (a negative depth = behind).
    fn unproject(&self, s: Vec3) -> Vec3 {
        if s.z > 0.0 {
            return self.unproject_front(s);
        }
        let q = self.unproject_front(Vec3::new(SCREEN_W - s.x, s.y, -s.z));
        let r = Quat::from_axis_angle(self.up.normalize_or(Vec3::Y), PI) * (q - self.eye);
        self.eye + r
    }

    /// The view's right axis scaled (`0x00DDC1D0` order 5 of the frame's
    /// angles applied to (x, 0, 0)).
    fn side(&self, x: f32) -> Vec3 {
        let f = self.target - self.eye;
        let yaw_back = (-f.x).atan2(-f.z);
        // Rotating (x, 0, 0) by the frame's yaw (+π: the back direction).
        Quat::from_rotation_y(yaw_back + PI) * Vec3::new(x, 0.0, 0.0)
    }

    /// `0x00DA7260`: the signed horizontal angle between `d` and the view.
    fn h_angle(&self, d: Vec3) -> f32 {
        let a = Vec3::new(d.x, 0.0, d.z);
        let f = self.target - self.eye;
        let b = Vec3::new(f.x, 0.0, f.z);
        if a.length() <= EPS || b.length() <= EPS {
            return 0.0;
        }
        let (a, b) = (a.normalize(), b.normalize());
        let ang = acos(b.dot(a));
        if ang != 0.0 && ang != PI && b.x * a.z - b.z * a.x < 0.0 {
            -ang
        } else {
            ang
        }
    }

    /// `0x00DB75F0`: the pitch change that puts `p` (screen `s`) at screen
    /// row `y`.
    fn pitch_to(&self, p: Vec3, s: Vec3, y: f32) -> f32 {
        let q = self.unproject(Vec3::new(s.x, y, s.z.abs()));
        let a = p - self.eye;
        let b = q - self.eye;
        let va = Vec3::new(0.0, a.y, Vec2::new(a.x, a.z).length());
        let vb = Vec3::new(0.0, b.y, Vec2::new(b.x, b.z).length());
        if va.length() <= EPS || vb.length() <= EPS {
            return 0.0;
        }
        let (va, vb) = (va.normalize(), vb.normalize());
        let ang = acos(vb.z * va.z + vb.x * va.x + vb.y * va.y);
        // `DAT_0163DAFC` / `DAT_0163D99C`: only turns of 0.001..0.999 rad.
        if !(0.001..=0.999).contains(&ang.abs()) {
            return 0.0;
        }
        if vb.z * va.y - vb.y * va.z <= 0.0 {
            ang
        } else {
            -ang
        }
    }

    /// `0x00DB71A0`: the yaw change that puts `p` (screen `s`) at screen
    /// column `x`; `sign` > 0 / < 0 forces the turn's sign.
    fn yaw_to(&self, p: Vec3, s: Vec3, x: f32, sign: f32) -> f32 {
        let q = self.unproject(Vec3::new(x, s.y, s.z.abs()));
        let a = Vec3::new(p.x - self.eye.x, 0.0, p.z - self.eye.z);
        let b = Vec3::new(q.x - self.eye.x, 0.0, q.z - self.eye.z);
        if a.length() <= EPS || b.length() <= EPS {
            return 0.0;
        }
        let (a, b) = (a.normalize(), b.normalize());
        let ang = acos(b.z * a.z + b.x * a.x);
        if sign == 0.0 {
            if b.x * a.z - b.z * a.x > 0.0 {
                -ang
            } else {
                ang
            }
        } else if sign <= 0.0 {
            -ang
        } else {
            ang
        }
    }
}

/// `0x00DDBB50`: acos clamped to [−1, 1].
fn acos(x: f32) -> f32 {
    if x <= -1.0 {
        PI
    } else if x >= 1.0 {
        0.0
    } else {
        x.acos()
    }
}

/// `0x00DBF6E0`: the world offset that frames `bodies` (each with its
/// screen margin) between the margins; `centre` ≥ 0 also centres them.
fn frame_bodies(f: &Frame, bodies: &[(Body, f32)], centre: f32) -> Vec3 {
    let dir = (f.target - f.eye).normalize_or(Vec3::Z);
    let (mut left, mut right) = (0.0f32, 0.0f32); // local_15c / local_154
    let (mut best, mut best_at) = (0.0f32, Vec3::ZERO); // local_158 / local_150
    let (mut min_a, mut max_b) = (0.0f32, 0.0f32);
    let (mut min_pt, mut max_pt) = (Vec3::ZERO, Vec3::ZERO);
    let mut f3 = 0.0f32;
    for (i, (b, margin)) in bodies.iter().enumerate() {
        let mut p = b.pos;
        let t = (p - f.eye).dot(dir);
        if t < 1.5 {
            p += dir * (1.5 - t);
        }
        let lo = margin * SCREEN_W;
        let hi = (1.0 - margin) * SCREEN_W;
        let side = f.side((b.ext.x.abs() + b.ext.z.abs()) * 0.5);
        let pa = p - side;
        let pb = p + side;
        let a = f.project(pa).x;
        let bx = f.project(pb).x;
        if i == 0 || a < min_a {
            min_a = a;
            min_pt = pa;
        }
        if i == 0 || max_b < bx {
            max_b = bx;
            max_pt = pb;
        }
        if lo < a {
            if bx <= hi {
                let mut r = bx - hi;
                f3 = a - lo;
                if i != 0 && r <= right {
                    r = right;
                }
                right = r;
                if i != 0 && left <= f3 {
                    f3 = left;
                }
                // LAB_00dbfc12
                left = f3;
                if right == 0.0 {
                    f3 = right;
                    if left == 0.0 {
                        break;
                    }
                }
            } else {
                right = 0.0;
                let mut l = a - lo;
                if i != 0 && left <= l {
                    l = left;
                }
                left = l;
                f3 = 0.0;
                if left == 0.0 {
                    break;
                }
                let over = bx - hi;
                let mut v = over;
                if i > 0 {
                    v = 0.0;
                    if over >= 0.0 {
                        v = if left < over { left } else { over };
                    }
                }
                if best < v {
                    best_at = pb;
                    best = v;
                }
                f3 = right;
                if left == 0.0 {
                    break;
                }
            }
        } else {
            f3 = right;
            if hi < bx {
                break;
            }
            left = 0.0;
            let mut r = bx - hi;
            if i != 0 && r <= right {
                r = right;
            }
            right = r;
            f3 = right;
            if right == 0.0 {
                break;
            }
            let under = a - lo;
            let mut v = right;
            if right <= under {
                v = under;
                if under > 0.0 {
                    v = 0.0;
                }
            }
            f3 = left;
            if v < best {
                best_at = pa;
                best = v;
            }
            // LAB_00dbfc12
            left = f3;
            if right == 0.0 {
                f3 = right;
                if left == 0.0 {
                    break;
                }
            }
        }
        f3 = right;
    }
    if centre >= 0.0 {
        let mid = (max_b + min_a) * 0.5;
        let half = SCREEN_W * centre * 0.5;
        let lo = SCREEN_W * 0.5 - half;
        let hi = half + SCREEN_W * 0.5;
        if lo <= mid || f3 == 0.0 {
            if hi < mid && left != 0.0 {
                let d = mid - hi;
                if d >= f3 || d.is_nan() {
                    f3 = d;
                    if d > left {
                        f3 = left;
                    }
                }
                left = f3;
                if best < left {
                    best_at = max_pt;
                    best = left;
                }
            }
        } else {
            let d = mid - lo;
            if f3 <= d {
                f3 = d;
                if left < d {
                    f3 = left;
                }
            }
            if f3 < best {
                best_at = min_pt;
                best = f3;
            }
        }
    }
    if best != 0.0 {
        let s = f.project(best_at);
        let q = f.unproject(Vec3::new(s.x - best, s.y, s.z));
        return best_at - q;
    }
    Vec3::ZERO
}

/// One view of the line (`0x00DC3840` sets it up; `0x00DD0900` steps it).
#[derive(Debug, Clone, Copy)]
struct View {
    /// `+0x00` bit 0: the escape view (`0x00DC41E0`).
    escape: bool,
    frame: Frame,
    /// `+0xE0` distance, `+0x100` / `+0x104` pitch (exe: + = above) and
    /// view yaw.
    dist: f32,
    ax: f32,
    yaw: f32,
    /// `+0x114` look-at height above Raiden, `+0x118` / `+0x11C` the
    /// pitch base / minimum.
    height: f32,
    ang_x_base: f32,
    ang_x_min: f32,
    /// `+0x120` pull-back, `+0x124` the screen-line pull-back, `+0x128`
    /// the escape view's fit.
    pull: f32,
    line_pull: f32,
    fit: f32,
    /// `+0x130` / `+0x140` the output eye / target, `+0x178` its fov.
    out_eye: Vec3,
    out_target: Vec3,
    out_fovy: f32,
    /// `+0x180` / `+0x190`: the eases.
    e1: Ease,
    e2: Ease,
    /// `+0x1A4`: the escape search's last offset.
    search: f32,
}

impl View {
    /// `0x00DA7460`: eye from the target, angles and distance.
    fn place_eye(&mut self) {
        self.frame.eye = self.frame.target + crate::follow_cam::eye_offset(self.ax, self.yaw, self.dist);
    }

    /// `0x00DB7750`: angles from eye / target.
    fn read_angles(&mut self) {
        let d = self.frame.target - self.frame.eye;
        let pitch = d.y.atan2(Vec2::new(d.x, d.z).length());
        self.ax = -pitch;
        self.yaw = wrap((-d.x).atan2(-d.z) + PI);
        self.dist = d.length();
    }

    fn set_yaw(&mut self, yaw: f32) {
        self.yaw = wrap(yaw);
        self.place_eye();
    }

    fn shift(&mut self, d: Vec3) {
        self.frame.eye += d;
        self.frame.target += d;
    }
}

/// The work block (`+0x520`, `0x00DB2B80` / `0x00DBC080`).
#[derive(Debug, Clone, Copy, Default)]
struct Work {
    prev_p: Vec3,
    prev_t: Vec3,
    vel_p: Vec3,
    vel_t: Vec3,
    id: u64,
    /// `+0x10` / `+0x20` Raiden, `+0x30` / `+0x40` the enemy, `+0x50` its
    /// aim point.
    p: Body,
    t: Body,
    aim: Vec3,
    /// Raiden where he is (the framing of `0x00DD0900`'s end).
    now: Body,
}

/// `Camera::StateLockOn`.
#[derive(Debug, Clone)]
pub struct LockOnCam {
    /// Raiden's (grounded, vertical velocity): the pull-back's gate.
    pub subject_ground: (bool, f32),
    /// `0x00DC3B10` skips the `+0x120` update when `DAT_01BEA094 & 0x20000`
    /// is set and the player manager (`0x00C13920`) has a player 1
    /// (vt+0x28(1)). The port runs one player, so this stays false.
    pub pull_frozen: bool,
    /// `+0x6E0..`: the blend toward the chosen pose (10 frames, s 0.5, a 1).
    blend: Ease,
    work: Work,
    main: View,
    escape_view: View,
    mirror: View,
    /// `+0x04` the escape view in use, `+0x6F0` its hold, `+0x6F4` the
    /// mirror flip's hold.
    escaping: bool,
    hold: i32,
    flip_hold: i32,
    /// `+0x700..`: the blended pose (eye, target, up, fov).
    eye: Vec3,
    target: Vec3,
    up: Vec3,
    fovy: f32,
    params: LockOnParams,
    default: LockOnParams,
    ang_x_max: f32,
}

/// The output of a step.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub eye: Vec3,
    pub target: Vec3,
    pub fovy: f32,
    /// The camera's angles (`+0x360` / `+0x364`) from the pose.
    pub ax: f32,
    pub yaw: f32,
}

impl LockOnCam {
    /// `0x00DC6ED0`: entered from the current camera (eye, target, fov).
    pub fn enter(eye: Vec3, target: Vec3, fovy: f32, player: Body, t: &Target, ang_x_max_deg: f32) -> LockOnCam {
        let frame = Frame { eye, target, up: Vec3::Y, fovy };
        let mut cam = LockOnCam {
            subject_ground: (true, 0.0),
            pull_frozen: false,
            blend: Ease { dur: 10.0, elapsed: 0.0, s: 0.5, a: 1.0 },
            work: Work { prev_p: player.pos, prev_t: t.pos, id: t.id, ..default() },
            main: Self::view(frame, t),
            escape_view: Self::view(frame, t),
            mirror: Self::view(frame, t),
            escaping: false,
            hold: 0,
            flip_hold: 0,
            eye,
            target,
            up: Vec3::Y,
            fovy,
            params: t.params,
            default: t.default,
            ang_x_max: ang_x_max_deg.to_radians(),
        };
        cam.work.p = player;
        cam.work.t = Body { pos: t.pos, ext: t.ext };
        cam.work.aim = t.aim;
        cam
    }

    /// `0x00DC3840`: a view on the current camera.
    fn view(frame: Frame, t: &Target) -> View {
        let p7 = t.params.group(7, &t.default);
        let p3 = t.params.group(3, &t.default);
        let mut base = p3.ang_x_base;
        if p3.control_flag & 0x8000_0000 != 0 {
            let h = t.ext.y + t.ext.y;
            if h > 3.0 {
                base -= ((h - 3.0) * (1.0 / 3.0)).min(1.0) * 0.122_173_05;
            }
        }
        let mut v = View {
            escape: false,
            frame,
            dist: 0.0,
            ax: 0.0,
            yaw: 0.0,
            height: 1.4 + p7.height_base,
            ang_x_base: base,
            ang_x_min: p3.ang_x_min,
            pull: 0.0,
            line_pull: 0.0,
            fit: 0.0,
            out_eye: frame.eye,
            out_target: frame.target,
            out_fovy: LOCK_FOVY,
            e1: Ease { dur: 0.0, elapsed: 0.0, s: 0.0, a: 0.0 },
            e2: Ease { dur: 0.0, elapsed: 0.0, s: 0.0, a: 0.0 },
            search: PI,
        };
        v.frame.up = Vec3::Y;
        v.read_angles();
        v
    }

    fn eases(v: &mut View, d1: f32, d2: f32) {
        v.e1 = Ease { dur: d1, elapsed: 0.0, s: 1.4, a: 0.5 };
        v.e2 = Ease { dur: d2, elapsed: 0.0, s: 1.4, a: 0.5 };
    }

    /// `0x00DB2B80` + `0x00DBC080` (`predict`) / `0x00DBC340` (without).
    fn update_work(&mut self, player: Body, t: &Target, predict: bool) {
        let w = &mut self.work;
        if predict {
            if t.id == w.id {
                w.vel_p = w.vel_p * 0.8 + (player.pos - w.prev_p) * 0.2;
                w.vel_t = w.vel_t * 0.8 + (t.pos - w.prev_t) * 0.2;
            } else {
                w.vel_p = Vec3::ZERO;
                w.vel_t = Vec3::ZERO;
            }
            w.id = t.id;
            w.prev_p = player.pos;
            w.prev_t = t.pos;
            let rate = t.params.group(9, &t.default).move_predictive_rate;
            let rel = w.vel_t * rate - w.vel_p;
            w.p = Body { pos: player.pos + w.vel_p, ext: player.ext };
            w.t = Body { pos: rel + t.pos, ext: t.ext };
            w.aim = rel + t.aim;
        } else {
            w.p = Body { pos: player.pos, ext: player.ext };
            w.t = Body { pos: t.pos, ext: t.ext };
            w.aim = t.aim;
        }
        w.now = player;
    }

    fn p(&self, group: u32) -> &LockOnParams {
        self.params.group(group, &self.default)
    }

    /// `0x00DBBF50`: too close to the line's direction (within
    /// `EscapeOverlapRange`): the yaw leaves the line by `EscapeOverlapYAng`.
    fn escape_overlap(&self, v: &mut View) {
        let p = self.p(8);
        let w = &self.work;
        let d = w.p.pos - w.t.pos;
        if d.length_squared() > p.escape_overlap_range * p.escape_overlap_range {
            return;
        }
        let line = (w.t.pos.x - w.p.pos.x).atan2(w.t.pos.z - w.p.pos.z);
        let off = wrap(line - v.yaw);
        let lim = p.escape_overlap_y_ang;
        if off.abs() < lim {
            let push = if off >= 0.0 { off - lim } else { lim + off };
            v.set_yaw(push + v.yaw);
        }
    }

    /// `0x00DC04C0`: the yaw change that keeps the aim inside the
    /// `margin` columns.
    fn keep_columns(f: &Frame, p: Vec3, margin: f32, sign: f32) -> f32 {
        let s = f.project(p);
        let half = SCREEN_W * 0.5;
        if s.x < SCREEN_W * margin || (s.x <= half && s.z < 0.0) {
            return f.yaw_to(p, s, SCREEN_W * margin, sign);
        }
        let right = (1.0 - margin) * SCREEN_W;
        if s.x <= right && (s.x <= half || s.z >= 0.0) {
            return 0.0;
        }
        f.yaw_to(p, s, right, sign)
    }

    /// `0x00DA73A0`: how far the line is off `ang` (sign: toward it).
    fn into_turn(f: &Frame, to: Vec3, from: Vec3, ang: f32) -> f32 {
        let a = f.h_angle(to - from);
        let x = a.abs() - ang;
        if x <= EPS {
            0.0
        } else if a >= 0.0 {
            -x
        } else {
            x
        }
    }

    /// `0x00DB72F0`: the aim's angle off the view kept within
    /// `DirYMin..Max`, signed by the screen order.
    fn dir_window(f: &Frame, aim: Vec3, player: Vec3, min: f32, max: f32) -> f32 {
        let a = f.h_angle(aim - player).abs();
        if a < min {
            let (sa, sp) = (f.project(aim), f.project(player));
            return if sa.x < sp.x { a - min } else { min - a };
        }
        if a <= max {
            return 0.0;
        }
        let (sa, sp) = (f.project(aim), f.project(player));
        if sa.x < sp.x {
            a - max
        } else {
            max - a
        }
    }

    /// `0x00DC3EA0`: the main views' yaw.
    fn step_yaw(&self, v: &mut View, moving: bool) {
        self.escape_overlap(v);
        let p = *self.p(4);
        let w = self.work;
        let mut turn = 0.0;
        let a = Self::into_turn(&v.frame, w.t.pos, w.p.pos, p.into_turn_y_ang);
        if (a * 0.3).abs() > 0.0 {
            turn = a * 0.3;
        }
        let mut d = Self::keep_columns(&v.frame, w.t.pos, p.into_turn_y_margin, turn);
        if d == 0.0 && !moving {
            d = Self::dir_window(&v.frame, w.aim, w.p.pos, p.dir_y_min, p.dir_y_max) * 0.1;
        }
        if turn.abs() < d.abs() {
            turn = d;
        }
        let e = v.e1.value();
        v.set_yaw(e * turn + v.yaw);
    }

    /// `0x00DCBF70`: the escape view's yaw: the first of twelve directions
    /// around the line (from the last one found) whose 5 m sphere cast from
    /// Raiden's chest is free.
    fn step_escape_yaw(&self, v: &mut View, world: Option<&CollisionWorld>) {
        const OFFS: [f32; 12] = [std::f32::consts::FRAC_PI_6, -std::f32::consts::FRAC_PI_6, 0.0, std::f32::consts::FRAC_PI_3, -std::f32::consts::FRAC_PI_3, FRAC_PI_2, -FRAC_PI_2, 2.094_395_2, -2.094_395_2, 2.617_993_8, -2.617_993_8, PI];
        let w = self.work;
        let d = Vec3::new(w.t.pos.x - w.p.pos.x, 0.0, w.t.pos.z - w.p.pos.z);
        let len = d.length();
        if len < EPS {
            return;
        }
        let line = (d.x / len).atan2(d.z / len);
        let from = w.p.pos + Vec3::Y * 1.4;
        let free = |ang: f32| -> Option<f32> {
            let probe = from + Quat::from_rotation_y(ang) * Vec3::new(0.0, 0.0, -5.0);
            let hit = world.is_some_and(|wd| wd.sweep_sphere_except(from, 1.0, probe - from, CollisionWorld::invisible_wall).is_some());
            (!hit).then(|| (v.frame.target.x - probe.x).atan2(v.frame.target.z - probe.z))
        };
        let mut want = line;
        let mut base = 0.0;
        if v.search.abs() < 3.054_326 {
            base = v.search;
            match free(wrap(line + v.search)) {
                Some(y) => want = y,
                None => v.search = PI,
            }
        }
        if v.search.abs() >= 3.054_326 {
            for o in OFFS {
                let off = wrap(o + base);
                if let Some(y) = free(wrap(off + line)) {
                    want = y;
                    v.search = off;
                    break;
                }
            }
        }
        let step = wrap(wrap(wrap(want - v.yaw) * 0.1 + v.yaw) - v.yaw);
        let e = v.e1.value();
        v.set_yaw(e * step + v.yaw);
    }

    /// `0x00DC0730` (lower) / `0x00DC05D0` (upper): the pitch change that
    /// keeps the enemy's feet / top inside the look limits.
    fn look_lower(f: &Frame, b: Body, begin: f32, end: f32, up: f32) -> f32 {
        let (y1, y2, y3) = ((1.0 - begin) * SCREEN_H, (1.0 - end) * SCREEN_H, SCREEN_H * up);
        let top = b.pos + Vec3::Y * (b.ext.y + b.ext.y);
        let (sf, st) = (f.project(b.pos), f.project(top));
        if y1 < sf.y && y3 < st.y {
            return f.pitch_to(b.pos, sf, y1);
        }
        if sf.y < y2 && y3 < st.y {
            return f.pitch_to(b.pos, sf, y2);
        }
        if y3 <= st.y {
            return 0.0;
        }
        f.pitch_to(top, st, y3)
    }

    fn look_upper(f: &Frame, b: Body, begin: f32, end: f32, down: f32) -> f32 {
        let y3 = (1.0 - down) * SCREEN_H;
        let top = b.pos + Vec3::Y * (b.ext.y + b.ext.y);
        let (sf, st) = (f.project(b.pos), f.project(top));
        if st.y < begin * SCREEN_H && sf.y < y3 {
            return f.pitch_to(top, st, begin * SCREEN_H);
        }
        if end * SCREEN_H < st.y && sf.y < y3 {
            return f.pitch_to(top, st, end * SCREEN_H);
        }
        if sf.y <= y3 {
            return 0.0;
        }
        f.pitch_to(b.pos, sf, y3)
    }

    /// `0x00DC4030`: the pitch: the base, eased toward the look limits by
    /// the height difference beyond 1 m (full at 3 m).
    fn step_pitch(&self, v: &mut View) {
        let w = self.work;
        let mut ax = v.ang_x_base;
        let dy = w.t.pos.y - w.p.pos.y;
        if dy.abs() - 1.0 > 0.0 {
            let k = ((dy.abs() - 1.0) * 0.5).clamp(0.0, 1.0);
            let d = if w.p.pos.y >= w.t.pos.y || w.p.pos.y.is_nan() {
                let p = self.p(6);
                Self::look_lower(&v.frame, w.t, p.lower_look_down_begin, p.lower_look_down_end, p.lower_look_up)
            } else {
                let p = self.p(5);
                Self::look_upper(&v.frame, w.t, p.upper_look_up_begin, p.upper_look_up_end, p.upper_look_down)
            };
            ax = ((d + v.ax) - ax) * k + ax;
        }
        v.ax = wrap(ax);
        v.place_eye();
    }

    /// `0x00DC0240`: the escape view's extra distance so the enemy's sides
    /// fit within `a` of the screen edges.
    fn fit_width(f: &Frame, b: Body, a: f32) -> f32 {
        let side = f.side((b.ext.x.abs() + b.ext.z.abs()) * 0.5);
        let dir = (f.target - f.eye).normalize_or(Vec3::Z);
        let t = HALF_FOV.tan() * (SCREEN_W / SCREEN_H);
        let mut best = 0.0f32;
        for (k, p) in [b.pos - side, b.pos + side].into_iter().enumerate() {
            let s = f.project(p);
            let depth = (p - f.eye).dot(dir).abs();
            let over = if k == 0 { a * SCREEN_W - s.x } else { s.x - (1.0 - a) * SCREEN_W };
            if over > 0.0 {
                best = best.max(depth * (over / SCREEN_W) * 2.0 * t);
            }
        }
        best
    }

    /// `0x00DBFFB0` (*inferred* shape: its stack frame does not
    /// decompile): the extra distance so the enemy's top fits below `a`
    /// of the screen height.
    fn fit_height(f: &Frame, b: Body, a: f32) -> f32 {
        let dir = (f.target - f.eye).normalize_or(Vec3::Z);
        let top = b.pos + Vec3::Y * (b.ext.y + b.ext.y);
        let s = f.project(top);
        let over = a * SCREEN_H - s.y;
        if over <= 0.0 {
            return 0.0;
        }
        (top - f.eye).dot(dir).abs() * (over / SCREEN_H) * 2.0 * HALF_FOV.tan()
    }

    /// `0x00DBFE60` on the view: the target's top (pos.y + 2 ext.y) against
    /// 5 %..10 % of the screen height.
    fn pull_back_delta(f: &Frame, b: Body) -> f32 {
        let dir = (f.target - f.eye).normalize_or(Vec3::Z);
        let top = b.pos + Vec3::Y * (b.ext.y + b.ext.y);
        crate::camera_steer::pull_back(f.project(top).y, (top - f.eye).dot(dir).abs(), SCREEN_H)
    }

    /// Original: 0x00DC3B10 (the lock-on distance: base, escape fit, `+0x120`
    /// pull-back with its player-1 gate, `+0x124` line pull, eased).
    fn step_dist(&self, v: &mut View) {
        let p2 = *self.p(2);
        let mut base = p2.dist_min;
        if v.escape {
            base += 2.0;
        }
        v.dist = base;
        v.place_eye();
        let w = self.work;
        if v.escape {
            let fit = Self::fit_width(&v.frame, w.t, 0.05).max(Self::fit_height(&v.frame, w.t, 0.1)).clamp(0.0, 2.0);
            v.fit = fit;
            v.dist = fit + base + v.pull + v.line_pull;
            v.place_eye();
        }
        // `+0x120`: Raiden's (grounded, vertical velocity) gate the growth.
        if !self.pull_frozen {
            v.pull = crate::camera_steer::pull_back_update(v.pull, self.subject_ground.0, self.subject_ground.1, || Self::pull_back_delta(&v.frame, w.t), p2.dist_max - p2.dist_min);
        }
        // `+0x124`: `PTR_0163B564` (0.0) times the old value below the line.
        let p11 = self.p(11);
        let s = v.frame.project(w.t.pos);
        v.line_pull = if SCREEN_H * p11.pull_back_line_y <= s.y { 0.0 } else { p11.pull_back_dist_offset };
        let e = v.e2.value();
        let prev = v.dist;
        v.dist = e * ((v.fit + base + v.pull + v.line_pull) - prev) + prev;
        v.place_eye();
    }

    /// `0x00DBBE30`: the look-at height.
    fn step_height(&self, v: &mut View) {
        let w = self.work;
        let horiz = Vec2::new(w.t.pos.x - w.p.pos.x, w.t.pos.z - w.p.pos.z).length() - Vec2::new(w.t.ext.x, w.t.ext.z).length();
        let k = (((w.t.pos.y - w.p.pos.y) * 0.25) / horiz.max(1.0)).clamp(-1.2, 0.0);
        let pull = if v.escape { 0.0 } else { (v.pull * 0.5).clamp(0.0, 0.5) };
        let e = v.e2.value();
        let d = ((v.height + w.p.pos.y + pull + k) - v.frame.target.y) * e;
        v.frame.eye.y += d;
        v.frame.target.y += d;
    }

    /// `0x00DBBD10`: the look-at slides along the view to within 0.25 m of
    /// Raiden.
    fn step_along(&self, v: &mut View) {
        let f = v.frame.target - v.frame.eye;
        let n = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::Z);
        let mut s = (self.work.p.pos.x - v.frame.target.x) * n.x + (self.work.p.pos.z - v.frame.target.z) * n.z;
        if s.abs() > 0.25 {
            s = if s <= 0.0 { s + 0.25 } else { s - 0.25 };
            let e = v.e2.value();
            v.shift(Vec3::new(n.x * s * e, 0.0, n.z * s * e));
        }
    }

    /// `0x00DD0900`: one view's frame.
    fn step_view(&self, v: &mut View, moving: bool, world: Option<&CollisionWorld>) {
        v.e1.elapsed = (v.e1.elapsed + 1.0).clamp(0.0, v.e1.dur);
        v.e2.elapsed = (v.e2.elapsed + 1.0).clamp(0.0, v.e2.dur);
        if v.escape {
            self.step_escape_yaw(v, world);
        } else {
            self.step_yaw(v, moving);
        }
        self.step_pitch(v);
        // `0x00DC3A00`: both characters framed (margins 0.1, centred
        // within 0.025).
        let w = self.work;
        let o = frame_bodies(&v.frame, &[(w.p, 0.1), (w.t, 0.1)], 0.025);
        let e = v.e2.value();
        v.shift(Vec3::new(o.x * e, 0.0, o.z * e));
        self.step_along(v);
        self.step_dist(v);
        self.step_height(v);
        // Raiden (where he is) kept inside 0.1 of the edges.
        let o = frame_bodies(&v.frame, &[(w.now, 0.1)], -1.0);
        v.shift(Vec3::new(o.x, 0.0, o.z));
        // `0x00DB28B0`: the output pose.
        let ax = v.ax.clamp(v.ang_x_min, self.ang_x_max);
        v.out_target = v.frame.target;
        v.out_eye = v.frame.target + crate::follow_cam::eye_offset(ax, v.yaw, v.dist);
        v.out_fovy = LOCK_FOVY;
    }

    /// `0x00DD0AC0`: the mirror view: the main one's yaw reflected across
    /// the line, then stepped.
    fn step_mirror(&mut self, moving: bool, world: Option<&CollisionWorld>) {
        let mut c = self.main;
        let w = self.work;
        let line = (-(w.t.pos.x - w.p.pos.x)).atan2(-(w.t.pos.z - w.p.pos.z));
        let off = wrap(self.main.yaw - line);
        c.set_yaw(wrap(line - off));
        self.step_view(&mut c, moving, world);
        self.mirror = c;
    }

    /// `0x00DCC340` (±10°, 0.1 m) / `0x00DCC620` (±30°, 0.5 m): a wall
    /// between Raiden's chest and the view's eye.
    fn blocked(&self, v: &View, cam_eye: Vec3, spread: f32, radius: f32, world: Option<&CollisionWorld>) -> bool {
        let Some(world) = world else { return false };
        let w = self.work;
        let close = Vec2::new(w.p.pos.x - w.t.pos.x, w.p.pos.z - w.t.pos.z).length() <= 15.0;
        if !(close && ((w.p.pos.y - w.t.pos.y).abs() <= 4.0 || cam_eye.distance(w.t.pos) <= 3.0)) {
            return false;
        }
        let from = w.p.pos + Vec3::Y * 1.4;
        let d = v.out_eye - from;
        if d.length() == 0.0 {
            return false;
        }
        for a in [spread, 0.0, -spread] {
            let r = Quat::from_rotation_y(a) * d;
            if let Some(h) = world.sweep_sphere_except(from, radius, r, CollisionWorld::invisible_wall) {
                if Vec2::new(h.normal.x, h.normal.z).length() >= EPS {
                    return true;
                }
            }
        }
        false
    }

    /// `0x00DD1CF0`: one frame. `cam` = the camera's current (eye, yaw).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, player: Body, t: &Target, cam_eye: Vec3, cam_yaw: f32, moving: bool, flip: bool, world: Option<&CollisionWorld>) -> Pose {
        self.params = t.params;
        self.default = t.default;
        self.blend.elapsed = (self.blend.elapsed + 1.0).clamp(0.0, self.blend.dur);
        self.update_work(player, t, true);
        let mut main = self.main;
        self.step_view(&mut main, moving, world);
        self.main = main;
        self.step_mirror(moving, world);
        if !self.main.escape && self.blocked(&self.main, cam_eye, 0.174_532_9, 0.1, world) {
            if !self.escaping {
                let near = wrap(cam_yaw - self.mirror.yaw).abs() < std::f32::consts::FRAC_PI_4;
                if self.flip_hold == 0 && near && !self.blocked(&self.mirror, cam_eye, std::f32::consts::FRAC_PI_6, 0.5, world) {
                    self.main = self.mirror;
                    Self::eases(&mut self.main, 15.0, 10.0);
                    self.flip_hold = 15;
                } else {
                    self.escaping = true;
                    // `0x00DC41E0`: the escape view from the main one.
                    let mut b = self.main;
                    b.escape = true;
                    b.search = PI;
                    Self::eases(&mut b, 15.0, 15.0);
                    self.escape_view = b;
                    self.flip_hold = 15;
                }
            } else if wrap(cam_yaw - self.mirror.yaw).abs() < std::f32::consts::FRAC_PI_4 && (self.mirror.escape || !self.blocked(&self.mirror, cam_eye, 0.174_532_9, 0.1, world)) {
                self.main = self.mirror;
            }
            self.hold = 15;
        }
        if flip {
            self.main = self.mirror;
        }
        let (want_eye, want_target) = if self.escaping {
            self.update_work(player, t, false);
            let mut b = self.escape_view;
            self.step_view(&mut b, moving, world);
            self.escape_view = b;
            (b.out_eye, b.out_target)
        } else {
            (self.main.out_eye, self.main.out_target)
        };
        let pose = self.blend_to(want_eye, want_target, player);
        if self.hold < 1 {
            if self.escaping {
                self.escaping = false;
                Self::eases(&mut self.escape_view, 30.0, 30.0);
            }
        } else {
            self.hold -= 1;
        }
        self.flip_hold = (self.flip_hold - 1).max(0);
        pose
    }

    /// `0x00DC6F70`: the blend toward the chosen pose, then Raiden's
    /// framing, and the camera's angles.
    fn blend_to(&mut self, eye: Vec3, target: Vec3, player: Body) -> Pose {
        let w = self.blend.value() * 0.08;
        let (e, t) = sphere_blend((self.eye, self.target), (eye, target), Vec3::Y, w);
        self.up = (self.up + (Vec3::Y - self.up) * w).normalize_or(Vec3::Y);
        self.fovy = LOCK_FOVY * w + (1.0 - w) * self.fovy;
        let frame = Frame { eye: e, target: t, up: self.up, fovy: self.fovy };
        // The margin argument is the blend weight's stack slot (as read).
        let o = frame_bodies(&frame, &[(player, w)], -1.0);
        self.eye = e;
        self.target = t;
        let (eye, target) = (e + o, t + o);
        let d = target - eye;
        Pose { eye, target, fovy: self.fovy, ax: -d.y.atan2(Vec2::new(d.x, d.z).length()), yaw: d.x.atan2(d.z) }
    }
}

/// `0x00DB6590`: the view pair blended: the eye's offset from the target
/// split along `up` (lerped) and across it (turned toward the new one by
/// `k` of the angle, `0x00DA6CA0`); a straight lerp when the turn is
/// degenerate.
fn sphere_blend(a: (Vec3, Vec3), b: (Vec3, Vec3), up: Vec3, k: f32) -> (Vec3, Vec3) {
    let split = |(eye, target): (Vec3, Vec3)| -> (Vec3, Vec3) {
        let d = target - eye;
        let along = up * up.dot(d);
        (along, d - along)
    };
    let (ala, pa) = split(a);
    let (alb, pb) = split(b);
    let lerp_t = a.1 + (b.1 - a.1) * k;
    if pa.length() > EPS && pb.length() > EPS {
        let (na, nb) = (pa.normalize(), pb.normalize());
        let c = na.dot(nb);
        if (-0.995..=0.995).contains(&c) {
            // The turn's axis is the up axis, signed as the cross product.
            let axis = if na.cross(nb).dot(up) < 0.0 { -up } else { up };
            let ang = acos(c) * k;
            let len = pa.length() + (pb.length() - pa.length()) * k;
            let perp = Quat::from_axis_angle(axis, ang) * na * len;
            let along = ala + (alb - ala) * k;
            return (lerp_t - (along + perp), lerp_t);
        }
    }
    (a.0 + (b.0 - a.0) * k, lerp_t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_round_trip() {
        let f = Frame { eye: Vec3::new(0.0, 2.0, -5.0), target: Vec3::new(0.0, 1.0, 0.0), up: Vec3::Y, fovy: LOCK_FOVY };
        for p in [Vec3::new(1.0, 1.0, 2.0), Vec3::new(-3.0, 0.5, 4.0)] {
            let s = f.project(p);
            assert!((f.unproject(s) - p).length() < 1e-3, "{p} {s} {}", f.unproject(s));
        }
        let c = f.project(f.target);
        assert!((c.x - SCREEN_W * 0.5).abs() < 0.5 && (c.y - SCREEN_H * 0.5).abs() < 0.5);
    }

    #[test]
    fn framing_moves_an_offscreen_body_in() {
        let f = Frame { eye: Vec3::new(0.0, 1.5, -6.0), target: Vec3::new(0.0, 1.5, 0.0), up: Vec3::Y, fovy: LOCK_FOVY };
        let b = Body { pos: Vec3::new(4.0, 0.0, 0.0), ext: Vec3::new(0.35, 0.9, 0.35) };
        let o = frame_bodies(&f, &[(b, 0.1)], -1.0);
        let f2 = Frame { eye: f.eye + o, target: f.target + o, ..f };
        let s = f2.project(b.pos + f.side(0.35));
        assert!(s.x <= SCREEN_W * 0.9 + 1.0, "{o} {s}");
    }
}
